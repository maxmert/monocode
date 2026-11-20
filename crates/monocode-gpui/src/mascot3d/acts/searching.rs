//! Searching: the mascot hunts for something: through a glass, in the dark,
//! in the dirt and in the files.
use super::{Act, bounce, ease, ease_in, ease_out, hop, idle, lerp, pop, random, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{BIT, EXCLAIM, GLOW_BIT, MAGNIFIER, SHEET, SPARK};
use crate::mascot3d::{Eyes, Figure, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "big eye",
        length: 6.,
        play: big_eye,
    },
    Act {
        name: "flashlight",
        length: 6.,
        play: flashlight,
    },
    Act {
        name: "radar",
        length: 3.,
        play: radar,
    },
    Act {
        name: "binoculars",
        length: 6.,
        play: binoculars,
    },
    Act {
        name: "digging",
        length: 3.,
        play: dig,
    },
    Act {
        name: "detective",
        length: 6.,
        play: detective,
    },
    Act {
        name: "sonar",
        length: 6.,
        play: sonar,
    },
    Act {
        name: "stargazing",
        length: 6.,
        play: telescope,
    },
    Act {
        name: "file drawer",
        length: 3.,
        play: drawer,
    },
    Act {
        name: "compass",
        length: 6.,
        play: compass,
    },
];

/// The eyes look at (x, y), unless they blink.
fn gaze(eyes: Eyes, x: f64, y: f64) -> Eyes {
    if eyes == Eyes::OPEN {
        Eyes::look(x as f32, y as f32)
    } else {
        eyes
    }
}

/// A value through keyframes `(time, value)`, eased from one to the next.
/// It holds the first value before the first key and the last after the
/// last.
fn track(t: f64, keys: &[(f64, f64)]) -> f64 {
    let mut value = keys[0].1;
    for pair in keys.windows(2) {
        let ((t0, v0), (t1, v1)) = (pair[0], pair[1]);
        if t >= t0 {
            value = lerp(v0, v1, ease(span(t, t0, t1)));
        }
    }
    value
}

/// A point `local` on a face at `at`, turned by `yaw` and `pitch` as an item
/// turns, on the stage.
fn on(at: [f64; 3], yaw: f64, pitch: f64, local: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = local;
    let (sp, cp) = pitch.sin_cos();
    let (y, z) = (cp * y + sp * z, -sp * y + cp * z);
    let (sy, cy) = yaw.sin_cos();
    let (x, z) = (cy * x + sy * z, -sy * x + cy * z);
    [at[0] + x, at[1] + y, at[2] + z]
}

/// It holds a magnifier to one eye; a giant eye looks around in the glass.
fn big_eye(t: f64, f: &Figure) -> Scene {
    let up = ease_out(span(t, 0.2, 0.7)) * (1. - ease_in(span(t, 5.3, 5.8)));
    // Left, right, down, at the viewer, up, and back.
    let keys_x = [
        (0.7, 0.),
        (1., -1.),
        (1.6, -1.),
        (1.9, 1.),
        (2.5, 1.),
        (2.8, 0.),
        (4.4, 0.),
    ];
    let keys_y = [
        (2.5, 0.),
        (2.8, 1.),
        (3.3, 1.),
        (3.5, 0.),
        (4.4, 0.),
        (4.6, -1.),
        (5.1, -1.),
    ];
    let (lx, ly) = (
        track(t, &keys_x),
        track(t, &keys_y) * (1. - span(t, 5.1, 5.4)),
    );
    // It leans in close to the viewer for a good look.
    let close = ease(span(t, 3.4, 3.7)) * (1. - ease(span(t, 4.2, 4.5)));
    let mut pose = idle(t);
    pose.yaw = 0.25 * lx;
    pose.roll = 0.06 * lx;
    pose.pitch = 0.08 * ly.max(0.);
    pose.z = 8. * close;
    pose.x = -2.;
    if up > 0.5 {
        pose.eyes = Eyes::Focused;
    }
    let rest = [16., -17., 9.];
    let lens = [f.eyes_x + 6., f.eyes, f.front + 2.5];
    let at = [0, 1, 2].map(|i| lerp(rest[i], lens[i], up));
    let mut scene = Scene::new(pose).with(
        place(&MAGNIFIER)
            .at(at[0], at[1], at[2])
            .roll(-0.3 * (1. - up))
            .size(1.5)
            .held(),
    );
    if up > 0.6 {
        let blink = (3.9..4.02).contains(&t);
        scene = scene.with(
            place(if blink { &EYE_LID } else { &EYE_WHITE })
                .at(at[0], at[1], at[2] + 1.5)
                .size(1.5)
                .held(),
        );
        if !blink {
            scene = scene.with(
                place(&EYE_PUPIL)
                    .at(at[0] + 2.6 * lx, at[1] + 2.6 * ly, at[2] + 3.)
                    .size(1.5)
                    .held(),
            );
        }
    }
    scene
}

