// slot for PS Vita — process entry. Sets up memory, clocks and vitaGL, then
// hands control to the Rust frontend (crates/slot-vita).

#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/clib.h>
#include <psp2/kernel/sysmem.h>
#include <psp2/kernel/threadmgr.h>
#include <psp2/io/stat.h>
#include <psp2/power.h>
#include <psp2/apputil.h>
#include <psp2/sysmodule.h>
#include <vitaGL.h>

#include <cerrno>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

#include "slot_vita_shim.h"
#include "shim_internal.h"

// Main thread stack: the frontend boots on this thread and the slot app
// state machine is deep. Worker threads set their own sizes.
extern "C" {
int sceUserMainThreadStackSize = 4 * 1024 * 1024;
// newlib heap: Rust (and every C core) allocate from here. The rest of the
// extended (ATTRIBUTE2=12) budget is left for vitaGL's own pools.
int _newlib_heap_size_user = 200 * 1024 * 1024;
}

static const char *ROOT = "ux0:data/slot";

// vitaGL's user RAM pool (see main()); its display setup takes ~6 MiB of
// this first. Measured use on the shelf and in games: 36.5 MiB with vitaGL's
// default 32 MiB vertex pool, so ~12.5 MiB with VERTEX_POOL.
static const int GL_RAM_POOL = 40 * 1024 * 1024;
// vitaGL's per-frame vertex/uniform ring. The default 32 MiB is sized for 3D
// games; slot draws a few hundred quads a frame, and an overflowing frame
// falls back to a normal allocation.
static const uint32_t VERTEX_POOL = 8 * 1024 * 1024;
// vitaGL's internal mem_utils.h: the common dialog budget it would otherwise
// take as a pool. Passing it as the threshold keeps it for the system.
static const int CDIALOG_MEM_SIZE = 0x8C6000;
// Default stack for Rust threads that don't ask for a size.
static const char *RUST_THREAD_STACK = "524288";

static void log_memory(const char *when) {
	SceKernelFreeMemorySizeInfo info;
	info.size = sizeof info;
	char msg[160];
	if (sceKernelGetFreeMemorySize(&info) < 0) {
		snprintf(msg, sizeof msg, "main: free memory %s: unavailable", when);
	} else {
		snprintf(msg, sizeof msg, "main: free memory %s: user %d KiB, cdram %d KiB, phycont %d KiB",
		         when, info.size_user / 1024, info.size_cdram / 1024, info.size_phycont / 1024);
	}
	svs_log(msg);
}

static bool exists(const char *path) {
	SceIoStat st;
	return sceIoGetstat(path, &st) >= 0;
}

static void make_dirs() {
	sceIoMkdir("ux0:data", 0777);
	sceIoMkdir(ROOT, 0777);
	char logs[128];
	snprintf(logs, sizeof logs, "%s/Logs", ROOT);
	sceIoMkdir(logs, 0777);
}

// Upstream writes its diagnostics with eprintln!, i.e. write(2, ...). VitaSDK's
// newlib maps fd 2 to the kernel's stderr, never reassigns fds 0-2 and has no
// dup2, so the link wraps write() (-Wl,--wrap=write in CMakeLists.txt) and
// fd 2 lands in `Logs/slot.log`, readable over FTP like on the H700.
static int stderr_log = -1;
// Held across each fd-2 write and the swap in svs_stderr_reopen, so no write
// can land on a closed (and maybe reused) descriptor.
static SceUID stderr_lock = -1;

static void lock_stderr() {
	if (stderr_lock >= 0)
		sceKernelLockMutex(stderr_lock, 1, nullptr);
}

static void unlock_stderr() {
	if (stderr_lock >= 0)
		sceKernelUnlockMutex(stderr_lock, 1);
}

static void slot_log_path(char *path, size_t size) {
	snprintf(path, size, "%s/Logs/slot.log", ROOT);
}

extern "C" ssize_t __real_write(int fd, const void *buf, size_t n);
extern "C" ssize_t __wrap_write(int fd, const void *buf, size_t n) {
	if (fd != 2 || stderr_log < 0)
		return __real_write(fd, buf, n);
	lock_stderr();
	ssize_t wrote = __real_write(stderr_log, buf, n);
	int error = errno;
	unlock_stderr();
	if (wrote <= 0 && n > 0) {
		// eprintln! panics when stderr fails; say why on the network log.
		char msg[96];
		snprintf(msg, sizeof msg, "main: stderr write of %u bytes returned %d, errno %d, thread 0x%x",
		         (unsigned)n, (int)wrote, error, sceKernelGetThreadId());
		svs_log(msg);
	}
	errno = error;
	return wrote;
}

