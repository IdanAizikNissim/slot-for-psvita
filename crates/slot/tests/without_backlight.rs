//! App::without_backlight (the PS Vita, whose backlight safe homebrew cannot
//! set): the system's brightness is the top of the scale and every step of
//! slot's brightness control dims below it.

mod common;

use slot_input::Action;
use slot_store::{BRIGHTNESS_MAX, DIM_MAX};

#[test]
fn brightness_only_dims_below_the_systems_level() {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    let mut a = common::boot(d.path());
    a.without_backlight();
    let top = DIM_MAX + BRIGHTNESS_MAX;
    assert_eq!(a.brightness_level(), top);
    a.apply(Action::BrightnessUp);
    assert_eq!(a.brightness_level(), top, "went past the system's level");
    for step in 1..=3 {
        a.apply(Action::BrightnessDown);
        assert_eq!(a.dim(), step);
        assert_eq!(a.brightness_level(), top - step);
    }
    for _ in 0..10 {
        a.apply(Action::BrightnessDown);
    }
    assert_eq!(a.dim(), DIM_MAX);
    for _ in 0..10 {
        a.apply(Action::BrightnessUp);
    }
    assert_eq!((a.dim(), a.brightness_level()), (0, top));
}
