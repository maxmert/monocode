//! Tiny point-cloud "voxel" toolkit: shapes are clouds of points with normals,
//! transformed by affine matrices and splatted into a low-res pixel buffer.
//!
//! Ported from anser's `src/lib/pixel3d/voxels.ts`. Clouds keep 32-bit
//! floats and the maths runs in 64-bit, as the TypeScript does, so a frame
//! comes out the same pixel for pixel.

/// `Math.hypot` as V8 computes it: scaled by the largest value, with a
/// compensated sum. A plain `sqrt` of the squares can differ in the last bit.
pub(crate) fn hypot(values: &[f64]) -> f64 {
    let max = values.iter().fold(0f64, |max, v| max.max(v.abs()));
    if max == 0. || !max.is_finite() {
        return max;
    }
    let (mut sum, mut compensation) = (0f64, 0f64);
    for value in values {
        let n = value.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

#[cfg(test)]
/// Points with unit normals and a material each.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cloud {
    /// x, y, z per point.
    pub pos: Vec<f32>,
    /// A unit normal per point.
    pub nrm: Vec<f32>,
    /// A material index per point.
    pub mat: Vec<u8>,
}

#[cfg(test)]
impl Cloud {
    pub(crate) fn len(&self) -> usize {
        self.mat.len()
    }
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct Builder {
    cloud: Cloud,
}

#[cfg(test)]
impl Builder {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add(&mut self, x: f64, y: f64, z: f64, nx: f64, ny: f64, nz: f64, m: u8) {
        let l = match hypot(&[nx, ny, nz]) {
            0. => 1.,
            l => l,
        };
        self.cloud.pos.extend([x as f32, y as f32, z as f32]);
        self.cloud
            .nrm
            .extend([(nx / l) as f32, (ny / l) as f32, (nz / l) as f32]);
        self.cloud.mat.push(m);
    }
    pub(crate) fn build(self) -> Cloud {
        self.cloud
    }
}

#[cfg(test)]
/// A copy mirrored across the z = 0 plane (a far ear, a far leg).
pub(crate) fn mirror_z(c: &Cloud) -> Cloud {
    let mut copy = c.clone();
    for i in (2..copy.pos.len()).step_by(3) {
        copy.pos[i] = -copy.pos[i];
        copy.nrm[i] = -copy.nrm[i];
    }
    copy
}

/// `[m00 m01 m02 m10 m11 m12 m20 m21 m22 tx ty tz]`
pub(crate) type Affine = [f64; 12];

pub(crate) const IDENTITY: Affine = [1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.];

pub(crate) fn translate(x: f64, y: f64, z: f64) -> Affine {
    [1., 0., 0., 0., 1., 0., 0., 0., 1., x, y, z]
}

pub(crate) fn scale(x: f64, y: f64, z: f64) -> Affine {
    [x, 0., 0., 0., y, 0., 0., 0., z, 0., 0., 0.]
}

/// A turn around the vertical axis. 0 faces right, −π/2 faces the viewer,
/// −π faces left.
pub(crate) fn rot_y(a: f64) -> Affine {
    let (s, c) = a.sin_cos();
    [c, 0., s, 0., 1., 0., -s, 0., c, 0., 0., 0.]
}

/// A turn within the side plane. Positive tips the front (+x) down (y
/// points down).
pub(crate) fn rot_z(a: f64) -> Affine {
    let (s, c) = a.sin_cos();
    [c, -s, 0., s, c, 0., 0., 0., 1., 0., 0., 0.]
}

/// A turn around the x axis; positive moves points above the axis toward +z.
pub(crate) fn rot_x(a: f64) -> Affine {
    let (s, c) = a.sin_cos();
    [1., 0., 0., 0., c, s, 0., -s, c, 0., 0., 0.]
}

/// a ∘ b: b first, then a.
pub(crate) fn compose(a: &Affine, b: &Affine) -> Affine {
    let mut o = [0.; 12];
    for r in 0..3 {
        for c in 0..3 {
            o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
        o[9 + r] = a[r * 3] * b[9] + a[r * 3 + 1] * b[10] + a[r * 3 + 2] * b[11] + a[9 + r];
    }
    o
}

/// The transforms applied last to first, as written: `chain(&[a, b])` is
/// `a ∘ b`.
pub(crate) fn chain(ms: &[Affine]) -> Affine {
    ms.iter().fold(IDENTITY, |acc, m| compose(&acc, m))
}

/// A rotation or a scale around a pivot point.
pub(crate) fn around(px: f64, py: f64, pz: f64, m: Affine) -> Affine {
    chain(&[translate(px, py, pz), m, translate(-px, -py, -pz)])
}

/// The inverse of an affine transform, for a point of the frame in body space.
#[allow(dead_code)]
pub(crate) fn invert(m: &Affine) -> Affine {
    let [a, b, c, d, e, f, g, h, i, tx, ty, tz] = *m;
    let big_a = e * i - f * h;
    let big_b = -(d * i - f * g);
    let big_c = d * h - e * g;
    let det = a * big_a + b * big_b + c * big_c;
    let mut r = [
        big_a / det,
        -(b * i - c * h) / det,
        (b * f - c * e) / det,
        big_b / det,
        (a * i - c * g) / det,
        -(a * f - c * d) / det,
        big_c / det,
        -(a * h - b * g) / det,
        (a * e - b * d) / det,
        0.,
        0.,
        0.,
    ];
    r[9] = -(r[0] * tx + r[1] * ty + r[2] * tz);
    r[10] = -(r[3] * tx + r[4] * ty + r[5] * tz);
    r[11] = -(r[6] * tx + r[7] * ty + r[8] * tz);
    r
}

pub(crate) fn apply_point(m: &Affine, x: f64, y: f64, z: f64) -> [f64; 3] {
    [
        m[0] * x + m[1] * y + m[2] * z + m[9],
        m[3] * x + m[4] * y + m[5] * z + m[10],
        m[6] * x + m[7] * y + m[8] * z + m[11],
    ]
}

#[cfg(test)]
/// How [`inflate`] turns a flat drawing into a solid.
pub(crate) struct Inflate {
    /// Model-space position of the drawing's top-left cell.
    pub x: f64,
    pub y: f64,
    /// Half the thickness in the middle of the shape.
    pub thickness: f64,
    /// How far from the outline the surface rounds off.
    pub round: f64,
    /// Samples per pixel along x and y (2 for parts that turn in the side plane).
    pub sub: usize,
    pub z_step: f64,
}

#[cfg(test)]
impl Default for Inflate {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            thickness: 1.,
            round: 1.,
            sub: 1,
            z_step: 0.5,
        }
    }
}

#[cfg(test)]
/// Turns a flat side-view drawing into a rounded solid: each pixel gets a
/// thickness that grows with its distance from the outline, like a pillow.
/// Returns the half thickness at a model-space point, for things placed on
/// the surface.
pub(crate) fn inflate(
    b: &mut Builder,
    rows: &[&str],
    o: &Inflate,
    material: impl Fn(char) -> u8,
) -> Box<dyn Fn(f64, f64) -> f64> {
    let rows: Vec<Vec<char>> = rows.iter().map(|row| row.chars().collect()).collect();
    let h = rows.len() as i64;
    let w = rows.iter().map(Vec::len).max().unwrap_or(0) as i64;
    let cell = |x: i64, y: i64| -> Option<char> {
        (y >= 0 && y < h && x >= 0)
            .then(|| rows[y as usize].get(x as usize).copied())
            .flatten()
            .filter(|ch| *ch != '.')
    };
    let mut empties = Vec::new();
    for y in -1..=h {
        for x in -1..=w {
            if cell(x, y).is_none() {
                empties.push((x as f64, y as f64));
            }
        }
    }
    // Float32Array, as in the TypeScript.
    let mut heights = vec![0f32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            if cell(x, y).is_none() {
                continue;
            }
            let d = empties.iter().fold(f64::INFINITY, |d, &(ex, ey)| {
                d.min(hypot(&[ex - x as f64, ey - y as f64]))
            });
            let u = ((d - 0.5) / o.round).min(1.);
            heights[(y * w + x) as usize] =
                (o.thickness * (1. - (1. - u).powi(2)).max(0.).sqrt()) as f32;
        }
    }
    let at = move |x: i64, y: i64| -> f64 {
        if x >= 0 && x < w && y >= 0 && y < h {
            heights[(y * w + x) as usize] as f64
        } else {
            0.
        }
    };
    let sub = o.sub.max(1);
    for y in 0..h {
        for x in 0..w {
            let Some(ch) = cell(x, y) else {
                continue;
            };
            let hz = at(x, y);
            let hx = (at(x + 1, y) - at(x - 1, y)) / 2.;
            let hy = (at(x, y + 1) - at(x, y - 1)) / 2.;
            let m = material(ch);
            let k = ((2. * hz) / o.z_step).ceil().max(1.) as usize;
            for sy in 0..sub {
                for sx in 0..sub {
                    let px = o.x + x as f64 + (sx as f64 + 0.5) / sub as f64;
                    let py = o.y + y as f64 + (sy as f64 + 0.5) / sub as f64;
                    for i in 0..=k {
                        let z = -hz + (2. * hz * i as f64) / k as f64;
                        b.add(px, py, z, -hx, -hy, if hz > 0. { z / hz } else { 1. }, m);
                    }
                }
            }
        }
    }
    let (ox, oy) = (o.x, o.y);
    Box::new(move |gx: f64, gy: f64| at((gx - ox).floor() as i64, (gy - oy).floor() as i64))
}

