//! Waiting: the mascot waits for the user's answer. It is the user's turn.
use super::{Act, blinking, bounce, ease, hop, idle, lerp, pop, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{CLOCK, EXCLAIM, HAND, MUG, NOTE, PUFF, SPARK, ZED};
use crate::mascot3d::{Eyes, Figure, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "foot tap",
        length: 6.,
        play: tap,
    },
    Act {
        name: "hourglass",
        length: 6.,
        play: hourglass,
    },
    Act {
        name: "dozing",
        length: 6.,
        play: doze,
    },
    Act {
        name: "coffee",
        length: 6.,
        play: coffee,
    },
    Act {
        name: "waving",
        length: 3.,
        play: hello,
    },
    Act {
        name: "desk bell",
        length: 3.,
        play: bell,
    },
    Act {
        name: "question sign",
        length: 6.,
        play: sign,
    },
    Act {
        name: "knock knock",
        length: 6.,
        play: knock,
    },
    Act {
        name: "rocking chair",
        length: 6.,
        play: rocking,
    },
    Act {
        name: "keepy-uppy",
        length: 3.,
        play: keepy,
    },
];

/// It taps a foot and glances at a ticking clock.
fn tap(t: f64, f: &Figure) -> Scene {
    // Two glances at the clock: one quick, one with a sigh.
    let glance = ease(span(t, 1.6, 1.9)) * (1. - ease(span(t, 2.6, 2.9)))
        + ease(span(t, 4.1, 4.4)) * (1. - ease(span(t, 5.2, 5.5)));
    let tapping = glance < 0.05;
    let down = tapping && (t / 0.25) as i32 % 2 == 1;
    let sigh = (span(t, 4.5, 5.1) * PI).sin();
    let mut pose = idle(t);
    pose.x = -6.;
    pose.yaw = 0.4 * glance;
    pose.talk = down;
    pose.roll = if down { 0.04 } else { 0. };
    pose.squash += if down { 0.05 } else { 0. } + 0.12 * sigh;
    pose.eyes = if glance > 0.5 {
        if t > 4. {
            Eyes::Focused
        } else {
            Eyes::look(1., -0.7)
        }
    } else if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else {
        Eyes::OPEN
    };
    // The clock bobs and swells a little when the mascot looks at it.
    let (cx, cy) = (23., f.top - 4. + 1.2 * wave(t, 3.));
    let size = 1.05 + 0.1 * glance;
    // The minute hand ticks twelve times: one whole turn a loop.
    let tick = (t / 0.5).floor() + ease(span(t % 0.5, 0., 0.12));
    Scene::new(pose)
        .with(
            place(&CLOCK)
                .at(cx, cy, 0.)
                .roll(0.08 * wave(t, 3.))
                .size(size),
        )
        .with(
            place(&HAND)
                .at(cx, cy, 1.6 * size)
                .roll(tick * TAU / 12.)
                .size(size),
        )
        .with(
            place(&HAND)
                .at(cx, cy, 1.4 * size)
                .roll(2.3)
                .size(0.65 * size),
        )
}

/// Sand runs through an hourglass; the mascot bumps it over with its side.
fn hourglass(t: f64, f: &Figure) -> Scene {
    // Two flips a loop, so the glass turns a whole turn.
    let half = (t / 3.).floor();
    let u = t - half * 3.;
    let flow = span(u, 0.2, 2.2);
    let up = (SAND as f64 * (1. - flow)).ceil() as usize;
    // After one flip the glass is upside down: its own top is at the bottom.
    let index = if half as i32 % 2 == 0 { up } else { SAND - up };
    let flip = ease(span(u, 2.5, 3.));
    let bump = (span(u, 2.3, 2.8) * PI).sin();
    let mut pose = idle(t);
    pose.x = -5. + 2. * bump;
    pose.y = -3. * bump;
    pose.roll = 0.25 * bump + 0.03 * wave(t, 1.5);
    pose.squash += 0.12 * (span(u, 2.1, 2.35) * PI).sin();
    pose.eyes = if (2.2..2.9).contains(&u) {
        Eyes::Happy
    } else if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else {
        // The eyes follow the sand down.
        Eyes::look(1., (flow * 1.2 - 0.6) as f32)
    };
    let knock = 3. * (span(u, 2.5, 3.) * PI).sin();
    let (x, y) = (26. + knock, f.top + 6. - knock * 0.5 + 0.8 * wave(t, 1.5));
    let mut scene =
        Scene::new(pose).with(place(&GLASSES[index]).at(x, y, 0.).roll(PI * (half + flip)));
    if up > 0 && flip == 0. {
        scene = scene.with(place(&STREAM).at(x, y, 3.6));
    }
    scene
}

