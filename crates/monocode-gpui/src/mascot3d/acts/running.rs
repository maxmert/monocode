//! Running: the mascot runs a command. Things whirr, launch, roll and tick.
use super::{Act, blinking, ease, ease_in, ease_out, hop, idle, lerp, pop, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{CHECK, CRATE, DROP, PUFF, SPARK};
use crate::mascot3d::{Eyes, Figure, Item, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "terminal",
        length: 6.,
        play: terminal,
    },
    Act {
        name: "jogging",
        length: 2.,
        play: jog,
    },
    Act {
        name: "rocket",
        length: 6.,
        play: rocket,
    },
    Act {
        name: "crank machine",
        length: 3.,
        play: crank,
    },
    Act {
        name: "conveyor belt",
        length: 3.,
        play: conveyor,
    },
    Act {
        name: "hamster wheel",
        length: 3.,
        play: wheel,
    },
    Act {
        name: "play button",
        length: 3.,
        play: button,
    },
    Act {
        name: "lever and lights",
        length: 6.,
        play: lever,
    },
    Act {
        name: "stopwatch",
        length: 6.,
        play: stopwatch,
    },
    Act {
        name: "steam train",
        length: 3.,
        play: train,
    },
    Act {
        name: "skateboard",
        length: 3.,
        play: skate,
    },
];

const GREY: u32 = 0x8b949e;
const WHITE: u32 = 0xe6edf3;
const YELLOW: u32 = 0xe3b341;
const GREEN: u32 = 0x3fb950;

/// It types a command into a terminal; the output scrolls up and ends with
/// a green line.
fn terminal(t: f64, _f: &Figure) -> Scene {
    const AT: [f64; 3] = [27., -18., -2.];
    // Ten lines of output, the "done" line, then the prompt.
    const LENGTHS: [usize; 12] = [12, 7, 15, 9, 18, 6, 13, 10, 16, 8, 9, 1];
    const COLOURS: [u32; 12] = [
        GREY, WHITE, GREY, GREY, YELLOW, GREY, WHITE, GREY, GREY, WHITE, GREEN, GREEN,
    ];
    const COMMAND: usize = 8;
    let out_at = |i: usize| match i {
        0..=9 => 1.3 + 0.24 * i as f64,
        10 => 3.9,
        _ => 4.4,
    };
    // Line k of the endless log, and when it comes out.
    let when = |k: i64| 6. * k.div_euclid(12) as f64 + out_at(k.rem_euclid(12) as usize);
    let newest = (0..12).filter(|&k| when(k) <= t).max().unwrap_or(-1);
    let since = t - when(newest);
    let scroll = 1. - ease(span(since, 0., 0.08));
    let window = place(&TERMINAL).at(AT[0], AT[1], AT[2]).size(1.25);
    let mut items = vec![window];
    for back in 0..9 {
        let k = newest - back;
        let i = k.rem_euclid(12) as usize;
        let row = 7. - back as f64 + scroll;
        if !(-0.2..=7.2).contains(&row) {
            continue;
        }
        let y = -6.5 + 2. * row;
        if i == 11 {
            // The prompt: a green "$", then the command as it is typed.
            let typed = (span(t - when(k), 1.9, 2.6) * COMMAND as f64).floor() as usize;
            items.push(on(&window, &GLOW_BARS[1], [-11., y, 0.6]).tint(GREEN));
            if typed > 0 {
                items.push(on(&window, &GLOW_BARS[typed], [-9., y, 0.6]).tint(WHITE));
            }
            let blink = (t * 2.).fract() < 0.5 || (t - when(k)) > 1.9;
            if k == newest && blink {
                let x = -9. + typed as f64;
                items.push(on(&window, &GLOW_BARS[1], [x, y, 0.6]).tint(WHITE));
            }
        } else if i == 10 {
            items.push(on(&window, &GLOW_BARS[2], [-11., y, 0.6]).tint(GREEN));
            items.push(on(&window, &GLOW_BARS[LENGTHS[i]], [-8., y, 0.6]).tint(GREEN));
        } else {
            items.push(on(&window, &GLOW_BARS[LENGTHS[i]], [-11., y, 0.6]).tint(COLOURS[i]));
        }
    }
    let output = (1.3..3.9).contains(&t);
    let typing = (0.3..1.0).contains(&t);
    let mut pose = idle(t);
    let (lift, squash) = hop(span(t, 3.9, 4.4));
    let enter = bump(span(t, 1.05, 1.3));
    pose.x = -12.;
    pose.yaw = 0.4;
    pose.y = -lift * 7.
        - if output {
            bump(span(since, 0., 0.2))
        } else {
            0.
        };
    pose.squash += squash
        + 0.12 * enter
        + if typing {
            0.04 * bump((t * 7.).fract())
        } else {
            0.
        };
    pose.pitch = if output {
        0.05 * bump(span(since, 0., 0.2))
    } else {
        0.
    };
    pose.eyes = if (3.9..4.45).contains(&t) {
        Eyes::Happy
    } else if blinking(t, 3., 2.6) {
        Eyes::Blink
    } else if typing {
        Eyes::Focused
    } else if output {
        Eyes::look(1., 0.6)
    } else {
        Eyes::look(1., 0.1)
    };
    Scene::new(pose).with_all(items)
}

