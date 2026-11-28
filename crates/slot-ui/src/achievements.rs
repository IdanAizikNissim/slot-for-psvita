//! RetroAchievements faces: the banner shown when an achievement unlocks
//! (or a game's set starts), a row of the Achievements page, and the
//! shelf's sync icon. Plain RGBA, built off the render thread or once.

use crate::plate::UndoFace;
use crate::power_menu::MENU_INK;
use crate::quick_menu::DIM_INK;
use crate::text;

/// A decoded badge (RetroAchievements' are 64x64).
#[derive(Clone, Copy)]
pub struct BadgeRgba<'a> {
    pub rgba: &'a [u8],
    pub w: u32,
    pub h: u32,
}

pub const BANNER_W: u32 = 620;
pub const BANNER_H: u32 = 104;
const BANNER_BADGE: u32 = 72;
const BANNER_PAD: u32 = 16;

pub const ROW_H: u32 = 80;
const ROW_BADGE: u32 = 60;
const ROW_GAP: u32 = 18;

/// A locked achievement's description: drawn at full strength on the
/// picked row, dimmed with the rest (ROW_DIM) it is still readable.
const LOCKED_INK: [u8; 3] = [0x80, 0x80, 0x8a];

/// How strongly the rows that are not picked are drawn.
pub const ROW_DIM: f32 = 0.7;
const GOLD: [u8; 3] = [0xf2, 0xc1, 0x4e];

const TROPHY_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#f2c14e" d="M7 3h10v2h3v3a4 4 0 0 1-4 4h-.4A5 5 0 0 1 13 14.9V17h3v2H8v-2h3v-2.1A5 5 0 0 1 8.4 12H8a4 4 0 0 1-4-4V5h3V3zm0 4H6v1a2 2 0 0 0 1 1.7V7zm10 0v2.7A2 2 0 0 0 18 8V7h-1z"/><rect x="7" y="20" width="10" height="1.6" rx=".8" fill="#f2c14e"/></svg>"##;

const SYNC_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="none" stroke="#fff" stroke-width="2.4" stroke-linecap="round" d="M19 12a7 7 0 0 1-12 4.9M5 12a7 7 0 0 1 12-4.9"/><path fill="#fff" d="M17.6 3.2v5.4h-5.4zM6.4 20.8v-5.4h5.4z"/></svg>"##;

fn blank(w: u32, h: u32) -> Vec<u8> {
    vec![0u8; (w * h * 4) as usize]
}

/// Source-over `src` (straight alpha) onto `dst`.
fn over(dst: &mut [u8], src: [u8; 4]) {
    let a = src[3] as u32;
    if a == 0 {
        return;
    }
    let under = dst[3] as u32 * (255 - a) / 255;
    let out = a + under;
    for c in 0..3 {
        dst[c] = ((src[c] as u32 * a + dst[c] as u32 * under + out / 2) / out) as u8;
    }
    dst[3] = out as u8;
}

/// A rounded rectangle of one colour.
fn panel(rgba: &mut [u8], w: u32, h: u32, radius: f32, colour: [u8; 4]) {
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (radius - fx).max(fx - (w as f32 - radius)).max(0.0);
            let dy = (radius - fy).max(fy - (h as f32 - radius)).max(0.0);
            let edge = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if edge > 0.0 {
                let at = ((y * w + x) * 4) as usize;
                let a = (colour[3] as f32 * edge) as u8;
                over(&mut rgba[at..at + 4], [colour[0], colour[1], colour[2], a]);
            }
        }
    }
}

