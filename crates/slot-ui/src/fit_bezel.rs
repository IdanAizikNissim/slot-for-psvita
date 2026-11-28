//! Bezel art fitted to a panel of any size around the picture (the PS
//! Vita's 960x544), after the Android port's fit_overlay. The art is split
//! into three columns: the window (the hole and the lens around it) is
//! scaled so the hole lands exactly on the picture; the side art either side
//! (LED, lettering) keeps its shape and sits in the middle of the room left;
//! the gaps are filled by mirroring a plain strip of the art's edge, and the
//! rows above and below the art the same way.

use std::path::Path;

use crate::art;
use crate::backdrop::{default_bezel_png, BezelArt};

/// Columns of plain shell mirrored into the gaps beside the art; narrow,
/// so one fits between lettering and the art's edge.
const STRIP: f32 = 6.0;
/// Rows of the art's top and bottom edges mirrored above and below it.
const STRIP_ROWS: f32 = 10.0;

/// The bundled art's picture rectangle and window column, measured from the
/// images: the GB / GBC art has a 9 px black lens and a 2 px highlight
/// around a 480x432 (3x) picture; the 3:2 Fit art has no lens.
fn designed(kind: BezelArt) -> Option<([f32; 4], (f32, f32))> {
    match kind {
        BezelArt::Default => Some(([120.0, 24.0, 480.0, 432.0], (108.0, 612.0))),
        BezelArt::Fit3x2 => Some(([93.0, 0.0, 533.0, 480.0], (93.0, 626.0))),
        BezelArt::Integer4x3 | BezelArt::Fit4x3 => None,
    }
}

fn key(canvas: (u32, u32), picture: [f32; 4]) -> Vec<u8> {
    let mut key = Vec::with_capacity(24);
    key.extend_from_slice(&canvas.0.to_le_bytes());
    key.extend_from_slice(&canvas.1.to_le_bytes());
    for v in picture {
        key.extend_from_slice(&v.to_le_bytes());
    }
    key
}

/// The bundled Game Boy (or Color, `colour`) art fitted around `picture`.
pub fn fitted_default_bezel(
    colour: bool,
    kind: BezelArt,
    canvas: (u32, u32),
    picture: [f32; 4],
) -> Option<Vec<u8>> {
    let png = default_bezel_png(colour, kind);
    let name = format!("{kind:?}");
    art::kept_image(
        &[
            b"fitted bezel v1",
            name.as_bytes(),
            &key(canvas, picture),
            png,
        ],
        &[],
        || {
            let (src, sw, sh) = art::decode_png_bytes(png)?;
            let (hole, window) = match designed(kind) {
                Some(found) => found,
                None => {
                    let hole = find_hole(&src, sw, sh)?;
                    (hole, window_column(&src, sw, hole))
                }
            };
            let rgba = fit_bezel(&src, (sw, sh), hole, window, canvas, picture);
            Some((rgba, canvas.0, canvas.1))
        },
    )
    .map(|(rgba, ..)| rgba)
}

/// A player's bezel file fitted around `picture`: its hole is found from its
/// transparency. A file the panel's size is used as it is; one without a
/// hole in the middle is stretched over the panel.
pub fn fitted_file_bezel(path: &Path, canvas: (u32, u32), picture: [f32; 4]) -> Option<Vec<u8>> {
    let name = path.to_string_lossy();
    art::kept_image(
        &[
            b"fitted bezel file v1",
            name.as_bytes(),
            &key(canvas, picture),
        ],
        &[path],
        || {
            let (src, sw, sh) = art::decode(path)?;
            if (sw, sh) == canvas {
                return Some((src, sw, sh));
            }
            let rgba = match find_hole(&src, sw, sh) {
                Some(hole) => fit_bezel(
                    &src,
                    (sw, sh),
                    hole,
                    window_column(&src, sw, hole),
                    canvas,
                    picture,
                ),
                None => art::cover_rgba(&src, sw, sh, canvas.0, canvas.1)?,
            };
            Some((rgba, canvas.0, canvas.1))
        },
    )
    .map(|(rgba, ..)| rgba)
}

