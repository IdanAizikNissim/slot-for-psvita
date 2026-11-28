//! SceCtrl/SceTouch → slot's raw buttons.
//!
//! Default layout keeps the Game Boy's positions: Circle is A (right),
//! Cross is B (left). The Vita has no L2/R2 and no Menu button, so the
//! touch surfaces stand in for them (RetroArch's Vita layout for L2/R2):
//!
//! - a finger on the rear touchpad's left half is L2 (hold to rewind), on its
//!   right half R2 (hold to fast-forward);
//! - a finger on the front screen is slot's Menu button, both as a tap and as
//!   the held modifier for chords; on the shelf (with Touch Shelf on) it is a
//!   gesture instead, handed to App::touch, and a tap on the slot is Menu.
//!
//! The left stick steers like the d-pad when the app asks for it, as on the
//! H700 sticks.

use slot_input::{Btn, InputSource, Millis, RawEvent};

use crate::ffi::{self, SvsPad};

const SELECT: u32 = 0x0000_0001;
const START: u32 = 0x0000_0008;
const UP: u32 = 0x0000_0010;
const RIGHT: u32 = 0x0000_0020;
const DOWN: u32 = 0x0000_0040;
const LEFT: u32 = 0x0000_0080;
const LTRIGGER: u32 = 0x0000_0100;
const RTRIGGER: u32 = 0x0000_0200;
const L1: u32 = 0x0000_0400;
const R1: u32 = 0x0000_0800;
const TRIANGLE: u32 = 0x0000_1000;
const CIRCLE: u32 = 0x0000_2000;
const CROSS: u32 = 0x0000_4000;
const SQUARE: u32 = 0x0000_8000;
const VOLUP: u32 = 0x0010_0000;
const VOLDOWN: u32 = 0x0020_0000;

const MAP: &[(u32, Btn)] = &[
    (UP, Btn::Up),
    (DOWN, Btn::Down),
    (LEFT, Btn::Left),
    (RIGHT, Btn::Right),
    (CIRCLE, Btn::A),
    (CROSS, Btn::B),
    (TRIANGLE, Btn::X),
    (SQUARE, Btn::Y),
    (LTRIGGER | L1, Btn::L1),
    (RTRIGGER | R1, Btn::R1),
    (START, Btn::Start),
    (SELECT, Btn::Select),
    (VOLUP, Btn::VolUp),
    (VOLDOWN, Btn::VolDown),
];

/// Order in which buttons are reported; the index is the bit in `held`.
const ORDER: [Btn; 17] = [
    Btn::Up,
    Btn::Down,
    Btn::Left,
    Btn::Right,
    Btn::A,
    Btn::B,
    Btn::X,
    Btn::Y,
    Btn::L1,
    Btn::R1,
    Btn::L2,
    Btn::R2,
    Btn::Start,
    Btn::Select,
    Btn::Menu,
    Btn::VolUp,
    Btn::VolDown,
];

/// Stick travel from centre (0..=127) that counts as a d-pad press.
const STICK_ON: u8 = 64;
/// Travel below which a stick press lets go (hysteresis).
const STICK_OFF: u8 = 40;

/// The front panel's resolution, twice the screen's.
const FRONT_SCALE: f32 = 2.0;

#[derive(Clone, Copy, PartialEq)]
enum Touch {
    Menu,
    Shelf,
}

pub struct VitaInput {
    held: u32,
    steer: bool,
    stick: [bool; 4],
    /// New touches are shelf gestures (route_touch).
    shelf: bool,
    /// What the finger on the front screen is, decided when it lands.
    touch: Option<Touch>,
    /// Where it is, in canvas pixels, while it is a shelf gesture.
    shelf_at: Option<[f32; 2]>,
}

impl VitaInput {
    pub fn new() -> Self {
        VitaInput {
            held: 0,
            steer: false,
            stick: [false; 4],
            shelf: false,
            touch: None,
            shelf_at: None,
        }
    }

    /// Whether a finger landing from now on is a shelf gesture or the Menu
    /// button. A touch keeps what it was when it landed until it lifts.
    pub fn route_touch(&mut self, shelf: bool) {
        self.shelf = shelf;
    }

    /// The shelf gesture's finger, in canvas pixels, for App::touch.
    pub fn shelf_touch(&self) -> Option<[f32; 2]> {
        self.shelf_at
    }

    pub fn steer_with_stick(&mut self, on: bool) {
        self.steer = on;
    }

    /// Buttons held right now, for boot chords (kid-mode unlock).
    pub fn held_now(&mut self) -> Vec<Btn> {
        let pad = read();
        let mask = self.mask(&pad);
        ORDER
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, b)| *b)
            .collect()
    }

    fn mask(&mut self, pad: &SvsPad) -> u32 {
        let mut down = Vec::with_capacity(8);
        for (bits, btn) in MAP {
            if pad.buttons & bits != 0 {
                down.push(*btn);
            }
        }
        self.shelf_at = None;
        match pad.front_touches > 0 {
            false => self.touch = None,
            true => match *self.touch.get_or_insert(match self.shelf {
                true => Touch::Shelf,
                false => Touch::Menu,
            }) {
                Touch::Menu => down.push(Btn::Menu),
                Touch::Shelf => {
                    self.shelf_at = Some([
                        pad.front_x as f32 / FRONT_SCALE,
                        pad.front_y as f32 / FRONT_SCALE,
                    ])
                }
            },
        }
        if pad.rear_left > 0 {
            down.push(Btn::L2);
        }
        if pad.rear_right > 0 {
            down.push(Btn::R2);
        }
        if self.steer {
            let (x, y) = (pad.lx as i16 - 128, pad.ly as i16 - 128);
            let axes = [
                (-y, Btn::Up),
                (y, Btn::Down),
                (-x, Btn::Left),
                (x, Btn::Right),
            ];
            for (i, (travel, btn)) in axes.into_iter().enumerate() {
                let limit = if self.stick[i] { STICK_OFF } else { STICK_ON } as i16;
                self.stick[i] = travel > limit;
                if self.stick[i] {
                    down.push(btn);
                }
            }
        } else {
            self.stick = [false; 4];
        }
        ORDER
            .iter()
            .enumerate()
            .filter(|(_, b)| down.contains(b))
            .fold(0, |m, (i, _)| m | (1 << i))
    }
}

fn read() -> SvsPad {
    let mut pad = SvsPad::default();
    unsafe { ffi::svs_input_read(&mut pad) };
    pad
}

impl InputSource for VitaInput {
    fn poll(&mut self, _now: Millis) -> Vec<RawEvent> {
        let pad = read();
        let now = self.mask(&pad);
        let changed = now ^ self.held;
        self.held = now;
        ORDER
            .iter()
            .enumerate()
            .filter(|(i, _)| changed & (1 << i) != 0)
            .map(|(i, b)| match now & (1 << i) != 0 {
                true => RawEvent::Down(*b),
                false => RawEvent::Up(*b),
            })
            .collect()
    }
}
