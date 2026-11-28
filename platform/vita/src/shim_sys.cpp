// Power, clock, filesystem and logging services for the Rust platform
// (crates/slot-vita/src/platform.rs).
#include <psp2/appmgr.h>
#include <psp2/io/devctl.h>
#include <psp2/io/fcntl.h>
#include <psp2/io/stat.h>
#include <psp2/kernel/clib.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/threadmgr.h>
#include <psp2/power.h>
#include <psp2/rtc.h>

#include <sys/statvfs.h>

#include <atomic>
#include <cerrno>
#include <cstddef>
#include <cstdio>
#include <cstring>

#include "slot_vita_shim.h"
#include "shim_internal.h"

// ---- Logging ----------------------------------------------------------------

static SceUID log_fd = -1;
static SceUID log_lock = -1;
static char log_path[160];

extern "C" void svs_log_open(const char *root) {
	snprintf(log_path, sizeof log_path, "%s/Logs/vita.log", root);
	log_fd = sceIoOpen(log_path, SCE_O_WRONLY | SCE_O_CREAT | SCE_O_TRUNC, 0666);
	log_lock = sceKernelCreateMutex("svs_log", 0, 0, nullptr);
}

extern "C" void svs_logs_resumed(void) {
	if (log_lock >= 0)
		sceKernelLockMutex(log_lock, 1, nullptr);
	SceIoStat st;
	int probe = log_fd < 0 ? 0 : sceIoGetstatByFd(log_fd, &st);
	SceUID fresh = sceIoOpen(log_path, SCE_O_WRONLY | SCE_O_CREAT | SCE_O_APPEND, 0666);
	if (fresh >= 0) {
		if (log_fd >= 0)
			sceIoClose(log_fd);
		log_fd = fresh;
	}
	if (log_lock >= 0)
		sceKernelUnlockMutex(log_lock, 1);
	int stderr_probe = svs_stderr_reopen();
	char msg[128];
	snprintf(msg, sizeof msg, "log: reopened after resume; old vita.log handle 0x%08x, old slot.log handle %d",
	         probe < 0 ? (unsigned)probe : 0u, stderr_probe);
	svs_log(msg);
}

extern "C" void svs_log(const char *line) {
	sceClibPrintf("%s\n", line);
	if (log_fd < 0)
		return;
	if (log_lock >= 0)
		sceKernelLockMutex(log_lock, 1, nullptr);
	SceUInt64 us = sceKernelGetProcessTimeWide();
	char stamp[32];
	int n = snprintf(stamp, sizeof stamp, "[%7llu.%03llu] ", us / 1000000ull, (us / 1000ull) % 1000ull);
	sceIoWrite(log_fd, stamp, n);
	sceIoWrite(log_fd, line, std::strlen(line));
	sceIoWrite(log_fd, "\n", 1);
	if (log_lock >= 0)
		sceKernelUnlockMutex(log_lock, 1);
}

// ---- Power ------------------------------------------------------------------

static std::atomic<uint32_t> power_events{0};

static int power_cb(int, int, int info, void *) {
	if (info & (SCE_POWER_CB_APP_SUSPEND | SCE_POWER_CB_SYSTEM_SUSPEND))
		power_events.fetch_or(SVS_POWER_SUSPENDING);
	if (info & (SCE_POWER_CB_APP_RESUME | SCE_POWER_CB_SYSTEM_RESUME))
		power_events.fetch_or(SVS_POWER_RESUMED);
	return 0;
}

static int power_thread(SceSize, void *) {
	SceUID cb = sceKernelCreateCallback("svs_power_cb", 0, power_cb, nullptr);
	scePowerRegisterCallback(cb);
	for (;;)
		sceKernelDelayThreadCB(1000 * 1000);
	return 0;
}

extern "C" void svs_power_start(void) {
	SceUID th = sceKernelCreateThread("svs_power", power_thread, 0x10000100, 0x4000, 0, 0, nullptr);
	if (th >= 0)
		sceKernelStartThread(th, 0, nullptr);
	else
		svs_log("power: could not start the callback thread");
}

extern "C" int svs_arm_clock(void) {
	return scePowerGetArmClockFrequency();
}

extern "C" uint32_t svs_take_power_events(void) {
	return power_events.exchange(0);
}

extern "C" int svs_battery_percent(void) {
	int p = scePowerGetBatteryLifePercent();
	return p < 0 ? -1 : p;
}

