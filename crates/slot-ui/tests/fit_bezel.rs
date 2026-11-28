//! Bezel art fitted to a panel of any size (slot_ui::fitted_default_bezel,
//! used by the PS Vita): the hole lands on the picture and nothing outside
//! it is see-through. Set SCRATCH_PNG_DIR to keep the images.

use slot_ui::BezelArt;

const VITA: (u32, u32) = (960, 544);

fn alpha(rgba: &[u8], x: u32, y: u32) -> u8 {
    rgba[((y * VITA.0 + x) * 4 + 3) as usize]
}

fn luma(rgba: &[u8], x: u32, y: u32) -> u32 {
    let o = ((y * VITA.0 + x) * 4) as usize;
    (rgba[o] as u32 * 3 + rgba[o + 1] as u32 * 6 + rgba[o + 2] as u32) / 10
}

fn keep(name: &str, rgba: &[u8]) {
    let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") else {
        return;
    };
    let file = std::fs::File::create(format!("{dir}/{name}.png")).expect("create png");
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), VITA.0, VITA.1);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(rgba).unwrap();
}

/// The picture's middle is clear (the art shades the picture's edge and
/// corners) and everything 2 px or more outside the picture is solid.
fn check_hole(rgba: &[u8], [px, py, pw, ph]: [f32; 4]) {
    assert_eq!(rgba.len(), (VITA.0 * VITA.1 * 4) as usize);
    for y in 0..VITA.1 {
        for x in 0..VITA.0 {
            let (xf, yf) = (x as f32 + 0.5, y as f32 + 0.5);
            let deep =
                xf > px + 12.0 && xf < px + pw - 12.0 && yf > py + 12.0 && yf < py + ph - 12.0;
            let out = xf < px - 2.0 || xf > px + pw + 2.0 || yf < py - 2.0 || yf > py + ph + 2.0;
            if deep {
                assert_eq!(alpha(rgba, x, y), 0, "covered at {x},{y}");
            }
            if out {
                assert_eq!(alpha(rgba, x, y), 255, "see-through at {x},{y}");
            }
        }
    }
}

#[test]
fn the_game_boy_art_fits_every_picture_on_the_vita() {
    for (name, colour, kind, picture) in [
        (
            "gb-integer",
            false,
            BezelArt::Default,
            [240.0, 56.0, 480.0, 432.0],
        ),
        (
            "gbc-integer",
            true,
            BezelArt::Default,
            [240.0, 56.0, 480.0, 432.0],
        ),
        (
            "gb-sp-screen",
            false,
            BezelArt::Default,
            [208.0, 27.2, 544.0, 489.6],
        ),
        (
            "gb-fit",
            false,
            BezelArt::Fit3x2,
            [178.0, 0.0, 604.0, 544.0],
        ),
    ] {
        let rgba = slot_ui::fitted_default_bezel(colour, kind, VITA, picture).expect(name);
        keep(&format!("fit-bezel-{name}"), &rgba);
        check_hole(&rgba, picture);
    }
}

#[test]
fn the_lens_stays_on_the_picture() {
    let picture = [240.0, 56.0, 480.0, 432.0];
    let rgba = slot_ui::fitted_default_bezel(false, BezelArt::Default, VITA, picture).unwrap();
    // 1:1 here: the black lens is the 9 px just outside the picture.
    for (x, y) in [(235, 270), (724, 270), (480, 51), (480, 492)] {
        assert!(luma(&rgba, x, y) < 12, "no lens at {x},{y}");
    }
    // The shell beyond it is the art's grey.
    assert!(luma(&rgba, 20, 270) > 40);
    assert!(luma(&rgba, 940, 20) > 40);
}

#[test]
fn fitting_is_steady() {
    let picture = [208.0, 27.2, 544.0, 489.6];
    let a = slot_ui::fitted_default_bezel(true, BezelArt::Default, VITA, picture);
    let b = slot_ui::fitted_default_bezel(true, BezelArt::Default, VITA, picture);
    assert!(a.is_some() && a == b);
}

#[test]
fn a_hole_is_found_from_the_middle() {
    let (w, h) = (100u32, 60u32);
    let mut rgba = vec![255u8; (w * h * 4) as usize];
    for y in 10..50 {
        for x in 20..70 {
            rgba[((y * w + x) * 4 + 3) as usize] = 0;
        }
    }
    assert_eq!(
        slot_ui::find_hole(&rgba, w, h),
        Some([20.0, 10.0, 50.0, 40.0])
    );
    let solid = vec![255u8; (w * h * 4) as usize];
    assert_eq!(slot_ui::find_hole(&solid, w, h), None);
}

#[test]
fn a_file_with_a_hole_is_fitted_around_the_picture() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mine.png");
    let (w, h) = (720u32, 480u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let o = ((y * w + x) * 4) as usize;
            let hole = (120..600).contains(&x) && (24..456).contains(&y);
            rgba[o..o + 4].copy_from_slice(&[90, 30, 30, if hole { 0 } else { 255 }]);
        }
    }
    let file = std::fs::File::create(&path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&rgba).unwrap();

    let picture = [178.0, 0.0, 604.0, 544.0];
    let fitted = slot_ui::fitted_file_bezel(&path, VITA, picture).expect("fitted");
    keep("fit-bezel-file", &fitted);
    check_hole(&fitted, picture);
}
