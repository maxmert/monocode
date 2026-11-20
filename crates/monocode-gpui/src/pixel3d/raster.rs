//! Draws posed point clouds into a small pixel frame: each point lands on a
//! pixel, the nearest one wins, and every pixel is then lit from the top
//! left into one of four tones. Depth jumps get a darker edge and the
//! silhouette an outline.
//!
//! Ported from anser's `src/lib/pixel3d/raster.ts`.
#[cfg(test)]
use super::voxels::Cloud;
use super::voxels::{Affine, apply_point, hypot};
use std::sync::LazyLock;

/// One pixel of a lit frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Cell {
    Empty,
    /// A shaded material, tone 0 (lit) to 3 (dark).
    Shaded(u8, u8),
    /// A material drawn in one colour, without light (eyes, glints).
    Flat(u8),
    /// The outline where the silhouette faces the light.
    OutlineLight,
    /// The outline where the silhouette turns away from it.
    OutlineDark,
}

/// How a figure's materials are drawn.
pub(crate) struct Shading<'a> {
    /// Materials drawn flat, by index.
    pub flat: &'a [u8],
    /// Materials that get no outline, by index (a beak against a head).
    pub no_outline: &'a [u8],
    /// A depth jump larger than this between neighbours darkens the far
    /// pixel (anser uses 2.2). Monocode's own setting: steep flat faces
    /// need a larger one.
    pub edge_gap: f64,
}

/// Light from the top left and a little in front, in view space.
static LIGHT: LazyLock<[f64; 3]> = LazyLock::new(|| {
    let v = [-0.45, -0.6, 0.75];
    let l = hypot(&v);
    [v[0] / l, v[1] / l, v[2] / l]
});
const TONES: [f64; 3] = [0.78, 0.45, 0.1];

/// A frame being drawn; (ox, oy) is where the figure's (0, 0) lands.
pub(crate) struct Raster {
    pub width: usize,
    pub height: usize,
    ox: f64,
    oy: f64,
    // 32-bit buffers, as the TypeScript's typed arrays.
    depth: Vec<f32>,
    mat: Vec<i16>,
    nx: Vec<f32>,
    ny: Vec<f32>,
    nz: Vec<f32>,
}

