//! The shelf under a finger (grab, drag_by, let_go, cart_under), used by
//! touch screens such as the PS Vita's.

use slot_store::{Cart, Platform};
use slot_ui::{Canvas, Draw, Shelf};

const VITA: Canvas = Canvas { w: 960.0, h: 544.0 };
const DT: f32 = 1.0 / 60.0;

fn shelf(n: usize) -> Shelf {
    Shelf::new(
        (0..n)
            .map(|i| Cart {
                platform: Platform::Gba,
                stem: format!("Cart {i}"),
                rom: format!("Games/GBA/Cart {i}.gba").into(),
                label: None,
                code: String::new(),
                shell: None,
                title: format!("CART {i}"),
                tags: Vec::new(),
            })
            .collect(),
    )
}

/// The rectangles the shelf draws, middle cart last-but-not-least: without
/// faces each cart is one plain rectangle, drawn slot -3 to 3.
fn drawn(s: &Shelf, canvas: Canvas) -> Vec<[f32; 4]> {
    let mut out = Vec::new();
    s.draw_row(canvas, None, 0.0, 0.0, 1.0, &mut out);
    out.iter()
        .filter_map(|d| match *d {
            Draw::Rect { x, y, w, h, .. } => Some([x, y, w, h]),
            _ => None,
        })
        .collect()
}

fn middle(r: [f32; 4]) -> (f32, f32) {
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

fn settle(s: &mut Shelf) {
    for _ in 0..240 {
        s.update(DT);
    }
}

#[test]
fn the_cart_under_a_point_is_the_one_drawn_there() {
    for canvas in [VITA, Canvas { w: 720.0, h: 480.0 }] {
        let s = shelf(5);
        let rects = drawn(&s, canvas);
        let centre = rects
            .iter()
            .copied()
            .find(|r| (r[0] + r[2] / 2.0 - canvas.w / 2.0).abs() < 1.0)
            .expect("a middle cart");
        let (cx, cy) = middle(centre);
        assert_eq!(s.cart_under(canvas, cx, cy), Some(0));
        let right = rects
            .iter()
            .copied()
            .filter(|r| r[0] > centre[0] + centre[2])
            .min_by(|a, b| a[0].total_cmp(&b[0]));
        if let Some(r) = right {
            assert_eq!(
                s.cart_under(canvas, r[0] + r[2] - 4.0, middle(r).1),
                Some(1)
            );
        }
        assert_eq!(s.cart_under(canvas, cx, 2.0), None, "above the carts");
    }
}

fn pitch(s: &Shelf) -> f32 {
    let rects = drawn(s, VITA);
    let mut xs: Vec<f32> = rects.iter().map(|r| middle(*r).0).collect();
    xs.sort_by(f32::total_cmp);
    let at = xs
        .iter()
        .position(|x| (x - VITA.w / 2.0).abs() < 1.0)
        .unwrap();
    xs[at + 1] - xs[at]
}

#[test]
fn dragging_two_carts_left_selects_two_to_the_right() {
    let mut s = shelf(6);
    let p = pitch(&s);
    s.grab();
    for _ in 0..20 {
        s.drag_by(-2.0 * p / 20.0);
    }
    assert_eq!(s.index, 2);
    s.let_go(0.0);
    settle(&mut s);
    assert!(!s.moving());
    assert!((s.scroll - s.scroll_target()).abs() < 0.01);
}

#[test]
fn a_throw_carries_the_shelf_on() {
    let mut s = shelf(12);
    let p = pitch(&s);
    s.grab();
    s.drag_by(-0.2 * p);
    s.let_go(-4.0 * p / 0.18);
    assert!(s.index >= 3, "a fast throw stopped at {}", s.index);
    assert!(s.moving());
    settle(&mut s);
    assert!(!s.moving());
}

#[test]
fn a_held_shelf_does_not_spring_back_until_let_go() {
    let mut s = shelf(4);
    let p = pitch(&s);
    s.grab();
    s.drag_by(-0.3 * p);
    let held = s.scroll;
    for _ in 0..30 {
        s.update(DT);
    }
    assert_eq!(s.scroll, held);
    assert_eq!(s.index, 0);
    s.let_go(0.0);
    settle(&mut s);
    assert_eq!(s.index, 0);
    assert!((s.scroll - s.scroll_target()).abs() < 0.01);
}

#[test]
fn a_shelf_of_one_gives_a_little_and_springs_back() {
    let mut s = shelf(1);
    let p = pitch_or(&s, 300.0);
    s.grab();
    s.drag_by(-3.0 * p);
    assert_eq!(s.index, 0);
    assert!((s.scroll - s.scroll_target()).abs() <= 0.31);
    s.let_go(-5000.0);
    settle(&mut s);
    assert_eq!(s.index, 0);
    assert!((s.scroll - s.scroll_target()).abs() < 0.01);
}

fn pitch_or(s: &Shelf, fallback: f32) -> f32 {
    let rects = drawn(s, VITA);
    match rects.len() > 1 {
        true => pitch(s),
        false => fallback,
    }
}
