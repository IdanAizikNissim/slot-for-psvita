//! `wallpaper::list_lazily` (the PS Vita): the listing answers from memory
//! and catches up in the background. Process-wide, so its own test binary.

use std::time::{Duration, Instant};

#[test]
fn a_lazy_listing_answers_from_memory_and_catches_up() {
    let root = tempfile::tempdir().unwrap();
    let walls = root.path().join("Wallpapers");
    std::fs::create_dir_all(&walls).unwrap();
    std::fs::write(walls.join("Wood.png"), b"png").unwrap();
    slot::wallpaper::list_lazily();
    assert_eq!(slot::wallpaper::list(root.path()), vec!["Wood.png"]);

    std::fs::write(walls.join("Clouds.png"), b"png").unwrap();
    assert_eq!(
        slot::wallpaper::list(root.path()),
        vec!["Wood.png"],
        "listed from the card again straight away"
    );

    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let files = slot::wallpaper::list(root.path());
        if files == vec!["Clouds.png", "Wood.png"] {
            break;
        }
        assert!(Instant::now() < until, "never caught up: {files:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
