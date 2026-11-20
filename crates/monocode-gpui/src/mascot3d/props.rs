//! The props every act can use. A prop's sizes in its doc are in its own
//! cells; `build` gives the stage pixels per cell (the mascot is 32 wide and
//! 32 high). Each prop's first ink takes an item's tint.
use super::kit::{Axis, Ink, Kit, Prop};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

type Lazy = LazyLock<Prop>;

const WHITE: u32 = 0xf5f6fa;
const PAPER: u32 = 0xf4f1e8;
const INK: u32 = 0x9a9aa6;
const STEEL: u32 = 0x9aa3ad;
const DARK: u32 = 0x343a44;
const YELLOW: u32 = 0xffcf40;
const WOOD: u32 = 0x9a6a44;

/// A thought cloud, 22 wide; its origin is the middle of its bottom.
pub(crate) static CLOUD: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(WHITE)]);
    for (c, r) in [
        ([-6., -5., 0.], 4.5),
        ([0., -7., 0.], 5.5),
        ([6., -5., 0.], 4.5),
        ([-3., -2.5, 0.], 3.5),
        ([3., -2.5, 0.], 3.5),
    ] {
        k.blob(c, [r, r, 3.], 0);
    }
    k.build(1., [0., 0., 0.])
});

/// A small round puff, 5 across: a thought dot, smoke, dust, steam.
pub(crate) static PUFF: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(WHITE)]);
    k.ball([0., 0., 0.], 2.2, 0);
    k.build(1., [0., 0., 0.])
});

/// One 2-pixel cube: confetti, a spark, a crumb.
pub(crate) static BIT: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(YELLOW)]);
    k.dot([0, 0, 0], 0);
    k.build(2., [0., 0., 0.])
});

/// One 2-pixel cube that gives light: a star in the sky, an ember.
pub(crate) static GLOW_BIT: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xfff2a8)]);
    k.dot([0, 0, 0], 0);
    k.build(2., [0., 0., 0.])
});

/// A four-point sparkle, 5 across, that gives light.
pub(crate) static SPARK: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xfff6c2)]);
    k.drawing(
        &["..#..", "..#..", "#####", "..#..", "..#.."],
        [-2, -2, 0],
        1,
        |_| Some(0),
    );
    k.build(1.2, [0., 0., 0.])
});

/// An open book, 18 wide and 12 high, its pages to the viewer; the origin
/// is the middle of its bottom edge. Tint: the cover.
pub(crate) static BOOK: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc8524a), Ink::Fixed(PAPER), Ink::Fixed(INK)]);
    k.block([-9, -11, -1], [8, 0, -1], 0);
    k.block([-8, -10, 0], [-1, -1, 0], 1);
    k.block([0, -10, 0], [7, -1, 0], 1);
    for y in [-8, -6, -4] {
        k.block([-7, y, 0], [-2, y, 0], 2);
        k.block([1, y, 0], [6, y, 0], 2);
    }
    k.build(1., [-0.5, 0., 0.])
});

/// One page, 8 wide and 10 high, for turning: its origin is the middle of
/// its left (spine) edge, so a yaw of π turns it over to the left.
pub(crate) static PAGE: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(PAPER), Ink::Fixed(INK)]);
    k.block([0, -5, 0], [7, 4, 0], 0);
    for y in [-3, -1, 1] {
        k.block([1, y, 0], [6, y, 0], 1);
    }
    k.build(1., [-0.5, 0., 0.])
});

/// A shut book lying flat, 12 wide, 3 thick and 9 deep; its origin is the
/// middle of its bottom. Tint: the cover.
pub(crate) static TOME: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x4a78c8), Ink::Fixed(PAPER)]);
    k.block([-6, -3, -4], [5, -1, 4], 0);
    k.paint(1, |[x, y, z]| y == -2 && x > -6 && z.abs() < 4);
    k.build(1., [-0.5, 0., 0.])
});

/// A laptop's base, 19 wide and 13 deep with dark keys on top; its origin
/// is the middle of its bottom.
pub(crate) static LAPTOP: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xb4bcc6), Ink::Fixed(0x3b4048)]);
    k.block([-9, -1, -6], [9, 0, 6], 0);
    k.paint(1, |[x, y, z]| {
        y == -1 && x.abs() <= 7 && (-4..=1).contains(&z)
    });
    k.build(1., [0., 0., 0.])
});