/// It sweeps a flashlight beam to the left, then to the right, and finds a gem.
fn flashlight(t: f64, f: &Figure) -> Scene {
    let facing = track(t, &[(0., -1.), (2.6, -1.), (3.1, 1.), (5.5, 1.), (6., -1.)]);
    // The beam sweeps down and up, and stops on the find at 3.9 s.
    let tilt = track(
        t,
        &[
            (0., 0.05),
            (1.2, 0.35),
            (2.4, -0.05),
            (3.2, -0.05),
            (3.9, 0.35),
            (5., 0.35),
            (5.5, 0.05),
        ],
    );
    let found = span(t, 3.9, 4.1) * (1. - span(t, 4.9, 5.1));
    let (y, squash) = hop(span(t, 4., 4.5));
    let mut pose = idle(t);
    pose.yaw = 0.8 * facing;
    pose.y = -5. * y;
    pose.squash += squash;
    pose.eyes = if found > 0. && t < 4.5 {
        Eyes::Wide
    } else if found > 0. {
        Eyes::Happy
    } else {
        gaze(pose.eyes, facing, tilt)
    };
    // The light, held in front: it points ahead, a little more to the side
    // than the face, and down by `tilt`.
    let aside = 0.45 * facing;
    let hand = [5. * facing, (f.eyes + 7.).min(-15.), f.front + 3.];
    let (s, c) = tilt.sin_cos();
    let ahead = |d: f64| {
        [
            hand[0] + d * aside.sin() * c,
            hand[1] + d * s,
            hand[2] + d * aside.cos() * c,
        ]
    };
    let lens = ahead(7.4);
    let mut scene = Scene::new(pose)
        .with(
            place(&TORCH)
                .at(hand[0], hand[1], hand[2])
                .yaw(aside - PI / 2.)
                .roll(tilt)
                .held(),
        )
        .with(
            place(&BEAM)
                .at(lens[0], lens[1], lens[2])
                .yaw(aside - PI / 2.)
                .roll(tilt)
                .held(),
        );
    if found > 0. {
        // The find lies where the beam ends.
        let end = ahead(29.4);
        scene = scene
            .with(
                place(&GEM)
                    .at(end[0], end[1] - 2., end[2])
                    .yaw(t * TAU / 3.)
                    .size(pop(found) * 1.1)
                    .held(),
            )
            .with(
                place(&EXCLAIM)
                    .at(0., f.top - 9., 0.)
                    .size(pop(span(t, 3.95, 4.3)) * (1. - span(t, 4.85, 5.05)))
                    .held(),
            );
    }
    scene
}

/// It watches a radar screen: the arm sweeps round, and blips light up.
fn radar(t: f64, _: &Figure) -> Scene {
    let at = [18., -19., 8.];
    let (yaw, pitch, size) = (-0.45, -0.3, 1.15);
    let sweep = t / 3. * TAU;
    let mut scene = Scene::new(Default::default())
        .with(place(&STAND).at(at[0], 0., at[2] - 3.))
        .with(
            place(&RADAR)
                .at(at[0], at[1], at[2])
                .yaw(yaw)
                .pitch(pitch)
                .size(size),
        );
    let arm = on(at, yaw, pitch, [0., 0., size]);
    for (k, color) in [0x7dff9b, 0x46c96b, 0x2b8a4a].into_iter().enumerate() {
        scene = scene.with(
            place(&RADAR_ARM)
                .at(arm[0], arm[1], arm[2])
                .yaw(yaw)
                .pitch(pitch)
                .roll(sweep - 0.18 * k as f64)
                .size(size)
                .tint(color),
        );
    }
    // Three blips light up as the arm passes, and fade.
    let mut last = 1.;
    for (a, r) in [(0.9, 6.), (2.6, 4.), (4.4, 7.)] {
        let since = (sweep - a).rem_euclid(TAU) / TAU;
        last = f64::min(last, since);
        let p = on(
            at,
            yaw,
            pitch,
            [r * a.sin() * size, -r * a.cos() * size, size],
        );
        scene = scene.with(
            place(&GLOW_BIT)
                .at(p[0], p[1], p[2])
                .size(1.7 * (1. - span(since, 0.05, 0.7)))
                .tint(0xb4ffc4),
        );
    }
    // A little hop at each blip.
    let (high, squash) = hop(span(last * 3., 0., 0.45));
    let mut pose = idle(t);
    pose.x = -9.;
    pose.yaw = 0.45 + 0.1 * sweep.sin();
    pose.roll = 0.04 * sweep.sin();
    pose.y = -3. * high;
    pose.squash += 0.6 * squash;
    pose.eyes = if last * 3. < 0.3 {
        Eyes::Wide
    } else {
        gaze(pose.eyes, 0.7 + 0.3 * sweep.sin(), -0.3 * sweep.cos())
    };
    scene.pose = pose;
    scene
}

