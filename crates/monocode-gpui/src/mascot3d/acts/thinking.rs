//! Thinking: the mascot works something out.
use super::{Act, blinking, bounce, ease, ease_out, hop, idle, pop, span, wave};
use crate::mascot3d::kit::{Ink, Kit, Prop};
use crate::mascot3d::props::{
    BOLT, BULB, BULB_LIT, CLOUD, DROP, EXCLAIM, GEAR, GEAR_SMALL, GLOW_BIT, PUFF, QUESTION, SPARK,
};
use crate::mascot3d::{Eyes, Figure, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "thought cloud",
        length: 6.,
        play: cloud,
    },
    Act {
        name: "light bulb",
        length: 6.,
        play: bulb,
    },
    Act {
        name: "gears",
        length: 6.,
        play: gears,
    },
    Act {
        name: "question to idea",
        length: 6.,
        play: question,
    },
    Act {
        name: "pacing",
        length: 6.,
        play: pacing,
    },
    Act {
        name: "orbiting ideas",
        length: 3.,
        play: orbit,
    },
    Act {
        name: "puzzle pieces",
        length: 6.,
        play: puzzle,
    },
    Act {
        name: "levitating",
        length: 6.,
        play: levitate,
    },
    Act {
        name: "twisty cube",
        length: 6.,
        play: twisty,
    },
    Act {
        name: "brainstorm",
        length: 6.,
        play: storm,
    },
];

/// Three dots rise from the head to a cloud with a turning gear in it.
fn cloud(t: f64, f: &Figure) -> Scene {
    let mut pose = idle(t);
    if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(0.8, -1.);
    }
    pose.roll = 0.05 * wave(t, 3.);
    let fade = 1. - span(t, 5.4, 5.9);
    let mut scene = Scene::new(pose);
    for (i, (x, y)) in [(12., 1.), (16., -4.), (20., -9.)].into_iter().enumerate() {
        let start = 0.2 + i as f64 * 0.25;
        let size = (0.45 + 0.2 * i as f64) * pop(span(t, start, start + 0.3)) * fade;
        let bob = wave(t + i as f64 * 0.4, 2.);
        scene = scene.with(place(&PUFF).at(x, f.top + y + bob, 0.).size(size));
    }
    let size = pop(span(t, 1., 1.5)) * fade;
    let y = f.top - 12. + 1.5 * wave(t, 3.);
    scene.with(place(&CLOUD).at(26., y, 0.).size(size)).with(
        place(&GEAR_SMALL)
            .at(26., y - 7. * size, 3.5 * size)
            .roll(t * 2.5)
            .size(size)
            .tint(0x8c97b2),
    )
}

/// A bulb rises over the head, flickers, lights up, and the mascot jumps.
fn bulb(t: f64, f: &Figure) -> Scene {
    let lit = t >= 2.4 || (t > 1.2 && (t * 9.) as i32 % 3 == 0);
    let gone = 1. - span(t, 5.5, 5.95);
    let (height, squash) = hop(span(t, 2.4, 3.1));
    let mut pose = idle(t);
    pose.y = -height * 9.;
    pose.squash += squash;
    pose.eyes = if t < 2.4 {
        Eyes::look(0., -1.)
    } else if t < 3.3 {
        Eyes::Wide
    } else {
        Eyes::Happy
    };
    let y = f.top - 1. - 5. * ease_out(span(t, 0.1, 0.9)) + wave(t, 2.);
    let mut scene = Scene::new(pose).with(
        place(if lit { &BULB_LIT } else { &BULB })
            .at(0., y, 0.)
            .yaw(0.4 * wave(t, 3.))
            .size(pop(span(t, 0.1, 0.6)) * gone)
            .held(),
    );
    if t > 2.4 {
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + t * 1.4;
            let r = 11. + wave(t + i as f64, 0.8);
            let twinkle = (0.7 + 0.3 * wave(t + i as f64 * 0.37, 0.4)) * pop(span(t, 2.4, 2.8));
            scene = scene.with(
                place(&SPARK)
                    .at(a.cos() * r, y - 8. + a.sin() * r * 0.8, 2.)
                    .size(twinkle * gone)
                    .held(),
            );
        }
    }
    scene
}