/// A line of text that gives light, 1 high: 3, 5 or 7 long. Tint: its
/// colour. The origin is its left end.
pub(crate) static LINE_3: Lazy = LazyLock::new(|| line(3));
pub(crate) static LINE_5: Lazy = LazyLock::new(|| line(5));
pub(crate) static LINE_7: Lazy = LazyLock::new(|| line(7));

fn line(len: i32) -> Prop {
    let mut k = Kit::new(&[Ink::Glow(0x7ee787)]);
    k.block([0, 0, 0], [len - 1, 0, 0], 0);
    k.build(1., [-0.5, 0., -0.5])
}

/// A magnifying glass, the lens 11 across; its origin is the lens' middle,
/// the handle down to the right.
pub(crate) static MAGNIFIER: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x4d5563), Ink::Fixed(0xcdeeff), Ink::Fixed(WOOD)]);
    k.ring([0., 0., 0.], Axis::Z, 5.5, 4., 0.6, 0);
    k.disc([0., 0., 0.], Axis::Z, 4., 0.2, 1);
    k.rod([4.2, 4.2, 0.], [8.5, 8.5, 0.], 1.3, 2);
    k.build(1.3, [0., 0., 0.])
});

/// A pencil along x, 19 long; its origin is the point.
pub(crate) static PENCIL: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(YELLOW),
        Ink::Fixed(0xf2d4a2),
        Ink::Fixed(0x2f3136),
        Ink::Fixed(0xf49ac1),
        Ink::Fixed(0xc3c9d1),
    ]);
    k.rod([-14., 0., 0.], [-4., 0., 0.], 1.6, 0);
    for x in -4..=-1 {
        let r = 1.6 * (-x as f64) / 4.;
        k.disc([x as f64, 0., 0.], Axis::X, r.max(0.5), 0.5, 1);
    }
    k.dot([0, 0, 0], 2);
    k.disc([-15., 0., 0.], Axis::X, 1.6, 0.5, 4);
    k.rod([-18., 0., 0.], [-16., 0., 0.], 1.6, 3);
    k.build(1.1, [0., 0., 0.])
});

/// A sheet of paper, 13 wide and 17 high, upright and facing the viewer;
/// its origin is its middle. Lines: the second ink.
pub(crate) static SHEET: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(PAPER), Ink::Fixed(INK)]);
    k.block([-6, -8, 0], [6, 8, 0], 0);
    for y in (-5..=6).step_by(3) {
        k.block([-4, y, 0], [4 - (y.rem_euclid(5)), y, 0], 1);
    }
    k.build(1., [0., 0., 0.])
});

/// A globe, 15 across, blue with green land; its origin is its middle.
pub(crate) static GLOBE: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x3d8bfd), Ink::Fixed(0x52c46b)]);
    k.ball([0., 0., 0.], 7.2, 0);
    k.paint(1, |[x, y, z]| {
        let (x, y, z) = (x as f64, y as f64, z as f64);
        let lon = z.atan2(x);
        let lat = (y / 7.2).clamp(-1., 1.).asin();
        (lon * 2.).sin() * (lat * 3. + 0.6).cos() + (lon * 3. + 1.).sin() * 0.5 > 0.55
    });
    k.build(1.3, [0., 0., 0.])
});

/// A gear with eight teeth, 13 across, facing the viewer; its origin is its
/// middle, so a roll turns it. Tint: the metal.
pub(crate) static GEAR: Lazy = LazyLock::new(|| gear(4.6, 8));
/// A small gear with six teeth, 9 across.
pub(crate) static GEAR_SMALL: Lazy = LazyLock::new(|| gear(3., 6));

fn gear(r: f64, teeth: usize) -> Prop {
    let mut k = Kit::new(&[Ink::Fixed(STEEL)]);
    k.ring([0., 0., 0.], Axis::Z, r, r * 0.38, 1., 0);
    for i in 0..teeth {
        let a = i as f64 / teeth as f64 * TAU;
        let (s, c) = a.sin_cos();
        k.rod(
            [c * r, s * r, 0.],
            [c * (r + 1.8), s * (r + 1.8), 0.],
            1.,
            0,
        );
    }
    k.build(1.3, [0., 0., 0.])
}

/// A light bulb, 9 across and 13 high, off; its origin is the bottom of its
/// base. Tint: the glass.
pub(crate) static BULB: Lazy = LazyLock::new(|| bulb(Ink::Fixed(0xe3e8ee)));
/// A light bulb that is on.
pub(crate) static BULB_LIT: Lazy = LazyLock::new(|| bulb(Ink::Glow(0xffe066)));

