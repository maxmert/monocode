//! Delegating: the mascot hands work to little helpers.
use super::{Act, blinking, bounce, ease, ease_in, hop, idle, lerp, pop, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{
    BIT, CHECK, CRATE, ENVELOPE, EXCLAIM, GLOW_BIT, NOTE, PENCIL, PLANE, PUFF, SPARK,
};
use crate::mascot3d::{Eyes, Figure, Item, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "budding helpers",
        length: 3.,
        play: budding,
    },
    Act {
        name: "hand off",
        length: 6.,
        play: handoff,
    },
    Act {
        name: "conductor",
        length: 3.,
        play: conductor,
    },
    Act {
        name: "megaphone",
        length: 3.,
        play: megaphone,
    },
    Act {
        name: "checklist",
        length: 6.,
        play: checklist,
    },
    Act {
        name: "paper planes",
        length: 6.,
        play: planes,
    },
    Act {
        name: "juggle and toss",
        length: 6.,
        play: juggle,
    },
    Act {
        name: "carrier pigeon",
        length: 6.,
        play: pigeon,
    },
    Act {
        name: "walkie-talkie",
        length: 6.,
        play: walkie,
    },
    Act {
        name: "org chart",
        length: 6.,
        play: chart,
    },
    Act {
        name: "courier",
        length: 3.,
        play: courier,
    },
];

/// `start`, then each move in turn: to `x` between `from` and `to`.
fn path(t: f64, start: f64, moves: &[(f64, f64, f64)]) -> f64 {
    moves.iter().fold(start, |x, &(from, to, target)| {
        lerp(x, target, ease(span(t, from, to)))
    })
}

/// `(x, y)` turned by `a` in the picture plane, as a roll turns it.
fn turn(x: f64, y: f64, a: f64) -> (f64, f64) {
    let (s, c) = a.sin_cos();
    (c * x - s * y, s * x + c * y)
}

/// A point on the curve from `a` through `b` to `c`, as `u` goes 0 to 1.
fn curve(a: [f64; 2], b: [f64; 2], c: [f64; 2], u: f64) -> [f64; 2] {
    let v = 1. - u;
    [0, 1].map(|k| v * v * a[k] + 2. * v * u * b[k] + u * u * c[k])
}

/// A helper at (x, y, z), turned by `yaw`; `step` shows its other step.
fn helper(x: f64, y: f64, z: f64, yaw: f64, step: bool) -> Item {
    place(if step { &HELPER_STEP } else { &HELPER })
        .at(x, y, z)
        .yaw(yaw)
}

/// The height of a walking helper's bounce and its step, at `t`.
fn stride(t: f64) -> (f64, bool) {
    (-bounce(t, 1. / 3.) * 1.5, (t * 6.) as i32 % 2 == 0)
}

/// It hops along with a parcel on its head, to deliver it. On the composer
/// it really hops along (see [`Scene::pace`]).
fn courier(t: f64, f: &Figure) -> Scene {
    /// How fast it goes, in pixels a second: 20 a hop.
    const PACE: f64 = 40.;
    const HOP: f64 = 0.5;
    let local = t % HOP;
    let (lift, squash) = hop(local / HOP);
    // It moves only in the air. The stage moves it at a steady pace, so
    // the pose holds it back on the ground and makes up for it in the air;
    // each hop ends where the next one starts.
    let air = ease(span(local / HOP, 0.2, 0.8));
    let mut pose = idle(t);
    pose.x = PACE * HOP * air - PACE * local;
    pose.y = -lift * 6.;
    pose.squash += squash;
    pose.yaw = 0.8;
    pose.roll = 0.08 * lift;
    pose.talk = lift > 0.2;
    pose.eyes = if lift > 0.5 {
        Eyes::Happy
    } else if blinking(t, 3., 2.3) {
        Eyes::Blink
    } else {
        Eyes::look(1., 0.)
    };
    // The parcel sits on its head, which a squash lowers.
    let top = f.top * (1. - pose.squash);
    let mut scene = Scene::new(pose).with(
        place(&CRATE)
            .at(0., top + 0.5, 0.)
            .size(0.55)
            .roll(-0.1 * lift)
            .held(),
    );
    scene.pace = PACE;
    // A little dust where it lands, which stays there as it hops on.
    let since = (t - 0.8 * HOP).rem_euclid(HOP);
    let v = since / 0.4;
    if v < 1. {
        let landed = PACE * HOP * 0.2;
        scene = scene.with(
            place(&PUFF)
                .at(landed - 4. - PACE * since, -1.5 - 2. * v, 3.)
                .size((0.6 + 0.5 * v) * (1. - ease_in(v)))
                .tint(0xd8c9b0),
        );
    }
    scene
}