/// Two gears turn together over the head.
fn gears(t: f64, f: &Figure) -> Scene {
    let mut pose = idle(t);
    pose.eyes = if blinking(t, 3., 2.2) {
        Eyes::Blink
    } else {
        Eyes::Focused
    };
    pose.roll = 0.06 * wave(t, 3.);
    // In one loop the big gear (8 teeth) turns 3 times and the small one
    // (6 teeth) 4 times, so the teeth stay meshed and the loop is seamless.
    let turn = t * TAU / 2.;
    Scene::new(pose)
        .with(place(&GEAR).at(-5., f.top - 10., 0.).roll(turn).held())
        .with(
            place(&GEAR_SMALL)
                .at(4., f.top - 14., 0.)
                .roll(-turn * 8. / 6. + 0.26)
                .tint(0xd9a441)
                .held(),
        )
}

/// A question mark turns over the head; then it is an idea.
fn question(t: f64, f: &Figure) -> Scene {
    let idea = t >= 4.;
    let side = if (t / 1.5) as i32 % 2 == 0 { -1. } else { 1. };
    let mut pose = idle(t);
    let (height, squash) = hop(span(t, 4., 4.6));
    pose.y = -height * 8.;
    pose.squash += squash;
    pose.roll = if idea {
        0.
    } else {
        0.12 * side * ease(span(t % 1.5, 0., 0.4))
    };
    pose.eyes = if idea && t < 5.5 {
        Eyes::Wide
    } else if idea {
        // Back to the look it starts with, for the next loop.
        Eyes::look(-0.8, -1.)
    } else if pose.eyes == Eyes::OPEN {
        Eyes::look(side as f32 * 0.8, -1.)
    } else {
        pose.eyes
    };
    let y = f.top - 9. + 1.5 * wave(t, 2.);
    let gone = 1. - span(t, 5.5, 5.95);
    let mark = if idea {
        place(&EXCLAIM)
            .at(0., y, 0.)
            .size(pop(span(t, 4., 4.4)) * 1.3 * gone)
    } else {
        place(&QUESTION)
            .at(0., y, 0.)
            .yaw(t * 1.6)
            .size(pop(span(t, 0., 0.4)) * 1.2 * (1. - span(t, 3.8, 4.)))
    };
    Scene::new(pose).with(mark.held())
}

/// It paces from side to side, turning at each end, deep in thought.
fn pacing(t: f64, f: &Figure) -> Scene {
    // Right for 2.6 s, turn, left for 2.6 s, turn.
    let (x, facing) = if t < 2.6 {
        (-12. + 24. * ease(t / 2.6), 1.)
    } else if t < 3. {
        (12., 1. - 2. * ease(span(t, 2.6, 3.)))
    } else if t < 5.6 {
        (12. - 24. * ease((t - 3.) / 2.6), -1.)
    } else {
        (-12., -1. + 2. * ease(span(t, 5.6, 6.)))
    };
    let walking = !(2.6..3.).contains(&t) && t < 5.6;
    let mut pose = idle(t);
    pose.x = x;
    pose.yaw = facing * 0.9;
    pose.y = if walking { -bounce(t, 0.5) * 1.5 } else { 0. };
    pose.talk = walking && (t * 4.) as i32 % 2 == 1;
    if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(0., -0.6);
    }
    let mut scene = Scene::new(pose);
    for i in 0..3 {
        let u = (t / 1.5 - i as f64 / 3.).rem_euclid(1.);
        scene = scene.with(
            place(&PUFF)
                .at(9. + i as f64 * 6., f.top - 3. - i as f64 * 4., 0.)
                .size(0.75 * pop(u * 2.).min(1.) * (1. - span(u, 0.8, 1.)))
                .tint(0xd7dce6)
                .held(),
        );
    }
    scene
}