fn bulb(glass: Ink) -> Prop {
    let mut k = Kit::new(&[glass, Ink::Fixed(STEEL), Ink::Fixed(0x6b7280)]);
    k.ball([0., -8., 0.], 4.4, 0);
    k.disc([0., -3., 0.], Axis::Y, 2.2, 1.6, 1);
    k.disc([0., -2., 0.], Axis::Y, 2.3, 0.4, 2);
    k.disc([0., -0., 0.], Axis::Y, 1.4, 0.6, 2);
    k.build(1.4, [0., 0., 0.])
}

fn glyph(rows: &[&str], color: u32, depth: i32) -> Prop {
    let mut k = Kit::new(&[Ink::Fixed(color)]);
    let (w, h) = (rows[0].len() as f64, rows.len() as f64);
    k.drawing(rows, [0, 0, 0], depth, |_| Some(0));
    k.build(
        1.5,
        [(w - 1.) / 2., (h - 1.) / 2., -(depth as f64 - 1.) / 2.],
    )
}

/// A question mark, 5 × 7; its origin is its middle. Tint: its colour.
pub(crate) static QUESTION: Lazy = LazyLock::new(|| {
    glyph(
        &[
            ".###.", "##.##", "...##", "..##.", "..#..", ".....", "..#..",
        ],
        0xffd84a,
        2,
    )
});

/// An exclamation mark, 2 × 7.
pub(crate) static EXCLAIM: Lazy =
    LazyLock::new(|| glyph(&["##", "##", "##", "##", "##", "..", "##"], 0xff7a59, 2));

/// A star, 7 × 7.
pub(crate) static STAR: Lazy = LazyLock::new(|| {
    glyph(
        &[
            "...#...", "..###..", "#######", ".#####.", "..###..", ".##.##.", "##...##",
        ],
        0xffd84a,
        2,
    )
});

/// A heart, 7 × 6.
pub(crate) static HEART: Lazy = LazyLock::new(|| {
    glyph(
        &[
            ".##.##.", "#######", "#######", ".#####.", "..###..", "...#...",
        ],
        0xff5f7a,
        2,
    )
});

/// A "Z", 5 × 5, for sleep.
pub(crate) static ZED: Lazy =
    LazyLock::new(|| glyph(&["#####", "...#.", "..#..", ".#...", "#####"], 0xcfe3ff, 1));

/// A check mark, 7 × 6.
pub(crate) static CHECK: Lazy = LazyLock::new(|| {
    glyph(
        &[
            "......#", ".....##", "#...##.", "##.##..", ".###...", "..#....",
        ],
        0x3fcf6a,
        2,
    )
});

/// A lightning bolt, 5 × 9, that gives light.
pub(crate) static BOLT: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xffe14d)]);
    k.drawing(
        &[
            "..###", ".###.", ".##..", "#####", "..##.", ".##..", ".#...", "#....", "#....",
        ],
        [0, 0, 0],
        1,
        |_| Some(0),
    );
    k.build(1.4, [2., 4., 0.])
});

/// A drop of water, 3 × 5: rain, sweat. Tint: its colour.
pub(crate) static DROP: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x6cc4ff)]);
    k.drawing(&[".#.", ".#.", "###", "###", ".#."], [0, 0, 0], 2, |_| {
        Some(0)
    });
    k.build(1.3, [1., 2., -0.5])
});

/// A music note, 5 × 7.
pub(crate) static NOTE: Lazy = LazyLock::new(|| {
    glyph(
        &[
            "..###", "..#.#", "..#..", "..#..", "###..", "###..", ".#...",
        ],
        0x2f3542,
        1,
    )
});

/// A round clock face, 17 across, facing the viewer; its origin is its
/// middle. Hands go on with [`HAND`].
pub(crate) static CLOCK: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xe5534b), Ink::Fixed(PAPER), Ink::Fixed(DARK)]);
    k.ring([0., 0., 0.], Axis::Z, 8.4, 6.8, 1., 0);
    k.disc([0., 0., -0.5], Axis::Z, 7., 0.5, 1);
    for i in 0..4 {
        let a = i as f64 * PI / 2.;
        k.dot(
            [
                (a.cos() * 5.5).round() as i32,
                (a.sin() * 5.5).round() as i32,
                0,
            ],
            2,
        );
    }
    k.build(1.2, [0., 0., 0.])
});

