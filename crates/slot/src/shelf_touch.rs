//! Touch gestures on the shelf, for platforms with a touch screen (the PS
//! Vita), after the Android port: swipe through the carts, tap or push one
//! into the slot, pull up for the core picker, hold for Cart Studio. This is
//! the recogniser only; App::touch applies what it hears.
//!
//! Positions are canvas pixels, times milliseconds.

use std::collections::VecDeque;

use slot_input::Millis;

/// How far a finger may wander and still tap or hold.
const TAP_SLOP: f32 = 10.0;
/// How far down a push goes before it puts the cart in.
const PUSH_DOWN: f32 = 40.0;
/// How far up a pull goes before it opens the core picker.
const PULL_UP: f32 = 40.0;
/// How long a still finger holds before Cart Studio opens.
const HOLD_MS: Millis = 500;
/// When the held cart starts to lift, showing the hold is coming.
const LIFT_FROM_MS: Millis = 180;
/// The stretch of movement a throw's speed is measured over.
const FLING_WINDOW_MS: Millis = 80;
/// A finger that rested this long before lifting throws nothing.
const REST_MS: Millis = 60;
/// A jump this far in one frame is another finger taking over.
const JUMP: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// A finger landed here: the shelf stops under it.
    Grab([f32; 2]),
    /// The finger moved this far sideways since the last frame.
    Drag(f32),
    /// The finger lifted after dragging, moving this fast (pixels a second).
    Fling(f32),
    /// A short touch that stayed put, where it landed.
    Tap([f32; 2]),
    /// The finger pushed down.
    Push,
    /// The finger pulled up.
    Pull,
    /// A still finger, this far into the hold (0 to 1); 0 puts the cart down.
    Lift(f32),
    /// The finger stayed still long enough.
    Hold,
    /// The touch is over without a gesture: let the shelf go.
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Pending,
    Sideways,
    Upright,
    Done,
}

struct Down {
    at: [f32; 2],
    since: Millis,
    last: [f32; 2],
    moved_at: Millis,
    trail: VecDeque<(Millis, f32)>,
    mode: Mode,
    /// The shelf was moving when the finger landed: this touch only stops it.
    caught: bool,
    lifting: bool,
}

#[derive(Default)]
pub struct ShelfTouch {
    down: Option<Down>,
}

impl ShelfTouch {
    pub fn active(&self) -> bool {
        self.down.is_some()
    }

    /// Feeds this frame's touch (None: no finger). `moving` says whether the
    /// shelf was still sliding, which makes a new touch a catch.
    pub fn feed(&mut self, at: Option<[f32; 2]>, now: Millis, moving: bool) -> Vec<Gesture> {
        match (at, self.down.as_mut()) {
            (None, None) => Vec::new(),
            (Some(p), None) => {
                self.down = Some(Down {
                    at: p,
                    since: now,
                    last: p,
                    moved_at: now,
                    trail: VecDeque::from([(now, p[0])]),
                    mode: Mode::Pending,
                    caught: moving,
                    lifting: false,
                });
                vec![Gesture::Grab(p)]
            }
            (Some(p), Some(d)) => d.moved(p, now),
            (None, Some(_)) => {
                let d = self.down.take().expect("a touch");
                d.lifted(now)
            }
        }
    }

    /// Ends the touch without a gesture (the shelf is no longer showing).
    pub fn cancel(&mut self) -> Vec<Gesture> {
        match self.down.take() {
            Some(d) if d.lifting => vec![Gesture::Lift(0.0), Gesture::Cancel],
            Some(_) => vec![Gesture::Cancel],
            None => Vec::new(),
        }
    }
}

impl Down {
    fn moved(&mut self, p: [f32; 2], now: Millis) -> Vec<Gesture> {
        let mut out = Vec::new();
        let step = [p[0] - self.last[0], p[1] - self.last[1]];
        if self.mode != Mode::Done && step[0].hypot(step[1]) > JUMP {
            if self.lifting {
                out.push(Gesture::Lift(0.0));
            }
            self.mode = Mode::Done;
            self.lifting = false;
            out.push(Gesture::Cancel);
            return out;
        }
        if step[0] != 0.0 || step[1] != 0.0 {
            self.moved_at = now;
        }
        let (dx, dy) = (p[0] - self.at[0], p[1] - self.at[1]);
        match self.mode {
            Mode::Pending if dx.abs() > TAP_SLOP || dy.abs() > TAP_SLOP => {
                if self.lifting {
                    self.lifting = false;
                    out.push(Gesture::Lift(0.0));
                }
                if dx.abs() >= dy.abs() {
                    self.mode = Mode::Sideways;
                    out.push(Gesture::Drag(dx));
                } else {
                    self.mode = Mode::Upright;
                    out.extend(self.upright(dy));
                }
            }
            Mode::Pending if !self.caught => {
                let held = now.saturating_sub(self.since);
                if held >= HOLD_MS {
                    self.mode = Mode::Done;
                    self.lifting = false;
                    out.push(Gesture::Hold);
                } else if held >= LIFT_FROM_MS {
                    self.lifting = true;
                    let t = (held - LIFT_FROM_MS) as f32 / (HOLD_MS - LIFT_FROM_MS) as f32;
                    out.push(Gesture::Lift(t));
                }
            }
            Mode::Pending | Mode::Done => {}
            Mode::Sideways => out.push(Gesture::Drag(step[0])),
            Mode::Upright => out.extend(self.upright(dy)),
        }
        self.last = p;
        self.trail.push_back((now, p[0]));
        while self
            .trail
            .front()
            .is_some_and(|(t, _)| now.saturating_sub(*t) > FLING_WINDOW_MS)
        {
            self.trail.pop_front();
        }
        out
    }

