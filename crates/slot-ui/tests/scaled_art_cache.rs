//! `cache_scaled_art_in` (used by the PS Vita build): scaled images are kept
//! on the card and read back, and stale or broken entries are rebuilt.
//! The cache directory is process-wide, so it lives in its own test binary.

use std::path::Path;

fn png(path: &Path, w: u32, h: u32, shade: u8) {
    let file = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let px: Vec<u8> = (0..w * h)
        .flat_map(|i| [shade, (i % 251) as u8, (i / w) as u8, 255])
        .collect();
    e.write_header().unwrap().write_image_data(&px).unwrap();
}

fn cached_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "rgba"))
        .collect();
    files.sort();
    files
}

#[test]
fn scaled_art_is_kept_and_rebuilt_when_it_goes_stale() {
    let card = tempfile::tempdir().unwrap();
    let cache = card.path().join("Cache/art");
    slot_ui::cache_scaled_art_in(cache.clone());

    let wallpaper = card.path().join("wall.png");
    png(&wallpaper, 64, 40, 10);
    let first = slot_ui::cover(&wallpaper, 48, 27).expect("scaled");
    assert_eq!(first.len(), 48 * 27 * 4);
    let files = cached_files(&cache);
    assert_eq!(files.len(), 1, "nothing was kept");
    assert_eq!(std::fs::read(&files[0]).unwrap(), first);

    // A second ask is served from the card, not rescaled.
    let planted = vec![7u8; first.len()];
    std::fs::write(&files[0], &planted).unwrap();
    assert_eq!(slot_ui::cover(&wallpaper, 48, 27).unwrap(), planted);
    std::fs::write(&files[0], &first).unwrap();

    // A cache file of the wrong length is not trusted.
    std::fs::write(&files[0], b"short").unwrap();
    assert_eq!(slot_ui::cover(&wallpaper, 48, 27).unwrap(), first);
    assert_eq!(std::fs::read(&files[0]).unwrap().len(), 48 * 27 * 4);

    // A changed file is a different entry.
    std::thread::sleep(std::time::Duration::from_millis(20));
    png(&wallpaper, 64, 40, 200);
    let changed = slot_ui::cover(&wallpaper, 48, 27).unwrap();
    assert_ne!(changed, first);
    assert_eq!(cached_files(&cache).len(), 2);

    // Made images of any size are kept with their size, keyed by their
    // inputs and by the files they were made from.
    let made = std::cell::Cell::new(0);
    let make = || {
        made.set(made.get() + 1);
        Some((vec![made.get() as u8; 3 * 2 * 4], 3, 2))
    };
    let first_face = slot_ui::kept_image(&[b"face", b"Emerald"], &[&wallpaper], make).unwrap();
    let again = slot_ui::kept_image(&[b"face", b"Emerald"], &[&wallpaper], make).unwrap();
    assert_eq!((made.get(), again.1, again.2), (1, 3, 2), "made twice");
    assert_eq!(again, first_face);
    slot_ui::kept_image(&[b"face", b"Fusion"], &[&wallpaper], make).unwrap();
    assert_eq!(made.get(), 2, "other inputs shared an entry");
    std::thread::sleep(std::time::Duration::from_millis(20));
    png(&wallpaper, 64, 40, 99);
    slot_ui::kept_image(&[b"face", b"Emerald"], &[&wallpaper], make).unwrap();
    assert_eq!(made.get(), 3, "a changed file did not remake");
    for entry in std::fs::read_dir(&cache).unwrap().flatten() {
        if entry.path().extension().is_some_and(|x| x == "img") {
            std::fs::write(entry.path(), b"SLI1junk").unwrap();
        }
    }
    slot_ui::kept_image(&[b"face", b"Emerald"], &[&wallpaper], make).unwrap();
    assert_eq!(made.get(), 4, "a broken entry was trusted");
    let changed = slot_ui::cover(&wallpaper, 48, 27).unwrap();

    // Embedded art is keyed by its bytes.
    let bytes = std::fs::read(&wallpaper).unwrap();
    assert_eq!(slot_ui::cover_bytes(&bytes, 48, 27).unwrap(), changed);
    assert_eq!(slot_ui::cover_bytes(&bytes, 48, 27).unwrap(), changed);
    assert_eq!(cached_files(&cache).len(), 4);
}
