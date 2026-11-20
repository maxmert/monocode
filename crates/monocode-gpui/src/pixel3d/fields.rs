//! Shapes as implicit fields: a field is below 1 inside its shape and above
//! 1 outside. [`solid`] fills a field's surface with points, each painted by
//! its own rule; [`surface`] and [`normal_at`] find where a surface is and
//! which way it faces, for things placed on it.
//!
//! Ported from anser's `src/lib/pixel3d/fields.ts`.
use super::voxels::{Builder, Cloud, hypot, sphere_shell};

pub(crate) type V3 = [f64; 3];

/// A cloud, built once by `fill`.
pub(crate) fn build(fill: impl FnOnce(&mut Builder)) -> Cloud {
    let mut b = Builder::default();
    fill(&mut b);
    b.build()
}

#[allow(dead_code)]
pub(crate) fn lerp3(a: V3, b: V3, t: f64) -> V3 {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// A blob's radius in each direction.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Radii {
    pub back: f64,
    pub front: f64,
    pub top: f64,
    pub bottom: f64,
    pub side: f64,
    /// Makes the bottom wider than the top (a pear); 0 for none.
    pub pear: f64,
}

/// A rounded solid around (cx, cy, cz) with its own radius in each direction,
/// like eight glued ellipsoid pieces. Exponents above 2 (for the upper and
/// the lower half) make it boxier: broad shoulders, a flat crown.
pub(crate) fn blob(
    cx: f64,
    cy: f64,
    cz: f64,
    r: Radii,
    (p_top, p_bottom): (f64, f64),
) -> impl Fn(f64, f64, f64) -> f64 + Clone {
    move |x, y, z| {
        let dx = x - cx;
        let dy = y - cy;
        let p = if dy < 0. { p_top } else { p_bottom };
        let side = r.side * (1. + r.pear * (dy / r.bottom).clamp(-1., 1.));
        (dx.abs() / if dx > 0. { r.front } else { r.back }).powf(p)
            + (dy.abs() / if dy < 0. { r.top } else { r.bottom }).powf(p)
            + ((z - cz).abs() / side).powf(p)
    }
}

/// A round tube along x from x0 to x1, with a radius that changes along it
/// and rounded ends.
pub(crate) fn tube(
    x0: f64,
    x1: f64,
    radius: impl Fn(f64) -> f64 + Clone,
    squash: (f64, f64),
) -> impl Fn(f64, f64, f64) -> f64 + Clone {
    move |x, y, z| {
        let cx = x0.min(x1).max(x0.max(x1).min(x));
        let r = radius(cx);
        ((x - cx) / r).powi(2) + (y / (r * squash.0)).powi(2) + (z / (r * squash.1)).powi(2)
    }
}

/// A smooth curve through (x, value) points, flat before the first and
/// after the last.
pub(crate) fn profile(knots: Vec<(f64, f64)>) -> impl Fn(f64) -> f64 + Clone {
    move |x| {
        if x <= knots[0].0 {
            return knots[0].1;
        }
        for pair in knots.windows(2) {
            let ((x0, v0), (x1, v1)) = (pair[0], pair[1]);
            if x <= x1 {
                let u = (x - x0) / (x1 - x0);
                return v0 + (v1 - v0) * u * u * (3. - 2. * u);
            }
        }
        knots[knots.len() - 1].1
    }
}

/// Fills a field's surface with points (one thin shell), each painted by its
/// position and normal: `paint(x, y, z, nx, ny, nz)`.
pub(crate) fn solid(
    b: &mut Builder,
    f: impl Fn(f64, f64, f64) -> f64,
    [x0, x1, y0, y1, z0, z1]: [f64; 6],
    paint: impl Fn(f64, f64, f64, f64, f64, f64) -> u8,
    step: f64,
) {
    let inside = |x: f64, y: f64, z: f64| f(x, y, z) <= 1.;
    // The same running sums as the TypeScript loops, for the same samples.
    let mut x = x0 + step / 2.;
    while x < x1 {
        let mut y = y0 + step / 2.;
        while y < y1 {
            let mut z = z0 + step / 2.;
            while z < z1 {
                if inside(x, y, z)
                    && !(inside(x + step, y, z)
                        && inside(x - step, y, z)
                        && inside(x, y + step, z)
                        && inside(x, y - step, z)
                        && inside(x, y, z + step)
                        && inside(x, y, z - step))
                {
                    let [nx, ny, nz] = normal_at(&f, x, y, z);
                    b.add(x, y, z, nx, ny, nz, paint(x, y, z, nx, ny, nz));
                }
                z += step;
            }
            y += step;
        }
        x += step;
    }
}

/// How far from (x, y, z) along (dx, dy, dz) the field's surface is; `None`
/// when the start is outside.
#[allow(clippy::too_many_arguments)]
pub(crate) fn surface(
    f: impl Fn(f64, f64, f64) -> f64,
    x: f64,
    y: f64,
    z: f64,
    dx: f64,
    dy: f64,
    dz: f64,
    max: f64,
) -> Option<f64> {
    if f(x, y, z) > 1. {
        return None;
    }
    let (mut lo, mut hi) = (0., max);
    for _ in 0..24 {
        let m = (lo + hi) / 2.;
        if f(x + dx * m, y + dy * m, z + dz * m) <= 1. {
            lo = m;
        } else {
            hi = m;
        }
    }
    Some(lo)
}

pub(crate) fn normal_at(f: impl Fn(f64, f64, f64) -> f64, x: f64, y: f64, z: f64) -> V3 {
    let h = 0.2;
    let n = [
        f(x + h, y, z) - f(x - h, y, z),
        f(x, y + h, z) - f(x, y - h, z),
        f(x, y, z + h) - f(x, y, z - h),
    ];
    let l = match hypot(&n) {
        0. => 1.,
        l => l,
    };
    [n[0] / l, n[1] / l, n[2] / l]
}

/// JavaScript's `ToInt32`: a number truncated and wrapped to 32 bits.
fn int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    (v.trunc() % 4_294_967_296.) as i64 as i32
}

/// A repeatable pseudo-random number in [0, 1) for a grid cell: for spots,
/// streaks and blotches.
pub(crate) fn hash(i: f64, j: f64, k: f64) -> f64 {
    let h = int32(i * 374_761_393. + j * 668_265_263. + k * 2_147_483_647.);
    let h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4_294_967_296.
}

/// A round rod between two points; `m` gives the material at t = 0 … 1 along it.
pub(crate) fn rod(b: &mut Builder, from: V3, to: V3, r: f64, m: impl Fn(f64) -> u8) {
    let shell = sphere_shell(r, 0.3f64.min(r / 2.));
    let [x0, y0, z0] = from;
    let [x1, y1, z1] = to;
    let steps = (hypot(&[x1 - x0, y1 - y0, z1 - z0]) / 0.3).ceil().max(1.) as usize;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let mi = m(t);
        for p in shell.chunks_exact(3) {
            let (sx, sy, sz) = (p[0] as f64, p[1] as f64, p[2] as f64);
            b.add(
                x0 + (x1 - x0) * t + sx,
                y0 + (y1 - y0) * t + sy,
                z0 + (z1 - z0) * t + sz,
                sx,
                sy,
                sz,
                mi,
            );
        }
    }
}
