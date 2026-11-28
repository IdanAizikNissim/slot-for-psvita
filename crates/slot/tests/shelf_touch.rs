//! Touch gestures on the shelf (App::touch, used by the PS Vita): swipe,
//! tap, push, pull, hold, and a tap on the slot for the menu.

mod common;

use slot::app::{App, Phase};
use slot_input::Action;
use slot_store::{write_slot_state, SlotState};
use tempfile::TempDir;

const VITA: (u32, u32) = (960, 544);
const DT: f32 = 1.0 / 60.0;
const FRAME_MS: u64 = 16;

fn app(touch: bool, touch_shelf: bool) -> (TempDir, App) {
    let d = common::tmp_root_with_carts(&["Alpha", "Bravo", "Charlie", "Delta", "Echo"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            touch_shelf,
            ..SlotState::default()
        },
    )
    .unwrap();
    let mut a = App::boot(d.path());
    a.set_panel(VITA);
    a.set_touch_screen(touch);
    for _ in 0..120 {
        a.update(DT);
    }
    (d, a)
}

/// One frame: the finger at `at` (or lifted), then time moves on.
fn frame(a: &mut App, at: Option<[f32; 2]>) {
    a.touch(at);
    a.update(DT);
}

fn tap(a: &mut App, p: [f32; 2]) {
    frame(a, Some(p));
    frame(a, Some(p));
    frame(a, None);
}

/// A point on the cart in `slot`, found the way a tap would.
fn on(a: &App, slot: i32) -> [f32; 2] {
    for y in (100..500).step_by(8) {
        for x in (0..960).step_by(8) {
            let p = [x as f32, y as f32];
            if a.cart_under(p[0], p[1]) == Some(slot) {
                // Step inside the cart, away from its edge.
                let (mut l, mut r) = (x, x);
                while a.cart_under(l as f32 - 4.0, p[1]) == Some(slot) {
                    l -= 4;
                }
                while a.cart_under(r as f32 + 4.0, p[1]) == Some(slot) {
                    r += 4;
                }
                return [(l + r) as f32 / 2.0, y as f32 + 60.0];
            }
        }
    }
    panic!("no cart in slot {slot}");
}

fn inserting(a: &App) -> bool {
    matches!(a.phase(), Phase::Inserting { .. } | Phase::Playing { .. })
}

#[test]
fn tapping_the_middle_cart_puts_it_in() {
    let (_d, mut a) = app(true, true);
    let middle = on(&a, 0);
    tap(&mut a, middle);
    assert!(inserting(&a), "{:?}", a.phase());
}

#[test]
fn tapping_a_side_cart_brings_it_to_the_middle() {
    let (_d, mut a) = app(true, true);
    let first = a.selected_stem().map(str::to_owned);
    let right = on(&a, 1);
    tap(&mut a, right);
    assert!(matches!(a.phase(), Phase::Shelf));
    assert_ne!(a.selected_stem().map(str::to_owned), first);
}

#[test]
fn swiping_left_moves_along_the_shelf() {
    let (_d, mut a) = app(true, true);
    let first = a.selected_stem().map(str::to_owned);
    let [x, y] = on(&a, 0);
    for i in 0..12 {
        frame(&mut a, Some([x - 30.0 * i as f32, y]));
    }
    frame(&mut a, None);
    for _ in 0..60 {
        a.update(DT);
    }
    assert!(matches!(a.phase(), Phase::Shelf));
    assert_ne!(a.selected_stem().map(str::to_owned), first);
}

#[test]
fn pushing_down_puts_the_cart_in_and_pulling_up_picks_a_core() {
    let (_d, mut a) = app(true, true);
    let [x, y] = on(&a, 0);
    for dy in [0.0, 20.0, 50.0] {
        frame(&mut a, Some([x, y + dy]));
    }
    frame(&mut a, None);
    assert!(inserting(&a), "{:?}", a.phase());

    let (_d, mut a) = app(true, true);
    for dy in [0.0, -20.0, -50.0] {
        frame(&mut a, Some([x, y + dy]));
    }
    frame(&mut a, None);
    assert!(a.core_picker().is_some());
}

#[test]
fn holding_a_cart_lifts_it_then_opens_cart_studio() {
    let (_d, mut a) = app(true, true);
    let p = on(&a, 0);
    let mut lifted = 0.0f32;
    for _ in 0..(600 / FRAME_MS) {
        frame(&mut a, Some(p));
        if a.studio().is_none() {
            lifted = lifted.max(a.touch_lift());
        }
    }
    assert!(lifted > 0.3, "the cart never lifted");
    assert!(a.studio().is_some());
    frame(&mut a, None);
    assert_eq!(a.touch_lift(), 0.0);
}

#[test]
fn tapping_the_slot_opens_the_menu() {
    let (_d, mut a) = app(true, true);
    let [x, y, w, h] = slot_ui::slot_bar_rect(a.canvas());
    tap(&mut a, [x + w / 2.0, y + h / 2.0]);
    assert!(
        matches!(a.phase(), Phase::QuickMenu { .. }),
        "{:?}",
        a.phase()
    );
}

#[test]
fn touching_a_moving_shelf_stops_it_without_putting_a_cart_in() {
    let (_d, mut a) = app(true, true);
    let p = on(&a, 0);
    a.apply(Action::ShelfRight);
    a.apply(Action::ShelfRight);
    a.update(DT);
    tap(&mut a, p);
    assert!(matches!(a.phase(), Phase::Shelf));
}

#[test]
fn touch_does_nothing_without_a_touch_screen_or_with_touch_shelf_off() {
    for (touch, on_) in [(false, true), (true, false)] {
        let (_d, mut a) = app(touch, on_);
        assert!(!a.touch_shelf_live());
        let p = on(&a, 0);
        tap(&mut a, p);
        assert!(matches!(a.phase(), Phase::Shelf));
    }
}

#[test]
fn a_game_is_not_the_shelf() {
    let (_d, mut a) = app(true, true);
    a.apply(Action::Insert);
    a.on_core_ready();
    for _ in 0..120 {
        a.update(DT);
    }
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert!(!a.touch_shelf_live());
}