/// It squeezes, and little helpers pop out of it and walk off each way.
fn budding(t: f64, _f: &Figure) -> Scene {
    let mut scene_items = Vec::new();
    let (mut effort, mut burst, mut lean, mut watch) = (0., 0., 0., 0.);
    for (h, side) in [1., -1.].into_iter().enumerate() {
        let born = 1.5 * h as f64;
        let u = (t - born).rem_euclid(3.);
        // The squeeze in the last 0.4 s before the birth.
        let wait = (born - t).rem_euclid(3.);
        if wait < 0.4 {
            effort = f64::max(effort, 1. - wait / 0.4);
        }
        if u < 0.35 {
            burst = f64::max(burst, 1. - u / 0.35);
            lean += side * (PI * u / 0.35).sin();
        }
        if (0.35..2.4).contains(&u) {
            watch = side;
        }
        let k = span(u, 0., 0.4);
        let walking = u > 0.5 && u < 2.4;
        let (bob, step) = stride(u);
        let (x, y, size) = if u < 0.4 {
            (
                side * lerp(10., 20., k),
                lerp(-16., 0., k) - 9. * (PI * k).sin(),
                pop(k),
            )
        } else {
            let w = span(u, 0.5, 2.4);
            (
                side * lerp(20., 36., w),
                if walking { bob } else { 0. },
                1. - ease(span(u, 2.4, 2.7)),
            )
        };
        let yaw = side * 0.8 * ease(span(u, 0.4, 0.55));
        scene_items.push(helper(x, y, 5., yaw, walking && step).size(size));
        // A puff where it leaves.
        let gone = span(u, 2.4, 2.9);
        if gone > 0. && gone < 1. {
            scene_items.push(
                place(&PUFF)
                    .at(side * 36., -5. - 4. * gone, 5.)
                    .size(pop(gone * 2.) * (1. - gone)),
            );
        }
    }
    let mut pose = idle(t);
    pose.squash += 0.2 * effort - 0.15 * burst;
    pose.x = 0.8 * effort * wave(t, 0.1);
    pose.roll = 0.12 * lean;
    pose.eyes = if effort > 0.2 {
        Eyes::Closed
    } else if burst > 0.4 {
        Eyes::Wide
    } else if watch != 0. && pose.eyes == Eyes::OPEN {
        Eyes::look(watch as f32 * 0.8, 0.4)
    } else {
        pose.eyes
    };
    Scene::new(pose).with_all(scene_items)
}

/// It tosses an envelope to a helper, who walks away with it.
fn handoff(t: f64, f: &Figure) -> Scene {
    let mx = -14.;
    let hx = path(t, 33., &[(0., 1.2, 15.), (3., 4.6, 33.)]);
    let hsize = pop(span(t, 0., 0.3)) * (1. - ease(span(t, 4.4, 4.7)));
    let walking = t < 1.2 || (3.0..4.6).contains(&t);
    let hyaw = -0.8 + 0.6 * ease(span(t, 1.1, 1.4)) + 1.0 * ease(span(t, 2.7, 3.));
    let (catch, _) = hop(span(t, 2.25, 2.75));
    let (bob, step) = stride(t);
    let hy = -catch * 6. + if walking { bob } else { 0. };
    let toss = span(t, 1.6, 2.3);
    let above = [mx, f.top - 9. + wave(t, 2.)];
    let carried = [hx, hy - 17.];
    let (ex, ey, esize, eyaw) = if t < 1.6 {
        (above[0], above[1], 1., 0.)
    } else if t < 2.3 {
        let u = ease(toss);
        (
            lerp(above[0], carried[0], u),
            lerp(above[1], carried[1], u) - 14. * (PI * toss).sin(),
            1.,
            TAU * u,
        )
    } else if t < 4.7 {
        (carried[0], carried[1], hsize, 0.)
    } else {
        (above[0], above[1], pop(span(t, 4.9, 5.4)), 0.)
    };
    let bye = (PI * span(t, 3., 4.4)).sin();
    let mut pose = idle(t);
    pose.x = mx;
    pose.roll = 0.2 * (PI * span(t, 1.4, 2.)).sin() + 0.12 * bye * wave(t, 0.5);
    pose.yaw = 0.3;
    pose.squash += 0.1 * (PI * span(t, 1.5, 1.8)).sin();
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if (1.6..2.3).contains(&t) {
        Eyes::Focused
    } else if (2.3..4.6).contains(&t) {
        Eyes::Happy
    } else if (4.7..5.5).contains(&t) {
        Eyes::look(0., -1.)
    } else {
        Eyes::look(1., 0.3)
    };
    Scene::new(pose)
        .with(helper(hx, hy, 0., hyaw, walking && step).size(hsize))
        .with(
            place(&ENVELOPE)
                .at(ex, ey, 3.)
                .yaw(eyaw)
                .roll(if t > 2.3 && t < 4.7 { hyaw * 0.2 } else { 0. })
                .size(0.85 * esize),
        )
}