/// It scans the land through binoculars: left, right and up to the sky.
fn binoculars(t: f64, f: &Figure) -> Scene {
    let up = 1. - ease(span(t, 4.6, 4.9)) * (1. - ease(span(t, 5.6, 5.95)));
    let pan = track(
        t,
        &[
            (0.3, 0.),
            (0.9, -0.8),
            (1.9, -0.8),
            (2.7, 0.8),
            (3.5, 0.8),
            (4.1, 0.),
        ],
    );
    let sky = ease(span(t, 3.6, 4.)) * (1. - ease(span(t, 4.4, 4.7)));
    let mut pose = idle(t);
    pose.yaw = pan + 0.04 * wave(t, 0.5) * up;
    pose.y = -3. * sky;
    pose.squash -= 0.1 * sky;
    pose.eyes = if (4.85..5.35).contains(&t) {
        Eyes::Wide
    } else if (5.35..5.75).contains(&t) {
        Eyes::Happy
    } else {
        gaze(pose.eyes, pan, -sky)
    };
    let at = [
        f.eyes_x,
        lerp(f.eyes + 13., f.eyes, up),
        f.front + lerp(5., 3.5, up),
    ];
    Scene::new(pose).with(
        place(&BINOCULARS)
            .at(at[0], at[1], at[2])
            .pitch(-0.5 * sky + 0.4 * (1. - up))
            .held(),
    )
}

/// It digs with a shovel: a hop drives the blade in, and dirt flies.
fn dig(t: f64, _: &Figure) -> Scene {
    let u = (t % 1.5) / 1.5;
    let (high, squash) = hop(span(u, 0., 0.55));
    let stab = ease_in(span(u, 0.3, 0.45)) * (1. - ease(span(u, 0.7, 1.)));
    let lever = ease_out(span(u, 0.5, 0.65)) * (1. - ease(span(u, 0.75, 1.)));
    let mut pose = idle(t);
    pose.x = -4.;
    pose.yaw = 0.45;
    pose.y = -6. * high;
    pose.squash += squash;
    pose.talk = (0.45..0.7).contains(&u);
    let spot = [19., 0., 6.];
    let mut scene = Scene::new(pose)
        .with(place(&MOUND).at(-28., 0., 2.).size(0.8))
        .with(place(&MOUND).at(spot[0], spot[1], spot[2]).size(1.1))
        .with(
            place(&SHOVEL)
                .at(spot[0] - 1., -7. + 5. * stab - 2. * lever, spot[2] + 2.)
                .roll(-0.15 - 0.5 * lever)
                .size(1.15),
        );
    // Each dig throws six bits of dirt over to the pile on the left.
    let mut look = 0.8;
    for dig in 0..2 {
        let since = (t - 0.95 - 1.5 * dig as f64).rem_euclid(3.);
        for i in 0..6 {
            let v = since / (0.75 + 0.15 * random(i, 1.));
            if v >= 1. {
                continue;
            }
            if i == 0 {
                look = lerp(0.8, -1., v);
            }
            let x = lerp(spot[0], -28. + 8. * random(i, 2.) - 4., v);
            let y = lerp(-5., -2., v) - (40. + 8. * random(i, 3.)) * (v * PI).sin();
            scene = scene.with(
                place(&BIT)
                    .at(x, y, lerp(spot[2] + 4., 6., v))
                    .size(1.1 + 0.6 * random(i, 4.))
                    .tint(if i % 2 == 0 { 0x7a5230 } else { 0x9c6b3e }),
            );
        }
    }
    scene.pose.eyes = if high > 0.05 {
        Eyes::Focused
    } else {
        gaze(scene.pose.eyes, look, 0.3)
    };
    scene
}

