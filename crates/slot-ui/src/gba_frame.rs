//! A Game Boy Advance style frame drawn around the picture, for panels that
//! have room beside or around a GBA game (the PS Vita) and no bezel art for
//! it: the shell in the cart's colour, a dark lens with the screen cut into
//! it and a soft shadow over the screen's edge, the logo under the screen
//! when there is room for it, a power LED to the left and a speaker grille
//! to the right.

use slot_store::Cart;

use crate::art;
use crate::shell::{indexed_shell, DEFAULT_SHELL};

const LOGO_PNG: &[u8] = include_bytes!("../assets/frame_lettering_gba.png");
const POWER_PNG: &[u8] = include_bytes!("../assets/frame_power.png");

/// The frame's colour when the cart has no colour of its own.
pub const GBA_INDIGO: [u8; 3] = [0x4b, 0x47, 0x9b];

const LENS: [f32; 3] = [29.0, 29.0, 34.0];
const LENS_RIM: [f32; 3] = [62.0, 62.0, 72.0];
const LED: [f32; 3] = [91.0, 220.0, 74.0];
const LOGO_INK: [f32; 3] = [216.0, 216.0, 224.0];
const LIGHT_INK: [f32; 3] = [232.0, 232.0, 238.0];
const DARK_INK: [f32; 3] = [42.0, 42.0, 48.0];
/// Darkening over the screen's edge, by pixel inwards.
const SHADOW: [f32; 4] = [0.36, 0.2, 0.1, 0.04];
const LENS_RADIUS: f32 = 14.0;

/// The colour of the frame for `cart`: the shell the player chose for it or
/// its own cartridge colour, else GBA indigo.
pub fn gba_frame_colour(cart: Option<&Cart>) -> [u8; 3] {
    cart.and_then(indexed_shell)
        .map(|shell| shell.colour)
        .filter(|colour| *colour != DEFAULT_SHELL.colour)
        .unwrap_or(GBA_INDIGO)
}