extern "C" int svs_battery_charging(void) {
	return scePowerIsBatteryCharging() ? 1 : 0;
}

extern "C" int svs_power_online(void) {
	return scePowerIsPowerOnline() ? 1 : 0;
}

extern "C" void svs_keep_awake(void) {
	sceKernelPowerTick(SCE_KERNEL_POWER_TICK_DISABLE_AUTO_SUSPEND);
	sceKernelPowerTick(SCE_KERNEL_POWER_TICK_DISABLE_OLED_DIMMING);
}

extern "C" void svs_exit(void) {
	svs_log("exit: back to LiveArea");
	sceKernelExitProcess(0);
	for (;;)
		sceKernelDelayThread(1000 * 1000);
}

extern "C" void svs_relaunch(void) {
	svs_log("exit: relaunching app0:eboot.bin");
	sceAppMgrLoadExec("app0:eboot.bin", nullptr, nullptr);
	sceKernelExitProcess(0);
	for (;;)
		sceKernelDelayThread(1000 * 1000);
}

// ---- Clock ------------------------------------------------------------------

// SceRtc ticks are microseconds since 0001-01-01.
static const uint64_t UNIX_EPOCH_TICK = 62135596800ull * 1000000ull;

extern "C" int64_t svs_unix_time(void) {
	SceRtcTick tick;
	if (sceRtcGetCurrentTick(&tick) < 0)
		return 0;
	return (int64_t)((tick.tick - UNIX_EPOCH_TICK) / 1000000ull);
}

extern "C" int32_t svs_utc_offset(void) {
	SceRtcTick utc, local;
	if (sceRtcGetCurrentTick(&utc) < 0)
		return 0;
	if (sceRtcConvertUtcToLocalTime(&utc, &local) < 0)
		return 0;
	return (int32_t)(((int64_t)local.tick - (int64_t)utc.tick) / 1000000ll);
}

// ---- Filesystem -------------------------------------------------------------

// Size and free bytes of a device ("ux0:"). sceAppMgrGetDevInfo is the call
// apps are allowed to make; sceIoDevctl(0x3001), which VitaShell uses, fails
// for a safe homebrew (slot logged "ux0 free 0 MiB" from its -1).
static int dev_info(const char *device, uint64_t *max, uint64_t *free_bytes) {
	int r = sceAppMgrGetDevInfo(device, max, free_bytes);
	if (r >= 0)
		return r;
	SceIoDevInfo info;
	std::memset(&info, 0, sizeof info);
	int d = sceIoDevctl(device, 0x3001, nullptr, 0, &info, sizeof info);
	if (d < 0) {
		static std::atomic<bool> logged{false};
		if (!logged.exchange(true)) {
			char msg[128];
			std::snprintf(msg, sizeof msg, "sys: no size for %s (appmgr 0x%08x, devctl 0x%08x)",
			              device, (unsigned)r, (unsigned)d);
			svs_log(msg);
		}
		return d;
	}
	*max = (uint64_t)info.max_size;
	*free_bytes = (uint64_t)info.free_size;
	return 0;
}

extern "C" int64_t svs_free_space(const char *device) {
	uint64_t max = 0, free_bytes = 0;
	if (dev_info(device, &max, &free_bytes) < 0)
		return -1;
	return (int64_t)free_bytes;
}

// statvfs for upstream's callers (OTA update, the Wi-Fi file server, RomM
// installs): newlib's has no Vita backend. Linked with -Wl,--wrap=statvfs.
// The struct matches the libc crate's newlib statvfs (u64 block counts).
extern "C" int __wrap_statvfs(const char *path, struct statvfs *out) {
	char device[16] = "ux0:";
	const char *colon = path ? std::strchr(path, ':') : nullptr;
	if (colon && colon - path + 1 < (ptrdiff_t)sizeof device) {
		std::memcpy(device, path, colon - path + 1);
		device[colon - path + 1] = '\0';
	}
	uint64_t max = 0, free_bytes = 0;
	if (dev_info(device, &max, &free_bytes) < 0) {
		errno = EIO;
		return -1;
	}
	const unsigned long block = 32 * 1024;
	std::memset(out, 0, sizeof *out);
	out->f_bsize = block;
	out->f_frsize = block;
	out->f_blocks = max / block;
	out->f_bfree = free_bytes / block;
	out->f_bavail = free_bytes / block;
	out->f_namemax = 255;
	return 0;
}