/// It runs to the right, fast, and dust puffs fly behind. On the composer
/// it really runs along (see [`Scene::pace`]).
fn jog(t: f64, f: &Figure) -> Scene {
    const STEP: f64 = 0.25;
    /// How fast it runs, in pixels a second: 16 a step.
    const PACE: f64 = 64.;
    let n = (t / STEP).floor() as i64;
    let local = t / STEP - n as f64;
    let mut pose = idle(t);
    pose.yaw = 1.05;
    pose.y = -3.5 * bump(local);
    pose.squash = 0.12 * (1. - bump(local)).powi(4) - 0.05 * bump(local);
    pose.roll = 0.13;
    pose.talk = n.rem_euclid(2) == 1;
    pose.eyes = if blinking(t, 2., 1.3) {
        Eyes::Blink
    } else {
        Eyes::Focused
    };
    let mut scene = Scene::new(pose);
    scene.pace = PACE;
    // A puff of dust from each step, blown back.
    for back in 0..3 {
        let born = (n - back) as f64 * STEP;
        let u = span(t - born, 0., 0.7);
        if u >= 1. {
            continue;
        }
        scene = scene.with(
            place(&PUFF)
                .at(
                    -9. - 16. * ease_out(u),
                    -2. - 4. * u,
                    2. + 2. * (n - back).rem_euclid(2) as f64,
                )
                .size((0.8 + 0.9 * u) * (1. - ease_in(u)))
                .tint(0xd8c9b0),
        );
    }
    // Streaks of speed behind it.
    for (i, y) in [-26., -17., -9.].into_iter().enumerate() {
        let u = (t / 0.5 + i as f64 * 0.37).fract();
        scene = scene.with(
            place(&STREAK)
                .at(-18. - 22. * u, y, -4.)
                .size(bump(u))
                .tint(0xc9d1d9),
        );
    }
    // Sweat flies off now and then.
    let u = (t + 0.3).fract();
    if u < 0.6 {
        let v = u / 0.6;
        scene = scene.with(
            place(&DROP)
                .at(2. - 16. * v, f.top + 4. - 6. * v + 14. * v * v, 2.)
                .roll(-1.)
                .size(1. - ease_in(v)),
        );
    }
    scene
}

/// A rocket shakes, launches on a plume of smoke, and floats back down on
/// a parachute.
fn rocket(t: f64, _f: &Figure) -> Scene {
    const PAD: [f64; 3] = [24., 0., 0.];
    const APEX: f64 = -27.;
    let climb = ease(span(t, 0.95, 2.15));
    let descend = span(t, 2.35, 5.3);
    let height = if t < 2.35 {
        APEX * climb
    } else {
        lerp(APEX, 0., ease_out(descend * 0.6 + 0.4 * descend * descend))
    };
    let landed = t >= 5.3;
    let height = if landed { 0. } else { height };
    let rumble = if t < 0.95 { span(t, 0.35, 0.95) } else { 0. };
    let sway = 4. * (t * 2.3).sin() * bump(descend);
    let x = PAD[0] + 0.6 * rumble * (t * 70.).sin() + sway;
    let y = -1.2 + height;
    let tilt = 0.18 * (t * 2.3).cos() * bump(descend);
    let mut pose = idle(t);
    let (lift, squash) = hop(span(t, 0.95, 1.5));
    let (lift2, squash2) = hop(span(t, 5.3, 5.8));
    pose.x = -12.;
    pose.yaw = 0.35;
    pose.y = -lift * 8. - lift2 * 6.;
    pose.squash += squash + squash2 + 0.08 * rumble;
    pose.eyes = if (5.3..5.8).contains(&t) {
        Eyes::Happy
    } else if (0.6..1.2).contains(&t) {
        Eyes::Wide
    } else if blinking(t, 3., 2.9) {
        Eyes::Blink
    } else if (1.2..5.3).contains(&t) {
        Eyes::look(0.7, (-1. + 1.3 * descend) as f32)
    } else {
        Eyes::look(1., 0.2)
    };
    let mut scene = Scene::new(pose)
        .with(place(&LAUNCH_PAD).at(PAD[0], PAD[1], PAD[2]))
        .with(place(&ROCKET).at(x, y, 0.).roll(tilt));
    // The flame while the engine burns.
    let burn = span(t, 0.9, 1.0) * (1. - span(t, 1.7, 1.9));
    if burn > 0. {
        scene = scene.with(
            place(&FLAME)
                .at(x, y + 0.5, 0.)
                .size(burn * (0.85 + 0.2 * (t * 40.).sin().abs())),
        );
    }
    // The parachute opens at the top and folds away after the landing.
    let chute = pop(span(t, 2.15, 2.45)) * (1. - ease_in(span(t, 5.35, 5.8)));
    if chute > 0. {
        scene = scene.with(
            place(&PARACHUTE)
                .at(x - 17.6 * tilt.sin(), y - 17.6 * tilt.cos(), 0.)
                .roll(tilt)
                .size(chute),
        );
    }
    // Smoke: a cloud on the pad, and a trail behind the rocket.
    let cloud = span(t, 0.5, 1.2) * (1. - span(t, 1.6, 2.5));
    for side in [-1., 1.] {
        scene = scene.with(
            place(&PUFF)
                .at(PAD[0] + side * (5. + 6. * cloud), -2., 4.)
                .size(1.5 * cloud)
                .tint(0xe4e7eb),
        );
    }
    for j in 0..7 {
        let born = 1.0 + 0.11 * j as f64;
        let u = span(t, born, born + 0.9);
        if u <= 0. || u >= 1. {
            continue;
        }
        let at = -1.2 + APEX * ease(span(born, 0.95, 2.15));
        scene = scene.with(
            place(&PUFF)
                .at(PAD[0] + 2. * wave(j as f64, 2.3), at + 3., 1.)
                .size((0.6 + 0.8 * u) * (1. - ease_in(u)))
                .tint(0xd6dae0),
        );
    }
    scene
}

/// It turns a crank on a machine; two pistons pump and steam puffs out.
fn crank(t: f64, _f: &Figure) -> Scene {
    const AT: [f64; 3] = [-24., 0., 0.];
    let angle = t.fract() * TAU;
    let mut pose = idle(t);
    pose.x = 8. + 1.5 * angle.cos();
    pose.y = -1. - angle.sin();
    pose.yaw = -0.45;
    pose.roll = -0.05 - 0.04 * angle.sin();
    pose.squash += 0.04 * angle.cos();
    pose.eyes = if blinking(t, 3., 2.2) {
        Eyes::Blink
    } else {
        Eyes::Focused
    };
    let mut scene = Scene::new(pose)
        .with(place(&ENGINE_BOX).at(AT[0], AT[1], AT[2]))
        .with(place(&CRANK).at(AT[0] + 7.2, -7.8, 8.).roll(angle));
    // The pistons move against each other.
    for (i, x) in [-6.5, 3.9].into_iter().enumerate() {
        let stroke = 2.6 * (1. + (angle + i as f64 * PI).sin());
        scene = scene.with(place(&PISTON).at(AT[0] + x, -14.3 - stroke, 0.));
    }
    // A gauge needle shivers.
    scene = scene.with(
        place(&NEEDLE)
            .at(AT[0] - 5.2, -9.1, 8.5)
            .roll(0.7 + 0.25 * (angle * 2.).sin()),
    );
    // A puff of steam at each stroke.
    for i in 0..2 {
        let v = (t + 0.5 * i as f64).fract();
        scene = scene.with(
            place(&PUFF)
                .at(AT[0] + 9.1 - 4. * v, -20. - 18. * v, -2.)
                .size((0.5 + 0.9 * v) * span(v, 0., 0.12) * (1. - ease_in(v)))
                .tint(0xeef1f4),
        );
    }
    scene
}

