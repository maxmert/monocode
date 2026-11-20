use super::acts::State;
use super::*;
use std::f64::consts::PI;

fn names() -> Vec<&'static str> {
    art::sprites().iter().map(|s| s.name.as_str()).collect()
}

/// The cells drawn on the stage's border: something reaches past it.
fn on_border(frame: &Frame) -> Option<(usize, usize)> {
    frame.cells.iter().enumerate().find_map(|(i, cell)| {
        let (x, y) = (i % WIDTH, i / WIDTH);
        let edge = x == 0 || y == 0 || x == WIDTH - 1 || y == HEIGHT - 1;
        (edge && cell.is_some()).then_some((x, y))
    })
}

#[test]
fn every_mascot_is_built_with_its_eyes() {
    for sprite in art::sprites() {
        let model = model(&sprite.name);
        assert_eq!(
            model.rest.eyes.len(),
            sprite.eyes[0].len(),
            "{} at rest",
            sprite.name
        );
        assert_eq!(
            model.talk.eyes.len(),
            sprite.eyes[1].len(),
            "{} talking",
            sprite.name
        );
        assert!(!model.rest.cubes.is_empty() && !model.talk.cubes.is_empty());
    }
    assert_eq!(model("mushroom").rest.spots.len(), 3);
}

#[test]
fn a_mascot_stays_on_the_stage_in_every_pose() {
    let poses = [
        Pose::default(),
        Pose {
            talk: true,
            eyes: Eyes::Crossed,
            ..Pose::default()
        },
        Pose {
            yaw: PI / 4.,
            y: -8.,
            squash: -0.2,
            ..Pose::default()
        },
        Pose {
            pitch: PI * 0.75,
            y: -14.,
            ..Pose::default()
        },
        Pose {
            roll: 0.3,
            squash: 0.3,
            eyes: Eyes::Hearts,
            ..Pose::default()
        },
        Pose {
            yaw: 1.,
            scatter: 1.,
            ..Pose::default()
        },
    ];
    for name in names() {
        for pose in &poses {
            let frame = render(name, pose, 0x459cf7);
            assert!(
                frame.cells.iter().any(Option::is_some),
                "{name} drew nothing"
            );
            assert_eq!(
                on_border(&frame),
                None,
                "{name} leaves the stage in {pose:?}"
            );
        }
    }
}

#[test]
fn every_act_loops_without_a_seam_and_stays_on_the_stage() {
    let names = names();
    for state in State::ALL {
        assert!(
            state.acts().len() >= 10,
            "{} has too few acts",
            state.name()
        );
        for (i, act) in state.acts().iter().enumerate() {
            let what = format!("{} act {} ({})", state.name(), i + 1, act.name);
            assert!(
                [2., 3., 6.].contains(&act.length),
                "{what} lasts {} s",
                act.length
            );
            let name = names[i % names.len()];
            let figure = figure(name);
            let at = |t: f64| render_scene(name, &(act.play)(t, &figure), 0xef8c39);
            // The end of the loop is its start again.
            let (start, end) = (at(0.), at(act.length));
            let seam = start
                .cells
                .iter()
                .zip(&end.cells)
                .filter(|(a, b)| a != b)
                .count();
            assert!(seam <= 24, "{what} jumps at its loop: {seam} pixels change");
            for k in 0..12 {
                let t = act.length * k as f64 / 12.;
                assert_eq!(
                    on_border(&at(t)),
                    None,
                    "{what} leaves the stage at {t:.2} s"
                );
            }
        }
    }
}
