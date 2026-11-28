//! slot's Wi-Fi status from the Vita's own connection (SceNetCtl).
//!
//! The Vita OS owns Wi-Fi: networks are joined and forgotten in its Settings,
//! and an app only sees whether it is connected. So this backend reports the
//! state, SSID and IP, and the management calls do nothing (the Wi-Fi pages
//! are hidden on the Vita, see app.rs). Without it slot fell back to its
//! desktop stand-in, a fake network called HOME that was always "joined".

use std::ffi::{c_char, CStr};
use std::net::Ipv4Addr;

use slot::wifi::{Backend, Saved, Scanned, State, Status};

use crate::ffi;

#[derive(Default)]
pub struct VitaWifi {
    /// The last state logged, so vita.log shows changes only.
    logged: Option<i32>,
}

fn text(buf: &[c_char]) -> Option<String> {
    let s = unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    (!s.is_empty()).then_some(s)
}

/// The Vita's Wi-Fi address, for the file server (it has no getifaddrs).
pub fn vita_ip() -> Option<Ipv4Addr> {
    VitaWifi {
        logged: Some(ffi::NET_CONNECTED),
    }
    .status()
    .ip?
    .parse()
    .ok()
}

impl Backend for VitaWifi {
    fn start(&mut self) -> bool {
        self.status().state != State::Off
    }

    fn stop(&mut self) {}

    fn block(&mut self) {}

    fn scan(&mut self) -> Vec<Scanned> {
        Vec::new()
    }

    /// The Vita's own connection, as the one network slot knows. slot only
    /// brings Wi-Fi up when something is saved (App::wifi_wanted), and on a
    /// Vita there always is: whatever the system is set to join.
    fn saved(&mut self) -> Vec<Saved> {
        let ssid = self
            .status()
            .ssid
            .unwrap_or_else(|| "PS Vita Wi-Fi".to_string());
        vec![Saved {
            id: 0,
            ssid,
            auto_join: true,
        }]
    }

    fn status(&mut self) -> Status {
        let (mut ssid, mut ip) = ([0 as c_char; 64], [0 as c_char; 32]);
        let net = unsafe {
            ffi::svs_net_status(
                ssid.as_mut_ptr(),
                ssid.len() as u32,
                ip.as_mut_ptr(),
                ip.len() as u32,
            )
        };
        if self.logged != Some(net) {
            self.logged = Some(net);
            ffi::log(&format!(
                "rust: wifi state {net} ssid {:?} ip {:?}",
                text(&ssid),
                text(&ip)
            ));
        }
        let state = match net {
            ffi::NET_CONNECTED => State::Completed,
            ffi::NET_CONNECTING => State::Associating,
            ffi::NET_IDLE => State::Idle,
            _ => State::Off,
        };
        let connected = state == State::Completed;
        Status {
            state,
            ssid: connected.then(|| text(&ssid)).flatten(),
            ip: connected.then(|| text(&ip)).flatten(),
        }
    }

    fn temp_disabled(&mut self, _id: u32) -> bool {
        false
    }

    fn add(&mut self, _ssid: &str, _password: &str, _hidden: bool) -> Option<u32> {
        None
    }

    fn connect(&mut self, _id: u32) {}

    fn finish_connect(&mut self) {}

    fn disconnect(&mut self) {}

    fn set_auto_join(&mut self, _id: u32, _on: bool) {}

    fn forget(&mut self, _id: u32) {}
}