/// Boxes ride a conveyor belt past it; each gets a check mark.
fn conveyor(t: f64, _f: &Figure) -> Scene {
    const Z: f64 = 13.;
    const TOP: f64 = -8.4;
    const TINTS: [Option<u32>; 3] = [None, Some(0x7aa6e8), Some(0xe88aa6)];
    let mut items = vec![place(&BELT).at(0., 0., Z)];
    // Marks on the belt move with it.
    for i in 0..6 {
        let x = (i as f64 * 12. + 20. * t).rem_euclid(72.) - 36.;
        if x.abs() < 32. {
            items.push(
                place(&STREAK)
                    .at(x - 1.5, -5.4, Z + 5.5)
                    .size(0.5)
                    .tint(0xa4adb8),
            );
        }
    }
    for side in [-1., 1.] {
        items.push(
            place(&ROLLER)
                .at(side * 36., -5.4, Z)
                .roll((t * 2.).fract() * TAU),
        );
    }
    let mut nearest = (f64::MAX, 0.);
    let mut nod: f64 = 0.;
    for (k, tint) in TINTS.iter().enumerate() {
        let p = (t / 3. + k as f64 / 3.).fract();
        let x = lerp(-31., 31., p);
        let size = span(p, 0., 0.06) * (1. - span(p, 0.94, 1.));
        let mut item = place(&CRATE).at(x, TOP, Z).size(0.62 * size);
        if let Some(colour) = tint {
            item = item.tint(*colour);
        }
        items.push(item);
        let mark = pop(span(p, 0.5, 0.56)) * (1. - span(p, 0.82, 0.88));
        if mark > 0. {
            items.push(place(&CHECK).at(x, TOP - 17., Z + 2.).size(mark));
        }
        if (x - 2.).abs() < nearest.0 && p < 0.6 {
            nearest = ((x - 2.).abs(), x);
        }
        nod = nod.max(bump(span(p, 0.47, 0.6)));
    }
    let mut pose = idle(t);
    pose.pitch = 0.16 * nod;
    pose.squash += 0.08 * nod;
    pose.yaw = 0.3 * (nearest.1 / 31.);
    pose.eyes = if blinking(t, 3., 2.75) {
        Eyes::Blink
    } else {
        Eyes::look((nearest.1 / 25.).clamp(-1., 1.) as f32, 0.8)
    };
    Scene::new(pose).with_all(items)
}

/// It runs inside a hamster wheel; once a loop the wheel carries it round.
fn wheel(t: f64, _f: &Figure) -> Scene {
    const CENTER: f64 = -27.5;
    const FEET: f64 = 24.;
    let spin = t.fract() * TAU;
    // Six steps a second.
    let n = (t * 6.).floor() as i64;
    let local = t * 6. - n as f64;
    let ride = ease(span(t, 1.5, 2.5));
    let riding = ride > 0. && ride < 1.;
    let a = ride * TAU;
    let dizzy = span(t, 2.5, 2.95);
    let mut pose = idle(t);
    pose.yaw = 0.7;
    pose.x = -FEET * a.sin();
    pose.y = CENTER + FEET * a.cos() - if riding { 0. } else { 2.5 * bump(local) };
    pose.roll = if riding {
        a
    } else {
        0.12 + 0.25 * bump(dizzy) * (dizzy * TAU * 2.).sin()
    };
    pose.talk = !riding && n.rem_euclid(2) == 1;
    pose.squash += if riding {
        0.
    } else {
        0.08 * (1. - bump(local)).powi(4)
    };
    pose.eyes = if riding {
        Eyes::Wide
    } else if dizzy > 0. && dizzy < 1. {
        Eyes::Crossed
    } else if blinking(t, 3., 0.9) {
        Eyes::Blink
    } else {
        Eyes::Focused
    };
    let mut scene = Scene::new(pose)
        .with(place(&STAND).at(0., 0., 0.))
        .with(place(&WHEEL).at(0., CENTER, 0.).roll(spin));
    if !riding {
        let u = t.fract();
        if u < 0.5 {
            let v = u / 0.5;
            scene = scene.with(
                place(&DROP)
                    .at(-4. - 10. * v, CENTER + 4. - 4. * v + 10. * v * v, 3.)
                    .size(span(v, 0., 0.15) * (1. - ease_in(v))),
            );
        }
    }
    scene
}

/// It jumps and stomps a big button; a play sign pops up over it.
fn button(t: f64, f: &Figure) -> Scene {
    let (lift, squash) = hop(span(t, 0.3, 1.1));
    let press = ease_out(span(t, 1.04, 1.12)) * (1. - ease(span(t, 2.55, 2.8)));
    let cap = -3.9 + 2.6 * press;
    let spring = bump(span(t, 2.55, 2.95));
    let mut pose = idle(t);
    pose.y = cap - 3.9 - lift * 11. - 2. * spring;
    pose.squash += squash + 0.12 * bump(span(t, 1.1, 1.45));
    pose.eyes = if (1.12..2.6).contains(&t) {
        Eyes::Stars
    } else if (0.3..1.1).contains(&t) {
        Eyes::Focused
    } else {
        Eyes::look(0., 1.)
    };
    let sign = pop(span(t, 1.12, 1.45)) * (1. - ease_in(span(t, 2.45, 2.7)));
    let mut scene = Scene::new(pose)
        .with(place(&BUTTON_BASE))
        .with(place(&BUTTON_CAP).at(0., cap, 0.));
    if sign > 0. {
        let y = f.top - 18. + 1.5 * wave(t, 1.);
        scene = scene.with(
            place(&PLAY)
                .at(0., y, 2.)
                .size(1.3 * sign)
                .yaw(0.25 * wave(t, 1.5)),
        );
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + PI / 4. + t;
            scene = scene.with(
                place(&SPARK)
                    .at(a.cos() * 16., y + a.sin() * 9., 3.)
                    .size(sign * (0.7 + 0.3 * wave(t + i as f64 * 0.2, 0.4))),
            );
        }
    }
    let ring = span(t, 1.1, 1.75);
    if ring > 0. && ring < 1. {
        scene = scene.with(
            place(&RIPPLE)
                .at(0., -0.5, 0.)
                .size(1.5 + 0.7 * ease_out(ring))
                .tint(if ring < 0.7 { 0x7ee787 } else { 0x2f6f3a }),
        );
    }
    scene
}

