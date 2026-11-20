//! A small 3D pixel engine for the mascots: shapes become point clouds
//! ("voxels"), posed with affine transforms and rasterized into a tiny frame
//! with a depth test, light from the top left, four tones per material and
//! an outline.
//!
//! Ported from anser's `src/lib/pixel3d` (fields, voxels, raster). The
//! golden test renders `golden_scene.ts` with both engines: the frames must
//! match pixel for pixel.
// The point-cloud builders serve the golden test; the mascots build cubes.
#[cfg(test)]
pub(crate) mod fields;
pub(crate) mod raster;
pub(crate) mod voxels;

#[cfg(test)]
mod tests {
    use super::fields::{Radii, blob, build, hash, profile, rod, solid, surface, tube};
    use super::raster::{Cell, Raster, Shading};
    use super::voxels::{
        Inflate, add_ball, around, chain, inflate, mirror_z, rot_x, rot_y, rot_z, scale, translate,
    };
    use serde_json::Value;

    /// `golden_scene.ts`, built and drawn by the Rust engine.
    #[test]
    fn the_golden_scene_matches_the_typescript_engine_pixel_for_pixel() {
        let golden: Value = serde_json::from_str(include_str!("golden_scene.json")).unwrap();
        let body = blob(
            0.,
            0.,
            0.,
            Radii {
                back: 6.,
                front: 7.,
                top: 5.,
                bottom: 4.,
                side: 5.,
                pear: 0.3,
            },
            (2.6, 2.),
        );
        let torso = build(|b| {
            solid(
                b,
                body.clone(),
                [-8., 9., -7., 6., -7., 7.],
                |x, y, z, _, ny, _| {
                    if ny > 0.5 {
                        1
                    } else if hash(x.floor(), y.floor(), z.floor()) > 0.8 {
                        2
                    } else {
                        0
                    }
                },
                0.45,
            )
        });
        let arm = build(|b| {
            solid(
                b,
                tube(
                    0.,
                    8.,
                    profile(vec![(0., 1.6), (4., 1.1), (8., 1.4)]),
                    (1., 0.8),
                ),
                [-2., 10., -3., 3., -3., 3.],
                |_, _, _, _, _, _| 0,
                0.45,
            )
        });
        let stick = build(|b| {
            rod(b, [0., 0., 0.], [6., -4., 2.], 0.9, |t| {
                if t < 0.5 { 3 } else { 1 }
            })
        });
        let ball = build(|b| add_ball(b, 0., 0., 0., 1.4, 4));
        let mut ear_depth = 0.;
        let ear = build(|b| {
            let at = inflate(
                b,
                &["..AA.", ".AAAA", "AABAA", ".AAA."],
                &Inflate {
                    x: -2.5,
                    y: -2.,
                    thickness: 1.5,
                    round: 1.5,
                    sub: 2,
                    z_step: 0.5,
                },
                |ch| if ch == 'A' { 0 } else { 5 },
            );
            ear_depth = at(0.2, 0.4);
        });
        let far_ear = mirror_z(&ear);

        let points: Vec<u64> = [&torso, &arm, &stick, &ball, &ear]
            .iter()
            .map(|c| c.len() as u64)
            .collect();
        let expected: Vec<u64> = serde_json::from_value(golden["points"].clone()).unwrap();
        assert_eq!(points, expected, "point counts");
        let reach = [
            surface(&body, 0., 0., 0., 1., 0., 0., 10.),
            surface(&body, 0., 0., 0., 0., -1., 0., 10.),
            surface(&body, 0., 0., 0., 0.6, 0.8, 0., 10.),
        ];
        for (ours, theirs) in reach.iter().zip(golden["surface"].as_array().unwrap()) {
            assert!(
                (ours.unwrap() - theirs.as_f64().unwrap()).abs() < 1e-9,
                "surface"
            );
        }
        assert_eq!(
            ear_depth,
            golden["earDepth"].as_f64().unwrap(),
            "inflate depth"
        );
        let hashes = [hash(3., -7., 11.), hash(-120., 45., 0.), hash(0., 0., 0.)];
        for (ours, theirs) in hashes.iter().zip(golden["hash"].as_array().unwrap()) {
            assert_eq!(*ours, theirs.as_f64().unwrap(), "hash");
        }

        let mut r = Raster::new(56, 50, 28., 26.);
        r.draw(&torso, &chain(&[rot_y(-0.7), rot_z(0.15)]));
        r.draw(
            &arm,
            &chain(&[translate(4., 1., 3.), rot_y(-0.7), rot_z(0.9)]),
        );
        r.draw(
            &stick,
            &chain(&[around(0., 0., 0., rot_x(0.4)), translate(-6., 2., -2.)]),
        );
        r.draw(&ball, &translate(-1.5, -2., 4.6));
        r.draw(
            &ear,
            &chain(&[translate(2., -6., 0.), rot_y(-0.3), scale(1.2, 1.2, 1.)]),
        );
        r.draw(&far_ear, &chain(&[translate(-2., -6., 0.), rot_y(-0.3)]));
        let cells = r.shade(&Shading {
            flat: &[4],
            no_outline: &[5],
            edge_gap: 2.2,
        });
        let materials: Vec<char> = "ABCDke".chars().collect();
        let key = |cell: &Cell| -> Option<String> {
            match *cell {
                Cell::Empty => None,
                Cell::Shaded(m, tone) => Some(format!("{}{tone}", materials[m as usize])),
                Cell::Flat(m) => Some(materials[m as usize].to_string()),
                Cell::OutlineLight => Some("ol".into()),
                Cell::OutlineDark => Some("od".into()),
            }
        };
        let theirs: Vec<Option<String>> = serde_json::from_value(golden["cells"].clone()).unwrap();
        let ours: Vec<Option<String>> = cells.iter().map(key).collect();
        let differences: Vec<_> = ours
            .iter()
            .zip(&theirs)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (a, b))| (i % 56, i / 56, a.clone(), b.clone()))
            .collect();
        assert!(
            differences.is_empty(),
            "{} cells differ: {differences:?}",
            differences.len()
        );
    }
}