/// The see-through rectangle in the middle of a bezel image, found by
/// walking out from the centre along the middle row and column. Faint
/// pixels (a shadow drawn over the picture's edge) count as the hole.
pub fn find_hole(rgba: &[u8], w: u32, h: u32) -> Option<[f32; 4]> {
    if w == 0 || h == 0 || rgba.len() < (w * h * 4) as usize {
        return None;
    }
    let clear = |x: u32, y: u32| rgba[((y * w + x) * 4 + 3) as usize] < 250;
    let (cx, cy) = (w / 2, h / 2);
    if !clear(cx, cy) {
        return None;
    }
    let (mut l, mut r, mut t, mut b) = (cx, cx, cy, cy);
    while l > 0 && clear(l - 1, cy) {
        l -= 1;
    }
    while r + 1 < w && clear(r + 1, cy) {
        r += 1;
    }
    while t > 0 && clear(cx, t - 1) {
        t -= 1;
    }
    while b + 1 < h && clear(cx, b + 1) {
        b += 1;
    }
    Some([l as f32, t as f32, (r + 1 - l) as f32, (b + 1 - t) as f32])
}

/// The window column of a bezel: the hole widened by the dark lens around
/// it (and a 2 px rim), so the lens stays attached to the picture.
fn window_column(rgba: &[u8], w: u32, hole: [f32; 4]) -> (f32, f32) {
    let y = (hole[1] + hole[3] / 2.0) as u32;
    let lens = |x: u32| {
        let i = ((y * w + x) * 4) as usize;
        let luma = (rgba[i] as u32 * 3 + rgba[i + 1] as u32 * 6 + rgba[i + 2] as u32) / 10;
        rgba[i + 3] < 250 || luma < 20
    };
    let most = (w / 12).max(4);
    let mut l = hole[0] as u32;
    let stop = l.saturating_sub(most);
    while l > stop && lens(l - 1) {
        l -= 1;
    }
    let mut r = (hole[0] + hole[2]) as u32;
    let stop = (r + most).min(w);
    while r < stop && lens(r) {
        r += 1;
    }
    (l.saturating_sub(2) as f32, (r + 2).min(w) as f32)
}

/// Fits bezel art `src` whose picture goes at `hole` (window column
/// `window`) to a `canvas`-sized image with the hole on `picture`.
pub fn fit_bezel(
    src: &[u8],
    (sw, sh): (u32, u32),
    hole: [f32; 4],
    (wl, wr): (f32, f32),
    (w, h): (u32, u32),
    picture: [f32; 4],
) -> Vec<u8> {
    let [dx, dy, dw, dh] = hole;
    let [px, py, pw, ph] = picture;
    let (kx, ky) = (pw / dw.max(1.0), ph / dh.max(1.0));
    let (sw_f, sh_f) = (sw as f32, sh as f32);
    let win_l = px + (wl - dx) * kx;
    let win_r = px + (wr - dx) * kx;
    let ks = ky;
    let left_w = wl * ks;
    let a0 = match left_w <= win_l {
        true => (win_l - left_w) / 2.0,
        false => win_l - left_w,
    };
    let a1 = a0 + left_w;
    let right_w = (sw_f - wr) * ks;
    let room = w as f32 - win_r;
    let b0 = match right_w <= room {
        true => win_r + (room - right_w) / 2.0,
        false => win_r,
    };
    let b1 = b0 + right_w;
    let (strip_l, strip_r) = (STRIP.min(wl), STRIP.min(sw_f - wr));
    let plain_l = plainest(src, (sw, sh), 0.0, wl, strip_l);
    let plain_r = plainest(src, (sw, sh), wr, sw_f, strip_r);
    // Each column samples only its own part of the art, so the hole's
    // transparency does not bleed into the side art.
    let within = |u: f32, lo: f32, hi: f32| u.clamp(lo + 0.5, (hi - 0.5).max(lo + 0.5));
    let us: Vec<f32> = (0..w)
        .map(|x| {
            let xc = x as f32 + 0.5;
            if xc >= win_l && xc < win_r {
                wl + (xc - win_l) / kx
            } else if xc < win_l {
                let u = if xc < a0 {
                    plain_l + reflect((a0 - xc) / ks, strip_l)
                } else if xc < a1 {
                    (xc - a0) / ks
                } else {
                    plain_l + reflect((xc - a1) / ks, strip_l)
                };
                within(u, 0.0, wl)
            } else {
                let u = if xc < b0 {
                    plain_r + reflect((b0 - xc) / ks, strip_r)
                } else if xc < b1 {
                    wr + (xc - b0) / ks
                } else {
                    plain_r + reflect((xc - b1) / ks, strip_r)
                };
                within(u, wr, sw_f)
            }
        })
        .collect();
    let strip_v = STRIP_ROWS.min(sh_f);
    let vs: Vec<f32> = (0..h)
        .map(|y| {
            let v = dy + (y as f32 + 0.5 - py) / ky;
            if v < 0.0 {
                reflect(-v, strip_v)
            } else if v > sh_f {
                sh_f - reflect(v - sh_f, strip_v)
            } else {
                v
            }
        })
        .collect();
    sample(src, (sw, sh), &us, &vs)
}

