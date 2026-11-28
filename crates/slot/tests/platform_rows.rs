//! `App::hide_for_platform`: rows for hardware a platform lacks (the PS
//! Vita has no lid, rumble motor or slot-managed Wi-Fi) leave every menu.

mod common;

use common::tmp_root_with_carts;
use slot::app::App;
use slot_ui::QuickRow;

#[test]
fn rows_a_platform_has_no_use_for_leave_every_menu() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut a = App::boot(d.path());
    a.confirm_clock();
    assert!(!a.hidden_rows().contains(&QuickRow::LidOff));
    assert!(!a.platform_hides(QuickRow::Server));

    a.hide_for_platform(&[QuickRow::LidOff, QuickRow::Wifi, QuickRow::Server]);
    for row in [QuickRow::LidOff, QuickRow::Wifi, QuickRow::Server] {
        assert!(
            a.hidden_rows().contains(&row),
            "{row:?} still on the shelf menu"
        );
        assert!(a.in_game_hidden().contains(&row), "{row:?} still in game");
        assert!(a.platform_hides(row));
    }
    assert!(!a.hidden_rows().contains(&QuickRow::About));
}