/// It dozes with Zs and a bubble, wakes with a start, and nods off again.
fn doze(t: f64, f: &Figure) -> Scene {
    let asleep = t < 3.9 || t >= 5.7;
    let awake = span(t, 3.9, 4.) * (1. - span(t, 5.2, 5.8));
    let breath = 0.5 - 0.5 * (t * TAU / 2.).cos();
    let (height, squash) = hop(span(t, 3.9, 4.4));
    let mut pose = idle(t);
    pose.y = -height * 5.;
    pose.squash = 0.05 * wave(t, 2.) + squash;
    pose.roll = (0.09 + 0.03 * wave(t, 2.)) * (1. - awake);
    pose.eyes = if asleep {
        Eyes::Closed
    } else if t < 4.4 {
        Eyes::Wide
    } else if t < 4.75 {
        Eyes::look(-1., 0.)
    } else if t < 5.1 {
        Eyes::look(1., 0.)
    } else if t < 5.4 {
        Eyes::OPEN
    } else {
        Eyes::Focused
    };
    let mut scene = Scene::new(pose);
    // A sleep bubble swells with each breath and pops on waking.
    let bubble = if t < 3.9 { 1. } else { pop(span(t, 5.7, 6.)) };
    let bx = f.eyes_x + 7.;
    scene = scene.with(
        place(&PUFF)
            .at(bx, f.eyes + 7., f.front + 3.)
            .size((0.7 + 0.9 * breath) * bubble)
            .tint(0xbfe4ff)
            .held(),
    );
    let burst = span(t, 3.9, 4.25);
    if burst > 0. && burst < 1. {
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + PI / 4.;
            let r = 3. + 7. * burst;
            scene = scene.with(
                place(&SPARK)
                    .at(bx + a.cos() * r, f.eyes + 7. + a.sin() * r, f.front + 3.)
                    .size(1. - burst),
            );
        }
    }
    // Zs rise from the head until it wakes.
    let gone = 1. - span(t, 3.9, 4.);
    for born in [0., 1.3, 2.6] {
        let age = span(t, born, born + 2.4);
        if age <= 0. || age >= 1. {
            continue;
        }
        let size = (0.6 + 0.8 * age) * pop(age * 4.) * (1. - span(age, 0.8, 1.)) * gone;
        scene = scene.with(
            place(&ZED)
                .at(
                    8. + 12. * age + 2. * wave(age, 0.5),
                    f.top - 2. - 20. * age,
                    2.,
                )
                .roll(0.25 * wave(age, 1.))
                .size(size),
        );
    }
    let mark = pop(span(t, 3.95, 4.25)) * (1. - span(t, 4.7, 4.95));
    scene.with(
        place(&EXCLAIM)
            .at(-12., f.top - 10., 2.)
            .size(1.3 * mark)
            .held(),
    )
}