/// It conducts three helpers with a baton; each one sings on its beat.
fn conductor(t: f64, _f: &Figure) -> Scene {
    const SINGERS: [f64; 3] = [6., 20., 34.];
    const COLORS: [u32; 3] = [0xff7ab6, 0x79c0ff, 0x7ee787];
    let beats = t * 2.;
    let beat = beats.floor() as i32;
    let v = beats - beat as f64;
    let who = beat.rem_euclid(3) as usize;
    let before = (beat - 1).rem_euclid(3) as usize;
    let grip: [f64; 3] = [-10., -19., 7.];
    let aim = |k: usize| (-11. - grip[1]).atan2(SINGERS[k] - grip[0]);
    let swing = ease(span(v, 0., 0.4));
    let angle = lerp(aim(before), aim(who), swing) - 1.1 * (PI * swing).sin();
    let mut pose = idle(t);
    pose.x = -24.;
    pose.yaw = 0.4;
    pose.squash += 0.07 * (PI * v).sin();
    pose.roll = 0.08 * (PI * swing).sin();
    if pose.eyes != Eyes::Blink {
        pose.eyes = if beat.rem_euclid(6) < 3 {
            Eyes::Closed
        } else {
            Eyes::Happy
        };
    }
    let mut scene = Scene::new(pose).with(place(&BATON).at(grip[0], grip[1], grip[2]).roll(angle));
    for (k, &x) in SINGERS.iter().enumerate() {
        // Beats since its last cue: it has two cues in a loop.
        let since = [k, k + 3]
            .iter()
            .map(|&b| (beats - b as f64).rem_euclid(6.))
            .fold(f64::MAX, f64::min);
        let (height, _) = hop(span(since, 0.3, 1.1));
        scene = scene.with(helper(x, -height * 6., -2., -0.35, height > 0.5).size(0.9));
        let age = since * 0.5 - 0.2;
        if (0. ..0.9).contains(&age) {
            scene = scene.with(
                place(&NOTE)
                    .at(x + 2. * (age * 7.).sin(), -17. - 14. * age, 2.)
                    .size(0.85 * pop(age / 0.15) * (1. - span(age, 0.6, 0.9)))
                    .tint(COLORS[k]),
            );
        }
    }
    scene
}

/// It shouts orders through a megaphone, and a far helper jumps to it.
fn megaphone(t: f64, _f: &Figure) -> Scene {
    let inhale = ease(span(t, 0., 0.6)) * (1. - ease(span(t, 0.6, 0.75)));
    let shout = span(t, 0.65, 0.75) * (1. - span(t, 1.85, 2.));
    let mut pose = idle(t);
    pose.x = -20. + 0.7 * shout * wave(t, 0.1);
    pose.yaw = 0.35;
    pose.squash += -0.12 * inhale + 0.08 * shout;
    pose.roll = -0.1 * inhale + 0.12 * shout;
    pose.talk = shout > 0.5;
    pose.eyes = if inhale > 0.1 {
        Eyes::Closed
    } else if shout > 0.5 {
        Eyes::Focused
    } else if (2.0..2.8).contains(&t) {
        Eyes::Happy
    } else {
        pose.eyes
    };
    let tilt = -0.12 - 0.08 * shout * wave(t, 0.1).abs();
    let mut scene = Scene::new(pose).with(place(&MEGAPHONE).at(12., -16., 3.).roll(tilt).held());
    let mouth = [-20. + 26. * 0.35f64.cos(), -18.];
    for j in 0..6 {
        let u = (t - 0.75 - 0.2 * j as f64) / 0.8;
        if !(0. ..1.).contains(&u) {
            continue;
        }
        scene = scene.with(
            place(&SOUND)
                .at(mouth[0] + 22. * u, mouth[1] + 2. * u, -2.)
                .size((0.6 + 0.9 * u) * (1. - span(u, 0.8, 1.))),
        );
    }
    // The helper leans back in the blast, then jumps to it.
    let blast = (PI * span(t, 1., 2.)).sin();
    let (height, _) = hop(span(t, 2.05, 2.6));
    let exclaim = pop(span(t, 2.1, 2.35)) * (1. - span(t, 2.7, 2.95));
    scene
        .with(
            helper(32., -height * 7., -2., -0.4, height > 0.3)
                .roll(0.22 * blast + 0.05 * blast * wave(t, 0.1)),
        )
        .with(
            place(&EXCLAIM)
                .at(32., -24. - height * 7., 0.)
                .size(exclaim),
        )
}

