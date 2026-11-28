// vitaGL surface hooks for slot_gfx::Surface (crates/slot-vita/src/surface.rs).
#include <vitaGL.h>

#include <cstdio>
#include <malloc.h>
#include <psp2/kernel/sysmem.h>

#include "slot_vita_shim.h"

extern "C" void svs_gl_size(uint32_t *w, uint32_t *h) {
	*w = 960;
	*h = 544;
}

extern "C" void *svs_gl_proc_address(const char *name) {
	return vglGetProcAddress(name);
}

extern "C" void svs_gl_swap(void) {
	vglSwapBuffers(GL_FALSE);
}

// Used/total MiB of vitaGL's pools, for sizing them (main.cpp).
extern "C" void svs_gl_mem_report(void) {
	static const struct {
		vglMemType type;
		const char *name;
	} pools[] = {{VGL_MEM_VRAM, "vram"}, {VGL_MEM_RAM, "ram"}, {VGL_MEM_PHYCONT, "phycont"}, {VGL_MEM_BUDGET, "cdlg"}};
	char msg[160];
	int n = snprintf(msg, sizeof msg, "gl: pools used/total MiB:");
	for (const auto &p : pools) {
		size_t total = vglMemTotal(p.type), free_bytes = vglMemFree(p.type);
		n += snprintf(msg + n, sizeof msg - n, " %s %.1f/%.1f", p.name,
		              (total - free_bytes) / 1048576.0, total / 1048576.0);
	}
	svs_log(msg);
	// newlib heap (Rust and the cores) and what the kernel has left for
	// thread stacks and late allocations.
	struct mallinfo mi = mallinfo();
	SceKernelFreeMemorySizeInfo info;
	info.size = sizeof info;
	int kernel = sceKernelGetFreeMemorySize(&info) < 0 ? -1 : info.size_user / 1024;
	snprintf(msg, sizeof msg, "heap: newlib used %.1f MiB of %.1f MiB arena, kernel user free %d KiB",
	         mi.uordblks / 1048576.0, mi.arena / 1048576.0, kernel);
	svs_log(msg);
}