/// A detective in a fedora follows paw prints with a magnifier.
fn detective(t: f64, f: &Figure) -> Scene {
    // It walks 30 px, stops to look round, walks 30 px, and stops to look
    // close. The prints repeat every 20 px, so 60 px loops.
    let walked = 30. * span(t, 0., 1.8) + 30. * span(t, 3., 4.8);
    let walking = t < 1.8 || (3. ..4.8).contains(&t);
    let close = (span(t, 4.9, 5.2) * PI / 2.).sin() * (1. - ease(span(t, 5.6, 6.)));
    let mut pose = idle(t);
    pose.x = -8.;
    pose.yaw = 0.55;
    pose.squash += 0.06;
    pose.pitch = 0.15 * close;
    if walking {
        pose.y = -1.2 * bounce(t, 0.3);
        pose.talk = (t / 0.3) as i32 % 2 == 1;
    }
    let round = span(t, 1.9, 2.9);
    pose.eyes = if round > 0. && round < 1. {
        let side = if round < 0.5 { -1. } else { 1. };
        gaze(pose.eyes, side, 0.)
    } else if close > 0.5 {
        Eyes::Focused
    } else {
        gaze(pose.eyes, 0.8, 0.8)
    };
    if round > 0. && round < 1. {
        pose.yaw = 0.55 - 0.9 * (round * PI).sin() * if round < 0.5 { 1. } else { 0.3 };
    }
    let mut scene = Scene::new(pose).with(
        place(&HAT)
            .at(0., f.top + 1., 0.)
            .roll(if walking { 0.08 * wave(t, 0.6) } else { 0. })
            .held(),
    );
    // Prints: two to a stride, left and right.
    for k in 0..11 {
        let x = -50. + 10. * k as f64 - walked.rem_euclid(20.);
        let fade = span(x, -40., -34.) * (1. - span(x, 32., 38.));
        if fade <= 0. {
            continue;
        }
        let z = if k % 2 == 0 { 9. } else { 2. };
        scene = scene.with(
            place(&PRINT)
                .at(x, -0.5, z)
                .yaw(0.15)
                .pitch(-1.)
                .size(1.3 * fade),
        );
    }
    let sway = if walking { 3. * wave(t, 0.9) } else { 0. };
    scene.with(
        place(&MAGNIFIER)
            .at(pose.x + 22. + sway, -16. + 4. * close, 9.)
            .roll(-0.1)
            .size(1.15),
    )
}

/// Sonar: it pings, arcs go out, and an echo comes back from a find.
fn sonar(t: f64, _: &Figure) -> Scene {
    // The arcs spread from the middle of the body.
    let center = -18.;
    // The first ping goes to both sides, the second to the right only.
    let pings = [0.3, 2.4];
    let mut scene = Scene::new(Default::default());
    // It squashes as it sends each ping.
    let mut squeeze: f64 = 0.;
    for (n, &at) in pings.iter().enumerate() {
        squeeze = squeeze.max((span(t, at - 0.15, at + 0.1) * PI).sin());
        // Two arcs go out to each side, then one echo comes back.
        for k in 0..2 {
            let u = span(t, at + 0.2 * k as f64, at + 0.2 * k as f64 + 1.);
            if u <= 0. || u >= 1. {
                continue;
            }
            let r = lerp(16., 40., u);
            let arc = &ARCS[((r - 16.) / 2.).round() as usize];
            for yaw in [0., PI] {
                if n == 1 && yaw > 0. {
                    continue;
                }
                scene = scene.with(place(arc).at(0., center, 0.).yaw(yaw));
            }
        }
        let back = span(t, at + 1., at + 1.7);
        if back > 0. && back < 1. {
            let r = lerp(40., 16., back);
            let arc = &ARCS[((r - 16.) / 2.).round() as usize];
            scene = scene.with(place(arc).at(0., center, 0.).tint(0xffb4dc));
        }
    }
    // The find: a blip where the arcs reach, and a gem after the second ping.
    let blip = (span(t, 1.1, 1.3) * PI)
        .sin()
        .max((span(t, 3.2, 3.4) * PI).sin());
    let rise = ease_out(span(t, 4.1, 4.5)) * (1. - ease_in(span(t, 5.3, 5.7)));
    let spot = [37., -6., 0.];
    scene = scene.with(
        place(&SPARK)
            .at(spot[0], spot[1] - 6. * rise, spot[2] + 2.)
            .size(1.3 * blip.max(rise * (0.7 + 0.3 * wave(t, 0.5)))),
    );
    scene = scene.with(
        place(&GEM)
            .at(spot[0], spot[1] - 6. * rise, spot[2])
            .yaw(t * TAU / 2.)
            .size(1.2 * pop(span(t, 4.1, 4.5)) * (1. - span(t, 5.3, 5.7))),
    );
    let (high, squash) = hop(span(t, 4.1, 4.7));
    let mut pose = idle(t);
    pose.squash += 0.15 * squeeze + squash;
    pose.y = -6. * high;
    pose.yaw = 0.5 * ease(span(t, 2.2, 2.5)) * (1. - ease(span(t, 5.5, 5.9)));
    pose.eyes = if squeeze > 0.3 {
        Eyes::Closed
    } else if (4.1..4.6).contains(&t) {
        Eyes::Wide
    } else if (4.6..5.4).contains(&t) {
        Eyes::Happy
    } else if (1.3..2.3).contains(&t) || (3.4..4.1).contains(&t) {
        gaze(pose.eyes, 1., 0.)
    } else {
        Eyes::Closed
    };
    scene.pose = pose;
    scene
}