/// A pencil ticks off a checklist, then the board flips to a fresh page.
fn checklist(t: f64, _f: &Figure) -> Scene {
    const TICKS: [f64; 3] = [0.9, 1.9, 2.9];
    let board = [16., -18., 4.];
    let flip = ease(span(t, 4.4, 5.2));
    let rows = [-3.9, 1.3, 6.5];
    let bx = board[0] - 3.9;
    let rest = [board[0] + 11., board[1] - 9.];
    let mut xs = vec![];
    let mut ys = vec![];
    for (r, &at) in TICKS.iter().enumerate() {
        let by = board[1] + rows[r];
        xs.extend([
            (at - 0.45, at - 0.1, bx),
            (at - 0.1, at, bx + 1.5),
            (at, at + 0.2, bx + 5.),
        ]);
        ys.extend([
            (at - 0.45, at - 0.1, by),
            (at - 0.1, at, by + 1.5),
            (at, at + 0.2, by - 4.),
        ]);
    }
    xs.push((3.2, 3.6, rest[0]));
    ys.push((3.2, 3.6, rest[1]));
    let (px, py) = (path(t, rest[0], &xs), path(t, rest[1], &ys));
    let (height, squash) = hop(span(t, 3.4, 4.0));
    let mut pose = idle(t);
    pose.x = -10.;
    pose.yaw = 0.3;
    pose.y = -height * 8.;
    pose.squash += squash;
    pose.pitch = TICKS
        .iter()
        .map(|&at| 0.15 * (PI * span(t, at - 0.1, at + 0.3)).sin())
        .sum();
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if (0.4..3.3).contains(&t) {
        Eyes::Focused
    } else if (3.3..4.3).contains(&t) {
        Eyes::Happy
    } else if (4.3..5.3).contains(&t) {
        Eyes::Wide
    } else {
        Eyes::look(1., 0.2)
    };
    let spin = TAU * flip;
    let mut scene = Scene::new(pose)
        .with(place(&CLIPBOARD).at(board[0], board[1], board[2]).yaw(spin))
        .with(
            place(&PENCIL)
                .at(px, py, board[2] + 4.)
                .roll(2.24)
                .size(0.8),
        );
    for (r, &at) in TICKS.iter().enumerate() {
        let (s, c) = spin.sin_cos();
        let (ox, oz) = (-3.9, 2.5);
        let size = 0.6 * pop(span(t, at + 0.05, at + 0.3)) * if flip < 0.5 { 1. } else { 0. };
        scene = scene.with(
            place(&CHECK)
                .at(
                    board[0] + c * ox + s * oz,
                    board[1] + rows[r],
                    board[2] - s * ox + c * oz,
                )
                .yaw(spin)
                .size(size),
        );
    }
    let cheer = span(t, 3.4, 4.2);
    if cheer > 0. && cheer < 1. {
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + 0.4 + cheer * 1.5;
            let r = 14. + 4. * cheer;
            scene = scene.with(
                place(&SPARK)
                    .at(board[0] + a.cos() * r, board[1] + a.sin() * r, 8.)
                    .size(pop(cheer * 3.) * (1. - cheer)),
            );
        }
    }
    scene
}

/// It throws paper planes one by one: a glide, a loop, and one to the left.
fn planes(t: f64, f: &Figure) -> Scene {
    const THROWS: [f64; 3] = [0.7, 2.7, 4.7];
    let facing = 1. - 2. * ease(span(t, 3.4, 4.)) + 2. * ease(span(t, 5.4, 6.));
    let mx = -4.;
    let mut pose = idle(t);
    pose.x = mx;
    pose.yaw = 0.45 * facing;
    let (mut wind, mut lunge) = (0., 0.);
    for &at in &THROWS {
        wind += ease(span(t, at - 0.6, at - 0.1)) * (1. - ease(span(t, at - 0.1, at)));
        lunge += (PI * span(t, at - 0.1, at + 0.35)).sin();
    }
    pose.roll = facing * (-0.15 * wind + 0.2 * lunge);
    pose.squash += 0.12 * wind - 0.12 * lunge;
    let mut scene_items = Vec::new();
    let mut follow = None;
    for (k, &at) in THROWS.iter().enumerate() {
        let side = if k == 2 { -1. } else { 1. };
        let u = (t - at + 0.6).rem_euclid(6.);
        if u >= 3. {
            continue;
        }
        let launch = [mx + side * 10., f.top + 4.];
        if u < 0.6 {
            let lift = -2. * wind;
            scene_items.push(
                place(&PLANE)
                    .at(mx + side * 4. - side * 3. * wind, f.top - 5. + lift, 2.)
                    .yaw(if side < 0. { PI } else { 0. })
                    .roll(-0.3)
                    .size(pop(span(u, 0., 0.25))),
            );
            continue;
        }
        let s = (u - 0.6) / 2.4;
        let at_s = |s: f64| -> [f64; 2] {
            let [x, y] = match k {
                0 => curve([0., 0.], [14., -20.], [32., -10.], s),
                1 => [
                    26. * s + 8. * (TAU * s).sin(),
                    -8. * (1. - (TAU * s).cos()) - 5. * s,
                ],
                _ => curve([0., 0.], [-12., -26.], [-24., -14.], s),
            };
            [launch[0] + x, launch[1] + y]
        };
        let [x, y] = at_s(s);
        let [ax, ay] = at_s(s - 0.01);
        let [bx, by] = at_s(s + 0.01);
        let (dx, dy) = (bx - ax, by - ay);
        let (yaw, roll) = if k == 2 {
            (PI, dy.atan2(-dx))
        } else {
            (0., dy.atan2(dx))
        };
        let size = (1. - 0.45 * s) * (1. - span(s, 0.85, 1.));
        scene_items.push(place(&PLANE).at(x, y, 2.).yaw(yaw).roll(roll).size(size));
        if s < 0.7 {
            follow = Some(((x - mx) / 20., (y - f.eyes) / 20.));
        }
    }
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if wind > 0.3 {
        Eyes::Focused
    } else if lunge > 0.5 {
        Eyes::Wide
    } else if let Some((x, y)) = follow {
        Eyes::look(x.clamp(-1., 1.) as f32, y.clamp(-1., 1.) as f32)
    } else {
        pose.eyes
    };
    Scene::new(pose).with_all(scene_items)
}

