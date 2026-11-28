//! `slot_power::Platform` for the Vita. The system owns brightness, the LED,
//! the clock and sleep, so most hooks are reports or no-ops.

use std::path::{Path, PathBuf};

use slot_power::{Battery, Charge, LedState, Platform};

use crate::ffi;

pub struct VitaPlatform {
    root: PathBuf,
}

impl VitaPlatform {
    pub fn new(root: PathBuf) -> Self {
        VitaPlatform { root }
    }

    pub fn report(&self) -> String {
        let free = std::ffi::CString::new("ux0:")
            .map(|d| unsafe { ffi::svs_free_space(d.as_ptr()) })
            .unwrap_or(-1);
        let free = match free {
            n if n < 0 => "unknown".to_string(),
            n => format!("{} MiB", n / (1024 * 1024)),
        };
        format!(
            "vita: battery {:?}, ux0 free {free}, utc offset {} s",
            self.battery(),
            unsafe { ffi::svs_utc_offset() }
        )
    }
}

impl Platform for VitaPlatform {
    fn set_backlight(&mut self, _step: u8) {}

    fn battery(&self) -> Option<Battery> {
        let percent = unsafe { ffi::svs_battery_percent() };
        (percent >= 0).then(|| Battery {
            percent: percent.min(100) as u8,
            charge: self.charge(),
        })
    }

    fn charge(&self) -> Charge {
        let charging = unsafe { ffi::svs_battery_charging() } != 0;
        let online = unsafe { ffi::svs_power_online() } != 0;
        match (charging, online) {
            (true, _) => Charge::Charging,
            (false, true) => Charge::Full,
            (false, false) => Charge::Discharging,
        }
    }

    fn set_led(&mut self, _state: LedState) {}

    fn poweroff(&mut self) -> ! {
        unsafe { ffi::svs_exit() }
    }

    fn restart(&mut self) -> ! {
        unsafe { ffi::svs_relaunch() }
    }

    fn root(&self) -> &Path {
        &self.root
    }

    /// UTC, like upstream's device platform. The wall clock comes from the
    /// zone, which app.rs takes from the Vita's settings (adopt_system_zone).
    fn now(&self) -> i64 {
        unsafe { ffi::svs_unix_time() }
    }

    fn set_clock(&mut self, _secs: i64) {}

    fn set_rumble(&mut self, _strength: u16) {}

    fn card_log(&self) -> Option<PathBuf> {
        Some(self.root.join("Logs").join("slot.log"))
    }
}