impl Raster {
    pub(crate) fn new(width: usize, height: usize, ox: f64, oy: f64) -> Self {
        let n = width * height;
        Self {
            width,
            height,
            ox,
            oy,
            depth: vec![f32::NEG_INFINITY; n],
            mat: vec![-1; n],
            nx: vec![0.; n],
            ny: vec![0.; n],
            nz: vec![0.; n],
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn splat(
        &mut self,
        m: &Affine,
        x: f64,
        y: f64,
        z: f64,
        nx: f64,
        ny: f64,
        nz: f64,
        mi: u8,
    ) {
        let big_x = m[0] * x + m[1] * y + m[2] * z + m[9];
        let big_y = m[3] * x + m[4] * y + m[5] * z + m[10];
        let big_z = m[6] * x + m[7] * y + m[8] * z + m[11];
        let sx = (self.ox + big_x).floor();
        let sy = (self.oy + big_y).floor();
        if sx < 0. || sy < 0. || sx >= self.width as f64 || sy >= self.height as f64 {
            return;
        }
        let i = sy as usize * self.width + sx as usize;
        if big_z <= self.depth[i] as f64 {
            return;
        }
        self.depth[i] = big_z as f32;
        self.mat[i] = mi as i16;
        self.nx[i] = (m[0] * nx + m[1] * ny + m[2] * nz) as f32;
        self.ny[i] = (m[3] * nx + m[4] * ny + m[5] * nz) as f32;
        self.nz[i] = (m[6] * nx + m[7] * ny + m[8] * nz) as f32;
    }

    #[cfg(test)]
    pub(crate) fn draw(&mut self, c: &Cloud, m: &Affine) {
        for (i, mat) in c.mat.iter().enumerate() {
            let j = i * 3;
            self.splat(
                m,
                c.pos[j] as f64,
                c.pos[j + 1] as f64,
                c.pos[j + 2] as f64,
                c.nrm[j] as f64,
                c.nrm[j + 1] as f64,
                c.nrm[j + 2] as f64,
                *mat,
            );
        }
    }

    /// Where a model-space point lands in the frame (not rounded), and its
    /// depth. Monocode's own, for decals.
    pub(crate) fn project(&self, m: &Affine, p: [f64; 3]) -> [f64; 3] {
        let [x, y, z] = apply_point(m, p[0], p[1], p[2]);
        [self.ox + x, self.oy + y, z]
    }

    /// Paints the drawn pixel (x, y) with material `mi` when the surface
    /// there is near `depth`: not hidden behind something, and not a part
    /// far behind. Monocode's own, for decals.
    pub(crate) fn repaint(&mut self, x: i64, y: i64, depth: f64, mi: u8) {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return;
        }
        let i = y as usize * self.width + x as usize;
        if self.mat[i] >= 0 && (self.depth[i] as f64 - depth).abs() < 2.5 {
            self.mat[i] = mi as i16;
        }
    }

    /// Lights the frame.
    pub(crate) fn shade(&self, s: &Shading) -> Vec<Cell> {
        let (width, height) = (self.width, self.height);
        let n = width * height;
        let mut tone = vec![0u8; n];
        for (i, tone) in tone.iter_mut().enumerate() {
            if self.mat[i] < 0 {
                continue;
            }
            let (nx, ny, nz) = (self.nx[i] as f64, self.ny[i] as f64, self.nz[i] as f64);
            let l = match hypot(&[nx, ny, nz]) {
                0. => 1.,
                l => l,
            };
            let light = (nx * LIGHT[0] + ny * LIGHT[1] + nz * LIGHT[2]) / l;
            *tone = if light > TONES[0] {
                0
            } else if light > TONES[1] {
                1
            } else if light > TONES[2] {
                2
            } else {
                3
            };
        }
        // Depth jumps (an arm over the body) get a darker edge.
        for y in 0..height {
            for x in 0..width {
                let i = y * width + x;
                if self.mat[i] < 0 {
                    continue;
                }
                for j in [i + 1, i + width] {
                    if (j == i + 1 && x == width - 1) || j >= n || self.mat[j] < 0 {
                        continue;
                    }
                    let gap = self.depth[i] as f64 - self.depth[j] as f64;
                    if gap > s.edge_gap {
                        tone[j] = (tone[j] + 1).min(3);
                    } else if gap < -s.edge_gap {
                        tone[i] = (tone[i] + 1).min(3);
                    }
                }
            }
        }
        let mut cells = vec![Cell::Empty; n];
        for i in 0..n {
            let m = self.mat[i];
            if m < 0 {
                continue;
            }
            let m = m as u8;
            cells[i] = if s.flat.contains(&m) {
                Cell::Flat(m)
            } else {
                Cell::Shaded(m, tone[i])
            };
        }
        // The outline: light where the silhouette faces the light, darker
        // where it turns away.
        let outlined = |x: isize, y: isize| {
            if x < 0 || y < 0 || x >= width as isize || y >= height as isize {
                return false;
            }
            let m = self.mat[y as usize * width + x as usize];
            m >= 0 && !s.no_outline.contains(&(m as u8))
        };
        for y in 0..height as isize {
            for x in 0..width as isize {
                let i = y as usize * width + x as usize;
                if self.mat[i] >= 0 {
                    continue;
                }
                if outlined(x - 1, y) || outlined(x, y - 1) {
                    cells[i] = Cell::OutlineDark;
                } else if outlined(x + 1, y) || outlined(x, y + 1) {
                    cells[i] = Cell::OutlineLight;
                }
            }
        }
        cells
    }
}