/// A clock hand, 6 long, pointing up from its origin: a roll turns it.
pub(crate) static HAND: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(DARK)]);
    k.block([0, -5, 0], [0, 0, 0], 0);
    k.build(1.2, [0., 0., -0.5])
});

/// A mug of coffee, 9 across and 8 high with a handle; its origin is the
/// middle of its bottom. Tint: the mug.
pub(crate) static MUG: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xf2efe9), Ink::Fixed(0x6b3f22)]);
    k.disc([0., -4., 0.], Axis::Y, 3.6, 3.5, 0);
    k.disc([0., -7., 0.], Axis::Y, 2.7, 0.5, 1);
    k.ring([4.5, -4., 0.], Axis::Z, 2.6, 1.3, 0.5, 0);
    k.build(1.3, [0., 0., 0.])
});

/// An envelope, 15 wide and 10 high, facing the viewer; its origin is its
/// middle. Tint: the paper.
pub(crate) static ENVELOPE: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xfbfaf6),
        Ink::Fixed(0xc9c6bd),
        Ink::Fixed(0xe5534b),
    ]);
    k.block([-7, -5, -1], [7, 4, 0], 0);
    k.paint(1, |[x, y, z]| {
        z == 0 && (y + 5 - (7 - x.abs()) / 2).abs() == 0
    });
    k.block([-1, -1, 1], [1, 0, 1], 2);
    k.build(1.2, [0., 0., 0.])
});

/// A paper plane, 13 long, its nose to +x; its origin is its middle.
pub(crate) static PLANE: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xfbfaf6), Ink::Fixed(0xd6d3cb)]);
    for x in -6..=6 {
        let half = ((6 - x) as f64 * 0.55).round() as i32;
        k.block([x, 0, -half], [x, 0, half], 0);
        if x < 5 {
            k.block([x, 1, 0], [x, 1 + (6 - x) / 5, 0], 1);
        }
    }
    k.build(1.3, [0., 0., 0.])
});

/// A gold cup, 13 wide and 15 high; its origin is the middle of its base.
pub(crate) static TROPHY: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xffc83d), Ink::Fixed(0x6b4a2f)]);
    for y in -14..=-8 {
        let r = 4.5 - (y + 14) as f64 * 0.35;
        k.disc([0., y as f64, 0.], Axis::Y, r, 0.5, 0);
    }
    for side in [-1., 1.] {
        k.ring([side * 5.2, -12., 0.], Axis::Z, 2.2, 1.1, 0.5, 0);
    }
    k.rod([0., -7., 0.], [0., -4., 0.], 1., 0);
    k.block([-4, -3, -3], [4, 0, 3], 1);
    k.block([-2, -4, -2], [2, -4, 2], 0);
    k.build(1.3, [0., 0., 0.])
});

/// A warning sign: a yellow triangle with "!", 11 wide; its origin is its
/// middle.
pub(crate) static WARNING: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xffc83d), Ink::Fixed(0x2b2b2b)]);
    k.drawing(
        &[
            ".....#.....",
            "....###....",
            "....#k#....",
            "...##k##...",
            "...##k##...",
            "..###k###..",
            "..#######..",
            ".####k####.",
            "###########",
        ],
        [0, 0, 0],
        2,
        |ch| Some(if ch == 'k' { 1 } else { 0 }),
    );
    k.build(1.4, [5., 4., -0.5])
});

/// A cardboard box with a tape stripe, 13 a side; its origin is the middle
/// of its bottom. Tint: the cardboard.
pub(crate) static CRATE: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc98f55), Ink::Fixed(0xe9d3a6)]);
    k.block([-6, -12, -6], [6, 0, 6], 0);
    k.paint(1, |[x, y, _]| {
        x.abs() <= 1 && y <= -10 || x.abs() <= 1 && y == -12
    });
    k.build(1.3, [0., 0., 0.])
});

/// A hammer, 14 long: the handle along y, the head on top; its origin is
/// the handle's end.
pub(crate) static HAMMER: Lazy = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(WOOD), Ink::Fixed(0x5b6170)]);
    k.rod([0., 0., 0.], [0., -11., 0.], 1., 0);
    k.block([-5, -14, -1], [4, -11, 1], 1);
    k.build(1.3, [0., 0., 0.])
});
