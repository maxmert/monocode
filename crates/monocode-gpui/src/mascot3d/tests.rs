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
        // The dino's sprite is a side view with one eye; in 3D it faces
        // the viewer with two.
        let eyes = |frame: usize| {
            if sprite.name == "dino" {
                2
            } else {
                sprite.eyes[frame].len()
            }
        };
        assert_eq!(model.rest.eyes.len(), eyes(0), "{} at rest", sprite.name);
        assert_eq!(model.talk.eyes.len(), eyes(1), "{} talking", sprite.name);
        assert!(!model.rest.cubes.is_empty() && !model.talk.cubes.is_empty());
    }
    assert_eq!(model("mushroom").rest.spots.len(), 3);
}

#[test]
fn the_dino_faces_the_viewer_and_shows_its_sprite_from_the_side() {
    let dino = model("dino");
    // Two eyes on the front of its face, one on each side.
    let eyes: Vec<[f64; 3]> = dino.rest.eyes.iter().map(|eye| eye.pupil.at).collect();
    assert!(eyes.iter().all(|at| at[2] == figure("dino").front));
    assert!(eyes[0][0] < 0. && eyes[1][0] > 0., "{eyes:?}");
    // From the side: the snout reaches forward, the tail back, as in the
    // sprite, where the snout is on the right and the tail on the left.
    let reach = |rows: std::ops::RangeInclusive<f64>| {
        let depths = dino
            .rest
            .cubes
            .iter()
            .filter(|c| rows.contains(&(c.center[1] / CUBE + 7.5)))
            .map(|c| c.center[2] / CUBE);
        let (back, front) = depths.fold((0f64, 0f64), |(b, f), z| (b.min(z), f.max(z)));
        (back, front)
    };
    let (_, snout) = reach(2.0..=3.);
    let (tail, _) = reach(4.0..=5.);
    let (_, body) = reach(4.0..=5.);
    assert!(snout > body, "the snout juts out past the body");
    assert!(tail <= -3., "the tail reaches back");
    // The talk frame takes a step: one foot forward, the other back.
    let feet = |shape: &Shape| {
        let front = |left: bool| {
            shape
                .cubes
                .iter()
                .filter(|c| c.center[1] / CUBE + 7.5 == 7. && (c.center[0] < 0.) == left)
                .map(|c| c.center[2])
                .fold(f64::MIN, f64::max)
        };
        front(true) - front(false)
    };
    assert_eq!(feet(&dino.rest), 0.);
    assert!(feet(&dino.talk) > 0., "the left foot steps forward");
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
    for (s, state) in State::ALL.into_iter().enumerate() {
        // A dictation is short, so listening has fewer acts; the end of
        // one has a nod and a shrug.
        let fewest = match state {
            State::Listening => 4,
            State::Heard => 2,
            _ => 10,
        };
        assert!(
            state.acts().len() >= fewest,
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
            // Each mascot plays one act of every state.
            let name = names[(i + s) % names.len()];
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