/// It juggles three boxes on its head, then tosses each one to a helper.
fn juggle(t: f64, f: &Figure) -> Scene {
    const HELPERS: [f64; 2] = [-33., 33.];
    const TOSS: [f64; 3] = [3.85, 4.25, 4.65];
    const TO: [usize; 3] = [1, 0, 1];
    const STACK: [f64; 3] = [0., 0., 1.];
    const SIZE: f64 = 0.5;
    let high = 13. * 1.3 * SIZE;
    let head = f.top - 1. - high / 2.;
    let shrink = 1. - ease(span(t, 5.45, 5.85));
    // Each helper hops when a box lands on it.
    let catch = |h: usize| -> f64 {
        (0..3)
            .filter(|&j| TO[j] == h)
            .map(|j| hop(span(t, TOSS[j] + 0.6, TOSS[j] + 0.95)).0)
            .fold(0., f64::max)
    };
    let mut scene_items = Vec::new();
    for (h, &x) in HELPERS.iter().enumerate() {
        let lift = catch(h) * 4.;
        scene_items.push(helper(
            x,
            -lift,
            0.,
            if x < 0. { 0.5 } else { -0.5 },
            lift > 1.,
        ));
    }
    let mut look = 0.;
    for j in 0..3 {
        let start = 0.25 + 0.4 * j as f64;
        let size = SIZE * pop(span(t, start - 0.25, start)) * shrink;
        if size <= 0. {
            continue;
        }
        let side = HELPERS[TO[j]].signum();
        // The box's middle, and its turn.
        let (x, y, roll) = if t < TOSS[j] {
            let u = ((t - start) / 1.2).max(0.);
            let lobe = if (u.floor() as i32 + j as i32) % 2 == 0 {
                1.
            } else {
                -1.
            };
            let u = u.fract();
            (
                lobe * 9. * (PI * u).sin(),
                head - 13. * 4. * u * (1. - u),
                lobe * PI * u,
            )
        } else {
            let w = span(t, TOSS[j], TOSS[j] + 0.6);
            let hx = HELPERS[TO[j]];
            let top = -9.3 - catch(TO[j]) * 4. - STACK[j] * high - high / 2.;
            if w < 1. {
                look = side;
            }
            (
                lerp(0., hx, w),
                lerp(head, top, w) - 12. * (PI * w).sin(),
                side * TAU * ease(w),
            )
        };
        // The crate's origin is the middle of its bottom.
        let (ox, oy) = turn(0., high / 2., roll);
        scene_items.push(place(&CRATE).at(x + ox, y + oy, 2.).roll(roll).size(size));
    }
    let hits = t > 0.5 && t < 4.75;
    let v = ((t - 0.25) * 2.5).rem_euclid(1.);
    let bump = if hits { (1. - v / 0.25).max(0.) } else { 0. };
    let mut pose = idle(t);
    pose.squash += 0.12 * bump;
    pose.roll = TOSS
        .iter()
        .zip(TO)
        .map(|(&at, h)| HELPERS[h].signum() * 0.18 * (PI * span(t, at - 0.1, at + 0.3)).sin())
        .sum();
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if look != 0. {
        Eyes::look(look as f32, 0.)
    } else if (5.2..5.8).contains(&t) {
        Eyes::Happy
    } else {
        Eyes::look(0., -1.)
    };
    Scene::new(pose).with_all(scene_items)
}

