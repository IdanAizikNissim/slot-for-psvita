/*
 * dlopen/dlsym for a platform without dynamic loading.
 *
 * Upstream slot loads libretro cores with libloading (dlopen + dlsym of the
 * retro_* entry points). On the Vita every core is linked into the eboot with
 * its symbols prefixed (mgba_retro_run, gpsp_retro_run, ...; see
 * platform/vita/cores/). These stand-ins resolve
 * "<anything>/<core>_libretro.<ext>" to that core's static symbol table, so
 * slot-retro's loading code runs unchanged.
 */
#include <stddef.h>
#include <string.h>

#include "slot_vita_cores.h"

typedef struct {
	const char *dli_fname;
	void *dli_fbase;
	const char *dli_sname;
	void *dli_saddr;
} Dl_info;

static const char *last_error = NULL;

/* gpsp_vm.c: entry points that must run with gpSP's JIT domain open. */
void *svs_core_override(const char *core, const char *symbol);

static const char *base_name(const char *path) {
	const char *slash = strrchr(path, '/');
	const char *colon = strrchr(path, ':');
	const char *cut = slash > colon ? slash : colon;
	return cut ? cut + 1 : path;
}

void *dlopen(const char *filename, int flags) {
	(void)flags;
	if (!filename) {
		last_error = "dlopen(NULL) is not supported on the Vita";
		return NULL;
	}
	const char *name = base_name(filename);
	for (const SvsStaticCore *core = svs_static_cores; core->name; core++) {
		size_t n = strlen(core->name);
		if (strncmp(name, core->name, n) == 0 && strncmp(name + n, "_libretro", 9) == 0) {
			last_error = NULL;
			return (void *)core;
		}
	}
	last_error = "core is not linked into this build";
	return NULL;
}

void *dlsym(void *handle, const char *symbol) {
	const SvsStaticCore *core = (const SvsStaticCore *)handle;
	if (!core) {
		last_error = "dlsym: null handle";
		return NULL;
	}
	for (const SvsStaticSym *sym = core->syms; sym->name; sym++) {
		if (strcmp(sym->name, symbol) == 0) {
			void *wrapper = svs_core_override(core->name, symbol);
			last_error = NULL;
			return wrapper ? wrapper : sym->addr;
		}
	}
	last_error = "symbol not exported by the static core";
	return NULL;
}

int dlclose(void *handle) {
	(void)handle;
	return 0;
}

char *dlerror(void) {
	const char *e = last_error;
	last_error = NULL;
	return (char *)e;
}

const char *svs_static_core(int index) {
	for (int i = 0; svs_static_cores[i].name; i++)
		if (i == index)
			return svs_static_cores[i].name;
	return NULL;
}

int dladdr(void *addr, Dl_info *info) {
	(void)addr;
	if (info)
		memset(info, 0, sizeof *info);
	return 0;
}
