//! The PS Vita's 960x544 panel (crates/slot-vita). Upstream's goldens cover
//! 640x480, 720x480, 720x720 and 1024x768; this is the first 30:17 panel.
//! Set SCRATCH_PNG_DIR to keep the frames for a visual check.
#![cfg(target_os = "macos")]

mod common;

use std::collections::VecDeque;

use common::{clocked, tmp_root_with_carts};
use slot::frontend::Frontend;
use slot_gfx::{Canvas, Compositor, HeadlessSurface};
use slot_input::{Btn, InputSource, Millis, RawEvent};
use slot_power::SimPlatform;

const VITA: (u32, u32) = (960, 544);
const DT: f32 = 1.0 / 60.0;
const STOPPED: i64 = 1_793_000_000;

struct Script(VecDeque<Vec<RawEvent>>);

impl InputSource for Script {
    fn poll(&mut self, _now: Millis) -> Vec<RawEvent> {
        self.0.pop_front().unwrap_or_default()
    }
}

struct Shown {
    w: usize,
    px: Vec<u8>,
}

impl Shown {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let o = (y * self.w + x) * 4;
        [self.px[o], self.px[o + 1], self.px[o + 2], self.px[o + 3]]
    }

    fn row(&self, y: usize, xs: std::ops::Range<usize>) -> Vec<u8> {
        let o = y * self.w * 4;
        self.px[o + xs.start * 4..o + xs.end * 4].to_vec()
    }

    fn dark(&self, x0: usize, y0: usize) -> bool {
        (y0..y0 + 8).all(|y| (x0..x0 + 8).all(|x| self.at(x, y)[..3].iter().all(|c| *c < 8)))
    }
}

fn write_png(name: &str, w: u32, h: u32, rgba: &[u8]) {
    let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") else {
        return;
    };
    let file = std::fs::File::create(format!("{dir}/{name}.png")).expect("create png");
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header()
        .expect("png header")
        .write_image_data(rgba)
        .expect("png data");
}

fn shelf(c: &mut Compositor, panel: (u32, u32), taps: &[Btn], name: &str) -> Shown {
    let d = tmp_root_with_carts(&["Emerald", "Zzz"]);
    clocked(d.path());
    let mut f = Frontend::boot(Box::new(
        SimPlatform::at(d.path().to_path_buf()).stopped_at(STOPPED),
    ));
    c.fit(panel);
    f.upload_faces(c);
    f.upload_bezel(c, panel);
    let mut input = Script(VecDeque::new());
    let mut now = 0;
    let mut step = |f: &mut Frontend, input: &mut Script| {
        now += 16;
        f.advance_at(input, now, DT);
    };
    for _ in 0..300 {
        step(&mut f, &mut input);
    }
    for btn in taps {
        input.0.push_back(vec![RawEvent::Down(*btn)]);
        step(&mut f, &mut input);
        input.0.push_back(vec![RawEvent::Up(*btn)]);
        for _ in 0..30 {
            step(&mut f, &mut input);
        }
    }
    for _ in 0..60 {
        step(&mut f, &mut input);
    }
    f.compose(c);
    let px = c.read_window(panel);
    write_png(&format!("vita-{name}"), panel.0, panel.1, &px);
    Shown {
        w: panel.0 as usize,
        px,
    }
}

fn compositor() -> Option<(HeadlessSurface, Compositor)> {
    let surface = HeadlessSurface::new().ok()?;
    let c = Compositor::new(&surface).ok()?;
    Some((surface, c))
}

#[test]
fn the_vita_panel_gets_a_native_canvas() {
    let canvas = Canvas::of(VITA);
    assert_eq!((canvas.w, canvas.h), (960.0, 544.0));
}

#[test]
fn the_wallpaper_covers_every_corner_of_the_vita() {
    let Some((_s, mut c)) = compositor() else {
        return;
    };
    let shown = shelf(&mut c, VITA, &[], "shelf");
    let (w, h) = (VITA.0 as usize, VITA.1 as usize - 58);
    for (x, y) in [(0, 0), (w - 8, 0), (0, h - 8), (w - 8, h - 8)] {
        assert!(!shown.dark(x, y), "the corner at ({x}, {y}) is bare");
    }
}

#[test]
fn the_footer_reaches_both_edges_of_the_vita() {
    let Some((_s, mut c)) = compositor() else {
        return;
    };
    let shown = shelf(&mut c, VITA, &[], "footer");
    for x in [1, VITA.0 as usize - 2] {
        let p = shown.at(x, VITA.1 as usize - 8);
        assert!(
            p[..3].iter().all(|c| *c < 0x40),
            "the footer does not reach x {x}: {p:?}"
        );
    }
}

#[test]
fn the_vita_shelf_centres_the_720x480_cart_texel_for_texel() {
    let Some((_s, mut c)) = compositor() else {
        return;
    };
    let reference = shelf(&mut c, (720, 480), &[], "reference-720x480");
    let shown = shelf(&mut c, VITA, &[], "centred");
    let (dx, dy) = ((VITA.0 as usize - 720) / 2, (VITA.1 as usize - 480) / 2);
    let crop = |s: &Shown, cx: usize, cy: usize| -> Vec<u8> {
        (cy - 50..cy + 50)
            .flat_map(|y| s.row(y, cx - 110..cx + 110))
            .collect()
    };
    assert!(
        crop(&shown, 360 + dx, 252 + dy) == crop(&reference, 360, 252),
        "the selected cart's label is not the 720x480 one, moved to the middle"
    );
}

#[test]
fn the_vita_quick_menu_renders() {
    let Some((_s, mut c)) = compositor() else {
        return;
    };
    let shown = shelf(&mut c, VITA, &[Btn::Menu], "quick-menu");
    assert!(shown.px.chunks(4).any(|p| p[..3] != [0, 0, 0]));
}
