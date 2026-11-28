//! The Vita main loop: `crates/slot/src/device_app.rs` without the H700's
//! panel rotation, second screen, boot logo and log syncing, plus the
//! Vita's suspend/resume notifications.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slot::app::Phase;
use slot::frontend::Frontend;
use slot::pacer::Pacer;
use slot_gfx::{Compositor, Surface};

use crate::audio::VitaAudioSink;
use crate::ffi;
use crate::input::VitaInput;
use crate::platform::VitaPlatform;
use crate::surface::VitaSurface;
use crate::wifi::VitaWifi;
use slot_ui::QuickRow;

const MIN_FRAME: Duration = Duration::from_millis(12);
const STEP_TIMEOUT: Duration = Duration::from_millis(12);
const KEEP_AWAKE_EVERY: Duration = Duration::from_secs(1);
const REPORT_EVERY: u32 = 600;
/// A frame this long gets its parts logged (at most SLOW_FRAME_LOGS times).
const SLOW_FRAME: Duration = Duration::from_millis(250);
const SLOW_FRAME_LOGS: u32 = 20;

/// slot-retro opens `<root>/System/<core>_libretro.so` with dlopen, and only
/// after checking the file exists. On the Vita the cores are linked into the
/// eboot and dl_static.c resolves those names to them, so each linked core
/// gets a small marker file at the path slot looks for.
fn mark_static_cores(root: &Path) {
    let system = root.join("System");
    let _ = std::fs::create_dir_all(&system);
    for core in ffi::static_cores() {
        let marker = system.join(format!(
            "{core}_libretro.{}",
            std::env::consts::DLL_EXTENSION
        ));
        if !marker.exists() {
            let note = format!(
                "{core} is linked into slot's eboot; this file tells slot it is installed.\n"
            );
            if let Err(e) = std::fs::write(&marker, note) {
                ffi::log(&format!("rust: core marker {}: {e}", marker.display()));
            }
        }
    }
    ffi::log(&format!("rust: static cores {:?}", ffi::static_cores()));
}

/// Settings with nothing behind them on a Vita: the OS manages Wi-Fi (joined
/// in its Settings, read by wifi.rs), and there is no lid, rumble motor or
/// OTA image.
const VITA_HIDDEN: [QuickRow; 7] = [
    QuickRow::Wifi,
    QuickRow::WifiPower,
    QuickRow::Networks,
    QuickRow::LidOff,
    QuickRow::CheckUpdates,
    QuickRow::Rumble,
    // The nickname is for Bluetooth link invites.
    QuickRow::Nickname,
];

/// The Vita keeps its own clock and time zone (Settings > Date & Time), so
/// slot uses the city closest to the Vita's current UTC offset instead of
/// asking on first boot. The cores read local time through libc, which this
/// points at the same zone.
fn adopt_vita_zone(frontend: &mut Frontend) {
    let utc = unsafe { ffi::svs_unix_time() };
    let offset_min = i64::from(unsafe { ffi::svs_utc_offset() }) / 60;
    let zone = slot_store::Zone::for_offset(offset_min, utc);
    ffi::log(&format!(
        "rust: vita utc offset {offset_min} min -> zone {} ({})",
        zone.name(),
        zone.posix()
    ));
    frontend.app_mut().adopt_system_zone(zone);
}

