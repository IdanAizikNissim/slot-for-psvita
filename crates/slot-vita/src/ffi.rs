//! Mirror of `platform/vita/include/slot_vita_shim.h`. Keep the two in step.

use std::ffi::{c_char, c_int, c_void, CString};

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct SvsPad {
    pub buttons: u32,
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
    pub front_touches: u8,
    pub rear_touches: u8,
    pub rear_left: u8,
    pub rear_right: u8,
    pub front_x: u16,
    pub front_y: u16,
}

// The shim header asserts the same size.
const _: () = assert!(std::mem::size_of::<SvsPad>() == 16);

pub const NET_OFF: c_int = 0;
pub const NET_IDLE: c_int = 1;
pub const NET_CONNECTING: c_int = 2;
pub const NET_CONNECTED: c_int = 3;

pub const POWER_SUSPENDING: u32 = 0x1;
pub const POWER_RESUMED: u32 = 0x2;

extern "C" {
    fn svs_log(line: *const c_char);

    pub fn svs_gl_size(w: *mut u32, h: *mut u32);
    pub fn svs_gl_proc_address(name: *const c_char) -> *mut c_void;
    pub fn svs_gl_swap();
    pub fn svs_gl_mem_report();

    pub fn svs_input_read(out: *mut SvsPad);

    pub fn svs_audio_open(rate: u32, grain_frames: u32) -> c_int;
    pub fn svs_audio_output(port: c_int, samples: *const i16) -> c_int;
    pub fn svs_audio_close(port: c_int);

    pub fn svs_battery_percent() -> c_int;
    pub fn svs_battery_charging() -> c_int;
    pub fn svs_power_online() -> c_int;
    pub fn svs_take_power_events() -> u32;
    pub fn svs_logs_resumed();
    pub fn svs_keep_awake();
    pub fn svs_arm_clock() -> c_int;
    pub fn svs_exit() -> !;
    pub fn svs_relaunch() -> !;
    pub fn svs_unix_time() -> i64;
    pub fn svs_utc_offset() -> i32;

    pub fn svs_free_space(device: *const c_char) -> i64;

    pub fn svs_net_status(ssid: *mut c_char, ssid_len: u32, ip: *mut c_char, ip_len: u32) -> c_int;

    fn svs_static_core(index: c_int) -> *const c_char;
}

/// Names of the libretro cores linked into this eboot.
pub fn static_cores() -> Vec<String> {
    (0..)
        .map(|i| unsafe { svs_static_core(i) })
        .take_while(|p| !p.is_null())
        .map(|p| {
            unsafe { std::ffi::CStr::from_ptr(p) }
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// One line to `Logs/vita.log` and sceClibPrintf.
pub fn log(line: &str) {
    if let Ok(c) = CString::new(line.replace('\0', " ")) {
        unsafe { svs_log(c.as_ptr()) }
    }
}
