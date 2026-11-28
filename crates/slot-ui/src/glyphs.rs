//! Which button glyphs on-screen hints show: upstream's letters, or the
//! PlayStation symbols for platforms whose buttons carry them (the PS Vita,
//! where circle is A, cross is B, triangle is X and square is Y, and the
//! menu is a tap on the screen).

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ButtonGlyphs {
    Letters,
    PlayStation,
}

static GLYPHS: AtomicU8 = AtomicU8::new(0);

/// Sets the glyphs for every legend and hint made from now on; call it
/// before the first faces are built.
pub fn use_button_glyphs(glyphs: ButtonGlyphs) {
    GLYPHS.store(glyphs as u8, Ordering::Relaxed);
}

pub fn button_glyphs() -> ButtonGlyphs {
    match GLYPHS.load(Ordering::Relaxed) {
        1 => ButtonGlyphs::PlayStation,
        _ => ButtonGlyphs::Letters,
    }
}

#[derive(Copy, Clone)]
enum Symbol {
    Circle,
    Cross,
    Triangle,
    Square,
    Tap,
}

/// The symbol a hint key shows instead of its letters, if any.
fn symbol(key: &str) -> Option<Symbol> {
    if button_glyphs() != ButtonGlyphs::PlayStation {
        return None;
    }
    match key {
        "A" => Some(Symbol::Circle),
        "B" => Some(Symbol::Cross),
        "X" => Some(Symbol::Triangle),
        "Y" => Some(Symbol::Square),
        "MENU" => Some(Symbol::Tap),
        _ => None,
    }
}

/// Whether `key` is drawn as a symbol (its cap is then square).
pub(crate) fn is_symbol(key: &str) -> bool {
    symbol(key).is_some()
}

/// Draws `key`'s symbol centred on a `w` x `h` RGBA cap; false when the key
/// has no symbol and should be lettered instead. `ink` colours the tap.
pub(crate) fn draw_symbol(cap: &mut [u8], w: u32, h: u32, key: &str, ink: [u8; 3]) -> bool {
    let Some(symbol) = symbol(key) else {
        return false;
    };
    let colour = match symbol {
        Symbol::Circle => [214, 58, 52],
        Symbol::Cross => [62, 112, 206],
        Symbol::Triangle => [32, 150, 120],
        Symbol::Square => [200, 82, 170],
        Symbol::Tap => ink,
    };
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let s = h as f32 / 20.0;
    let inside = |x: f32, y: f32| -> bool {
        let (dx, dy) = (x - cx, y - cy);
        let d = match symbol {
            Symbol::Circle => ((dx * dx + dy * dy).sqrt() - 5.6 * s).abs() - 1.15 * s,
            Symbol::Cross => {
                let a = 5.0 * s;
                segment(dx, dy, [-a, -a], [a, a]).min(segment(dx, dy, [-a, a], [a, -a])) - 1.25 * s
            }
            Symbol::Triangle => {
                let r = 6.6 * s;
                let p = [[0.0, -r], [r * 0.866, r * 0.5], [-r * 0.866, r * 0.5]];
                let dy = dy - 0.6 * s;
                (0..3)
                    .map(|i| segment(dx, dy, p[i], p[(i + 1) % 3]))
                    .fold(f32::INFINITY, f32::min)
                    - 1.05 * s
            }
            Symbol::Square => (dx.abs().max(dy.abs()) - 4.8 * s).abs() - 1.05 * s,
            Symbol::Tap => {
                let r = (dx * dx + dy * dy).sqrt();
                (r - 2.2 * s).min((r - 6.4 * s).abs() - 0.8 * s)
            }
        };
        d <= 0.0
    };
    const SUB: u32 = 4;
    for y in 0..h {
        for x in 0..w {
            let mut hits = 0;
            for sy in 0..SUB {
                for sx in 0..SUB {
                    let px = x as f32 + (sx as f32 + 0.5) / SUB as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SUB as f32;
                    hits += inside(px, py) as u32;
                }
            }
            if hits == 0 {
                continue;
            }
            let t = hits as f32 / (SUB * SUB) as f32;
            let o = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                let v = cap[o + c] as f32;
                cap[o + c] = (v + (colour[c] as f32 - v) * t).round() as u8;
            }
        }
    }
    true
}

/// Distance from (x, y) to the segment a-b.
fn segment(x: f32, y: f32, a: [f32; 2], b: [f32; 2]) -> f32 {
    let (bx, by) = (b[0] - a[0], b[1] - a[1]);
    let (px, py) = (x - a[0], y - a[1]);
    let t = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    let (ex, ey) = (px - bx * t, py - by * t);
    (ex * ex + ey * ey).sqrt()
}