/// It blows on a mug of coffee, takes a long sip, and sighs happily.
fn coffee(t: f64, f: &Figure) -> Scene {
    let blow = (0.4..1.2).contains(&t);
    let lift = ease(span(t, 1.5, 2.1)) * (1. - ease(span(t, 3.3, 3.9)));
    let sipping = (2.1..3.3).contains(&t);
    let content = (3.9..4.9).contains(&t);
    let gulp = (span(t, 2.4, 2.65) * PI).sin() + (span(t, 2.85, 3.1) * PI).sin();
    let mut pose = idle(t);
    pose.x = -5.;
    pose.roll = 0.07 * lift;
    pose.squash += 0.06 * gulp;
    pose.talk = blow || content;
    pose.eyes = if sipping || blow {
        Eyes::Closed
    } else if content {
        Eyes::Happy
    } else if lift > 0. {
        Eyes::look(1., 0.5)
    } else {
        pose.eyes
    };
    // The mug moves from its rest at the side up to the mouth, and tips.
    let size = 1.45;
    let mx = lerp(17., 9., lift);
    let my = lerp(-5., f.eyes + 11., lift);
    let mz = lerp(2., f.front + 5., lift);
    let tip = -0.85 * ease(span(t, 2., 2.4)) * (1. - ease(span(t, 3.1, 3.4)));
    let h = 8. * 1.3 * size;
    let (top_x, top_y) = (mx + tip.sin() * h, my - tip.cos() * h);
    let mut scene = Scene::new(pose).with(
        place(&MUG)
            .at(mx, my, mz)
            .roll(tip)
            .size(size)
            .tint(0xe8574f)
            .held(),
    );
    // Steam rises from the mug; a blow bends it away.
    let push = if blow {
        (span(t, 0.4, 0.6) * PI / 2.).sin() * (1. - span(t, 1., 1.2))
    } else {
        0.
    };
    for i in 0..3 {
        let u = (t / 1.5 + i as f64 / 3.).rem_euclid(1.);
        scene = scene.with(
            place(&PUFF)
                .at(
                    top_x + 1.5 * wave(u, 0.6) + 9. * push * u,
                    top_y - 2. - 12. * u,
                    mz,
                )
                .size(0.8 * (u * PI).sin())
                .tint(0xdfe4ec)
                .held(),
        );
    }
    // A happy sigh: a little puff from the mouth.
    let sigh = span(t, 3.9, 4.8);
    if sigh > 0. && sigh < 1. {
        scene = scene.with(
            place(&PUFF)
                .at(
                    f.eyes_x - 6. - 6. * sigh,
                    f.eyes + 6. - 6. * sigh,
                    f.front + 2.,
                )
                .size(0.9 * (sigh * PI).sin())
                .held(),
        );
    }
    scene
}

/// It waves a big glove at the user, then hops with a "!".
fn hello(t: f64, f: &Figure) -> Scene {
    let waving = t < 2.;
    let (height, squash) = hop(span(t, 2., 2.7));
    let mut pose = idle(t);
    pose.y = -height * 7.;
    pose.squash += squash;
    pose.roll = if waving { 0.05 * wave(t, 0.5) } else { 0. };
    pose.talk = (waving && (t / 0.25) as i32 % 2 == 1) || (2.15..2.6).contains(&t);
    pose.eyes = if (2.05..2.8).contains(&t) {
        Eyes::Wide
    } else {
        Eyes::Happy
    };
    let swing = if waving { 0.5 * wave(t, 0.5) } else { 0. };
    let raise = 4. * (span(t, 2., 2.8) * PI).sin();
    let mark = pop(span(t, 2.1, 2.4)) * (1. - span(t, 2.7, 2.95));
    Scene::new(pose)
        .with(
            place(&GLOVE)
                .at(22., f.eyes + 6. - raise, 3.)
                .roll(swing + 0.15)
                .held(),
        )
        .with(
            place(&EXCLAIM)
                .at(-9., f.top - 9., 2.)
                .roll(-0.15)
                .size(1.4 * mark)
                .held(),
        )
}

