//! Small pixel drawings pinned to a surface: a glint in an eye, a shut
//! lid's line, the spots on a cap.
//!
//! A decal keeps its drawn shape at every angle: it narrows when the
//! surface turns far, and hides when the surface turns away or something
//! passes in front of it.
use crate::pixel3d::raster::Raster;
use crate::pixel3d::voxels::{Affine, hypot};

/// A point on a surface, and the way the surface faces there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pin {
    pub at: [f64; 3],
    pub normal: [f64; 3],
}

/// A pixel of a decal: column, row and material.
pub(crate) type Dot = (usize, usize, u8);

/// Below this the surface faces away: the decal hides.
const HIDDEN: f64 = 0.3;
/// Below this the surface is turned far: the decal loses its far column.
const NARROW: f64 = 0.62;

/// Draws `cells` (column, row, material) of a `width` × `height` drawing
/// centred on `pin`, on a surface posed by `m`.
pub(crate) fn stamp(
    raster: &mut Raster,
    m: &Affine,
    pin: &Pin,
    (width, height): (usize, usize),
    cells: impl IntoIterator<Item = Dot>,
) {
    let [nx, ny, nz] = pin.normal;
    let turned = [
        m[0] * nx + m[1] * ny + m[2] * nz,
        m[3] * nx + m[4] * ny + m[5] * nz,
        m[6] * nx + m[7] * ny + m[8] * nz,
    ];
    let facing = turned[2] / hypot(&turned).max(1e-9);
    if facing < HIDDEN {
        return;
    }
    let [px, py, depth] = raster.project(m, pin.at);
    // The far column: the one on the side the surface turns away from.
    let dropped =
        (facing < NARROW && width > 1).then(|| if turned[0] > 0. { width - 1 } else { 0 });
    for (column, row, material) in cells {
        if Some(column) == dropped {
            continue;
        }
        let x = (px + column as f64 + 0.5 - width as f64 / 2.).floor() as i64;
        let y = (py + row as f64 + 0.5 - height as f64 / 2.).floor() as i64;
        raster.repaint(x, y, depth, material);
    }
}

/// The cells of a drawing: one character per pixel, `.` for none; `ink`
/// gives each character's material.
pub(crate) fn cells(rows: &[&str], ink: impl Fn(char) -> Option<u8>) -> ((usize, usize), Vec<Dot>) {
    let width = rows
        .iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0);
    let cells = rows
        .iter()
        .enumerate()
        .flat_map(|(y, row)| row.chars().enumerate().map(move |(x, ch)| (x, y, ch)))
        .filter_map(|(x, y, ch)| ink(ch).map(|m| (x, y, m)))
        .collect();
    ((width, rows.len()), cells)
}
