//! Listening: the user dictates into the composer, and the mascot listens.
//! Sound waves come to it; the stage makes them grow with the voice (see
//! [`is_wave`]). When the dictation ends, it nods (the words stay) or
//! shrugs (a cancel).
use super::{Act, bounce, ease, ease_in, idle, lerp, pop, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{CHECK, LINE_3, LINE_5, NOTE, PENCIL, PUFF};
use crate::mascot3d::{Eyes, Figure, Item, Scene, place};
use std::f64::consts::TAU;
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "ear trumpet",
        length: 3.,
        play: trumpet,
    },
    Act {
        name: "headphones",
        length: 3.,
        play: headphones,
    },
    Act {
        name: "notepad",
        length: 6.,
        play: notepad,
    },
    Act {
        name: "word snack",
        length: 3.,
        play: snack,
    },
];

/// The end of a dictation: a nod when its words stay, a shrug for a cancel.
pub(crate) const HEARD: &[Act] = &[
    Act {
        name: "got it",
        length: 2.,
        play: got_it,
    },
    Act {
        name: "shrug",
        length: 2.,
        play: shrug,
    },
];

/// The prop is a sound wave, which the stage sizes with the voice.
pub(crate) fn is_wave(prop: &Prop) -> bool {
    std::ptr::eq(prop, &*WAVE)
}

/// 0 to 1 and back to 0, as `u` goes 0 to 1.
fn bump(u: f64) -> f64 {
    (u.clamp(0., 1.) * std::f64::consts::PI).sin()
}

/// Sound waves from `from` to `to`, `count` of them in each `period`. A
/// wave bulges the way it goes.
fn waves(t: f64, from: [f64; 3], to: [f64; 3], period: f64, count: usize) -> Vec<Item> {
    let leftward = to[0] < from[0];
    (0..count)
        .map(|i| {
            let u = (t / period + i as f64 / count as f64).fract();
            let at = [0, 1, 2].map(|k| lerp(from[k], to[k], u));
            let wave = place(&WAVE).at(at[0], at[1], at[2]).size(bump(u));
            if leftward { wave.flipped() } else { wave }
        })
        .collect()
}

/// It holds an ear trumpet out to the side and leans in to catch the words.
fn trumpet(t: f64, f: &Figure) -> Scene {
    let mut pose = idle(t);
    pose.yaw = 0.4;
    pose.roll = 0.06 + 0.02 * wave(t, 1.5);
    pose.y = -0.6 * bounce(t, 1.5);
    if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(0.9, 0.1);
    }
    let ear = [f.half_width - 1., f.eyes + 1., 1.];
    Scene::new(pose)
        .with(place(&TRUMPET).at(ear[0], ear[1], ear[2]).held())
        .with_all(waves(
            t,
            [40., ear[1], 2.],
            [ear[0] + 14., ear[1], 2.],
            1.,
            3,
        ))
}

/// Headphones on, it bobs to the voice, eyes shut, and notes float up.
fn headphones(t: f64, f: &Figure) -> Scene {
    let beat = bounce(t, 0.75);
    let mut pose = idle(t);
    pose.y = -1.5 * beat;
    pose.squash += 0.05 * (1. - beat);
    pose.roll = 0.08 * wave(t, 1.5);
    pose.eyes = Eyes::Happy;
    let reach = f.half_width + 1.;
    let side = reach + 4.;
    let u = (t / 1.5).fract();
    Scene::new(pose)
        .with(
            place(&HEADPHONES)
                .at(0., f.eyes, 0.)
                .size(reach / 13.)
                .held(),
        )
        .with_all(waves(t, [-40., f.eyes, 0.], [-side, f.eyes, 0.], 1.5, 2))
        .with_all(waves(t, [40., f.eyes, 0.], [side, f.eyes, 0.], 1.5, 2))
        .with(
            place(&NOTE)
                .at(side + 2. + 4. * u, f.eyes - 6. - 14. * u, 2.)
                .size(0.8 * bump(u))
                .tint(0xb197fc),
        )
}

/// It takes notes on a pad as it listens, and turns the page.
fn notepad(t: f64, f: &Figure) -> Scene {
    const PAD: [f64; 3] = [-3., -2., 11.];
    const LINES: [f64; 3] = [-10., -7., -4.];
    let mut pose = idle(t);
    pose.yaw = -0.15;
    pose.pitch = 0.06;
    // It looks down at the pad, and up now and then.
    let up = bump(span(t, 2.4, 3.0));
    if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(lerp(-0.2, 0.4, up) as f32, lerp(0.9, -0.2, up) as f32);
    }
    let turn = span(t, 5.2, 6.);
    let mut scene = Scene::new(pose).with(place(&PAD_PROP).at(PAD[0], PAD[1], PAD[2]));
    // A line each 1.5 seconds; the pencil writes the newest one.
    let mut pencil = None;
    for (k, y) in LINES.into_iter().enumerate() {
        let written = span(t, k as f64 * 1.5, k as f64 * 1.5 + 1.2);
        if written <= 0. {
            continue;
        }
        let x = PAD[0] - 4.;
        scene = scene.with(
            place(if written < 0.5 { &LINE_3 } else { &LINE_5 })
                .at(x, PAD[1] + y + 2., PAD[2] + 0.7)
                .size(1. - ease_in(turn))
                .tint(0x8a93a3),
        );
        if written < 1. {
            pencil = Some((x + 6. * written, PAD[1] + y + 2.));
        }
    }
    let (px, py) = pencil.unwrap_or((PAD[0] + 3., PAD[1] - 3.));
    let wiggle = 0.6 * (t * TAU * 3.).sin();
    // The pencil goes away as the page turns, and comes back for the next.
    let shown = ease(span(t, 0., 0.3)) * (1. - ease_in(turn));
    scene = scene.with(
        place(&PENCIL)
            .at(px, py - 0.5 + wiggle * 0.3, PAD[2] + 1.5)
            .roll(2.3)
            .size(0.55 * shown),
    );
    scene.with_all(waves(
        t,
        [38., f.eyes, 1.],
        [f.half_width + 6., f.eyes, 1.],
        1.5,
        2,
    ))
}