/// It hops onto a desk bell and rings it twice.
fn bell(t: f64, _f: &Figure) -> Scene {
    const BELL_X: f64 = 14.;
    const HOME: f64 = -16.;
    // The bell's knob is this high; the mascot stands on it.
    let stand = 20.;
    let press = 2.5 * (dip(t, 1.) + dip(t, 1.6));
    let mut pose = idle(t);
    let arc = |u: f64| (u * PI).sin();
    let (x, y, squash) = if t < 0.4 {
        (HOME, 0., 0.2 * arc(span(t, 0.15, 0.4)))
    } else if t < 1. {
        let u = span(t, 0.4, 1.);
        (
            lerp(HOME, BELL_X, ease(u)),
            -stand * u - 9. * arc(u),
            -0.06 * arc(u),
        )
    } else if t < 2.1 {
        let up = 3. * arc(span(t, 1.25, 1.6));
        (BELL_X, -stand + press - up, 0.08 * press - 0.05 * up / 3.)
    } else if t < 2.7 {
        let u = span(t, 2.1, 2.7);
        (
            lerp(BELL_X, HOME, ease(u)),
            -stand * (1. - u) - 8. * arc(u),
            -0.06 * arc(u),
        )
    } else {
        (HOME, 0., 0.2 * arc(span(t, 2.7, 2.95)))
    };
    pose.x = x;
    pose.y = y;
    pose.squash += squash;
    pose.talk = (1.65..2.05).contains(&t);
    pose.eyes = if (1.0..2.1).contains(&t) {
        Eyes::Happy
    } else if (0.4..1.).contains(&t) || (2.1..2.7).contains(&t) {
        Eyes::look(0., 0.6)
    } else {
        Eyes::look(1., 0.6)
    };
    let shake = 0.06 * (t * TAU * 8.).sin() * (dip(t, 1.) + dip(t, 1.6));
    let mut scene = Scene::new(pose)
        .with(place(&BELL).at(BELL_X, 0., 0.).roll(shake))
        .with(place(&KNOB).at(BELL_X, -13. + press, 0.));
    // Rings spread out from the bell after each press.
    for at in [1., 1.6] {
        let u = span(t, at, at + 0.5);
        if u <= 0. || u >= 1. {
            continue;
        }
        for side in [-1., 1.] {
            for k in 0..2 {
                let r = 15. + 7. * u + 5. * k as f64;
                scene = scene.with(
                    place(&RING_ARC)
                        .at(BELL_X + side * r, -9. - 3. * k as f64, 2.)
                        .yaw(if side < 0. { PI } else { 0. })
                        .size((1. - u) * (1. - 0.3 * k as f64)),
                );
            }
        }
    }
    scene
}

/// A press and release from `at`: 0 to 1 and back within 0.3 s.
fn dip(t: f64, at: f64) -> f64 {
    let u = span(t, at, at + 0.3);
    if u < 0.25 {
        u / 0.25
    } else {
        1. - ease((u - 0.25) / 0.75)
    }
}

/// It holds up a "?" sign, bobs it, spins it, and tilts its head.
fn sign(t: f64, f: &Figure) -> Scene {
    // The bobbing fades out before the spin and back in at the end.
    let bobbing = 1. - ease(span(t, 2.6, 3.)) + ease(span(t, 5.4, 6.));
    let bob = bobbing * bounce(t, 0.75);
    let sway = bobbing * wave(t, 1.5);
    let spin = ease(span(t, 3., 4.));
    let tilt = ease(span(t, 4., 4.4)) * (1. - ease(span(t, 5., 5.5)));
    let mut pose = idle(t);
    pose.y = -2. * bob;
    pose.roll = 0.15 * tilt + 0.05 * sway;
    pose.talk = bob > 0.7;
    pose.eyes = if bobbing > 0.5 {
        Eyes::Happy
    } else if spin < 1. {
        Eyes::look(1., -0.6)
    } else if blinking(t, 3., 1.8) {
        Eyes::Blink
    } else {
        Eyes::OPEN
    };
    Scene::new(pose).with(
        place(&SIGN)
            .at(23., f.eyes + 14. - 3. * bob, -1.)
            .yaw(spin * TAU)
            .roll(0.12 * sway)
            .held(),
    )
}