/// A pigeon on its head flies off with a letter and comes back for more.
fn pigeon(t: f64, f: &Figure) -> Scene {
    let (height, squash) = hop(span(t, 0.9, 1.4));
    let bye = (PI * span(t, 1.4, 3.3)).sin();
    let mut pose = idle(t);
    pose.y = -height * 7.;
    pose.squash += squash + 0.12 * (PI * span(t, 5.65, 5.95)).sin();
    pose.roll = 0.12 * bye * wave(t, 0.6);
    let perch = [2., f.top - 5.4 + pose.y];
    let out = span(t, 1.15, 3.3);
    let back = span(t, 4.3, 5.7);
    let (at, size, flying) = if t < 1.15 || t >= 5.7 {
        (perch, 1., false)
    } else if t < 3.3 {
        let p = curve(perch, [26., -32.], [34., -50.], ease(out));
        (p, (1. - 0.6 * ease(out)) * (1. - span(out, 0.85, 1.)), true)
    } else if t < 4.3 {
        (perch, 0., false)
    } else {
        let p = curve([-36., -50.], [-14., -50.], perch, ease(back));
        (p, (0.4 + 0.6 * ease(back)) * span(back, 0., 0.15), true)
    };
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if bye > 0.2 {
        Eyes::Happy
    } else if (3.3..4.3).contains(&t) {
        Eyes::look(-0.7, -1.)
    } else if flying {
        Eyes::look(((at[0] - 2.) / 20.).clamp(-1., 1.) as f32, -1.)
    } else {
        Eyes::look(0.3, -1.)
    };
    let flap = -0.35 - 0.95 * (0.5 + 0.5 * (TAU * t / 0.3).sin());
    let nod = if flying {
        0.
    } else {
        0.15 * (TAU * t / 0.75).sin().max(0.)
    };
    let letter = if t < 3.3 {
        size
    } else {
        pop(span(t, 5.65, 5.95))
    };
    let mut scene = Scene::new(pose)
        .with(
            place(&BIRD)
                .at(at[0], at[1], 3.)
                .roll(nod - if flying { 0.15 } else { 0. })
                .size(size),
        )
        .with(
            place(&ENVELOPE)
                .at(at[0], at[1] + 9. * size, 5.)
                .size(0.45 * letter),
        );
    if flying {
        for yaw in [0., PI] {
            scene = scene.with(
                place(&WING)
                    .at(at[0] - 0.5, at[1] - 2.5 * size, 3.)
                    .yaw(yaw)
                    .pitch(flap)
                    .size(size),
            );
        }
    }
    scene
}

/// It talks into a walkie-talkie; a helper far off hears it and calls back.
fn walkie(t: f64, _f: &Figure) -> Scene {
    let talking = (0.3..2.3).contains(&t);
    let listening = (2.9..4.3).contains(&t);
    let (height, squash) = hop(span(t, 4.5, 5.1));
    let mut pose = idle(t);
    pose.x = -16.;
    pose.yaw = 0.3;
    pose.y = -height * 8.;
    pose.squash += squash;
    pose.pitch = 0.15 * ((PI * span(t, 3.2, 3.6)).sin() + (PI * span(t, 3.8, 4.2)).sin());
    if talking {
        pose.talk = (t / 0.15) as i32 % 2 == 1;
        pose.roll = 0.05 * wave(t, 0.5);
    }
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if talking {
        Eyes::Focused
    } else if (4.5..5.3).contains(&t) {
        Eyes::Happy
    } else {
        Eyes::look(1., 0.)
    };
    let shake = if talking { 0.05 * wave(t, 0.1) } else { 0. };
    let roll = -0.2 + shake;
    let base = [pose.x + 21., -15. + pose.y];
    let (tx, ty) = turn(2.6, -14.3, roll);
    let tip = [base[0] + tx, base[1] + ty];
    let led = if talking && (t * 5.) as i32 % 2 == 0 {
        0xff5a5a
    } else if listening && (t * 5.) as i32 % 2 == 0 {
        0x7ee787
    } else {
        0x4a5262
    };
    let far = [34., -15.];
    let (got, _) = hop(span(t, 1.3, 1.8));
    let calls = listening && (t * 4.) as i32 % 2 == 0;
    let mut scene = Scene::new(pose)
        .with(place(&WALKIE).at(base[0], base[1], 5.).roll(roll))
        .with(place(&GLOW_BIT).at(tip[0], tip[1] - 1., 5.).tint(led))
        .with(helper(far[0], -got * 6., -4., -0.5, calls));
    // Out to the helper, then back.
    for (start, from, to) in [(0.5, tip, far), (2.9, far, tip)] {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        for j in 0..4 {
            let u = (t - start - 0.4 * j as f64) / 0.8;
            if !(0. ..1.).contains(&u) {
                continue;
            }
            scene = scene.with(
                place(&SOUND)
                    .at(from[0] + dx * u, from[1] + dy * u, 2.)
                    .roll(dy.atan2(dx))
                    .size((0.8 + 0.6 * u) * (1. - span(u, 0.85, 1.))),
            );
        }
    }
    scene
}