/// It shoves a lever; lamps light up one by one, flash, and go out.
fn lever(t: f64, _f: &Figure) -> Scene {
    const LAMPS: [u32; 5] = [0x3fb950, 0x7ee787, 0xffd33d, 0xff9f43, 0xff5f57];
    const PANEL_X: f64 = -28.;
    const BASE_X: f64 = 26.;
    let shove = ease_in(span(t, 1.0, 1.22));
    let back = span(t, 4.6, 5.2);
    let arm = if t < 4.6 {
        lerp(-0.6, 0.6, shove)
    } else {
        lerp(0.6, -0.6, ease_out(back)) + 0.15 * (back * TAU * 1.5).sin() * (1. - back)
    };
    // How many lamps are on, and whether they flash.
    let rising = ((t - 1.3) / 0.3).floor() + 1.;
    let falling = 5. - ((t - 3.8) / 0.15).floor();
    let lit = if t < 1.3 {
        0
    } else if t < 2.8 {
        rising.clamp(0., 5.) as usize
    } else if t < 3.8 {
        if (t * 6.).fract() < 0.6 { 5 } else { 0 }
    } else {
        falling.clamp(0., 5.) as usize
    };
    let flashing = (2.8..3.8).contains(&t);
    let mut pose = idle(t);
    let windup = bump(span(t, 0.55, 1.0));
    let push = ease(span(t, 0.95, 1.2)) * (1. - ease(span(t, 1.5, 2.)));
    let clunk = bump(span(t, 1.2, 1.4));
    let (lift, squash) = hop(span(t, 2.9, 3.5));
    pose.x = 2. + 3. * push - 2. * windup;
    pose.y = -lift * 8.;
    pose.roll = 0.16 * push - 0.08 * windup;
    pose.squash += squash + 0.1 * clunk;
    let watching = span(t, 1.3, 1.6) * (1. - span(t, 4.4, 5.));
    pose.yaw = 0.3 * (1. - watching) * (1. - push) - 0.35 * watching;
    let lamp_y = |i: usize| -7. - 8. * i as f64;
    pose.eyes = if flashing && t < 3.6 {
        Eyes::Stars
    } else if blinking(t, 3., 0.4) {
        Eyes::Blink
    } else if push > 0.5 {
        Eyes::Focused
    } else if watching > 0.5 {
        let y = lamp_y(lit.clamp(1, 5) - 1);
        Eyes::look(-1., ((y + 22.) / 16.).clamp(-1., 1.) as f32)
    } else {
        Eyes::look(1., 0.)
    };
    let mut scene = Scene::new(pose)
        .with(place(&PANEL).at(PANEL_X, 0., -2.))
        .with(place(&LEVER_BASE).at(BASE_X, 0., 0.))
        .with(place(&LEVER_ARM).at(BASE_X, -6.5, 0.).roll(arm));
    for (i, &colour) in LAMPS.iter().enumerate() {
        let on = i < lit;
        let lamp = if on { &LAMP_ON } else { &LAMP_OFF };
        let born = 1.3 + 0.3 * i as f64;
        let bulge = if on && !flashing {
            1. + 0.3 * bump(span(t, born, born + 0.2))
        } else {
            1.
        };
        let mut item = place(lamp).at(PANEL_X, lamp_y(i), 1.5).size(bulge);
        if on {
            item = item.tint(colour);
        }
        scene = scene.with(item);
    }
    scene
}

/// A stopwatch ticks round once; it taps along and its eyes follow the hand.
fn stopwatch(t: f64, _f: &Figure) -> Scene {
    const AT: [f64; 3] = [-23., -20., 0.];
    let n = (t / 0.5).floor();
    let local = t / 0.5 - n;
    let step = n as usize % 12;
    let hand = (step as f64 + ease_out(span(local, 0., 0.25))) * TAU / 12.;
    let ding = span(t, 5.45, 5.9);
    let ringing = ding > 0. && ding < 1.;
    let click = bump(span(t, 5.4, 5.6));
    let shake = if ringing {
        0.12 * (ding * TAU * 5.).sin() * (1. - ding)
    } else {
        0.
    };
    let mut pose = idle(t);
    let tap = 1. - ease_out(span(local, 0., 0.3));
    let side = if step.is_multiple_of(2) { 1. } else { -1. };
    let (lift, squash) = hop(span(t, 5.45, 5.9));
    pose.x = 11.;
    pose.yaw = -0.35;
    pose.y = -lift * 6.;
    pose.squash += squash + 0.07 * tap;
    // It sways to the other side at each tick, and stands still to ring.
    pose.roll = 0.06 * side * (2. * ease(span(local, 0., 0.3)) - 1.);
    pose.roll *= 1. - span(t, 5.4, 5.5) + span(t, 5.95, 6.);
    pose.eyes = if ringing {
        Eyes::Happy
    } else if blinking(t, 3., 1.25) {
        Eyes::Blink
    } else {
        Eyes::look((-0.5 + 0.5 * hand.sin()) as f32, -(hand.cos() as f32))
    };
    let watch = place(&STOPWATCH)
        .at(AT[0], AT[1] + 0.8 * click, AT[2])
        .roll(shake);
    let mut scene = Scene::new(pose)
        .with(watch)
        .with(on(&watch, &SWEEP, [0., 0., 1.3]).roll(shake + hand));
    if ringing {
        for i in 0..4 {
            let a = -PI / 2. + (i as f64 - 1.5) * 0.6;
            let r = 17. + 6. * ding;
            scene = scene.with(
                place(&SPARK)
                    .at(AT[0] + a.cos() * r, AT[1] + a.sin() * r * 0.8, 2.)
                    .size(1. - ding),
            );
        }
    }
    scene
}