/// It walks up close to the screen and knocks on the glass.
fn knock(t: f64, f: &Figure) -> Scene {
    let near = ease(span(t, 0.8, 1.8)) * (1. - ease(span(t, 4.4, 5.4)));
    let walking = (0.8..1.8).contains(&t) || (4.4..5.4).contains(&t);
    let knocks = [2.1, 2.5, 2.9];
    let tap: f64 = knocks
        .iter()
        .map(|&k| (span(t, k, k + 0.25) * PI).sin())
        .sum();
    let mut pose = idle(t);
    pose.size = 1. + 0.42 * near;
    pose.z = 7. * near + 1.5 * tap;
    pose.y = if walking { -1.5 * bounce(t, 0.5) } else { 0. };
    pose.pitch = -0.28 * tap;
    pose.talk = walking && (t * 4.) as i32 % 2 == 1;
    pose.roll = 0.12 * ease(span(t, 3.4, 3.7)) * (1. - ease(span(t, 4., 4.4)));
    pose.eyes = if (2.0..3.3).contains(&t) {
        if tap > 0.5 { Eyes::Closed } else { Eyes::Wide }
    } else if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else {
        Eyes::OPEN
    };
    let mut scene = Scene::new(pose);
    // Each knock leaves a ring on the glass in front of it.
    for &k in &knocks {
        let u = span(t, k + 0.12, k + 0.5);
        if u <= 0. || u >= 1. {
            continue;
        }
        scene = scene.with(
            place(&KNOCK_RING)
                .at(f.eyes_x, f.top + 7., f.front + 6.)
                .size(0.5 + 0.9 * u)
                .held(),
        );
    }
    // A glint shows the glass while it is close.
    scene.with(
        place(&GLARE)
            .at(-24., -40., 30.)
            .size(near * pop(span(t, 1.6, 2.)) * (1. - span(t, 4.2, 4.4))),
    )
}

/// It rocks in a rocking chair and hums.
fn rocking(t: f64, f: &Figure) -> Scene {
    // The rockers are an arc of a circle of radius R. The chair rolls on
    // them along the ground.
    const R: f64 = 40.;
    const SEAT: f64 = 8.;
    let a = 0.15 * wave(t, 3.);
    let mut pose = idle(t);
    pose.roll = a;
    pose.x = R * a - a.sin() * (R - SEAT);
    pose.y = -R + a.cos() * (R - SEAT);
    let hum = (t / 1.5).fract() < 0.3;
    pose.talk = hum;
    pose.eyes = if (2.4..4.).contains(&t) {
        if blinking(t, 3., 0.2) {
            Eyes::Blink
        } else {
            Eyes::OPEN
        }
    } else {
        Eyes::Happy
    };
    let mut scene = Scene::new(pose).with(place(&CHAIR).at(0., SEAT, 0.).held());
    for i in 0..2 {
        let u = (t / 3. + i as f64 * 0.5).rem_euclid(1.);
        let size = 0.8 * pop(u * 4.) * (1. - span(u, 0.75, 1.));
        scene = scene.with(
            place(&NOTE)
                .at(
                    pose.x + 25. + 6. * u + 2. * wave(u, 0.5),
                    f.top - 2. - 14. * u,
                    2.,
                )
                .roll(0.2 * wave(u, 1.))
                .size(size)
                .tint(0xa8d8ff),
        );
    }
    scene
}