/// Three lights circle the head like electrons; the eyes follow one.
fn orbit(t: f64, f: &Figure) -> Scene {
    let a = t * TAU / 3.;
    let mut pose = idle(t);
    pose.yaw = 0.2 * wave(t, 3.);
    if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(a.cos() as f32, (a.sin() * 0.5) as f32 - 0.3);
    }
    let center = [0., f.top + 6., 0.];
    let mut scene = Scene::new(pose);
    for (i, color) in [0x7ee787, 0x79c0ff, 0xff9bd2].into_iter().enumerate() {
        let tilt = i as f64 * PI / 3. - 0.5;
        let b = a + i as f64 * TAU / 3.;
        let (x, y, z) = (b.cos() * 22., b.sin() * 6., b.sin() * 14.);
        let (y, z) = (y * tilt.cos() - z * tilt.sin() * 0.3, z);
        scene = scene.with(
            place(&GLOW_BIT)
                .at(center[0] + x, center[1] + y, center[2] + z)
                .size(2.)
                .tint(color),
        );
    }
    scene
}

/// Two puzzle pieces drift in over the head and click together.
fn puzzle(t: f64, f: &Figure) -> Scene {
    let join = ease(span(t, 0.3, 2.8));
    let click = span(t, 2.8, 3.3);
    let gone = 1. - span(t, 5.5, 5.95);
    let (height, squash) = hop(span(t, 2.8, 3.5));
    let mut pose = idle(t);
    pose.y = -height * 7.;
    pose.squash += squash;
    pose.eyes = if t < 2.8 {
        Eyes::look((2. * join - 1.) as f32 * 0.6, -1.)
    } else if t < 5.5 {
        Eyes::Happy
    } else {
        Eyes::look(-0.6, -1.)
    };
    let y = f.top - 12. + wave(t, 3.);
    let apart = (1. - join) * 14.;
    let size = pop(span(t, 0., 0.5)) * gone * 1.4;
    let mut scene = Scene::new(pose)
        .with(
            place(&PIECE_A)
                .at(-2.6 * size - apart, y, 0.)
                .roll((1. - join) * 0.6)
                .size(size)
                .held(),
        )
        .with(
            place(&PIECE_B)
                .at(2.6 * size + apart, y, 0.)
                .roll(-(1. - join) * 0.6)
                .size(size)
                .held(),
        );
    if click > 0. && click < 1. {
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + PI / 4.;
            let r = 6. + 10. * click;
            scene = scene.with(
                place(&SPARK)
                    .at(a.cos() * r, y + a.sin() * r, 2.)
                    .size(1. - click)
                    .held(),
            );
        }
    }
    scene
}

/// It floats up, eyes shut, turning slowly among twinkles.
fn levitate(t: f64, f: &Figure) -> Scene {
    let rise = ease(span(t, 0., 1.)) * (1. - ease(span(t, 5., 6.)));
    let mut pose = idle(t);
    pose.y = -rise * (7. + 1.5 * wave(t, 2.));
    pose.yaw = 0.3 * wave(t, 6.);
    pose.eyes = Eyes::Closed;
    let mut scene = Scene::new(pose);
    for i in 0..5 {
        let a = i as f64 * TAU / 5. + t * TAU / 6.;
        let twinkle = 0.6 + 0.4 * wave(t + i as f64 * 0.31, 0.7);
        scene = scene.with(
            place(&SPARK)
                .at(
                    a.cos() * 24.,
                    f.top + 14. + a.sin() * 5. - rise * 7.,
                    a.sin() * 10.,
                )
                .size(twinkle * rise),
        );
    }
    scene
}