    fn upright(&mut self, dy: f32) -> Option<Gesture> {
        let gesture = match dy {
            dy if dy >= PUSH_DOWN => Gesture::Push,
            dy if dy <= -PULL_UP => Gesture::Pull,
            _ => return None,
        };
        self.mode = Mode::Done;
        Some(gesture)
    }

    fn lifted(self, now: Millis) -> Vec<Gesture> {
        let mut out = Vec::new();
        if self.lifting {
            out.push(Gesture::Lift(0.0));
        }
        match self.mode {
            Mode::Pending if !self.caught => out.push(Gesture::Tap(self.at)),
            Mode::Sideways => out.push(Gesture::Fling(self.speed(now))),
            _ => out.push(Gesture::Cancel),
        }
        out
    }

    /// Pixels a second over the last stretch of the drag; nothing if the
    /// finger came to rest before lifting.
    fn speed(&self, now: Millis) -> f32 {
        if now.saturating_sub(self.moved_at) > REST_MS {
            return 0.0;
        }
        match (self.trail.front(), self.trail.back()) {
            (Some(&(t0, x0)), Some(&(t1, x1))) if t1 > t0 => {
                (x1 - x0) / ((t1 - t0) as f32 / 1000.0)
            }
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(steps: &[(Millis, Option<[f32; 2]>)], moving: bool) -> Vec<Gesture> {
        let mut t = ShelfTouch::default();
        steps
            .iter()
            .flat_map(|&(now, at)| t.feed(at, now, moving))
            .collect()
    }

    #[test]
    fn a_short_still_touch_is_a_tap() {
        let g = run(
            &[
                (0, Some([100.0, 200.0])),
                (16, Some([103.0, 201.0])),
                (32, None),
            ],
            false,
        );
        assert_eq!(
            g,
            vec![Gesture::Grab([100.0, 200.0]), Gesture::Tap([100.0, 200.0])]
        );
    }

    #[test]
    fn touching_a_moving_shelf_only_stops_it() {
        let g = run(&[(0, Some([100.0, 200.0])), (16, None)], true);
        assert_eq!(g, vec![Gesture::Grab([100.0, 200.0]), Gesture::Cancel]);
    }

    #[test]
    fn a_sideways_drag_then_a_throw() {
        let mut t = ShelfTouch::default();
        let mut g = t.feed(Some([500.0, 300.0]), 0, false);
        for (i, x) in [490.0, 470.0, 440.0, 400.0].into_iter().enumerate() {
            g.extend(t.feed(Some([x, 300.0]), 16 * (i as Millis + 1), false));
        }
        g.extend(t.feed(None, 80, false));
        assert_eq!(
            g[1],
            Gesture::Drag(-30.0),
            "the slop is made up on the first drag"
        );
        assert_eq!(g[2], Gesture::Drag(-30.0));
        match g.last() {
            Some(Gesture::Fling(v)) => assert!(*v < -1000.0, "{v}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_finger_that_rests_before_lifting_throws_nothing() {
        let mut t = ShelfTouch::default();
        t.feed(Some([500.0, 300.0]), 0, false);
        t.feed(Some([400.0, 300.0]), 16, false);
        t.feed(Some([400.0, 300.0]), 200, false);
        assert_eq!(t.feed(None, 216, false), vec![Gesture::Fling(0.0)]);
    }

    #[test]
    fn down_pushes_and_up_pulls() {
        let push = run(
            &[
                (0, Some([480.0, 300.0])),
                (16, Some([482.0, 345.0])),
                (32, None),
            ],
            false,
        );
        assert_eq!(push[1], Gesture::Push);
        assert_eq!(push.last(), Some(&Gesture::Cancel));
        let pull = run(
            &[(0, Some([480.0, 300.0])), (16, Some([480.0, 255.0]))],
            false,
        );
        assert_eq!(pull[1], Gesture::Pull);
    }

    #[test]
    fn holding_still_lifts_the_cart_then_opens_the_studio() {
        let mut t = ShelfTouch::default();
        t.feed(Some([480.0, 300.0]), 0, false);
        assert!(t.feed(Some([480.0, 300.0]), 100, false).is_empty());
        let lift = t.feed(Some([480.0, 300.0]), 340, false);
        assert!(matches!(lift[..], [Gesture::Lift(x)] if (x - 0.5).abs() < 0.01));
        assert_eq!(
            t.feed(Some([480.0, 300.0]), 500, false),
            vec![Gesture::Hold]
        );
        assert_eq!(t.feed(None, 600, false), vec![Gesture::Cancel]);
    }

    #[test]
    fn a_short_hold_still_taps_and_puts_the_cart_down() {
        let g = run(
            &[
                (0, Some([480.0, 300.0])),
                (300, Some([480.0, 300.0])),
                (316, None),
            ],
            false,
        );
        assert_eq!(&g[2..], &[Gesture::Lift(0.0), Gesture::Tap([480.0, 300.0])]);
    }

    #[test]
    fn a_second_finger_taking_over_cancels() {
        let g = run(
            &[
                (0, Some([100.0, 300.0])),
                (16, Some([800.0, 300.0])),
                (32, None),
            ],
            false,
        );
        assert_eq!(g[1], Gesture::Cancel);
        assert_eq!(g[2], Gesture::Cancel);
    }
}