/// It keeps a beach ball up with its head, stepping under it.
fn keepy(t: f64, f: &Figure) -> Scene {
    // The ball touches the head at 0, 1 and 2 s, each time at another x.
    let spots = [-6., 6., 0., -6.];
    let n = (t.floor() as usize).min(2);
    let u = t - n as f64;
    let ball_x = lerp(spots[n], spots[n + 1], u);
    // A header: the head rises to meet the ball.
    let to_hit = u.min(1. - u);
    let header = (1. - to_hit / 0.12).max(0.);
    let mut pose = idle(t);
    pose.x = lerp(spots[n], spots[n + 1], ease(span(u, 0.15, 0.8)));
    pose.y = -3. * header;
    pose.squash = if u > 0.7 && u < 0.92 {
        0.15 * (span(u, 0.7, 0.92) * PI).sin()
    } else {
        0.
    } - 0.08 * header;
    pose.talk = (0.2..0.8).contains(&u) && (u * 8.) as i32 % 2 == 1;
    let r = 7.2;
    let height = 8. * 4. * u * (1. - u);
    let ball_y = f.top - 3. - r - height;
    pose.eyes = if header > 0.5 {
        Eyes::Happy
    } else {
        Eyes::look(((ball_x - pose.x) / 8.) as f32, -1.)
    };
    Scene::new(pose).with(
        place(&BALL)
            .at(ball_x, ball_y, 0.)
            .roll(-t * TAU / 3.)
            .yaw(0.4),
    )
}

/// Rows of sand an hourglass bulb holds when full.
const SAND: usize = 5;

/// Hourglasses with 0 to 5 rows of sand in the top bulb; the rest is in
/// the bottom bulb.
static GLASSES: LazyLock<Vec<Prop>> = LazyLock::new(|| (0..=SAND).map(glass).collect());

/// An hourglass, 11 wide and 15 high, with `top` rows of sand above; its
/// origin is its middle, so a roll of π turns it over.
fn glass(top: usize) -> Prop {
    let mut k = Kit::new(&[
        Ink::Fixed(0x9a6a44),
        Ink::Fixed(0xd6f0ff),
        Ink::Fixed(0xf3c76b),
    ]);
    k.block([-5, -7, -3], [5, -7, 3], 0);
    k.block([-5, 7, -3], [5, 7, 3], 0);
    for y in -6..=6 {
        let r = 1. + (y as f64).abs() * 0.6;
        let sand = (y < 0 && -y <= top as i32) || (y > 0 && 7 - y <= (SAND - top) as i32);
        k.disc(
            [0., y as f64, 0.],
            Axis::Y,
            r,
            0.5,
            if sand { 2 } else { 1 },
        );
    }
    for x in [-4, 4] {
        k.block([x, -6, 3], [x, 6, 3], 0);
        k.block([x, -6, -3], [x, 6, -3], 0);
    }
    k.build(1.5, [0., 0., 0.])
}

/// A thin stream of falling sand, 6 long, from its top.
static STREAM: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xf3c76b)]);
    k.block([0, 0, 0], [0, 5, 0], 0);
    k.build(1.2, [0., 0., 0.])
});

/// A cartoon glove, 11 wide and 10 high, its palm to the viewer; its
/// origin is the bottom of the cuff, so a roll waves it.
static GLOVE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xfafafa), Ink::Fixed(0xc9cfdb)]);
    k.drawing(
        &[
            "..##.##.##.",
            "..##.##.##.",
            "..##.##.##.",
            "#.########.",
            "##########.",
            ".#########.",
            "..#######..",
            "...######..",
            "..cccccccc.",
            "..cccccccc.",
        ],
        [0, 0, 0],
        2,
        |ch| Some(if ch == 'c' { 1 } else { 0 }),
    );
    k.build(1.8, [5.5, 9.5, -0.5])
});

/// A desk bell without its knob, 13 across; its origin is the middle of
/// its bottom.
static BELL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xffcf40), Ink::Fixed(0x3a3f4b)]);
    k.ball([0., -1.5, 0.], 5.4, 0);
    k.clear([-7, -1, -7], [7, 5, 7]);
    k.disc([0., -0.5, 0.], Axis::Y, 6.6, 0.6, 1);
    k.build(1.8, [0., 0.5, 0.])
});

/// The bell's knob on its rod, 3 across; its origin is the rod's foot.
static KNOB: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xb4bcc6), Ink::Fixed(0x6b7280)]);
    k.rod([0., -1., 0.], [0., 0., 0.], 0.6, 1);
    k.blob([0., -2., 0.], [1.6, 1., 1.6], 0);
    k.build(1.8, [0., 0.5, 0.])
});