/// It rides a little steam train to the right; the wheels turn and the
/// chimney puffs. On the composer the train really goes along (see
/// [`Scene::pace`]).
fn train(t: f64, _f: &Figure) -> Scene {
    const WAGON_X: f64 = -14.;
    const ENGINE_X: f64 = 19.;
    /// How fast it goes, in pixels a second: the wheels roll two turns.
    const PACE: f64 = 44.;
    let spin = (t * 2.).fract() * TAU;
    let clack = |phase: f64| bump(((t + phase) * 2.).fract()).powi(6);
    let wagon_y = -0.8 * clack(0.15);
    let engine_y = -0.8 * clack(0.);
    let puff_phase = (t * 2.).fract();
    let mut pose = idle(t);
    pose.x = WAGON_X;
    pose.y = -7.2 + wagon_y - 1.2 * clack(0.2);
    pose.yaw = 0.35;
    pose.roll = -0.05;
    pose.talk = puff_phase < 0.18;
    pose.eyes = if blinking(t, 3., 1.9) {
        Eyes::Blink
    } else if (1.2..2.4).contains(&t) {
        Eyes::look(1., -0.2)
    } else {
        Eyes::Happy
    };
    let mut scene = Scene::new(pose)
        .with(place(&WAGON).at(WAGON_X, wagon_y, 0.))
        .with(place(&ENGINE).at(ENGINE_X, engine_y, 0.))
        .with(place(&COUPLING).at((WAGON_X + ENGINE_X) / 2. + 1.5, -4.2, 0.));
    scene.pace = PACE;
    for (x, z, y) in [
        (WAGON_X - 9., 8., wagon_y),
        (WAGON_X + 9., 8., wagon_y),
        (ENGINE_X - 7., 6., engine_y),
        (ENGINE_X + 4., 6., engine_y),
    ] {
        scene = scene.with(place(&WHEEL_SMALL).at(x, y - 3.6, z).roll(spin));
    }
    // Puffs rise from the chimney and drift back.
    for i in 0..3 {
        let u = (puff_phase + i as f64) / 3.;
        scene = scene.with(
            place(&PUFF)
                .at(
                    ENGINE_X + 7. - 22. * u,
                    -24. - 26. * ease_out(u) + engine_y,
                    0.,
                )
                .size((1.3 + 1.5 * u) * span(u, 0., 0.08) * (1. - ease_in(span(u, 0.5, 1.))))
                .tint(0xf1f3f5),
        );
    }
    scene
}

/// It rides a skateboard to the right: two kicks of a foot, a long glide,
/// and a little ollie. On the composer it really rolls along (see
/// [`Scene::pace`]).
fn skate(t: f64, _f: &Figure) -> Scene {
    /// How fast it rolls, in pixels a second.
    const PACE: f64 = 56.;
    /// The top of the board's deck.
    const DECK: f64 = -4.8;
    let push = span(t, 0., 0.8);
    let kick = bump((push * 2.).fract());
    let pushing = t < 0.8;
    let (lift, squash) = hop(span(t, 2.1, 2.8));
    let air = lift * 8.;
    let mut pose = idle(t);
    pose.yaw = 0.9;
    pose.y = DECK - air;
    pose.squash += squash + 0.08 * kick;
    // It leans into the push, and sways a little as it glides.
    pose.roll = 0.14 * bump(push) - 0.04 * wave(t, 1.5) * (1. - bump(push));
    pose.talk = pushing && kick > 0.3;
    pose.eyes = if lift > 0.3 {
        Eyes::Wide
    } else if pushing || t > 2.9 {
        Eyes::Focused
    } else if blinking(t, 3., 1.6) {
        Eyes::Blink
    } else {
        Eyes::Happy
    };
    // The nose comes up as it pops the ollie, and the tail as it lands.
    let tilt = -0.3 * bump(span(t, 2.1, 2.5)) + 0.15 * bump(span(t, 2.5, 2.8));
    let mut scene = Scene::new(pose).with(place(&SKATEBOARD).at(0., -air, 0.).roll(tilt));
    scene.pace = PACE;
    // A puff of dust from each kick.
    for k in 0..2 {
        let born = 0.15 + 0.4 * k as f64;
        let u = span(t, born, born + 0.6);
        if u > 0. && u < 1. {
            scene = scene.with(
                place(&PUFF)
                    .at(-10. - 10. * ease_out(u), -1.5 - 2. * u, 3.)
                    .size((0.7 + 0.6 * u) * (1. - ease_in(u)))
                    .tint(0xd8c9b0),
            );
        }
    }
    // Streaks of speed behind it as it glides.
    let glide = span(t, 0.8, 1.2) * (1. - span(t, 2.6, 3.));
    for (i, y) in [-22., -12.].into_iter().enumerate() {
        let u = (t / 0.6 + i as f64 * 0.5).fract();
        scene = scene.with(
            place(&STREAK)
                .at(-16. - 20. * u, y + DECK, -4.)
                .size(bump(u) * glide)
                .tint(0xc9d1d9),
        );
    }
    scene
}

/// 0 to 1 and back to 0, as `u` goes 0 to 1.
fn bump(u: f64) -> f64 {
    (u.clamp(0., 1.) * PI).sin()
}

/// `p` turned as an item turns: its roll, then its pitch, then its yaw.
fn turn(p: [f64; 3], yaw: f64, pitch: f64, roll: f64) -> [f64; 3] {
    let [x, y, z] = p;
    let (s, c) = roll.sin_cos();
    let (x, y) = (c * x - s * y, s * x + c * y);
    let (s, c) = pitch.sin_cos();
    let (y, z) = (c * y + s * z, -s * y + c * z);
    let (s, c) = yaw.sin_cos();
    let (x, z) = (c * x + s * z, -s * x + c * z);
    [x, y, z]
}

