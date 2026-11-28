/*
 * slot for PS Vita — the one contract between the Rust frontend
 * (crates/slot-vita, mirrored in src/ffi.rs) and the C++ platform shim.
 *
 * Every function here is implemented in platform/vita/src/ (C++) and called
 * from Rust. Keep types plain (fixed-width ints, pointers) so the Rust side
 * can mirror them without bindgen.
 */
#ifndef SLOT_VITA_SHIM_H
#define SLOT_VITA_SHIM_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---- Entry: implemented in Rust ------------------------------------------ */

/* Runs the frontend; returns when the user quits. `root` is the card root,
 * e.g. "ux0:data/slot". */
int slot_vita_main(const char *root);

/* ---- Logging ------------------------------------------------------------- */

/* Appends one line to <root>/Logs/vita.log and mirrors it to sceClibPrintf
 * (visible with NetLoggingMgr/PrincessLog). */
void svs_log(const char *line);
/* After a resume: files opened before a suspend can stop taking writes on
 * some cards, so both logs (vita.log and the stderr slot.log) are reopened
 * for appending, and a line says whether the old handles still worked. */
void svs_logs_resumed(void);

/* ---- Graphics (vitaGL) --------------------------------------------------- */

/* Display size in pixels (960x544 on handheld). */
void svs_gl_size(uint32_t *w, uint32_t *h);
/* Resolves a GL entry point for the `gl` crate's loader. */
void *svs_gl_proc_address(const char *name);
/* Presents the frame (waits for vblank). */
void svs_gl_swap(void);
/* Logs used/total MiB of vitaGL's memory pools. */
void svs_gl_mem_report(void);

/* ---- Input (SceCtrl / SceTouch) ----------------------------------------- */

/* The rear touchpad reports x in 0..1919; its halves stand in for L2/R2. */
#define SVS_REAR_SPLIT_X 960

typedef struct SvsPad {
	uint32_t buttons;   /* SCE_CTRL_* bit mask */
	uint8_t lx, ly;     /* left stick, 0..255, 128 = centre */
	uint8_t rx, ry;     /* right stick */
	uint8_t front_touches;
	uint8_t rear_touches;
	uint8_t rear_left;  /* rear touches with x < SVS_REAR_SPLIT_X (L2) */
	uint8_t rear_right; /* rear touches with x >= SVS_REAR_SPLIT_X (R2) */
	uint16_t front_x, front_y; /* first front touch in 0..1919 x 0..1087 */
} SvsPad;

/* crates/slot-vita/src/ffi.rs asserts the same size. */
#ifdef __cplusplus
static_assert(sizeof(SvsPad) == 16, "SvsPad layout changed; update ffi.rs");
#else
_Static_assert(sizeof(SvsPad) == 16, "SvsPad layout changed; update ffi.rs");
#endif

void svs_input_read(SvsPad *out);

/* ---- Audio (SceAudioOut) ------------------------------------------------- */

/* Opens a stereo S16 output port. Returns a port id >= 0, or < 0 on error.
 * `grain_frames` must be a multiple of 64. */
int svs_audio_open(uint32_t rate, uint32_t grain_frames);
/* Blocks until the previous grain has played, then queues `frames`
 * (== grain_frames) interleaved stereo samples. */
int svs_audio_output(int port, const int16_t *samples);
void svs_audio_close(int port);

/* ---- Power / system ------------------------------------------------------ */

/* Battery percent 0..100, or -1 when unknown. */
int svs_battery_percent(void);
/* 1 if charging, 0 if not. */
int svs_battery_charging(void);
/* 1 if on external power. */
int svs_power_online(void);

/* Bits returned by svs_take_power_events (cleared on read). */
#define SVS_POWER_SUSPENDING 0x1u
#define SVS_POWER_RESUMED    0x2u
uint32_t svs_take_power_events(void);

/* The CPU clock in MHz. */
int svs_arm_clock(void);

/* Keeps the system from auto-suspending / dimming (call ~once a second). */
void svs_keep_awake(void);

/* Leaves the app (back to LiveArea). */
void svs_exit(void) __attribute__((noreturn));
/* Restarts the app from app0:eboot.bin. */
void svs_relaunch(void) __attribute__((noreturn));

/* Wall clock as unix seconds (local time offset applied separately). */
int64_t svs_unix_time(void);
/* Local time zone offset from UTC in seconds. */
int32_t svs_utc_offset(void);

/* ---- Cores --------------------------------------------------------------- */

/* Name of the i-th libretro core linked into this eboot ("gambatte", "gpsp",
 * "mgba"), or NULL past the end. */
const char *svs_static_core(int index);

/* ---- Network (SceNet / SceNetCtl) ---------------------------------------- */

#define SVS_NET_OFF 0        /* SceNet not initialised */
#define SVS_NET_IDLE 1       /* no access point */
#define SVS_NET_CONNECTING 2 /* associating or getting an address */
#define SVS_NET_CONNECTED 3  /* has an IP address */

/* The system's Wi-Fi state; on SVS_NET_CONNECTED also its SSID and IP as
 * NUL-terminated strings (truncated to the given lengths). */
int svs_net_status(char *ssid, uint32_t ssid_len, char *ip, uint32_t ip_len);

/* ---- Filesystem ---------------------------------------------------------- */

/* Free bytes on a device such as "ux0:", or -1. */
int64_t svs_free_space(const char *device);

#ifdef __cplusplus
}
#endif

#endif
