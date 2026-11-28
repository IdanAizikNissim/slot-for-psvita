//! slot on the PS Vita.
//!
//! This crate is compiled as a staticlib for `armv7-sony-vita-newlibeabihf`
//! and linked into the eboot built by `platform/vita/CMakeLists.txt`. The C++
//! side owns `main`, vitaGL and the Sce services; everything it offers is
//! declared in `platform/vita/include/slot_vita_shim.h` and mirrored in
//! [`ffi`]. On every other target the crate is empty so the workspace still
//! builds and tests on a desktop.
#![cfg(target_os = "vita")]

mod app;
mod audio;
pub mod ffi;
mod input;
mod platform;
mod surface;
mod web;
mod wifi;

use std::ffi::{c_char, CStr};
use std::path::PathBuf;

/// Entry point called from `main.cpp` once vitaGL is up.
#[no_mangle]
pub extern "C" fn slot_vita_main(root: *const c_char) -> i32 {
    let root = if root.is_null() {
        PathBuf::from("ux0:data/slot")
    } else {
        PathBuf::from(
            unsafe { CStr::from_ptr(root) }
                .to_string_lossy()
                .into_owned(),
        )
    };
    ffi::log(&format!("rust: frontend starting at {}", root.display()));
    std::panic::set_hook(Box::new(|info| {
        ffi::log(&format!("rust: panic: {info}"));
    }));
    app::run(root);
    0
}