/// It floats atop an org chart; orders go down and results come back up.
fn chart(t: f64, _f: &Figure) -> Scene {
    const TEAM: [f64; 3] = [-28., 0., 28.];
    let (top, bar, foot) = (-26., -18., -12.);
    let grow = |a: f64, b: f64, c: f64, d: f64| ease(span(t, a, b)) * (1. - ease(span(t, c, d)));
    let trunk = grow(0.2, 0.5, 5.6, 5.85);
    let arms = grow(0.5, 1., 5.2, 5.6);
    let drops = grow(1., 1.25, 5., 5.2);
    let (height, squash) = hop(span(t, 4.4, 5.));
    let order = (PI * span(t, 1.8, 2.1)).sin();
    let mut pose = idle(t);
    pose.size = 0.68;
    pose.y = top - height * 6. + wave(t, 3.);
    pose.squash += squash + 0.12 * order;
    pose.talk = order > 0.3;
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if (4.4..5.).contains(&t) {
        Eyes::Happy
    } else if order > 0.3 {
        Eyes::Focused
    } else {
        Eyes::look(0., 1.)
    };
    let mut scene = Scene::new(pose);
    scene.shadow = false;
    let dot = |x: f64, y: f64, size: f64| place(&BIT).at(x, y, 0.).size(size).tint(0xc9d1dc);
    for i in 0..4 {
        let show = (trunk * 4. - i as f64).clamp(0., 1.);
        scene = scene.with(dot(0., top + 1. + 2. * i as f64, show));
    }
    for i in 1..=14 {
        let show = (arms * 14. - i as f64 + 1.).clamp(0., 1.);
        for side in [-1., 1.] {
            scene = scene.with(dot(side * 2. * i as f64, bar, show));
        }
    }
    for &x in &TEAM {
        for i in 1..=2 {
            let show = (drops * 2. - i as f64 + 1.).clamp(0., 1.);
            scene = scene.with(dot(x, bar + 2. * i as f64, show));
        }
    }
    // Along the lines from the top to helper `k`, as `u` goes 0 to 1.
    let along = |k: usize, u: f64| -> [f64; 2] {
        let x = TEAM[k];
        let total = (bar - top) + x.abs() + (foot - bar);
        let d = u * total;
        if d < bar - top {
            [0., top + d]
        } else if d < bar - top + x.abs() {
            [x.signum() * (d - (bar - top)), bar]
        } else {
            [x, bar + d - (bar - top) - x.abs()]
        }
    };
    for (k, &x) in TEAM.iter().enumerate() {
        let born = 1.25 + if k == 1 { 0. } else { 0.15 };
        let size = pop(span(t, born, born + 0.3)) * (1. - ease(span(t, 4.8, 5.)));
        let (jump, _) = hop(span(t, 2.8, 3.3));
        scene = scene.with(helper(x, -jump * 5., 0., -x.signum() * 0.3, jump > 0.3).size(size));
        for (from, to, color, up) in [(2., 2.8, 0xffe14d, false), (3.6, 4.4, 0x7ee787, true)] {
            let u = span(t, from, to);
            if u <= 0. || u >= 1. {
                continue;
            }
            let [px, py] = along(k, if up { 1. - u } else { u });
            scene = scene.with(place(&GLOW_BIT).at(px, py, 1.).size(1.4).tint(color));
        }
    }
    scene
}

// The props.

/// A helper, a little cube bot in the mascot's colour with an antenna, 11
/// wide and 14 high; its origin is the middle of its feet.
fn helper_prop(step: bool) -> Prop {
    let mut k = Kit::new(&[
        Ink::Body(0.),
        Ink::Fixed(0x1d2326),
        Ink::Glow(0x7ee787),
        Ink::Body(-0.25),
    ]);
    k.block([-3, -6, -2], [3, -2, 2], 0);
    k.clear([-3, -6, -2], [-3, -6, 2])
        .clear([3, -6, -2], [3, -6, 2]);
    k.block([-2, -5, 2], [-2, -4, 2], 1)
        .block([1, -5, 2], [1, -4, 2], 1);
    let feet = if step { [-3, 1] } else { [-2, 2] };
    for x in feet {
        k.block([x, -1, -1], [x + if step { 1 } else { 0 }, -1, 1], 3);
    }
    k.block([0, -8, 0], [0, -7, 0], 3).dot([0, -9, 0], 2);
    k.build(1.55, [-0.5, -0.5, 0.])
}

static HELPER: LazyLock<Prop> = LazyLock::new(|| helper_prop(false));
static HELPER_STEP: LazyLock<Prop> = LazyLock::new(|| helper_prop(true));