/// It peers through a telescope and steps back to watch a shooting star.
fn telescope(t: f64, f: &Figure) -> Scene {
    let away = ease(span(t, 2., 2.3)) * (1. - ease(span(t, 4., 4.4)));
    let (high, squash) = hop(span(t, 3.3, 3.9));
    let mut pose = idle(t);
    pose.x = -11. - 4. * away;
    pose.yaw = 0.35 * (1. - away);
    pose.y = -6. * high;
    pose.squash += squash;
    let star = span(t, 2.3, 3.2);
    pose.eyes = if away < 0.5 {
        Eyes::Focused
    } else if t < 2.3 {
        gaze(pose.eyes, 1., -1.)
    } else if t < 3.2 {
        Eyes::look((1. - 2. * star) as f32, -1.)
    } else {
        Eyes::Stars
    };
    let pivot = [8., f.eyes - 4., 2.];
    let aim = -0.45 - 0.1 * wave(t, 6.);
    let swing = 0.15 * wave(t + 1.5, 6.);
    let mut scene = Scene::new(pose)
        .with(
            place(&TRIPOD)
                .at(pivot[0], pivot[1], pivot[2])
                .size(-pivot[1] / 20.),
        )
        .with(
            place(&TELESCOPE)
                .at(pivot[0], pivot[1], pivot[2])
                .yaw(swing)
                .roll(aim),
        );
    // Stars twinkle in the sky.
    for (i, (x, y)) in [
        (22., -48.),
        (38., -40.),
        (32., -52.),
        (-30., -48.),
        (-38., -38.),
    ]
    .into_iter()
    .enumerate()
    {
        let twinkle = 0.6 + 0.4 * wave(t + i as f64 * 0.37, 1.);
        scene = scene.with(place(&SPARK).at(x, y, -10.).size(twinkle));
    }
    if star > 0. && star < 1. {
        let (x, y) = (lerp(38., -34., star), lerp(-50., -40., star));
        scene = scene.with(place(&STAR_BIG).at(x, y, -6.).roll(star * TAU));
        for k in 1..5 {
            let back = k as f64 * 0.035;
            let s = (star - back).max(0.);
            scene = scene.with(
                place(&GLOW_BIT)
                    .at(lerp(38., -34., s), lerp(-50., -40., s), -6.)
                    .size(1.2 - 0.2 * k as f64),
            );
        }
    }
    scene
}

/// It rummages in a file drawer and tosses papers over its head.
fn drawer(t: f64, _: &Figure) -> Scene {
    let cabinet = [21., 0., -2.];
    let jiggle = 0.8 * wave(t, 0.75);
    let mut pose = idle(t);
    pose.x = -3.;
    pose.yaw = 0.5;
    pose.roll = 0.1;
    // It ducks into the drawer and pops up with each toss.
    let duck = (t / 0.75).fract();
    pose.y = 1.5 * (duck * PI).sin();
    pose.squash += 0.1 * (duck * PI).sin();
    pose.talk = duck > 0.5;
    pose.eyes = if duck > 0.6 {
        gaze(pose.eyes, -0.6, -1.)
    } else {
        Eyes::Focused
    };
    let mut scene = Scene::new(pose)
        .with(
            place(&CABINET)
                .at(cabinet[0], cabinet[1], cabinet[2])
                .size(1.2),
        )
        .with(
            place(&DRAWER)
                .at(cabinet[0], -10.8, cabinet[2] + 7.2 + 9. + jiggle)
                .size(1.2),
        );
    // Four papers a loop; each one flies for 1.2 s, spinning.
    let colors = [0xf4f1e8, 0xfff3b0, 0xcfe7ff, 0xffd3e0];
    for (i, color) in colors.into_iter().enumerate() {
        let u = (t - 0.6 - 0.75 * i as f64).rem_euclid(3.) / 1.2;
        if u >= 1. {
            continue;
        }
        let x = lerp(cabinet[0], -30. + 6. * random(i, 1.), u);
        let y = lerp(-16., -3., u) - 32. * (u * PI).sin();
        scene = scene.with(
            place(&SHEET)
                .at(x, y, lerp(14., 4., u))
                .roll(-u * TAU * 1.5 * if i % 2 == 0 { 1. } else { -1. } + 0.3)
                .yaw(0.4 * (u * TAU).sin())
                .size(0.55 * pop(u * 5.) * (1. - span(u, 0.85, 1.)))
                .tint(color),
        );
    }
    scene
}