pub fn run(root: PathBuf) {
    slot::boot_time::mark("start");
    slot::root::ensure(&root);
    // Backgrounds and wallpapers rescaled to 960x544 are kept on the card;
    // see slot_ui::cache_scaled_art_in.
    slot_ui::cache_scaled_art_in(root.join("Cache").join("art"));
    // The Vita's face buttons carry circle, cross, triangle and square.
    slot_ui::use_button_glyphs(slot_ui::ButtonGlyphs::PlayStation);
    // Not an ANBERNIC: the About sticker shows "PS VITA" alone.
    slot_ui::sticker_without_maker();
    // The wallpaper and bezel folders are listed every frame; keep that off
    // the card.
    slot::wallpaper::list_lazily();
    slot::bezel::list_lazily();
    // mGBA runs GBA games at about half speed here as built; idle-loop
    // detection and fewer rewind snapshots bring it close to full speed.
    slot::core::set_platform_options(&[(
        slot_store::Core::Mgba,
        "mgba_idle_optimization",
        "Detect and Remove",
    )]);
    slot::emu::set_slow_snapshot(std::time::Duration::from_millis(4));
    mark_static_cores(&root);
    let _ = std::thread::Builder::new()
        .name("slot-fonts".into())
        .spawn(slot_ui::warm_fonts);

    let mut surface = VitaSurface::new();
    let mut compositor = match Compositor::new(&surface) {
        Ok(c) => c,
        Err(e) => {
            ffi::log(&format!("rust: compositor: {e}"));
            return;
        }
    };
    slot::boot_time::mark("compositor");
    let window = surface.window_size();
    ffi::log(&format!("rust: panel {}x{}", window.0, window.1));

    let platform = VitaPlatform::new(root.clone());
    ffi::log(&format!("rust: {}", platform.report()));

    let mut sink = VitaAudioSink::new();
    if let Err(e) = slot::audio::AudioSink::open(&mut sink, slot::audio::OUTPUT_HZ) {
        ffi::log(&format!("rust: audio: {e}"));
    }
    slot::boot_time::mark("audio");

    let mut frontend = Frontend::boot_with(Box::new(platform), Box::new(sink));
    adopt_vita_zone(&mut frontend);
    frontend
        .app_mut()
        .set_wifi(slot::wifi::Wifi::spawn(Box::new(VitaWifi::default())));
    frontend.app_mut().connect_wifi();
    // The file server, at the address SceNetCtl reports. No mDNS: the
    // receipt shows the address, PIN and a QR code.
    frontend.app_mut().set_server_net(slot::server::ServerNet {
        ip: crate::wifi::vita_ip,
        ports: slot::server::PORTS.to_vec(),
        responder: |_| None,
    });
    // RetroAchievements: signed in from Tools > RetroAchievements.
    frontend.app_mut().start_achievements();
    frontend.app_mut().hide_for_platform(&VITA_HIDDEN);
    // No upstream bezel art fits 960x544: black bars, and bezels (a
    // generated frame for GBA) fitted around the picture.
    frontend.app_mut().fit_bezels_to_panel();
    // No link radio, and netplay is not ported: SELECT + Menu says so.
    frontend.app_mut().without_link_play();
    // Safe homebrew cannot set the backlight (SceAVConfig and the registry
    // refuse it): the system's brightness is the top, slot only dims below.
    frontend.app_mut().without_backlight();
    slot::boot_time::mark("frontend");
    frontend.set_left_stick(true);
    // Swipe, tap, push and hold carts on the shelf (Touch Shelf).
    frontend.app_mut().set_touch_screen(true);
    frontend.upload_boot_faces(&mut compositor);
    frontend.upload_bezel(&mut compositor, window);
    slot::boot_time::mark("bezel");

    let mut input = VitaInput::new();
    if slot::kid::unlock_chord(&input.held_now()) {
        frontend.app_mut().unlock_kid_mode();
    }
    let card = root.clone();
    let swept = std::thread::Builder::new()
        .name("slot-sweep".into())
        .spawn(move || {
            slot::root::sweep_temps(&card);
            crate::web::install(&card);
        });
    if let Err(e) = swept {
        ffi::log(&format!("rust: sweep thread did not start: {e}"));
    }

    frontend.drive_emulator();
    let mut pacer = Pacer::new();
    let mut first = true;
    let mut awake_at = Instant::now();
    let (mut frames, mut missed) = (0u32, 0u32);
    let mut work_sum = Duration::ZERO;
    // Advance, waiting on the emulator, render and swap, summed per report.
    let mut parts = [Duration::ZERO; 4];
    let mut slow_logged = 0u32;
    ffi::log("rust: entering main loop");
    loop {
        pacer.wait();
        let began = Instant::now();

        let events = unsafe { ffi::svs_take_power_events() };
        if events & ffi::POWER_SUSPENDING != 0 {
            ffi::log("rust: suspending, saving first");
            frontend.stop();
        }
        if events & ffi::POWER_RESUMED != 0 {
            // Before anything logs: the old log handles may be dead.
            unsafe { ffi::svs_logs_resumed() };
            ffi::log("rust: resumed");
            pacer = Pacer::new();
        }

        input.steer_with_stick(frontend.app().left_stick_dpad());
        input.route_touch(frontend.app().touch_shelf_live());
        frontend.advance(&mut input);
        frontend.app_mut().touch(input.shelf_touch());
        let advanced = Instant::now();
        if frontend.restarting() {
            frontend.restart();
        }
        if frontend.relaunching() {
            frontend.relaunch();
            unsafe { ffi::svs_relaunch() };
        }
        if frontend.powering_off() {
            frontend.poweroff();
            return;
        }

        // The Vita sleeps after its idle time (Settings > Power Save); not
        // during a game, nor while the file server or an art download works,
        // nor while RomM pairing waits on the phone.
        let app = frontend.app();
        let working = matches!(app.phase(), Phase::Playing { .. } | Phase::RommPair)
            || app.server_open()
            || app.art_busy();
        if working && awake_at.elapsed() >= KEEP_AWAKE_EVERY {
            unsafe { ffi::svs_keep_awake() };
            awake_at = Instant::now();
        }

        let stepping = Instant::now();
        frontend.step_emulator(pacer.period(), STEP_TIMEOUT);
        let rendering = Instant::now();
        frontend.render(&mut compositor, window);
        let swap = Instant::now();
        let work = swap - began;
        if let Err(e) = surface.swap() {
            ffi::log(&format!("rust: swap: {e}"));
            frontend.stop();
            return;
        }
        let swap_took = swap.elapsed();
        if work + swap_took >= SLOW_FRAME && slow_logged < SLOW_FRAME_LOGS {
            slow_logged += 1;
            let ms = |d: Duration| d.as_secs_f64() * 1e3;
            ffi::log(&format!(
                "rust: slow frame {}: advance {:.0} ms, emulator {:.0} ms, render {:.0} ms, swap {:.0} ms",
                frames + 1,
                ms(advanced - began),
                ms(rendering - stepping),
                ms(swap - rendering),
                ms(swap_took),
            ));
        }
        missed += u32::from(pacer.swapped(work, swap_took > Duration::from_millis(1)));
        frames += 1;
        work_sum += work;
        parts[0] += advanced - began;
        parts[1] += rendering - stepping;
        parts[2] += swap - rendering;
        parts[3] += swap_took;
        if frames == REPORT_EVERY {
            ffi::log(&format!(
                "rust: pace: {REPORT_EVERY} frames, {missed} missed, work avg {:.1} ms (window max {:.1} ms), period {:.2} ms, cpu {} MHz; avg advance {:.1}, emulator {:.1}, render {:.1}, swap {:.1} ms",
                (work_sum / REPORT_EVERY).as_secs_f64() * 1e3,
                pacer.work().as_secs_f64() * 1e3,
                pacer.period().as_secs_f64() * 1e3,
                unsafe { ffi::svs_arm_clock() },
                (parts[0] / REPORT_EVERY).as_secs_f64() * 1e3,
                (parts[1] / REPORT_EVERY).as_secs_f64() * 1e3,
                (parts[2] / REPORT_EVERY).as_secs_f64() * 1e3,
                (parts[3] / REPORT_EVERY).as_secs_f64() * 1e3,
            ));
            (frames, missed, work_sum) = (0, 0, Duration::ZERO);
            parts = [Duration::ZERO; 4];
            unsafe { ffi::svs_gl_mem_report() };
            let w = frontend.app().wifi();
            ffi::log(&format!(
                "rust: wifi held {} state {:?} ip {:?} (phase {:?})",
                w.held,
                w.status.state,
                w.status.ip,
                std::mem::discriminant(frontend.app().phase())
            ));
        }
        if first {
            first = false;
            slot::boot_time::mark("first frame");
            ffi::log("rust: first frame presented");
            unsafe { ffi::svs_gl_mem_report() };
        }
        if let Some(left) = MIN_FRAME.checked_sub(began.elapsed()) {
            std::thread::sleep(left);
        }
    }
}