/// It turns a twisty cube in front of itself, one layer at a time.
fn twisty(t: f64, f: &Figure) -> Scene {
    let step = (t / 1.5).floor();
    let twist = (step + ease(span(t % 1.5, 0.6, 1.0))) * PI / 2.;
    let (_, squash) = hop(span(t % 1.5, 0.95, 1.4));
    let mut pose = idle(t);
    pose.squash += squash * 0.4;
    pose.eyes = if blinking(t, 3., 0.4) {
        Eyes::Blink
    } else {
        Eyes::Focused
    };
    let spin = 0.6 + 0.4 * wave(t, 6.);
    let at = [0., -12., f.front + 9.];
    Scene::new(pose)
        .with(
            place(&TWISTY_BASE)
                .at(at[0], at[1], at[2])
                .yaw(spin)
                .pitch(-0.3)
                .size(1.6)
                .held(),
        )
        .with(
            place(&TWISTY_TOP)
                .at(at[0], at[1], at[2])
                .yaw(spin + twist)
                .pitch(-0.3)
                .size(1.6)
                .held(),
        )
}

/// A small storm cloud rains over the head; lightning brings ideas.
fn storm(t: f64, f: &Figure) -> Scene {
    let flash = (t % 2.) > 1.4 && (t % 2.) < 1.65;
    let mut pose = idle(t);
    if flash {
        pose.eyes = Eyes::Wide;
        pose.squash = 0.12;
    } else if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(0., -1.);
    }
    let y = f.top - 12. + wave(t, 3.);
    let mut scene =
        Scene::new(pose).with(place(&CLOUD).at(0., y, 0.).size(0.8).tint(0x8f98ab).held());
    for i in 0..4 {
        let u = (t * 1.5 + i as f64 * 0.27).rem_euclid(1.);
        scene = scene.with(
            place(&DROP)
                .at(-6. + i as f64 * 4., y + 1. + u * 10., 0.)
                .size(span(u, 0., 0.15) * (1. - span(u, 0.8, 1.)))
                .held(),
        );
    }
    if flash {
        scene = scene.with(place(&BOLT).at(5., y + 4., 2.).size(1.2).held());
        for i in 0..3 {
            let a = i as f64 * TAU / 3. + t;
            scene = scene.with(
                place(&SPARK)
                    .at(a.cos() * 18., f.top + 8. + a.sin() * 6., 3.)
                    .size(0.8)
                    .held(),
            );
        }
    }
    scene
}

/// The left puzzle piece: a tab to the right. 8 × 7, its origin the middle
/// of its square part.
static PIECE_A: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x5aa9ff)]);
    k.drawing(
        &[
            "######..", "######..", "#######.", "########", "#######.", "######..", "######..",
        ],
        [0, 0, 0],
        2,
        |_| Some(0),
    );
    k.build(1., [2.5, 3., -0.5])
});

/// The right puzzle piece: a hollow to the left for the tab. 6 × 7.
static PIECE_B: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xffb547)]);
    k.drawing(
        &[
            "######", "######", ".#####", "..####", ".#####", "######", "######",
        ],
        [0, 0, 0],
        2,
        |_| Some(0),
    );
    k.build(1., [2.5, 3., -0.5])
});

const TWISTY_COLOURS: [Ink; 6] = [
    Ink::Fixed(0xf5f5f5),
    Ink::Fixed(0xffd23f),
    Ink::Fixed(0xff7b3a),
    Ink::Fixed(0xe63946),
    Ink::Fixed(0x2bb38f),
    Ink::Fixed(0x4f7bff),
];

fn twisty_layer(rows: std::ops::RangeInclusive<i32>) -> Prop {
    let mut k = Kit::new(&TWISTY_COLOURS);
    for x in 0..3 {
        for y in rows.clone() {
            for z in 0..3 {
                let colour = (x * 7 + y * 3 + z * 5 + x * z) as usize % 6;
                k.dot([x, y, z], colour as u8);
            }
        }
    }
    k.build(2.5, [1., 1., 1.])
}

/// A twisty cube's top layer and the two below it, 7.5 a side together;
/// the origin is the cube's middle.
static TWISTY_TOP: LazyLock<Prop> = LazyLock::new(|| twisty_layer(0..=0));
static TWISTY_BASE: LazyLock<Prop> = LazyLock::new(|| twisty_layer(1..=2));