/// A compass needle spins and settles; it hops that way, and the needle swings back.
fn compass(t: f64, f: &Figure) -> Scene {
    let half = if t < 3. { 0. } else { 1. };
    let u = t - 3. * half;
    // Each half turns the needle two whole turns and a half, with a wobble
    // as it settles.
    let settle = span(u, 1.2, 2.);
    let needle = -PI / 2.
        + half * (PI + 2. * TAU)
        + (PI + 2. * TAU) * ease_out(span(u, 0.2, 1.2))
        + 0.6 * (settle * 3. * PI).sin() * (1. - settle);
    let side = if half == 0. { 1. } else { -1. };
    let turn = ease(span(u, 1.9, 2.2)) * (1. - ease(span(u, 2.8, 3.)));
    let steps = span(u, 2.1, 2.9);
    let (high, squash) = hop((steps * 2.).fract());
    let mut pose = idle(t);
    pose.x = -5. * side + 10. * side * ease(steps);
    pose.yaw = 0.6 * side * turn;
    pose.y = if steps > 0. && steps < 1. {
        -4. * high
    } else {
        0.
    };
    pose.squash += if steps > 0. && steps < 1. { squash } else { 0. };
    pose.eyes = if (0.7..1.2).contains(&u) {
        Eyes::Crossed
    } else if (1.2..1.9).contains(&u) {
        Eyes::Wide
    } else if turn > 0.5 {
        gaze(pose.eyes, side, 0.)
    } else {
        gaze(pose.eyes, needle.sin() * 0.8, 0.7)
    };
    let pitch = -0.35;
    let at = [0., -9., f.front + 8.];
    let pin = on(at, 0., pitch, [0., 0., 1.6]);
    Scene::new(pose)
        .with(place(&COMPASS).at(at[0], at[1], at[2]).pitch(pitch).held())
        .with(
            place(&NEEDLE)
                .at(pin[0], pin[1], pin[2])
                .pitch(pitch)
                .roll(needle)
                .held(),
        )
}

const STEEL: u32 = 0x9aa3ad;
const WOOD: u32 = 0x9a6a44;
const BRASS: u32 = 0xd9a441;

/// The white of a giant eye in a magnifier's glass, 9 across.
static EYE_WHITE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xfdfdf8)]);
    k.disc([0., 0., 0.], Axis::Z, 4.2, 0.4, 0);
    k.build(1., [0., 0., 0.])
});

/// A giant eye shut: a dark line across the glass, 7 wide.
static EYE_LID: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x1d2326)]);
    k.block([-3, 0, 0], [3, 0, 0], 0);
    k.build(1., [0., 0., 0.])
});

/// A giant eye's pupil, 5 across, with a glint.
static EYE_PUPIL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x1d2326), Ink::Fixed(0xffffff)]);
    k.disc([0., 0., 0.], Axis::Z, 2.3, 0.4, 0);
    k.dot([-1, -1, 1], 1);
    k.build(1., [0., 0., 0.])
});

/// A flashlight along x, 16 long; its origin is the middle of its grip and
/// its glass is 7 px ahead of it.
static TORCH: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xd94c3d), Ink::Fixed(STEEL), Ink::Glow(0xfff6c8)]);
    k.rod([-7., 0., 0.], [2., 0., 0.], 1.6, 0);
    k.disc([4., 0., 0.], Axis::X, 2.8, 1.5, 1);
    k.disc([5.8, 0., 0.], Axis::X, 2.1, 0.4, 2);
    k.block([-3, -2, 0], [-1, -2, 0], 1);
    k.build(1.2, [0., 0., 0.])
});

/// A cone of light along x, 21 long and 15 across at its end, that gives
/// light; its origin is its tip.
static BEAM: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xfff1a0)]);
    for x in 0..=20 {
        k.disc([x as f64, 0., 0.], Axis::X, 1.6 + x as f64 * 0.3, 0.5, 0);
    }
    k.build(1., [0., 0., 0.])
});

/// A gem, 7 across and 9 high: a find. Its origin is its middle.
static GEM: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x4fd8ff), Ink::Fixed(0xc8f4ff)]);
    for x in -3..=3_i32 {
        for y in -4..=4_i32 {
            for z in -3..=3_i32 {
                if (x.abs() + z.abs()) as f64 + y.abs() as f64 * 0.75 <= 3. {
                    k.dot([x, y, z], if y < -1 { 1 } else { 0 });
                }
            }
        }
    }
    k.build(1., [0., 0., 0.])
});

/// A round radar screen, 21 across, facing the viewer, with rings and a
/// cross that give light; its origin is its middle.
static RADAR: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x5b6472),
        Ink::Glow(0x0f2f1d),
        Ink::Glow(0x2e8a4f),
    ]);
    k.disc([0., 0., -1.], Axis::Z, 10.5, 0.5, 0);
    k.ring([0., 0., 0.], Axis::Z, 10.5, 8.6, 0.4, 0);
    k.disc([0., 0., 0.], Axis::Z, 8.6, 0.4, 1);
    k.ring([0., 0., 0.], Axis::Z, 5., 4.1, 0.4, 2);
    k.block([-8, 0, 0], [8, 0, 0], 2);
    k.block([0, -8, 0], [0, 8, 0], 2);
    k.build(1., [0., 0., 0.])
});

