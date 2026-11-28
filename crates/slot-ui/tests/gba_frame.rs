//! The generated Game Boy Advance frame (slot_ui::gba_frame, used by the PS
//! Vita). Set SCRATCH_PNG_DIR to keep the images.

const VITA: (u32, u32) = (960, 544);
const FIT: [f32; 4] = [72.0, 0.0, 816.0, 544.0];
const INTEGER: [f32; 4] = [120.0, 32.0, 720.0, 480.0];

fn px(rgba: &[u8], x: u32, y: u32) -> [u8; 4] {
    let o = ((y * VITA.0 + x) * 4) as usize;
    [rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]]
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

fn check_hole(rgba: &[u8], [x0, y0, w, h]: [f32; 4]) {
    for y in 0..VITA.1 {
        for x in 0..VITA.0 {
            let (xf, yf) = (x as f32 + 0.5, y as f32 + 0.5);
            let inside = xf > x0 && xf < x0 + w && yf > y0 && yf < y0 + h;
            let deep = xf > x0 + 4.0 && xf < x0 + w - 4.0 && yf > y0 + 4.0 && yf < y0 + h - 4.0;
            let a = px(rgba, x, y)[3];
            if deep {
                assert_eq!(a, 0, "covered at {x},{y}");
            }
            if !inside {
                assert_eq!(a, 255, "see-through at {x},{y}");
            }
        }
    }
}

#[test]
fn the_frame_cuts_the_screen_out_exactly() {
    for (name, picture) in [("fit", FIT), ("integer", INTEGER)] {
        let rgba = slot_ui::gba_frame(VITA, picture, slot_ui::GBA_INDIGO).expect(name);
        assert_eq!(rgba.len(), (VITA.0 * VITA.1 * 4) as usize);
        keep(&format!("gba-frame-{name}"), &rgba);
        check_hole(&rgba, picture);
    }
}

#[test]
fn a_full_screen_picture_has_no_frame() {
    assert!(slot_ui::gba_frame(VITA, [0.0, 0.0, 960.0, 544.0], slot_ui::GBA_INDIGO).is_none());
}

#[test]
fn the_shadow_falls_only_where_the_lens_is() {
    let rgba = slot_ui::gba_frame(VITA, FIT, slot_ui::GBA_INDIGO).unwrap();
    // Fit fills the height: the left edge is shaded, the top is not.
    assert!(px(&rgba, 72, 270)[3] > 0);
    assert_eq!(px(&rgba, 480, 0)[3], 0);
    let rgba = slot_ui::gba_frame(VITA, INTEGER, slot_ui::GBA_INDIGO).unwrap();
    assert!(px(&rgba, 480, 32)[3] > 0);
}

#[test]
fn the_logo_sits_under_the_screen_only_when_there_is_room() {
    let bright = |rgba: &[u8], ys: std::ops::Range<u32>| {
        ys.flat_map(|y| (300..660).map(move |x| (x, y)))
            .filter(|&(x, y)| px(rgba, x, y)[0] > 150)
            .count()
    };
    let integer = slot_ui::gba_frame(VITA, INTEGER, slot_ui::GBA_INDIGO).unwrap();
    assert!(bright(&integer, 512..538) > 200, "no logo");
    let fit = slot_ui::gba_frame(VITA, FIT, slot_ui::GBA_INDIGO).unwrap();
    assert_eq!(
        bright(&fit, 0..544).min(1),
        0,
        "the screen is not see-through"
    );
}

#[test]
fn the_shell_takes_the_given_colour() {
    let red = [0xc2, 0x33, 0x2e];
    let rgba = slot_ui::gba_frame(VITA, INTEGER, red).unwrap();
    keep("gba-frame-red", &rgba);
    let [r, g, b, a] = px(&rgba, 10, 480);
    assert_eq!(a, 255);
    assert!(r > 150 && g < 80 && b < 80, "{r},{g},{b}");
    assert_eq!(slot_ui::gba_frame_colour(None), slot_ui::GBA_INDIGO);
}

#[test]
fn the_frame_is_steady() {
    let a = slot_ui::gba_frame(VITA, FIT, slot_ui::GBA_INDIGO);
    assert_eq!(a, slot_ui::gba_frame(VITA, FIT, slot_ui::GBA_INDIGO));
}