/// The frame as straight RGBA the size of `canvas`, see-through over
/// `picture`; None when the picture leaves no room for one.
pub fn gba_frame(canvas: (u32, u32), picture: [f32; 4], shell: [u8; 3]) -> Option<Vec<u8>> {
    let (w, h) = canvas;
    let (wf, hf) = (w as f32, h as f32);
    let [px, py, pw, ph] = picture;
    let (left, top) = (px, py);
    let (right, bottom) = (wf - px - pw, hf - py - ph);
    if left.max(right).max(top).max(bottom) < 16.0 || w == 0 || h == 0 {
        return None;
    }
    let side = (0.22 * left.min(right)).clamp(8.0, 28.0);
    let lens_top = match top >= 1.0 {
        true => py - (0.5 * top).clamp(6.0, 20.0),
        false => -2.0 * LENS_RADIUS,
    };
    let lens_bottom = if bottom >= 28.0 {
        hf - 6.0
    } else if bottom >= 1.0 {
        py + ph + (0.5 * bottom).clamp(6.0, 20.0)
    } else {
        hf + 2.0 * LENS_RADIUS
    };
    let lens = [px - side, lens_top, px + pw + side, lens_bottom];
    // Screen edges with lens around them get the shadow; edges at the
    // panel's edge do not.
    let shaded = [left >= 1.0, top >= 1.0, right >= 1.0, bottom >= 1.0];
    let base = shell.map(|c| c as f32);

    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let yc = y as f32 + 0.5;
        let lift = 1.05 - 0.1 * yc / hf;
        let cover_y = overlap(y as f32, py, py + ph);
        for x in 0..w {
            let xc = x as f32 + 0.5;
            let grain = grain(x, y) * 2.0;
            let mut col = base.map(|c| c * lift + grain);
            let d = round_rect(xc, yc, lens, LENS_RADIUS);
            if d > 0.0 && d < 2.5 {
                let dim = 1.0 - 0.18 * (1.0 - d / 2.5);
                col = col.map(|c| c * dim);
            }
            let in_lens = (0.5 - d).clamp(0.0, 1.0);
            if in_lens > 0.0 {
                let rim = (1.0 + d / 1.5).clamp(0.0, 1.0);
                let lens_col = mix(LENS, LENS_RIM, rim);
                col = mix(col, lens_col, in_lens);
            }
            let inside = overlap(x as f32, px, px + pw) * cover_y;
            let shadow = match inside > 0.0 {
                true => edge_shadow(xc, yc, picture, shaded),
                false => 0.0,
            };
            // The frame covers 1 - inside of the pixel; the shadow (black)
            // covers `shadow` of the screen part.
            let alpha = (1.0 - inside) + inside * shadow;
            let o = ((y * w + x) * 4) as usize;
            if alpha <= 0.0 {
                continue;
            }
            let k = (1.0 - inside) / alpha;
            for c in 0..3 {
                out[o + c] = (col[c] * k).round().clamp(0.0, 255.0) as u8;
            }
            out[o + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    let light = 0.3 * base[0] + 0.59 * base[1] + 0.11 * base[2] > 160.0;
    let ink = match light {
        true => DARK_INK,
        false => LIGHT_INK,
    };
    let strip = lens_bottom - (py + ph);
    if bottom >= 28.0 && strip >= 20.0 {
        let tall = (0.58 * strip).clamp(10.0, 16.0);
        let centre = [px + pw / 2.0, py + ph + strip / 2.0];
        stamp(&mut out, canvas, LOGO_PNG, centre, tall, LOGO_INK, 0.9);
    }
    let left_room = lens[0];
    if left_room >= 40.0 {
        let at = [left_room / 2.0, (0.3 * hf).round()];
        led(&mut out, canvas, at);
        let tall = (0.16 * left_room).clamp(8.0, 12.0);
        stamp(
            &mut out,
            canvas,
            POWER_PNG,
            [at[0], at[1] + 13.0 + tall / 2.0],
            tall,
            ink,
            0.75,
        );
    }
    let right_room = wf - lens[2];
    if right_room >= 40.0 {
        grille(
            &mut out,
            canvas,
            [lens[2] + right_room / 2.0, 0.7 * hf],
            base,
        );
    }
    Some(out)
}

/// How much of pixel [p, p + 1) lies within [lo, hi).
fn overlap(p: f32, lo: f32, hi: f32) -> f32 {
    ((p + 1.0).min(hi) - p.max(lo)).clamp(0.0, 1.0)
}

/// Signed distance to a rounded rectangle [x0, y0, x1, y1]: negative inside.
fn round_rect(x: f32, y: f32, [x0, y0, x1, y1]: [f32; 4], r: f32) -> f32 {
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
    let (qx, qy) = ((x - cx).abs() - hx, (y - cy).abs() - hy);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

fn edge_shadow(x: f32, y: f32, [px, py, pw, ph]: [f32; 4], shaded: [bool; 4]) -> f32 {
    let edges = [x - px, y - py, px + pw - x, py + ph - y];
    let near = edges
        .iter()
        .zip(shaded)
        .filter(|(_, on)| *on)
        .map(|(d, _)| *d)
        .fold(f32::INFINITY, f32::min);
    match near.floor() {
        d if d < 0.0 => 0.0,
        d => SHADOW.get(d as usize).copied().unwrap_or(0.0),
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t)
}

/// A faint, steady speckle so wide areas of one colour do not band.
fn grain(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 1023) as f32 / 511.5 - 1.0
}

fn blend(out: &mut [u8], o: usize, colour: [f32; 3], t: f32) {
    for c in 0..3 {
        let v = out[o + c] as f32;
        out[o + c] = (v + (colour[c] - v) * t).round().clamp(0.0, 255.0) as u8;
    }
}

/// Draws the coverage mask `png` scaled to `tall` pixels high, centred on
/// `centre`, in `colour`.
fn stamp(
    out: &mut [u8],
    (w, h): (u32, u32),
    png: &[u8],
    centre: [f32; 2],
    tall: f32,
    colour: [f32; 3],
    opacity: f32,
) {
    let Some((mask, mw, mh)) = art::decode_png_bytes(png) else {
        return;
    };
    let k = tall / mh as f32;
    let (dw, dh) = (mw as f32 * k, tall);
    let (x0, y0) = (centre[0] - dw / 2.0, centre[1] - dh / 2.0);
    const SUB: u32 = 4;
    let ys = (y0.floor().max(0.0) as u32)..((y0 + dh).ceil().min(h as f32) as u32);
    for y in ys {
        let xs = (x0.floor().max(0.0) as u32)..((x0 + dw).ceil().min(w as f32) as u32);
        for x in xs {
            let mut sum = 0.0;
            for sy in 0..SUB {
                for sx in 0..SUB {
                    let u = (x as f32 + (sx as f32 + 0.5) / SUB as f32 - x0) / k;
                    let v = (y as f32 + (sy as f32 + 0.5) / SUB as f32 - y0) / k;
                    if u < 0.0 || v < 0.0 || u >= mw as f32 || v >= mh as f32 {
                        continue;
                    }
                    // The mask is decoded to RGBA; its grey is the coverage.
                    sum += mask[((v as u32 * mw + u as u32) * 4) as usize] as f32;
                }
            }
            let cover = sum / (SUB * SUB) as f32 / 255.0 * opacity;
            let o = ((y * w + x) * 4) as usize;
            if cover > 0.0 && out[o + 3] == 255 {
                blend(out, o, colour, cover);
            }
        }
    }
}

/// The power LED: a lit green dot with a soft glow.
fn led(out: &mut [u8], (w, h): (u32, u32), [cx, cy]: [f32; 2]) {
    const R: f32 = 5.5;
    let reach = 16.0;
    let ys = ((cy - reach).max(0.0) as u32)..((cy + reach).min(h as f32) as u32);
    for y in ys {
        let xs = ((cx - reach).max(0.0) as u32)..((cx + reach).min(w as f32) as u32);
        for x in xs {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let r = (dx * dx + dy * dy).sqrt();
            let o = ((y * w + x) * 4) as usize;
            if out[o + 3] != 255 {
                continue;
            }
            let disc = (R + 0.5 - r).clamp(0.0, 1.0);
            let glow = 0.5 * (-((r - R).max(0.0) / 4.0).powi(2)).exp() * (1.0 - disc);
            for c in 0..3 {
                let v = out[o + c] as f32 + LED[c] * glow;
                out[o + c] = v.round().clamp(0.0, 255.0) as u8;
            }
            if disc > 0.0 {
                let shine = (1.0 - ((dx + 1.5).powi(2) + (dy + 1.5).powi(2)).sqrt() / 2.5).max(0.0);
                let core = mix(LED, [255.0, 255.0, 255.0], 0.5 * shine);
                blend(out, o, core, disc);
            }
        }
    }
}

/// Speaker holes: a few rows of small dark dots, alternate rows offset.
fn grille(out: &mut [u8], (w, h): (u32, u32), [cx, cy]: [f32; 2], shell: [f32; 3]) {
    const R: f32 = 2.6;
    const GAP: f32 = 9.0;
    let hole = shell.map(|c| c * 0.38);
    let edge = shell.map(|c| (c * 1.25 + 12.0).min(255.0));
    for row in 0..6 {
        let shift = if row % 2 == 1 { GAP / 2.0 } else { 0.0 };
        for col in 0..3 {
            let dot = [
                cx + (col as f32 - 1.0) * GAP + shift - GAP / 4.0,
                cy + (row as f32 - 2.5) * GAP * 0.87,
            ];
            let ys =
                ((dot[1] - R - 2.0).max(0.0) as u32)..((dot[1] + R + 2.0).min(h as f32) as u32);
            for y in ys {
                let xs =
                    ((dot[0] - R - 2.0).max(0.0) as u32)..((dot[0] + R + 2.0).min(w as f32) as u32);
                for x in xs {
                    let o = ((y * w + x) * 4) as usize;
                    if out[o + 3] != 255 {
                        continue;
                    }
                    let (dx, dy) = (x as f32 + 0.5 - dot[0], y as f32 + 0.5 - dot[1]);
                    // A light lip just below each hole, then the hole.
                    let lip = (R + 0.5 - (dx * dx + (dy - 0.8).powi(2)).sqrt()).clamp(0.0, 1.0);
                    blend(out, o, edge, 0.5 * lip);
                    let inside = (R + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                    blend(out, o, hole, inside);
                }
            }
        }
    }
}
