/*
 * gpSP's dynarec on slot's threads.
 *
 * gpSP writes and runs its translated code in a VM memory block. On the Vita
 * that block is only writable while a thread holds the VM domain open
 * (sceKernelOpenVMDomain; sceKernelCloseVMDomain hands it back). gpSP opens
 * it once, in retro_init, and never closes it, which works in RetroArch
 * because everything runs on one thread.
 *
 * slot opens a core on a short-lived thread (session.rs) and runs it on the
 * emulator worker (emu.rs). The opener thread exited still holding the
 * domain, the worker's own open was refused (0x80010058), and its first code
 * write (retro_load_game -> reset_gba -> init_emitter) took a data abort.
 *
 * dl_static.c hands slot these wrappers instead of gpSP's entry points: each
 * one opens the domain for the length of the call and closes it again, so no
 * thread keeps it when it returns to slot. Entry points that rebuild the
 * emitter's stubs (load, reset, unserialize) also sync the whole block; see
 * svs_gpsp_vm_sync in vm_block.c.
 */
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

#include <psp2/kernel/sysmem.h>
#include <psp2/kernel/threadmgr.h>

#include "slot_vita_shim.h"

/* Weak: a build without gpSP links (cores_none.c) and never reaches here,
 * because dlopen of gpsp fails first. */
extern void gpsp_retro_init(void) __attribute__((weak));
extern void gpsp_retro_deinit(void) __attribute__((weak));
extern bool gpsp_retro_load_game(const void *game) __attribute__((weak));
extern bool gpsp_retro_load_game_special(unsigned type, const void *info, size_t num) __attribute__((weak));
extern void gpsp_retro_unload_game(void) __attribute__((weak));
extern void gpsp_retro_run(void) __attribute__((weak));
extern void gpsp_retro_reset(void) __attribute__((weak));
extern bool gpsp_retro_serialize(void *data, size_t size) __attribute__((weak));
extern bool gpsp_retro_unserialize(const void *data, size_t size) __attribute__((weak));
extern void gpsp_retro_cheat_reset(void) __attribute__((weak));
extern void gpsp_retro_cheat_set(unsigned index, bool enabled, const char *code) __attribute__((weak));

/* vm_block.c: cache sync over the whole JIT block. */
void svs_gpsp_vm_sync(void);

/* The first few transitions, and any failure (capped), go to vita.log. */
static int logged;

static void note(const char *what, const char *call, int r) {
	if (logged >= 12 || (r >= 0 && logged >= 6))
		return;
	logged++;
	char msg[128];
	snprintf(msg, sizeof msg, "vm: %s on thread 0x%x: %s -> 0x%x", what,
	         (unsigned)sceKernelGetThreadId(), call, (unsigned)r);
	svs_log(msg);
}

static void enter(const char *what) {
	note(what, "open", sceKernelOpenVMDomain());
}

static void leave(const char *what) {
	note(what, "close", sceKernelCloseVMDomain());
}

static void init(void) {
	gpsp_retro_init(); /* allocates the block and opens the domain */
	leave("retro_init");
}

static void deinit(void) {
	enter("retro_deinit");
	gpsp_retro_deinit();
	leave("retro_deinit");
}

static bool load_game(const void *game) {
	enter("retro_load_game");
	bool ok = gpsp_retro_load_game(game);
	svs_gpsp_vm_sync();
	leave("retro_load_game");
	return ok;
}

static bool load_game_special(unsigned type, const void *info, size_t num) {
	enter("retro_load_game_special");
	bool ok = gpsp_retro_load_game_special(type, info, num);
	svs_gpsp_vm_sync();
	leave("retro_load_game_special");
	return ok;
}

static void unload_game(void) {
	enter("retro_unload_game");
	gpsp_retro_unload_game();
	leave("retro_unload_game");
}

static void run(void) {
	enter("retro_run");
	gpsp_retro_run();
	leave("retro_run");
}

static void reset(void) {
	enter("retro_reset");
	gpsp_retro_reset();
	svs_gpsp_vm_sync();
	leave("retro_reset");
}

static bool serialize(void *data, size_t size) {
	enter("retro_serialize");
	bool ok = gpsp_retro_serialize(data, size);
	leave("retro_serialize");
	return ok;
}

static bool unserialize(const void *data, size_t size) {
	enter("retro_unserialize");
	bool ok = gpsp_retro_unserialize(data, size);
	svs_gpsp_vm_sync();
	leave("retro_unserialize");
	return ok;
}

static void cheat_reset(void) {
	enter("retro_cheat_reset");
	gpsp_retro_cheat_reset();
	leave("retro_cheat_reset");
}

static void cheat_set(unsigned index, bool enabled, const char *code) {
	enter("retro_cheat_set");
	gpsp_retro_cheat_set(index, enabled, code);
	leave("retro_cheat_set");
}

static const struct {
	const char *name;
	void *addr;
} wrapped[] = {
	{"retro_init", (void *)init},
	{"retro_deinit", (void *)deinit},
	{"retro_load_game", (void *)load_game},
	{"retro_load_game_special", (void *)load_game_special},
	{"retro_unload_game", (void *)unload_game},
	{"retro_run", (void *)run},
	{"retro_reset", (void *)reset},
	{"retro_serialize", (void *)serialize},
	{"retro_unserialize", (void *)unserialize},
	{"retro_cheat_reset", (void *)cheat_reset},
	{"retro_cheat_set", (void *)cheat_set},
};

/* The wrapper dlsym should return for `symbol` of `core`, or NULL to use the
 * core's own entry point. */
void *svs_core_override(const char *core, const char *symbol) {
	if (strcmp(core, "gpsp") != 0 || !gpsp_retro_run)
		return NULL;
	for (size_t i = 0; i < sizeof wrapped / sizeof wrapped[0]; i++)
		if (strcmp(wrapped[i].name, symbol) == 0)
			return wrapped[i].addr;
	return NULL;
}