/// Words rise out of the field below, and it gulps each one.
fn snack(t: f64, f: &Figure) -> Scene {
    let mouth = [0., f.eyes + 7., f.front + 2.];
    let mut pose = idle(t);
    let mut scene = Scene::new(pose);
    let (mut gulp, mut look) = (0f64, None);
    for i in 0..3 {
        let u = (t - i as f64).rem_euclid(3.);
        if u >= 1. {
            continue;
        }
        let side = if i % 2 == 0 { 1. } else { -1. };
        let start = [side * 22., 6., 6.];
        let bend = [side * 20., f.eyes - 4., 8.];
        let e = ease(u);
        let v = 1. - e;
        let at = [0, 1, 2].map(|k| v * v * start[k] + 2. * v * e * bend[k] + e * e * mouth[k]);
        scene = scene.with(
            place(if i == 1 { &LINE_3 } else { &LINE_5 })
                .at(at[0] - 2., at[1], at[2])
                .size(1.4 * ease(span(u, 0., 0.15)) * (1. - ease_in(span(u, 0.75, 1.))))
                .tint(0xe6edf3),
        );
        gulp = gulp.max(bump(span(u, 0.8, 1.)));
        look.get_or_insert((side * (1. - u), lerp(1., -0.2, u)));
    }
    pose.talk = gulp > 0.2;
    pose.squash += 0.06 * gulp;
    if let (Eyes::Open { .. }, Some((x, y))) = (pose.eyes, look) {
        pose.eyes = Eyes::look(x as f32, y as f32);
    }
    scene.pose = pose;
    scene
}

/// Two nods, and a check mark over its head.
fn got_it(t: f64, f: &Figure) -> Scene {
    let mut pose = idle(t);
    pose.pitch = 0.18 * bump(span(t, 0.2, 0.5)) + 0.18 * bump(span(t, 0.55, 0.85));
    if (0.2..1.6).contains(&t) {
        pose.eyes = Eyes::Happy;
    }
    let size = pop(span(t, 0.3, 0.6)) * (1. - ease_in(span(t, 1.5, 1.9)));
    Scene::new(pose).with(place(&CHECK).at(0., f.top - 8., 2.).size(size))
}

/// A shrug and a sigh.
fn shrug(t: f64, f: &Figure) -> Scene {
    let mut pose = idle(t);
    let u = span(t, 0.2, 1.4);
    pose.roll = 0.12 * (u * TAU).sin();
    pose.squash -= 0.08 * bump(span(t, 0.2, 0.7));
    if (0.25..0.8).contains(&t) {
        pose.eyes = Eyes::Closed;
    }
    let sigh = span(t, 0.5, 1.4);
    Scene::new(pose).with(
        place(&PUFF)
            .at(-4. - 8. * sigh, f.eyes + 6. - 3. * sigh, f.front + 2.)
            .size(0.9 * bump(sigh))
            .tint(0xc9d1d9),
    )
}

/// A sound wave: an arc that bulges to the right, 3 × 7 at 1.2. Its origin
/// is its middle.
static WAVE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xbfe3ff)]);
    k.drawing(
        &["#..", ".#.", "..#", "..#", "..#", ".#.", "#.."],
        [-1, -3, 0],
        1,
        |_| Some(0),
    );
    k.build(1.2, [0., 0., 0.])
});

/// A brass ear trumpet along x: its narrow end at the origin, the bell 10
/// out to the right.
static TRUMPET: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xd9a441), Ink::Fixed(0x5a3d12)]);
    for x in 0..=9 {
        let r = 0.9 + 3.2 * (x as f64 / 9.).powi(2);
        k.disc([x as f64, 0., 0.], Axis::X, r, 0.5, 0);
    }
    k.disc([9.6, 0., 0.], Axis::X, 3., 0.2, 1);
    k.build(1., [0., 0., 0.])
});

/// Headphones for a head 26 wide: a band over the top and a cup on each
/// side. The origin is between the cups.
static HEADPHONES: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x2b2f36), Ink::Fixed(0xff6b8b)]);
    let r = 13.;
    for step in 0..=36 {
        let a = std::f64::consts::PI * step as f64 / 36.;
        k.dot(
            [
                (r * a.cos()).round() as i32,
                (-r * a.sin()).round() as i32 - 1,
                0,
            ],
            0,
        );
    }
    for side in [-1, 1] {
        let x = side * 13;
        k.block([x - 1, -2, -2], [x + 1, 3, 2], 0);
        k.block([x - side * 2, -1, -1], [x - side * 2, 2, 1], 1);
    }
    k.build(1., [0., 0., 0.])
});

/// A notepad, 10 wide and 12 high, its page to the viewer: the origin is
/// the middle of its bottom edge.
static PAD_PROP: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xf4f1e8), Ink::Fixed(0x3d7dd8)]);
    k.block([-5, -11, 0], [4, 0, 0], 0);
    k.block([-5, -12, 0], [4, -12, 1], 1);
    k.build(1., [-0.5, 0., 0.])
});