/// `prop` stuck on `base` at `local` (the base's own pixels): it moves,
/// turns and grows with the base.
fn on(base: &Item, prop: &'static Prop, local: [f64; 3]) -> Item {
    let s = base.size;
    let d = turn(
        [local[0] * s, local[1] * s, local[2] * s],
        base.yaw,
        base.pitch,
        base.roll,
    );
    Item {
        prop,
        at: [base.at[0] + d[0], base.at[1] + d[1], base.at[2] + d[2]],
        tint: None,
        ..*base
    }
}

/// Lines that give light, 0 to 24 cells long, 1 a cell; the origin is the
/// first cell. Tint: the colour.
static GLOW_BARS: LazyLock<Vec<Prop>> = LazyLock::new(|| {
    (0..=24)
        .map(|n| {
            let mut k = Kit::new(&[Ink::Glow(WHITE)]);
            if n > 0 {
                k.block([0, 0, 0], [n - 1, 0, 0], 0);
            }
            k.build(1., [0., 0., 0.])
        })
        .collect()
});

/// A terminal window, 26 × 23: a title bar with three dots and a dark
/// screen; its origin is its middle.
static TERMINAL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x2d333b),
        Ink::Glow(0x0d1117),
        Ink::Fixed(0xd0d5dc),
        Ink::Fixed(0xff5f57),
        Ink::Fixed(0xfebc2e),
        Ink::Fixed(0x28c840),
    ]);
    k.block([-13, -12, -1], [12, 10, -1], 0);
    k.block([-13, -12, 0], [12, -10, 0], 2);
    k.block([-13, -9, 0], [12, 10, 0], 0);
    k.block([-12, -8, 0], [11, 9, 0], 1);
    k.dot([-11, -11, 1], 3)
        .dot([-9, -11, 1], 4)
        .dot([-7, -11, 1], 5);
    k.build(1., [-0.5, -0.5, 0.])
});

/// A streak, 6 × 1: speed, a dash on the ground. Tint: its colour.
static STREAK: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc9d1d9)]);
    k.block([0, 0, 0], [5, 0, 0], 0);
    k.build(1.2, [0., 0., 0.])
});

/// A rocket, 18 high at 1.1: a white body, a red nose and fins, a round
/// window; its origin is the bottom of its nozzle.
static ROCKET: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf2f4f7),
        Ink::Fixed(0xe5484d),
        Ink::Fixed(0x4dabf7),
        Ink::Fixed(0x5b6170),
    ]);
    k.disc([0., -8., 0.], Axis::Y, 3.2, 4.5, 0);
    for (y, r) in [(-13., 2.7), (-14., 2.1), (-15., 1.4), (-16., 0.7)] {
        k.disc([0., y, 0.], Axis::Y, r, 0.5, 1);
    }
    k.disc([0., -9., 3.], Axis::Z, 1.5, 0.5, 2);
    k.block([-5, -5, 0], [-4, -1, 0], 1)
        .block([4, -5, 0], [5, -1, 0], 1);
    k.block([-4, -7, 0], [-4, -6, 0], 1)
        .block([4, -7, 0], [4, -6, 0], 1);
    k.disc([0., -2., 0.], Axis::Y, 2., 1., 3);
    k.build(1.1, [0., -0.5, 0.])
});

/// A launch pad, 17 across; its origin is the middle of its bottom.
static LAUNCH_PAD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x8a929e), Ink::Fixed(0xffcf40)]);
    k.disc([0., 0., 0.], Axis::Y, 7., 0.5, 0);
    k.paint(1, |[x, _, z]| {
        (x + z).rem_euclid(4) == 0 && x * x + z * z > 25
    });
    k.build(1.2, [0., 0.5, 0.])
});

/// A flame that gives light, 4 wide; its origin is its top.
static FLAME: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xff8a3d), Ink::Glow(0xffe066)]);
    k.blob([0., 3., 0.], [2., 3.5, 2.], 0);
    k.blob([0., 2., 2.], [1., 2., 0.5], 1);
    k.build(1.1, [0., 0., 0.])
});

/// A parachute, 13 across at 1.1: a striped dome on four strings; its
/// origin is where the strings meet.
static PARACHUTE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xff5f57),
        Ink::Fixed(0xf6f3ea),
        Ink::Fixed(0x9aa3ad),
    ]);
    for x in -7..=7 {
        for y in -4..=0 {
            for z in -7..=7 {
                let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
                let d = fx * fx / 42. + fy * fy / 14. + fz * fz / 42.;
                if (0.45..=1.).contains(&d) {
                    let sector = (fz.atan2(fx) / (TAU / 8.) + 8.).floor() as i32;
                    k.dot([x, y, z], (sector % 2) as u8);
                }
            }
        }
    }
    for (x, z) in [(-5.5, 0.), (5.5, 0.), (0., -5.5), (0., 5.5)] {
        k.rod([x, 0.5, z], [0., 6., 0.], 0.3, 2);
    }
    k.build(1.1, [0., 6., 0.])
});

/// A machine, 18 × 11 at 1.3, yellow with a hazard stripe, two piston
/// sleeves, a chimney and a gauge; its origin is the middle of its bottom.
static ENGINE_BOX: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf2a93b),
        Ink::Fixed(0x2b2f36),
        Ink::Fixed(0x5b6170),
        Ink::Fixed(0xf6f3ea),
    ]);
    k.block([-9, -11, -5], [8, -1, 4], 0);
    k.paint(1, |[x, y, _]| y >= -3 && (x + y).rem_euclid(4) < 2);
    for x in [-5., 3.] {
        k.disc([x, -12.5, 0.], Axis::Y, 2.2, 1.5, 2);
    }
    k.disc([7., -13., -3.], Axis::Y, 1.3, 2., 2);
    k.disc([-4., -7., 5.], Axis::Z, 2.6, 0.5, 3);
    k.build(1.3, [-0.5, -0.5, -0.5])
});

/// A piston, 7 high at 1.3: a rod and a red cap; its origin is the rod's
/// foot.
static PISTON: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc3c9d1), Ink::Fixed(0xe5484d)]);
    k.rod([0., 0., 0.], [0., -5., 0.], 0.9, 0);
    k.disc([0., -6., 0.], Axis::Y, 2., 0.5, 1);
    k.build(1.3, [0., 0., 0.])
});