/// A radar's sweeping arm, 8 long, that gives light: up from its origin, so
/// a roll turns it. Tint: its colour.
static RADAR_ARM: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0x7dff9b)]);
    k.block([0, -8, 0], [0, 0, 0], 0);
    k.build(1., [0., 0., 0.])
});

/// A pole on a round foot, 15 high; its origin is the middle of the foot.
static STAND: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x4a525e)]);
    k.rod([0., -14., 0.], [0., 0., 0.], 1., 0);
    k.disc([0., -0.5, 0.], Axis::Y, 4., 0.5, 0);
    k.build(1., [0., 0., 0.])
});

/// Binoculars, 16 wide, the big lenses to the viewer; the origin is the
/// middle of the bridge.
static BINOCULARS: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x2f3540),
        Ink::Fixed(0x6b7a8c),
        Ink::Fixed(0x9fe3ff),
    ]);
    for x in [-3.5, 3.5] {
        k.disc([x, 0., -1.], Axis::Z, 2.8, 3., 0);
        k.disc([x, 0., 2.5], Axis::Z, 3.1, 0.6, 1);
        k.disc([x, 0., 3.2], Axis::Z, 2., 0.3, 2);
    }
    k.block([-1, -1, -2], [1, 0, 0], 1);
    k.build(1.2, [0., 0., 0.])
});

/// A shovel, 27 high: a steel blade at the bottom, a wooden handle and a
/// grip; its origin is the blade's tip.
static SHOVEL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(STEEL), Ink::Fixed(WOOD), Ink::Fixed(0x2f3136)]);
    k.drawing(
        &[
            "#######", "#######", "#######", "#######", "#######", ".#####.", "..###..", "...#...",
        ],
        [-3, -8, 0],
        1,
        |_| Some(0),
    );
    k.rod([0., -9., 0.], [0., -24., 0.], 0.8, 1);
    k.block([-3, -26, 0], [3, -25, 0], 2);
    k.build(1., [0., -1., 0.])
});

/// A dome of dirt, 17 wide and 5 high; its origin is the middle of its
/// foot.
static MOUND: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x7a5230), Ink::Fixed(0x5e3d22)]);
    k.blob([0., 0., 0.], [7., 4., 5.], 0);
    k.clear([-8, 1, -6], [8, 5, 6]);
    k.paint(1, |[x, y, z]| (x * 3 + y * 5 + z * 7).rem_euclid(5) == 0);
    k.build(1.2, [0., 0., 0.])
});

/// A detective's fedora, 23 wide: a wide brim, a crown with a dent on
/// top and a dark band; its origin is the middle of the brim.
static HAT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x8a6a4a), Ink::Fixed(0x2f2825)]);
    k.blob([0., -4., 0.], [5.5, 4.5, 4.5], 0);
    k.clear([-6, 1, -6], [6, 3, 6]);
    k.disc([0., 0., 0.], Axis::Y, 9., 0.5, 0);
    k.paint(1, |[x, y, z]| y == -1 && x * x + z * z <= 36);
    // The dent along the top.
    k.clear([-3, -9, 0], [3, -8, 0]);
    k.build(1.1, [0., 0., 0.])
});

/// A paw print, 7 wide and 6 high, facing the viewer; its origin is its
/// middle.
static PRINT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x5a4636)]);
    k.drawing(
        &[
            "..#.#..", "#.....#", "...#...", "..###..", ".#####.", ".##.##.",
        ],
        [-3, -3, 0],
        1,
        |_| Some(0),
    );
    k.build(1., [0., 0., 0.])
});

/// Sonar arcs that give light: the right part of a ring, 70° of it,
/// facing the viewer, for radii 16 to 40 in steps of 2. Its origin is the
/// ring's middle. Tint: its colour.
static ARCS: LazyLock<Vec<Prop>> = LazyLock::new(|| {
    (0..13)
        .map(|i| {
            let r = 16. + 2. * i as f64;
            let mut k = Kit::new(&[Ink::Glow(0x7fd6ff)]);
            k.ring([0., 0., 0.], Axis::Z, r + 0.8, r - 0.8, 0.4, 0);
            let cut = (r * 35_f64.to_radians().cos()).floor() as i32;
            k.clear([-50, -50, -1], [cut, 50, 1]);
            k.build(1., [0., 0., 0.])
        })
        .collect()
});

/// A telescope along x, 31 long, blue with brass bands; its origin is the
/// pivot on the tripod, the eyepiece 11 px back.
static TELESCOPE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x3d5a99),
        Ink::Fixed(BRASS),
        Ink::Fixed(0x9fe3ff),
    ]);
    k.rod([-8., 0., 0.], [10., 0., 0.], 2., 0);
    k.disc([13., 0., 0.], Axis::X, 3., 3., 0);
    k.disc([16.5, 0., 0.], Axis::X, 3.2, 0.5, 1);
    k.disc([17., 0., 0.], Axis::X, 2.3, 0.3, 2);
    k.disc([-9.5, 0., 0.], Axis::X, 1.4, 1.5, 1);
    k.disc([0., 0., 0.], Axis::X, 2.4, 0.6, 1);
    k.build(1.1, [0., 0., 0.])
});