/// `src` scaled (bilinear) into a `size` square at (x, y); `grey` drains
/// its colour and dims it, for an achievement not yet earned.
#[allow(clippy::too_many_arguments)]
fn blit(
    dst: &mut [u8],
    dst_w: u32,
    dst_h: u32,
    src: BadgeRgba,
    x: u32,
    y: u32,
    size: u32,
    grey: bool,
) {
    if src.w == 0 || src.h == 0 || src.rgba.len() < (src.w * src.h * 4) as usize {
        return;
    }
    let sample = |sx: f32, sy: f32, c: usize| -> f32 {
        let fx = (sx - 0.5).clamp(0.0, (src.w - 1) as f32);
        let fy = (sy - 0.5).clamp(0.0, (src.h - 1) as f32);
        let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(src.w - 1), (y0 + 1).min(src.h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: u32, y: u32| src.rgba[((y * src.w + x) * 4) as usize + c] as f32;
        let top = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
        let bottom = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
        top * (1.0 - ty) + bottom * ty
    };
    for oy in 0..size {
        for ox in 0..size {
            let (px, py) = (x + ox, y + oy);
            if px >= dst_w || py >= dst_h {
                continue;
            }
            let sx = (ox as f32 + 0.5) * src.w as f32 / size as f32;
            let sy = (oy as f32 + 0.5) * src.h as f32 / size as f32;
            let mut c = [0u8; 4];
            for (i, v) in c.iter_mut().enumerate() {
                *v = sample(sx, sy, i).round() as u8;
            }
            if grey {
                let luma = (c[0] as u32 * 30 + c[1] as u32 * 59 + c[2] as u32 * 11) / 100;
                let dim = (luma * 55 / 100) as u8;
                c = [dim, dim, dim, c[3]];
            }
            let at = ((py * dst_w + px) * 4) as usize;
            over(&mut dst[at..at + 4], c);
        }
    }
}

fn svg(svg: &str, size: u32) -> Option<Vec<u8>> {
    crate::art::render_svg(svg, size, size)
}

/// Text in a box at (x, y), left aligned, in `ink`.
#[allow(clippy::too_many_arguments)]
fn words(
    dst: &mut [u8],
    dst_w: u32,
    text_box: [u32; 4],
    said: &str,
    lines: usize,
    px: (f32, f32),
    ink: [u8; 3],
) {
    let Some(font) = text::label_font() else {
        return;
    };
    let [x, y, w, h] = text_box;
    let layout = text::fit_box(font, said, w as f32, h as f32, lines, px.0, px.1);
    let cov = text::coverage_left(w, h, &layout, 0.0);
    for row in 0..h {
        for col in 0..w {
            let a = cov[(row * w + col) as usize];
            if a == 0 || x + col >= dst_w {
                continue;
            }
            let at = (((y + row) * dst_w + x + col) * 4) as usize;
            if at + 4 <= dst.len() {
                over(&mut dst[at..at + 4], [ink[0], ink[1], ink[2], a]);
            }
        }
    }
}

/// The banner shown as an achievement unlocks, or as a game's set starts:
/// its badge (a trophy without one), the title and a line of detail.
pub fn achievement_banner(badge: Option<BadgeRgba>, title: &str, detail: &str) -> UndoFace {
    let (w, h) = (BANNER_W, BANNER_H);
    let mut rgba = blank(w, h);
    panel(&mut rgba, w, h, 18.0, [0x14, 0x14, 0x18, 236]);
    let top = (h - BANNER_BADGE) / 2;
    match badge {
        Some(b) => blit(&mut rgba, w, h, b, BANNER_PAD, top, BANNER_BADGE, false),
        None => {
            if let Some(icon) = svg(TROPHY_SVG, BANNER_BADGE) {
                let face = BadgeRgba {
                    rgba: &icon,
                    w: BANNER_BADGE,
                    h: BANNER_BADGE,
                };
                blit(&mut rgba, w, h, face, BANNER_PAD, top, BANNER_BADGE, false);
            }
        }
    }
    let x = BANNER_PAD * 2 + BANNER_BADGE;
    let tw = w - x - BANNER_PAD;
    words(&mut rgba, w, [x, 14, tw, 40], title, 1, (28.0, 18.0), GOLD);
    words(
        &mut rgba,
        w,
        [x, 52, tw, 42],
        detail,
        2,
        (18.0, 14.0),
        MENU_INK,
    );
    UndoFace { rgba, w, h }
}

/// A row of the Achievements page, `w` wide: badge, title, description and
/// points, as the picked row shows them; the others are drawn at ROW_DIM
/// over the same face, so moving the pick builds nothing. One not yet
/// earned is greyed.
pub fn achievement_row(
    badge: Option<BadgeRgba>,
    title: &str,
    description: &str,
    points: u32,
    earned: bool,
    w: u32,
) -> UndoFace {
    let h = ROW_H;
    let mut rgba = blank(w, h);
    let top = (h - ROW_BADGE) / 2;
    let x0 = 10;
    match badge {
        Some(b) => blit(&mut rgba, w, h, b, x0, top, ROW_BADGE, !earned),
        None => {
            if let Some(icon) = svg(TROPHY_SVG, ROW_BADGE) {
                let face = BadgeRgba {
                    rgba: &icon,
                    w: ROW_BADGE,
                    h: ROW_BADGE,
                };
                blit(&mut rgba, w, h, face, x0, top, ROW_BADGE, !earned);
            }
        }
    }
    let points_w = 90;
    let x = x0 + ROW_BADGE + ROW_GAP;
    let tw = w.saturating_sub(x + points_w + ROW_GAP);
    let (title_ink, detail_ink) = match earned {
        true => (MENU_INK, DIM_INK),
        false => (DIM_INK, LOCKED_INK),
    };
    words(
        &mut rgba,
        w,
        [x, 8, tw, 34],
        title,
        1,
        (24.0, 15.0),
        title_ink,
    );
    words(
        &mut rgba,
        w,
        [x, 42, tw, 34],
        description,
        2,
        (15.0, 12.0),
        detail_ink,
    );
    let points_ink = if earned { GOLD } else { title_ink };
    let said = format!("{points}");
    if let Some(font) = text::label_font() {
        let layout = text::fit(font, &said, points_w as f32, 1, 26.0, 16.0);
        let ink_w = text::line_width(font, &layout.lines.concat(), layout.px, layout.tracking);
        let px = w.saturating_sub(10 + ink_w.ceil() as u32);
        words(
            &mut rgba,
            w,
            [px, 20, points_w, 40],
            &said,
            1,
            (26.0, 16.0),
            points_ink,
        );
    }
    UndoFace { rgba, w, h }
}

/// The picked row's backdrop, drawn under its face.
pub fn achievement_highlight(w: u32) -> UndoFace {
    let mut rgba = blank(w, ROW_H);
    panel(&mut rgba, w, ROW_H, 12.0, [0xff, 0xff, 0xff, 26]);
    UndoFace { rgba, w, h: ROW_H }
}

/// The shelf's sync arrows, `px` square, in `ink`.
pub fn sync_icon_face(px: u32, ink: [u8; 3]) -> UndoFace {
    let mut rgba = svg(SYNC_SVG, px).unwrap_or_else(|| blank(px, px));
    for p in rgba.chunks_exact_mut(4) {
        p[0] = ink[0];
        p[1] = ink[1];
        p[2] = ink[2];
    }
    UndoFace { rgba, w: px, h: px }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_at(f: &UndoFace, x: u32, y: u32) -> u8 {
        f.rgba[((y * f.w + x) * 4 + 3) as usize]
    }

    #[test]
    fn a_banner_has_its_badge_and_words() {
        let badge: Vec<u8> = [200, 200, 200, 255].repeat(64 * 64);
        let face = achievement_banner(
            Some(BadgeRgba {
                rgba: &badge,
                w: 64,
                h: 64,
            }),
            "First Steps",
            "Leave the house",
        );
        assert_eq!((face.w, face.h), (BANNER_W, BANNER_H));
        let mid = BANNER_PAD + BANNER_BADGE / 2;
        let at = ((BANNER_H / 2 * face.w + mid) * 4) as usize;
        assert_eq!(&face.rgba[at..at + 3], &[200, 200, 200]);
        assert_eq!(alpha_at(&face, 0, 0), 0, "rounded corner");
    }

    #[test]
    fn a_banner_without_a_badge_shows_a_trophy() {
        let face = achievement_banner(None, "Game", "You have 1 of 2 achievements");
        let mid = BANNER_PAD + BANNER_BADGE / 2;
        let at = ((BANNER_H / 2 * face.w + mid) * 4) as usize;
        assert_eq!(&face.rgba[at..at + 3], &GOLD);
    }

    #[test]
    fn an_unearned_row_is_grey() {
        let badge: Vec<u8> = [255, 0, 0, 255].repeat(64 * 64);
        let b = BadgeRgba {
            rgba: &badge,
            w: 64,
            h: 64,
        };
        let earned = achievement_row(Some(b), "A", "B", 5, true, 700);
        let locked = achievement_row(Some(b), "A", "B", 5, false, 700);
        let at = (((ROW_H / 2) * 700 + 10 + ROW_BADGE / 2) * 4) as usize;
        assert_eq!(earned.rgba[at], 255);
        assert_eq!(locked.rgba[at], locked.rgba[at + 1], "no colour left");
        assert!(locked.rgba[at] < 100);
    }

    #[test]
    fn the_highlight_is_a_faint_rounded_panel() {
        let face = achievement_highlight(300);
        assert_eq!(alpha_at(&face, 0, 0), 0, "rounded corner");
        assert_eq!(alpha_at(&face, 150, ROW_H / 2), 26);
    }

    #[test]
    fn the_sync_icon_has_ink() {
        let face = sync_icon_face(24, [1, 2, 3]);
        assert!(face.rgba.chunks_exact(4).any(|p| p[3] > 200));
    }
}