/// A crank wheel facing the viewer, 9 across at 1.3, with a handle that
/// sticks out; its origin is the axle.
static CRANK: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xe5484d),
        Ink::Fixed(0x9a6a44),
        Ink::Fixed(0x8f2f33),
    ]);
    k.disc([0., 0., 0.], Axis::Z, 3.5, 0.5, 0);
    k.rod([-2.5, 0., 0.5], [2.5, 0., 0.5], 0.5, 2);
    k.rod([2.7, 0., 0.], [2.7, 0., 3.], 0.6, 1);
    k.ball([2.7, 0., 3.6], 1.1, 1);
    k.build(1.3, [0., 0., 0.])
});

/// A gauge needle, 3 long; its origin is its pivot.
static NEEDLE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xe5484d)]);
    k.block([0, -2, 0], [0, 0, 0], 0);
    k.build(1.1, [0., 0., 0.])
});

/// A conveyor belt, 60 × 7 × 8 at 1.2, on two legs; its origin is the
/// middle of its bottom. The belt's top is 8.4 up.
static BELT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x4a5260),
        Ink::Fixed(0x23272e),
        Ink::Fixed(0x353b45),
    ]);
    k.block([-30, -5, -4], [29, -3, 3], 0);
    k.block([-30, -6, -4], [29, -6, 3], 1);
    for x in [-26, 24] {
        k.block([x, -2, -2], [x + 1, 0, 1], 2);
    }
    k.build(1.2, [-0.5, 0.5, -0.5])
});

/// A roller for the end of the belt, 6 across, with a mark that shows it
/// turn; its origin is its axle.
static ROLLER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x8a929e), Ink::Fixed(0x2b2f36)]);
    k.disc([0., 0., 0.], Axis::Z, 2.6, 4.5, 0);
    k.block([0, -2, 5], [0, 2, 5], 1);
    k.build(1.2, [0., 0., 0.])
});

/// A hamster wheel, 54 across at 1.5: two blue rings joined by rungs, with
/// spokes at the back; its origin is its hub.
static WHEEL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x4dabf7),
        Ink::Fixed(0xd5dbe3),
        Ink::Fixed(0x2f6fb5),
    ]);
    for z in [-9., 9.] {
        k.ring([0., 0., z], Axis::Z, 17.7, 16.3, 0.5, 0);
    }
    for i in 0..20 {
        let (s, c) = (i as f64 * TAU / 20.).sin_cos();
        k.rod([c * 16.6, s * 16.6, -9.], [c * 16.6, s * 16.6, 9.], 0.45, 1);
    }
    for i in 0..4 {
        let (s, c) = (i as f64 * TAU / 4. + 0.4).sin_cos();
        k.rod([0., 0., -9.], [c * 16.4, s * 16.4, -9.], 0.5, 2);
    }
    k.disc([0., 0., -9.], Axis::Z, 1.6, 0.5, 2);
    k.build(1.5, [0., 0., 0.])
});

/// The wheel's stand: two legs from the hub to the ground, behind it; its
/// origin is the ground under the hub.
static STAND: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x5b6170)]);
    for side in [-1., 1.] {
        k.rod([0., -18., -10.], [side * 11., 0., -10.], 0.7, 0);
    }
    k.rod([-12., 0., -10.], [12., 0., -10.], 0.7, 0);
    k.build(1.5, [0., 0.5, 0.])
});

/// A big round button's base, 34 across at 1.3; its origin is the middle of
/// its bottom.
static BUTTON_BASE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x3a3f47), Ink::Fixed(0x5b6170)]);
    k.disc([0., -1., 0.], Axis::Y, 13., 1., 0);
    k.paint(1, |[x, y, z]| y == -2 && x * x + z * z >= 121);
    k.build(1.3, [0., 0.5, 0.])
});

/// The button's green cap, 26 across at 1.3; its origin is the middle of
/// its bottom.
static BUTTON_CAP: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x3fb950), Ink::Fixed(0x7ee787)]);
    k.disc([0., -1., 0.], Axis::Y, 10., 1., 0);
    k.paint(1, |[x, y, z]| y == -2 && x * x + z * z >= 64);
    k.build(1.3, [0., 0.5, 0.])
});

/// A play sign: a red rounded box with a white triangle, 15 × 11 at 1.1;
/// its origin is its middle.
static PLAY: LazyLock<Prop> = LazyLock::new(|| {
    let rows = [
        ".#############.",
        "#####w#########",
        "#####ww########",
        "#####www#######",
        "#####wwww######",
        "#####wwwww#####",
        "#####wwww######",
        "#####www#######",
        "#####ww########",
        "#####w#########",
        ".#############.",
    ];
    let mut k = Kit::new(&[Ink::Fixed(0xff3b3b), Ink::Fixed(0xffffff)]);
    k.drawing(&rows, [0, 0, 0], 2, |ch| {
        Some(if ch == 'w' { 1 } else { 0 })
    });
    k.drawing(&rows, [0, 0, 1], 1, |ch| (ch == 'w').then_some(1));
    k.build(1.1, [7., 5., 0.])
});

/// A flat ring on the ground that gives light, 20 across; its origin is its
/// middle. Tint: its colour.
static RIPPLE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0x7ee787)]);
    k.ring([0., 0., 0.], Axis::Y, 10., 8.8, 0.4, 0);
    k.build(1., [0., 0., 0.])
});

/// A dark panel for the lamps, 10 × 44; its origin is the middle of its
/// bottom.
static PANEL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x3a3f47), Ink::Fixed(0x5b6170)]);
    k.block([-5, -44, -1], [4, -1, 0], 0);
    k.paint(1, |[x, y, _]| x == -5 || x == 4 || y == -44);
    k.build(1., [-0.5, -0.5, 0.])
});

/// A lamp, 7 across, off.
static LAMP_OFF: LazyLock<Prop> = LazyLock::new(|| lamp(Ink::Fixed(0x2b2f36)));
/// A lamp that is on. Tint: its light.
static LAMP_ON: LazyLock<Prop> = LazyLock::new(|| lamp(Ink::Glow(0xffffff)));

fn lamp(ink: Ink) -> Prop {
    let mut k = Kit::new(&[ink]);
    k.ball([0., 0., 0.], 2.4, 0);
    k.build(1.4, [0., 0., 0.])
}