/// A sound arc ")", 2 wide and 5 high, that gives light; its origin is
/// its middle.
static RING_ARC: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xfff2a8)]);
    k.drawing(&["#.", ".#", ".#", ".#", "#."], [0, 0, 0], 1, |_| Some(0));
    k.build(1.8, [0.5, 2., 0.])
});

/// A sign on a stick with a "?" on both faces, 13 wide; its origin is the
/// stick's foot.
static SIGN: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf4f1e8),
        Ink::Fixed(0x9a6a44),
        Ink::Fixed(0x4f7bff),
    ]);
    k.block([-6, -19, 0], [6, -10, 0], 0);
    k.block([-1, -9, 0], [0, 0, 0], 1);
    let mark = [
        ".###.", "##.##", "...##", "..##.", "..#..", ".....", "..#..",
    ];
    k.drawing(&mark, [-2, -18, 1], 1, |_| Some(2));
    let back: Vec<String> = mark.iter().map(|row| row.chars().rev().collect()).collect();
    let back: Vec<&str> = back.iter().map(String::as_str).collect();
    k.drawing(&back, [-2, -18, -1], 1, |_| Some(2));
    k.build(1.6, [0., 0.5, 0.])
});

/// A ring that gives light, 9 across, facing the viewer: a knock on the
/// glass. Its origin is its middle.
static KNOCK_RING: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xe8f4ff)]);
    k.ring([0., 0., 0.], Axis::Z, 4.5, 3.4, 0., 0);
    k.build(1.4, [0., 0., 0.])
});

/// Two slanted glints of light on glass, 7 wide and 9 high; its origin is
/// its middle.
static GLARE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xcfe6ff)]);
    k.drawing(
        &[
            "....##.", "...##..", "..##..#", ".##..##", "##..##.", "#..##..", "..##...", ".##....",
            "##.....",
        ],
        [0, 0, 0],
        1,
        |_| Some(0),
    );
    k.build(1.4, [3., 4., 0.])
});

/// A wooden rocking chair seen from the front, 46 wide; its origin is the
/// middle of the rockers' lowest point, and the seat is 8 above it.
static CHAIR: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x9a6a44), Ink::Fixed(0x7a4f32)]);
    // Rockers: part of a circle 20 cells round.
    for z in [-3, 3] {
        for x in -11..=11_i32 {
            let lift = 20. - (400. - (x * x) as f64).sqrt();
            k.dot([x, -(lift.round() as i32), z], 1);
        }
    }
    for x in [-7, 7] {
        for z in [-3, 3] {
            k.block([x, -2, z], [x, -1, z], 1);
        }
    }
    // The seat, the back and the arms.
    k.block([-9, -3, -4], [9, -3, 3], 0);
    for x in [-9, 9] {
        k.block([x, -23, -4], [x, -4, -4], 0);
        k.block([x, -11, -3], [x, -11, 3], 0);
        k.block([x, -10, 3], [x, -4, 3], 0);
    }
    k.block([-9, -23, -4], [9, -22, -4], 0);
    k.block([-9, -16, -4], [9, -16, -4], 0);
    k.build(2., [0., 0.5, 0.])
});

/// A beach ball, 9 across, in six coloured slices; its origin is its
/// middle.
static BALL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf5f6fa),
        Ink::Fixed(0xe5534b),
        Ink::Fixed(0x4f7bff),
        Ink::Fixed(0xffcf40),
    ]);
    k.ball([0., 0., 0.], 4.5, 0);
    k.paint(1, |[x, _, z]| slice(x, z) == 0);
    k.paint(2, |[x, _, z]| slice(x, z) == 2);
    k.paint(3, |[x, _, z]| slice(x, z) == 4);
    k.build(1.6, [0., 0., 0.])
});

/// Which of six slices around the up axis the cell (x, z) is in.
fn slice(x: i32, z: i32) -> i32 {
    let a = (z as f64).atan2(x as f64) + PI;
    ((a / TAU * 6.).floor() as i32).rem_euclid(6)
}