/// A wooden tripod, 20 high; its origin is the head, its feet on y 20.
static TRIPOD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(WOOD), Ink::Fixed(BRASS)]);
    for foot in [[-7., 20., 3.], [7., 20., 3.], [0., 20., -7.]] {
        k.rod([0., 1., 0.], foot, 0.7, 0);
    }
    k.block([-1, 0, -1], [1, 1, 1], 1);
    k.build(1., [0., 0., 0.])
});

/// A big twinkle for a shooting star, 7 across, that gives light.
static STAR_BIG: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xfff6c2)]);
    k.drawing(
        &[
            "...#...", "...#...", "..###..", "#######", "..###..", "...#...", "...#...",
        ],
        [-3, -3, 0],
        1,
        |_| Some(0),
    );
    k.build(1.2, [0., 0., 0.])
});

/// A filing cabinet, 17 wide and 28 high, with a gap for its middle
/// drawer; its origin is the middle of its foot.
static CABINET: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x7d8fa6),
        Ink::Fixed(0x56657a),
        Ink::Fixed(BRASS),
        Ink::Fixed(0xf4f1e8),
    ]);
    k.block([-8, -27, -6], [8, 0, 6], 0);
    k.paint(1, |[_, y, z]| z == 6 && (y == -18 || y == -9));
    k.clear([-7, -17, -5], [7, -10, 6]);
    for y in [-23, -5] {
        k.block([-3, y + 2, 7], [3, y + 2, 7], 2);
        k.block([-2, y - 1, 7], [2, y, 7], 3);
    }
    k.build(1.2, [0., 0., 0.])
});

/// A file drawer pulled out: a front with a handle and files with
/// coloured tabs behind it, 15 wide and 12 deep; its origin is the middle
/// of the front's foot.
static DRAWER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x7d8fa6),
        Ink::Fixed(BRASS),
        Ink::Fixed(0xf4f1e8),
        Ink::Fixed(0xe5534b),
        Ink::Fixed(0x4f7bff),
        Ink::Fixed(0x2bb38f),
    ]);
    k.block([-7, -6, 0], [7, 0, 0], 0);
    k.block([-2, -3, 1], [2, -3, 1], 1);
    k.block([-6, 0, -12], [6, 0, -1], 0);
    k.block([-7, -4, -12], [-7, 0, -1], 0);
    k.block([7, -4, -12], [7, 0, -1], 0);
    for (i, z) in (-11..=-2).step_by(3).enumerate() {
        k.block([-5, -6, z], [5, -1, z], 2);
        let x = -4 + (i as i32 * 3) % 8;
        k.block([x, -7, z], [x + 1, -7, z], 3 + (i % 3) as u8);
    }
    k.build(1., [0., 0., 0.])
});

/// A brass compass, 19 across, facing the viewer, with N in red; its
/// origin is its middle. The needle goes on with [`NEEDLE`].
static COMPASS: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(BRASS),
        Ink::Fixed(0xf6efdc),
        Ink::Fixed(0xd2463c),
        Ink::Fixed(0x3a3f4a),
    ]);
    k.ring([0., 0., 0.], Axis::Z, 8.6, 7.4, 1., 0);
    k.disc([0., 0., -1.], Axis::Z, 7.6, 0.5, 1);
    k.disc([0., 0., -2.], Axis::Z, 8.6, 0.5, 0);
    k.block([-1, -6, 0], [1, -6, 0], 2);
    k.dot([0, -7, 0], 2);
    for at in [[6, 0, 0], [0, 6, 0], [-6, 0, 0]] {
        k.dot(at, 3);
    }
    k.ring([0., -10., 0.], Axis::Z, 1.8, 0.8, 0.5, 0);
    k.build(1.2, [0., 0., 0.])
});

/// A compass needle, 11 long, red to the north (up from its origin) and
/// white to the south; a roll turns it.
static NEEDLE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xe5483b),
        Ink::Fixed(0xdfe3ea),
        Ink::Fixed(0x2b2f36),
    ]);
    k.drawing(
        &[
            "..#..", "..#..", ".###.", ".###.", ".###.", "##o##", ".www.", ".www.", ".www.",
            "..w..", "..w..",
        ],
        [-2, -5, 0],
        1,
        |ch| match ch {
            '#' => Some(0),
            'w' => Some(1),
            _ => Some(2),
        },
    );
    k.build(1.2, [0., 0., 0.])
});