/// A conductor's baton along x, 14 long: a cork grip at its origin and a
/// white stick.
static BATON: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xf5f6fa), Ink::Fixed(0xc8955c)]);
    k.rod([3., 0., 0.], [12., 0., 0.], 0.5, 0);
    k.blob([1.5, 0., 0.], [1.8, 1., 1.], 1);
    k.build(1.15, [0., 0., 0.])
});

/// A sound arc that gives light, 7 high, bulging to +x; its origin is the
/// middle of the arc.
static SOUND: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xfff2a8)]);
    for x in 0i32..=7 {
        for y in -7i32..=7 {
            let d = ((x * x + y * y) as f64).sqrt();
            if (d - 5.).abs() <= 0.65 && (y as f64).abs() <= x as f64 * 1.3 {
                k.dot([x, y, 0], 0);
            }
        }
    }
    k.build(1.2, [5., 0., 0.])
});

/// A megaphone along x, 15 long: the mouthpiece at its origin and the bell
/// to +x.
static MEGAPHONE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xff6b4a),
        Ink::Fixed(0xf5f6fa),
        Ink::Fixed(0x40464f),
    ]);
    for x in 0..=9 {
        let r = 1.6 + x as f64 * 0.42;
        k.disc(
            [x as f64, 0., 0.],
            Axis::X,
            r,
            0.5,
            if x == 9 || x == 4 { 1 } else { 0 },
        );
    }
    k.block([-2, -1, -1], [-1, 1, 1], 2);
    k.block([2, 2, -1], [3, 5, 1], 2);
    k.build(1.3, [0., 0., 0.])
});

/// A clipboard, 13 wide and 18 high, with a clip and three rows of boxes;
/// its origin is its middle.
static CLIPBOARD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xb5814c),
        Ink::Fixed(0xf6f3ea),
        Ink::Fixed(0xb4bcc6),
        Ink::Fixed(0x4d5563),
        Ink::Fixed(0xa6adbb),
    ]);
    k.block([-6, -8, -1], [6, 9, -1], 0);
    k.block([-5, -6, 0], [5, 8, 0], 1);
    k.block([-3, -9, 0], [3, -7, 1], 2);
    for y in [-4, 0, 4] {
        k.block([-4, y, 1], [-2, y + 2, 1], 3);
        k.clear([-3, y + 1, 1], [-3, y + 1, 1]);
        k.block([0, y + 1, 1], [4, y + 1, 1], 4);
    }
    k.build(1.3, [0., 0., 0.])
});

/// A pigeon seen from the side, its beak to +x, 23 long; its origin is the
/// middle of its body. The wings go on with [`WING`].
static BIRD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xc3c9d4),
        Ink::Fixed(0x8790a3),
        Ink::Fixed(0xff9f43),
        Ink::Fixed(0x1d2326),
        Ink::Fixed(0x7fc8a9),
    ]);
    k.blob([0., 0., 0.], [4., 2.6, 2.4], 0);
    k.block([-7, -1, -1], [-4, 0, 1], 1);
    k.ball([4., -2.5, 0.], 2., 0);
    k.paint(4, |[x, y, _]| (2..=3).contains(&x) && (-1..=0).contains(&y));
    k.paint(1, |[x, y, _]| (-3..=1).contains(&x) && y <= -2);
    k.block([6, -3, 0], [7, -2, 0], 2);
    k.dot([5, -3, 2], 3);
    k.dot([-1, 3, 0], 2).dot([1, 3, 0], 2);
    k.build(1.55, [0., 0., 0.])
});

/// A wing, 9 wide and 11 long, flat, out to +z from its origin: a pitch
/// flaps it.
static WING: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc3c9d4), Ink::Fixed(0x8790a3)]);
    for z in 0..=6 {
        let back = if z >= 4 { z - 3 } else { 0 };
        k.block(
            [-3 - back, 0, z],
            [2 - back / 2, 0, z],
            if z >= 5 { 1 } else { 0 },
        );
    }
    k.build(1.55, [0., 0., -0.5])
});

/// A walkie-talkie, 7 wide and 12 high, with an antenna up from its top
/// right; its origin is its middle.
static WALKIE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x3a4250),
        Ink::Fixed(0x8b93a3),
        Ink::Fixed(0xffcf40),
        Ink::Fixed(0x1f242c),
    ]);
    k.block([-3, -5, -1], [3, 6, 1], 0);
    k.paint(1, |[x, y, z]| {
        z == 1 && (y == 1 || y == 3 || y == 5) && x.abs() <= 2
    });
    k.paint(2, |[x, y, z]| {
        z == 1 && (-4..=-2).contains(&y) && x.abs() <= 2
    });
    k.block([2, -11, 0], [2, -6, 0], 3);
    k.dot([-2, -6, 0], 1);
    k.build(1.3, [0., 0., 0.])
});
