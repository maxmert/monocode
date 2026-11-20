//! A small kit to build props from cubes: boxes, balls, rods, discs, rings
//! and flat drawings pushed into depth.
//!
//! Cells are whole numbers: x to the right, y down, z toward the viewer.
//! Each cell holds an ink; [`Kit::build`] keeps the faces that show and
//! scales a cell to `cube` stage pixels.
//!
//! ```ignore
//! static MUG: LazyLock<Prop> = LazyLock::new(|| {
//!     let mut k = Kit::new(&[Ink::Fixed(0xf1f1f1), Ink::Fixed(0x6b3f22)]);
//!     k.disc([0., 0., 0.], Axis::Y, 2.5, 3., 0);   // the cup
//!     k.disc([0., -3., 0.], Axis::Y, 1.8, 0.5, 1); // the coffee
//!     k.build(1.5, [0., 3., 0.])                    // origin: the bottom
//! });
//! ```
use super::voxel::{Cube, Dir, Face};
use std::collections::HashMap;

/// How a prop's cells are coloured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ink {
    /// A fixed colour, lit like the mascot.
    Fixed(u32),
    /// A colour that gives light: a screen, a flame, a lit bulb. Not shaded.
    Glow(u32),
    /// The project's colour (as the mascot's body), lighter or darker.
    Body(f32),
}

/// A built prop: the cubes that show, their size, and their inks.
pub(crate) struct Prop {
    pub cubes: Vec<Cube>,
    /// Stage pixels per cell.
    pub cube: f64,
    pub inks: Vec<Ink>,
}

/// An axis, for discs and rings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
    Z,
}

/// Cells being filled.
pub(crate) struct Kit {
    cells: HashMap<[i32; 3], u8>,
    inks: Vec<Ink>,
}

fn cell(p: [f64; 3]) -> [i32; 3] {
    p.map(|v| v.round() as i32)
}

impl Kit {
    pub(crate) fn new(inks: &[Ink]) -> Self {
        Self {
            cells: HashMap::new(),
            inks: inks.to_vec(),
        }
    }

    /// Fills one cell.
    pub(crate) fn dot(&mut self, at: [i32; 3], ink: u8) -> &mut Self {
        self.cells.insert(at, ink);
        self
    }

    /// Fills the box between two corners, both included.
    pub(crate) fn block(&mut self, from: [i32; 3], to: [i32; 3], ink: u8) -> &mut Self {
        for x in from[0].min(to[0])..=from[0].max(to[0]) {
            for y in from[1].min(to[1])..=from[1].max(to[1]) {
                for z in from[2].min(to[2])..=from[2].max(to[2]) {
                    self.cells.insert([x, y, z], ink);
                }
            }
        }
        self
    }

    /// Fills the cells whose centres pass `inside`, within a box.
    fn fill(
        &mut self,
        from: [f64; 3],
        to: [f64; 3],
        ink: u8,
        inside: impl Fn([f64; 3]) -> bool,
    ) -> &mut Self {
        let (lo, hi) = (cell(from), cell(to));
        for x in lo[0] - 1..=hi[0] + 1 {
            for y in lo[1] - 1..=hi[1] + 1 {
                for z in lo[2] - 1..=hi[2] + 1 {
                    if inside([x as f64, y as f64, z as f64]) {
                        self.cells.insert([x, y, z], ink);
                    }
                }
            }
        }
        self
    }

    /// A ball.
    pub(crate) fn ball(&mut self, c: [f64; 3], r: f64, ink: u8) -> &mut Self {
        self.blob(c, [r, r, r], ink)
    }

    /// An egg or a pillow: a ball with radii (rx, ry, rz).
    pub(crate) fn blob(&mut self, c: [f64; 3], r: [f64; 3], ink: u8) -> &mut Self {
        let from = [c[0] - r[0], c[1] - r[1], c[2] - r[2]];
        let to = [c[0] + r[0], c[1] + r[1], c[2] + r[2]];
        self.fill(from, to, ink, |p| {
            (0..3)
                .map(|i| ((p[i] - c[i]) / r[i].max(0.01)).powi(2))
                .sum::<f64>()
                <= 1.
        })
    }