#[cfg(test)]
/// Points on a sphere's shell, to sweep tubes and pompoms.
pub(crate) fn sphere_shell(r: f64, step: f64) -> Vec<f32> {
    let mut points = Vec::new();
    let n = (r / step).ceil() as i64;
    for i in -n..=n {
        for j in -n..=n {
            for k in -n..=n {
                let (x, y, z) = (i as f64 * step, j as f64 * step, k as f64 * step);
                let d = hypot(&[x, y, z]);
                if d <= r && d > r - step * 1.2 {
                    points.extend([x as f32, y as f32, z as f32]);
                }
            }
        }
    }
    points
}

#[cfg(test)]
pub(crate) fn add_ball(b: &mut Builder, cx: f64, cy: f64, cz: f64, r: f64, m: u8) {
    let shell = sphere_shell(r, 0.5);
    for p in shell.chunks_exact(3) {
        let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
        b.add(cx + x, cy + y, cz + z, x, y, z, m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hypot_matches_v8_on_awkward_values() {
        assert_eq!(hypot(&[3., 4.]), 5.);
        assert_eq!(hypot(&[0., 0., 0.]), 0.);
        // Values from Node's Math.hypot.
        assert_eq!(hypot(&[-0.45, -0.6, 0.75]), 1.0606601717798214);
        assert_eq!(hypot(&[0.3, 0.7]), 0.7615773105863908);
        assert_eq!(hypot(&[1e-3, 2.5, -7.25]), 7.66893089028712);
    }

    #[test]
    fn a_chain_applies_its_last_transform_first() {
        let m = chain(&[translate(10., 0., 0.), scale(2., 2., 2.)]);
        assert_eq!(apply_point(&m, 1., 1., 1.), [12., 2., 2.]);
        let back = invert(&m);
        let p = apply_point(&back, 12., 2., 2.);
        assert!((p[0] - 1.).abs() < 1e-12 && (p[1] - 1.).abs() < 1e-12);
    }
}