/// Where the plainest `len` columns of the art between `lo` and `hi` start:
/// the ones closest to the part's usual colour, so the strip mirrored into
/// gaps carries no lettering or LED glow.
fn plainest(src: &[u8], (sw, sh): (u32, u32), lo: f32, hi: f32, len: f32) -> f32 {
    let (lo, hi, len) = (lo as usize, (hi as usize).min(sw as usize), len as usize);
    if len == 0 || hi < lo + len {
        return lo as f32;
    }
    let luma = |x: usize, y: usize| {
        let o = (y * sw as usize + x) * 4;
        match src[o + 3] < 250 {
            true => 1000,
            false => (src[o] as i32 * 3 + src[o + 1] as i32 * 6 + src[o + 2] as i32) / 10,
        }
    };
    let mut seen: Vec<i32> = (0..sh as usize)
        .step_by(4)
        .flat_map(|y| (lo..hi).step_by(2).map(move |x| (x, y)))
        .map(|(x, y)| luma(x, y))
        .collect();
    seen.sort_unstable();
    let usual = seen[seen.len() / 2];
    let column: Vec<i64> = (lo..hi)
        .map(|x| {
            (0..sh as usize)
                .map(|y| (luma(x, y) - usual).abs() as i64)
                .sum()
        })
        .collect();
    (0..=column.len() - len)
        .min_by_key(|&at| column[at..at + len].iter().sum::<i64>())
        .map_or(lo as f32, |at| (lo + at) as f32)
}

/// Mirrors distance `d` back and forth within `len`: 0..len..0..len.
fn reflect(d: f32, len: f32) -> f32 {
    if len < 1.0 {
        return 0.5;
    }
    let p = d.rem_euclid(2.0 * len);
    match p < len {
        true => p,
        false => 2.0 * len - p,
    }
}

/// The two source pixels either side of continuous coordinate `u` and the
/// weight of the second.
fn taps(u: f32, n: u32) -> (usize, usize, f32) {
    let t = (u - 0.5).clamp(0.0, n.saturating_sub(1) as f32);
    let i = t.floor() as usize;
    let j = (i + 1).min(n.saturating_sub(1) as usize);
    (i, j, t - i as f32)
}

/// Bilinear sampling of `src` at the separable coordinates `us` x `vs`,
/// weighted by alpha so transparent pixels do not darken the edges.
fn sample(src: &[u8], (sw, sh): (u32, u32), us: &[f32], vs: &[f32]) -> Vec<u8> {
    let (w, stride) = (us.len(), sw as usize * 4);
    let cols: Vec<(usize, usize, f32)> = us.iter().map(|&u| taps(u, sw)).collect();
    let mut out = vec![0u8; w * vs.len() * 4];
    for (y, &v) in vs.iter().enumerate() {
        let (y0, y1, fy) = taps(v, sh);
        let rows = [(&src[y0 * stride..], 1.0 - fy), (&src[y1 * stride..], fy)];
        for (x, &(x0, x1, fx)) in cols.iter().enumerate() {
            let mut acc = [0f32; 4];
            for (row, wy) in rows {
                for (col, wx) in [(x0, 1.0 - fx), (x1, fx)] {
                    let weight = wx * wy;
                    if weight <= 0.0 {
                        continue;
                    }
                    let p = &row[col * 4..col * 4 + 4];
                    let a = p[3] as f32 * weight;
                    acc[0] += p[0] as f32 * a;
                    acc[1] += p[1] as f32 * a;
                    acc[2] += p[2] as f32 * a;
                    acc[3] += a;
                }
            }
            if acc[3] <= 0.0 {
                continue;
            }
            let o = (y * w + x) * 4;
            for c in 0..3 {
                out[o + c] = (acc[c] / acc[3]).round().min(255.0) as u8;
            }
            out[o + 3] = acc[3].round().min(255.0) as u8;
        }
    }
    out
}