    /// A rod with round ends, from `a` to `b`.
    pub(crate) fn rod(&mut self, a: [f64; 3], b: [f64; 3], r: f64, ink: u8) -> &mut Self {
        let from = [a[0].min(b[0]) - r, a[1].min(b[1]) - r, a[2].min(b[2]) - r];
        let to = [a[0].max(b[0]) + r, a[1].max(b[1]) + r, a[2].max(b[2]) + r];
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let dd = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(1e-9);
        self.fill(from, to, ink, |p| {
            let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / dd)
                .clamp(0., 1.);
            let q = [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t];
            (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>() <= r * r
        })
    }

    /// A disc (a cylinder) around `axis`: radius `r`, `half` its thickness
    /// either side of `c`.
    pub(crate) fn disc(
        &mut self,
        c: [f64; 3],
        axis: Axis,
        r: f64,
        half: f64,
        ink: u8,
    ) -> &mut Self {
        self.ring(c, axis, r, -1., half, ink)
    }

    /// A ring around `axis`: between radii `inner` and `outer`.
    pub(crate) fn ring(
        &mut self,
        c: [f64; 3],
        axis: Axis,
        outer: f64,
        inner: f64,
        half: f64,
        ink: u8,
    ) -> &mut Self {
        let reach = [outer.max(half); 3];
        let from = [c[0] - reach[0], c[1] - reach[1], c[2] - reach[2]];
        let to = [c[0] + reach[0], c[1] + reach[1], c[2] + reach[2]];
        self.fill(from, to, ink, |p| {
            let d = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
            let (along, a, b) = match axis {
                Axis::X => (d[0], d[1], d[2]),
                Axis::Y => (d[1], d[0], d[2]),
                Axis::Z => (d[2], d[0], d[1]),
            };
            let r2 = a * a + b * b;
            along.abs() <= half && r2 <= outer * outer && (inner < 0. || r2 >= inner * inner)
        })
    }

    /// A flat drawing pushed into depth: `rows` from the top, one character
    /// a cell, `.` or a space for none; `top_left` is the first row's first
    /// cell and the drawing is `depth` cells deep from there, backward.
    pub(crate) fn drawing(
        &mut self,
        rows: &[&str],
        top_left: [i32; 3],
        depth: i32,
        ink: impl Fn(char) -> Option<u8>,
    ) -> &mut Self {
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if ch == '.' || ch == ' ' {
                    continue;
                }
                let Some(ink) = ink(ch) else { continue };
                for z in 0..depth.max(1) {
                    self.cells.insert(
                        [
                            top_left[0] + x as i32,
                            top_left[1] + y as i32,
                            top_left[2] - z,
                        ],
                        ink,
                    );
                }
            }
        }
        self
    }

    /// Empties the box between two corners, both included.
    pub(crate) fn clear(&mut self, from: [i32; 3], to: [i32; 3]) -> &mut Self {
        self.cells.retain(|p, _| {
            !(0..3).all(|i| p[i] >= from[i].min(to[i]) && p[i] <= from[i].max(to[i]))
        });
        self
    }

    /// Changes the ink of the filled cells that pass `which`.
    pub(crate) fn paint(&mut self, ink: u8, which: impl Fn([i32; 3]) -> bool) -> &mut Self {
        for (p, i) in self.cells.iter_mut() {
            if which(*p) {
                *i = ink;
            }
        }
        self
    }

    /// The prop: each cell `cube` pixels a side, the cell point `origin`
    /// at the prop's (0, 0, 0).
    pub(crate) fn build(&self, cube: f64, origin: [f64; 3]) -> Prop {
        let mut cubes: Vec<Cube> = self
            .cells
            .iter()
            .filter_map(|(&[x, y, z], &ink)| {
                let faces: Vec<Face> = Dir::ALL
                    .into_iter()
                    .filter(|dir| {
                        let (dx, dy, dz) = dir.step();
                        !self.cells.contains_key(&[x + dx, y + dy, z + dz])
                    })
                    .map(|dir| Face {
                        dir,
                        material: 2 * ink + u8::from(dir == Dir::Up),
                    })
                    .collect();
                (!faces.is_empty()).then(|| Cube {
                    center: [
                        (x as f64 - origin[0]) * cube,
                        (y as f64 - origin[1]) * cube,
                        (z as f64 - origin[2]) * cube,
                    ],
                    column: 0,
                    faces,
                })
            })
            .collect();
        // A steady order, so a frame is the same every time.
        cubes.sort_by(|a, b| {
            a.center
                .partial_cmp(&b.center)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Prop {
            cubes,
            cube,
            inks: self.inks.clone(),
        }
    }
}
