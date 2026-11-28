//! App::without_link_play (the PS Vita): SELECT + Menu says there is no link
//! support instead of opening a link menu that cannot work.

mod common;

use slot::app::App;
use slot_input::Action;
use slot_ui::Toast;

fn playing(link_play: bool) -> (tempfile::TempDir, App) {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    let mut a = common::boot(d.path());
    if !link_play {
        a.without_link_play();
    }
    a.apply(Action::Insert);
    a.on_core_ready();
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    (d, a)
}

#[test]
fn without_link_play_the_link_menu_is_a_toast() {
    let (_d, mut a) = playing(false);
    a.apply(Action::GameMenu);
    assert_eq!(a.game_menu(), None);
    assert_eq!(a.toast(), Some(Toast::NoLink));
}

#[test]
fn link_play_is_untouched_by_default() {
    let (_d, mut a) = playing(true);
    a.apply(Action::GameMenu);
    assert_ne!(a.toast(), Some(Toast::NoLink));
}
