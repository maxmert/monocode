//! The monos' mascots as data: their 8×8 drawings and how each pixel is
//! coloured. The 2D avatar and the 3D mascots both draw from here.
use gpui::{Hsla, rgb};
use serde::Deserialize;
use std::sync::LazyLock;

/// One mascot: its 8×8 drawing at rest and in the talk frame (`#` filled),
/// and where its eyes are in each.
#[derive(Deserialize)]
pub(crate) struct Sprite {
    pub name: String,
    pub rest: Vec<String>,
    pub talk: Vec<String>,
    pub eyes: [Vec<[u32; 2]>; 2],
}
static SPRITES: LazyLock<Vec<Sprite>> =
    LazyLock::new(|| serde_json::from_str(include_str!("sprites.json")).unwrap());

/// The mascot `name`, or the ghost for an unknown name.
pub(crate) fn sprite(name: &str) -> &'static Sprite {
    SPRITES
        .iter()
        .find(|m| m.name == name)
        .unwrap_or(&SPRITES[1])
}

/// All mascots, in the picker's order.
pub(crate) fn sprites() -> &'static [Sprite] {
    &SPRITES
}

/// `c` lighter (positive `t`, toward white) or darker (negative).
pub(crate) fn tone(mut c: Hsla, t: f32) -> Hsla {
    c.l = if t >= 0. {
        c.l + (1. - c.l) * t
    } else {
        c.l * (1. + t)
    };
    c
}

/// How one pixel of a mascot is coloured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Paint {
    /// The body colour, toned by this much (see [`tone`]).
    Body(f32),
    /// A fixed colour (an ear, a flame, a belly), toned by this much.
    Fixed(u32, f32),
}

impl Paint {
    pub(crate) fn color(self, base: Hsla) -> Hsla {
        match self {
            Paint::Body(t) => tone(base, t),
            Paint::Fixed(color, t) => tone(rgb(color).into(), t),
        }
    }
}

/// The paint of pixel (x, y) of mascot `name`.
pub(crate) fn paint(name: &str, x: usize, y: usize) -> Paint {
    match name {
        "ghost" if y >= 6 => Paint::Body(-0.08),
        "robot" => match y {
            0 => Paint::Fixed(0xf0d9b1, 0.),
            2 | 3 => Paint::Body(0.26),
            4 => Paint::Body(-0.24),
            _ => Paint::Body(0.),
        },
        "cat" if (x == 2 || x == 5) && y == 1 => Paint::Fixed(0xd78f8b, 0.),
        "cat" if y <= 1 => Paint::Body(-0.03),
        "cat" if y == 5 || y == 6 => Paint::Body(0.07),
        "crab" if y <= 1 => Paint::Body(0.05),
        "mushroom" if y >= 5 => Paint::Fixed(0xf1e3be, 0.),
        "rocket" if y >= 6 => Paint::Fixed(0xf9c081, 0.),
        "rocket" if y == 5 => Paint::Body(-0.25),
        "dino" if y == 2 && x >= 5 => Paint::Fixed(0xece0ae, 0.),
        "frog" if y == 4 => Paint::Fixed(0xf5e7ad, -0.03),
        _ => Paint::Body(0.),
    }
}

/// The colour of mascot `name`'s pupils.
pub(crate) fn pupil(name: &str) -> u32 {
    if name == "rocket" { 0x243e51 } else { 0x263331 }
}

/// The mushroom's three cap spots: x, y, width and height in sprite pixels,
/// at rest (the talk frame moves them one pixel down).
pub(crate) const MUSHROOM_SPOTS: [(f32, f32, f32, f32); 3] = [
    (3., 0.42, 0.6, 0.35),
    (1.65, 1.4, 0.5, 0.38),
    (5.5, 1.7, 0.35, 0.4),
];
