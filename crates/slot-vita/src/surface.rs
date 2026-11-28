//! `slot_gfx::Surface` over vitaGL. The GL context is created in `main.cpp`
//! (vglInitExtended) before Rust starts, so there is nothing to make current.

use std::ffi::{c_void, CString};

use slot_gfx::{GfxError, Surface};

use crate::ffi;

pub struct VitaSurface {
    size: (u32, u32),
}

impl VitaSurface {
    pub fn new() -> Self {
        let (mut w, mut h) = (0, 0);
        unsafe { ffi::svs_gl_size(&mut w, &mut h) };
        VitaSurface { size: (w, h) }
    }
}

impl Surface for VitaSurface {
    fn make_current(&mut self) -> Result<(), GfxError> {
        Ok(())
    }

    fn window_size(&self) -> (u32, u32) {
        self.size
    }

    fn swap(&mut self) -> Result<(), GfxError> {
        unsafe { ffi::svs_gl_swap() };
        Ok(())
    }

    fn proc_address(&self, name: &str) -> *const c_void {
        match CString::new(name) {
            Ok(c) => unsafe { ffi::svs_gl_proc_address(c.as_ptr()) as *const c_void },
            Err(_) => std::ptr::null(),
        }
    }
}
