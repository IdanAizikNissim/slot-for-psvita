//! Bezels fitted to a panel upstream has no art for (App::fit_bezels_to_panel,
//! used by the PS Vita's 960x544): black bars instead of the placeholder,
//! bezels on for every system, and the hole on the actual picture.

mod common;

use slot::app::App;
use slot::bezel_fit::FittedArt;
use slot_input::Action;
use slot_store::{write_slot_state, BezelPick, Platform, Scale, SlotState};
use tempfile::TempDir;

const VITA: (u32, u32) = (960, 544);

fn playing(d: &TempDir, state: SlotState, fit: bool) -> App {
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..state
        },
    )
    .unwrap();
    let mut a = App::boot(d.path());
    a.set_panel(VITA);
    if fit {
        a.fit_bezels_to_panel();
    }
    a.apply(Action::Insert);
    a.on_core_ready();
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    a
}

fn gba(scale: Scale, fit: bool) -> App {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    let a = playing(
        &d,
        SlotState {
            scale_gba: scale,
            ..SlotState::default()
        },
        fit,
    );
    assert_eq!(a.playing_platform(), Platform::Gba);
    a
}

fn gb(scale: Scale) -> App {
    let d = common::tmp_root_with_gb_carts(&["Tetris"]);
    let a = playing(
        &d,
        SlotState {
            scale_gb: scale,
            ..SlotState::default()
        },
        true,
    );
    assert_eq!(a.playing_platform(), Platform::Gb);
    a
}

#[test]
fn without_the_opt_in_the_vita_keeps_upstreams_placeholder() {
    let a = gba(Scale::Fit, false);
    assert!(a.placeholder_bezel().is_some());
    assert!(!a.panel_bezels());
    assert_eq!(a.fitted_bezel_want(), None);
}

#[test]
fn fitted_bezels_leave_black_bars_not_the_placeholder() {
    let a = gba(Scale::Fit, true);
    assert!(a.panel_bezels());
    assert_eq!(a.placeholder_bezel(), None);
    assert_eq!(a.game_bezel_size(), VITA);
}

#[test]
fn gba_gets_the_generated_frame_by_default() {
    let a = gba(Scale::Fit, true);
    assert_eq!(a.resolved_bezel(Platform::Gba), BezelPick::Default);
    let want = a.fitted_bezel_want().expect("a frame");
    assert!(matches!(want.art, FittedArt::GbaFrame(_)));
    assert_eq!(want.canvas, VITA);
    assert_eq!(want.picture, [72.0, 0.0, 816.0, 544.0]);
    let a = gba(Scale::Integer, true);
    assert_eq!(
        a.fitted_bezel_want().map(|w| w.picture),
        Some([120.0, 32.0, 720.0, 480.0])
    );
}

#[test]
fn a_full_screen_gba_picture_has_no_bezel() {
    let a = gba(Scale::FullScreen, true);
    assert_eq!(a.fitted_bezel_want(), None);
    assert_eq!(a.shown_game_bezel(), None);
}

#[test]
fn game_boy_bezels_fit_each_picture() {
    let want = |scale| gb(scale).fitted_bezel_want().expect("a bezel");
    let integer = want(Scale::Integer);
    assert_eq!(integer.picture, [240.0, 56.0, 480.0, 432.0]);
    assert!(matches!(
        integer.art,
        FittedArt::Default {
            colour: false,
            art: slot_ui::BezelArt::Default
        }
    ));
    let fit = want(Scale::Fit);
    assert_eq!(fit.picture, [178.0, 0.0, 604.0, 544.0]);
    assert!(matches!(
        fit.art,
        FittedArt::Default {
            art: slot_ui::BezelArt::Fit3x2,
            ..
        }
    ));
    // SP Screen: the whole 240x160 frame at 3.4x, the console's 160x144
    // inside it.
    let sp = want(Scale::SpFrame);
    assert_eq!(sp.picture, [208.0, 27.2, 544.0, 489.6]);
}

#[test]
fn none_means_no_bezel() {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    let a = playing(
        &d,
        SlotState {
            bezel_gba: BezelPick::None,
            ..SlotState::default()
        },
        true,
    );
    assert_eq!(a.fitted_bezel_want(), None);
    assert_eq!(a.placeholder_bezel(), None);
}

#[test]
fn a_players_gba_bezel_file_is_offered_and_fitted() {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    let dir = d.path().join(slot::bezel::GAME_BEZELS).join("GBA");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Mine.png"), b"png").unwrap();
    let a = playing(
        &d,
        SlotState {
            bezel_gba: BezelPick::File("Mine.png".into()),
            ..SlotState::default()
        },
        true,
    );
    assert_eq!(a.bezel_files(Platform::Gba), vec!["Mine.png".to_string()]);
    let want = a.fitted_bezel_want().expect("the file");
    assert_eq!(want.art, FittedArt::File(dir.join("Mine.png")));
}
