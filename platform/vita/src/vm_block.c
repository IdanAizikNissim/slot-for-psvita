/*
 * JIT memory for gpSP's dynarec.
 *
 * libretro gpSP (platform=vita) calls getVMBlock() for a code block it then
 * opens with sceKernelOpenVMDomain(). RetroArch provides it from its own
 * sbrk replacement; slot keeps newlib's allocator and hands out one
 * dedicated block instead, allocated on first use and kept for the life of
 * the process (gpSP reuses it across games).
 */
#include <stdio.h>

#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/sysmem.h>
#include <psp2/kernel/threadmgr.h>

#include "slot_vita_shim.h"

/* gpSP's ROM (10 MiB) + RAM (512 KiB) translation caches, rounded up to the
 * 1 MiB granularity VM blocks need. */
#define GPSP_VM_SIZE (11 * 1024 * 1024)

static SceUID vm_block = -1;

int getVMBlock(void) {
	if (vm_block < 0) {
		vm_block = sceKernelAllocMemBlockForVM("slot-gpsp-jit", GPSP_VM_SIZE);
		if (vm_block < 0)
			svs_log("vm: sceKernelAllocMemBlockForVM failed; gpSP falls back to no JIT cache");
		else {
			void *base = NULL;
			sceKernelGetMemBlockBase(vm_block, &base);
			char msg[96];
			snprintf(msg, sizeof msg, "vm: gpSP JIT block 0x%x at %p, allocated on thread 0x%x",
			         (unsigned)vm_block, base, (unsigned)sceKernelGetThreadId());
			svs_log(msg);
		}
	}
	return vm_block;
}

/* Write back and invalidate the caches over the start of the block.
 *
 * gpSP syncs each block it translates (translate_icache_sync), but not the
 * stubs init_emitter writes at the start of the cache during load/reset
 * (division helpers, BIOS hooks; well under STUB_SYNC_SIZE): the following
 * flush moves its sync pointer past them. Syncing them here keeps the
 * instruction cache from running stale bytes there. Called by gpsp_vm.c
 * with the domain open. The whole 11 MiB block took 112 ms. */
#define STUB_SYNC_SIZE (256 * 1024)
void svs_gpsp_vm_sync(void) {
	static int logged;
	void *base = NULL;
	if (vm_block < 0 || sceKernelGetMemBlockBase(vm_block, &base) < 0)
		return;
	SceUInt64 t0 = sceKernelGetProcessTimeWide();
	int r = sceKernelSyncVMDomain(vm_block, base, STUB_SYNC_SIZE);
	if (!logged || r < 0) {
		logged = 1;
		char msg[96];
		snprintf(msg, sizeof msg, "vm: synced the JIT stubs (0x%x) in %u us",
		         (unsigned)r, (unsigned)(sceKernelGetProcessTimeWide() - t0));
		svs_log(msg);
	}
}