/// A lever's base, 10 × 5 at 1.3; its origin is the middle of its bottom.
static LEVER_BASE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x4a5260),
        Ink::Fixed(0x23272e),
        Ink::Fixed(0xffcf40),
    ]);
    k.block([-4, -5, -3], [4, -1, 3], 0);
    k.block([-3, -5, 0], [3, -5, 0], 1);
    k.paint(2, |[x, y, z]| z == 3 && y == -2 && x % 2 == 0);
    k.build(1.3, [0., -0.5, 0.])
});

/// A lever's arm, 17 long at 1.3, with a red knob; its origin is its pivot,
/// so a roll pulls it.
static LEVER_ARM: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc3c9d1), Ink::Fixed(0xe5484d)]);
    k.rod([0., 0., 0.], [0., -11., 0.], 0.7, 0);
    k.ball([0., -12.5, 0.], 2.2, 1);
    k.build(1.3, [0., 0., 0.])
});

/// A stopwatch, 23 across at 1.3: a steel case, a white face with marks and
/// a button on top; its origin is the face's middle.
static STOPWATCH: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xc3c9d1),
        Ink::Fixed(0xf8f7f2),
        Ink::Fixed(0x343a44),
        Ink::Fixed(0xe5484d),
    ]);
    k.ring([0., 0., 0.], Axis::Z, 9., 7.3, 1., 0);
    k.disc([0., 0., -0.5], Axis::Z, 7.5, 0.5, 1);
    for i in 0..12 {
        let (s, c) = (i as f64 * TAU / 12.).sin_cos();
        let r = if i % 3 == 0 { 5.6 } else { 6. };
        k.dot([(s * r).round() as i32, (-c * r).round() as i32, 0], 2);
    }
    k.rod([0., -9., 0.], [0., -10.5, 0.], 0.8, 0);
    k.disc([0., -11.5, 0.], Axis::Y, 2., 0.5, 3);
    k.rod([6.8, -6.8, 0.], [7.8, -7.8, 0.], 0.8, 0);
    k.build(1.3, [0., 0., 0.])
});

/// The stopwatch's red hand, 6 long, pointing up from its origin.
static SWEEP: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xe5484d), Ink::Fixed(0x343a44)]);
    k.block([0, -6, 0], [0, 0, 0], 0);
    k.dot([0, 0, 1], 1);
    k.build(1.3, [0., 0., 0.])
});

/// A little steam engine facing right, 23 long at 1.2: a red boiler, a cab
/// with a window, a chimney and a cow catcher; its origin is the rail top
/// under its middle.
static ENGINE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xd9483b),
        Ink::Fixed(0x2b2f36),
        Ink::Fixed(0xbfe3ff),
        Ink::Fixed(0xffcf40),
        Ink::Fixed(0x8a929e),
    ]);
    k.block([-10, -6, -5], [10, -5, 4], 1);
    k.rod([-3., -10., 0.], [9., -10., 0.], 3.4, 0);
    k.paint(3, |[x, y, _]| (x == 2 || x == 6) && y < -5);
    k.block([-10, -17, -5], [-4, -7, 4], 0);
    k.block([-11, -18, -6], [-3, -18, 5], 1);
    k.block([-9, -15, 5], [-6, -12, 5], 2);
    k.disc([6., -15., 0.], Axis::Y, 1.4, 1.5, 1);
    k.disc([6., -17.5, 0.], Axis::Y, 2.2, 0.5, 1);
    k.block([11, -5, -3], [12, -3, 2], 4);
    k.ball([10., -10., 0.], 1.1, 3);
    k.build(1.2, [0., 0., -0.5])
});

/// An open wagon, 25 × 7 at 1.2, deep enough for a mascot; its origin is
/// the rail top under its middle.
static WAGON: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x3d7dd8),
        Ink::Fixed(0xffcf40),
        Ink::Fixed(0x2b2f36),
    ]);
    k.block([-12, -6, -6], [12, -5, 6], 2);
    k.block([-12, -12, 6], [12, -7, 6], 0);
    k.block([-12, -12, -6], [12, -7, -6], 0);
    k.block([-12, -12, -6], [-12, -7, 6], 0);
    k.block([12, -12, -6], [12, -7, 6], 0);
    k.paint(1, |[_, y, z]| y == -10 && z.abs() == 6);
    k.build(1.2, [0., 0., 0.])
});

/// A bar that joins the wagon to the engine.
static COUPLING: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x2b2f36)]);
    k.block([-3, 0, 0], [3, 0, 0], 0);
    k.build(1.2, [0., 0., 0.])
});

/// A skateboard, 20 long at 1.2 with its nose to +x: a deck with turned-up
/// ends on two trucks and four wheels. Its origin is the ground under its
/// middle; the deck's top is 4.8 up.
static SKATEBOARD: LazyLock<Prop> = LazyLock::new(|| {
    // A dark deck shows on a mascot of any colour.
    let mut k = Kit::new(&[
        Ink::Fixed(0x3a3f47),
        Ink::Fixed(0xaab3bd),
        Ink::Fixed(0xf4f1e8),
    ]);
    k.block([-7, -3, -3], [7, -3, 3], 0);
    k.block([-8, -4, -3], [-8, -4, 3], 0);
    k.block([8, -4, -3], [8, -4, 3], 0);
    k.block([-5, -2, -1], [-4, -2, 1], 1);
    k.block([4, -2, -1], [5, -2, 1], 1);
    for x in [-5, 4] {
        for z in [-3, 2] {
            k.block([x, -1, z], [x + 1, 0, z + 1], 2);
        }
    }
    k.build(1.2, [0., 0.5, 0.])
});

/// A small wheel facing the viewer, 7 across, with a spoke that shows it
/// turn; its origin is its middle.
static WHEEL_SMALL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x2b2f36),
        Ink::Fixed(0xe5484d),
        Ink::Fixed(0xc3c9d1),
    ]);
    k.disc([0., 0., 0.], Axis::Z, 3., 0.5, 0);
    k.disc([0., 0., 1.], Axis::Z, 1.6, 0.5, 1);
    k.block([0, -2, 1], [0, 2, 1], 2);
    k.build(1.2, [0., 0., 0.])
});