extern "C" int svs_stderr_reopen(void) {
	char path[128];
	slot_log_path(path, sizeof path);
	lock_stderr();
	struct stat st;
	int probe = stderr_log < 0 || fstat(stderr_log, &st) == 0 ? 0 : -errno;
	int fresh = open(path, O_WRONLY | O_CREAT | O_APPEND, 0666);
	if (fresh >= 0) {
		if (stderr_log >= 0)
			close(stderr_log);
		stderr_log = fresh;
	}
	unlock_stderr();
	return probe;
}

static void redirect_stderr() {
	char path[128];
	slot_log_path(path, sizeof path);
	stderr_lock = sceKernelCreateMutex("svs_stderr", 0, 0, nullptr);
	stderr_log = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0666);
	char msg[96];
	snprintf(msg, sizeof msg, "main: stderr -> Logs/slot.log (fd %d)", stderr_log);
	svs_log(msg);
	static const char hello[] = "slot.log: stderr from slot (eprintln!) starts here\n";
	write(2, hello, sizeof hello - 1);
}

int main(int, char **) {
	make_dirs();
	svs_log_open(ROOT);
	redirect_stderr();
	svs_log("main: slot for PS Vita starting");

	SceAppUtilInitParam init = {};
	SceAppUtilBootParam boot = {};
	sceAppUtilInit(&init, &boot);

	scePowerSetArmClockFrequency(444);
	scePowerSetBusClockFrequency(222);
	scePowerSetGpuClockFrequency(222);
	scePowerSetGpuXbarClockFrequency(166);

	if (!exists("ur0:data/libshacccg.suprx") && !exists("ur0:data/external/libshacccg.suprx")) {
		svs_log("main: libshacccg.suprx is missing; run ShaRKBR33D to extract it. vitaGL cannot compile shaders.");
	}

	// Compiled GXP shaders are cached per app so later boots skip libshacccg.
	sceIoMkdir("ux0:data/slot/Cache", 0777);
	sceIoMkdir("ux0:data/slot/Cache/shaders", 0777);
	vglSetShaderCachePath("ux0:data/slot/Cache/shaders");

	// vitaGL takes all CDRAM, a GL_RAM_POOL slice of user RAM and no
	// physically contiguous pool (slot never used it). Its init time is
	// mostly the kernel handing over those blocks: 1.38 s with vglInitExtended's
	// defaults (all user RAM but 64 MiB, all phycont). Everything allocated
	// from the kernel later comes out of what is left: every thread stack,
	// gpSP's JIT block (vm_block.c, 11 MB), audio ports. The newlib heap was
	// carved out before main.
	log_memory("before vitaGL");
	SceKernelFreeMemorySizeInfo free_mem;
	free_mem.size = sizeof free_mem;
	sceKernelGetFreeMemorySize(&free_mem);
	vglSetCircularPoolSize(VERTEX_POOL);
	// Thresholds are what vitaGL leaves free, measured after its display
	// setup. It returns GL_TRUE only when the requested framebuffer size was
	// not available and it fell back to a smaller one; there is no failure.
	if (vglInitWithCustomThreshold(0, 960, 544, free_mem.size_user - GL_RAM_POOL, 0, 0x7fffffff,
	                               CDIALOG_MEM_SIZE, SCE_GXM_MULTISAMPLE_NONE)) {
		svs_log("main: vitaGL fell back to a smaller framebuffer than 960x544");
	}
	log_memory("after vitaGL");
	vglWaitVblankStart(GL_TRUE);
	svs_log("main: vitaGL up");

	svs_power_start();
	svs_input_start();
	svs_net_start();

	// Upstream spawns its threads (66 call sites) with Rust's default 2 MiB
	// stack. Linux only reserves that address space; the Vita commits every
	// stack in full from the user RAM vitaGL leaves, so a handful of threads
	// used it up
	// ("failed to spawn thread: No more processes"). std reads this once,
	// at the first spawn.
	setenv("RUST_MIN_STACK", RUST_THREAD_STACK, 1);
	// Outside the H700 build slot treats Wi-Fi as configured only when its
	// own wpa config exists or SLOT_WIFI says the host manages Wi-Fi
	// (update::host_wifi). The Vita OS does, so art fetching is allowed.
	setenv("SLOT_WIFI", "1", 1);
	// The About sticker and RomM name the device after this.
	setenv("BASEOS_MODEL", "PS Vita", 1);

	int code = slot_vita_main(ROOT);

	char msg[64];
	snprintf(msg, sizeof msg, "main: frontend returned %d", code);
	svs_log(msg);
	sceKernelExitProcess(0);
	return 0;
}
