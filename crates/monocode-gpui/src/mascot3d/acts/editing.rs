//! Editing: the mascot changes things. It writes, types, builds, cuts and
//! paints.
use super::{Act, blinking, ease, ease_in, ease_out, hop, idle, lerp, pop, random, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{BIT, HAMMER, LAPTOP, PENCIL, PUFF, SPARK};
use crate::mascot3d::{Eyes, Figure, Item, Scene, place};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "pencil",
        length: 6.,
        play: pencil,
    },
    Act {
        name: "laptop",
        length: 6.,
        play: laptop,
    },
    Act {
        name: "hammer",
        length: 3.,
        play: hammer,
    },
    Act {
        name: "painted egg",
        length: 6.,
        play: egg,
    },
    Act {
        name: "wrench",
        length: 6.,
        play: wrench,
    },
    Act {
        name: "block tower",
        length: 6.,
        play: tower,
    },
    Act {
        name: "scissors",
        length: 3.,
        play: scissors,
    },
    Act {
        name: "chalkboard",
        length: 6.,
        play: chalkboard,
    },
    Act {
        name: "code shuffle",
        length: 6.,
        play: shuffle,
    },
    Act {
        name: "chisel",
        length: 6.,
        play: chisel,
    },
];

/// It writes five lines on a sheet with a big pencil, then tears the sheet off.
fn pencil(t: f64, _f: &Figure) -> Scene {
    const PAGE: [f64; 3] = [26., -17., 0.];
    const SIZE: f64 = 1.3;
    const WORDS: [&[i32]; 5] = [&[4, 4], &[2, 6], &[5, 3], &[3, 1, 4], &[6]];
    const LEFT: f64 = -3.6;
    let start = |k: usize| 0.5 + 0.9 * k as f64;
    let width = |k: usize| (WORDS[k].iter().map(|w| w + 1).sum::<i32>() - 1) as f64 * 1.2;
    let row = |k: usize| -7.2 + 3.6 * k as f64;
    // The point, on the sheet: it rests over the top, writes each line and
    // lifts between lines.
    let rest = [LEFT - 2., -13., 5.];
    let mut point = rest;
    for k in 0..5 {
        let (a, b) = (start(k), start(k) + 0.7);
        let from = if k == 0 {
            rest
        } else {
            [LEFT + width(k - 1), row(k - 1), 2.5]
        };
        let to = [LEFT, row(k), 2.5];
        if t >= a - 0.25 && t < a {
            point = glide(from, to, ease(span(t, a - 0.25, a)), 3.);
        } else if t >= a && t < b {
            let u = span(t, a, b);
            point = [LEFT + width(k) * u, row(k) + 0.5 * wave(t, 0.1), 2.5];
        }
    }
    let end = start(4) + 0.7;
    if t >= end {
        point = glide(
            [LEFT + width(4), row(4), 2.5],
            rest,
            ease(span(t, end, end + 0.5)),
            3.,
        );
    }
    let writing = (0..5).any(|k| t >= start(k) && t < start(k) + 0.7);
    let mut pose = idle(t);
    let (lift, squash) = hop(span(t, 4.95, 5.4));
    pose.x = -8.;
    pose.y = -lift * 6.
        - if writing {
            1.2 * bump((t * 5.).fract())
        } else {
            0.
        };
    pose.squash += squash;
    pose.yaw = 0.4 + 0.03 * point[0] / 5.;
    pose.roll = 0.05 + 0.03 * (point[1] / 8.);
    pose.pitch = 0.08
        * (0..5)
            .map(|k| bump(span(t, start(k), start(k) + 0.3)))
            .sum::<f64>();
    pose.eyes = if (4.95..5.3).contains(&t) {
        Eyes::Happy
    } else if (5.3..5.75).contains(&t) {
        Eyes::look(0.8, -1.)
    } else if blinking(t, 3., 1.7) {
        Eyes::Blink
    } else if writing {
        Eyes::Focused
    } else {
        Eyes::look(0.9, 0.3)
    };
    // The written sheet tears off at the end; a fresh one waits under it.
    let tear = ease_in(span(t, 5.1, 5.7));
    let sheet = place(&PAPER)
        .at(
            PAGE[0] + 8. * tear,
            PAGE[1] - 16. * tear,
            PAGE[2] + 6. * tear,
        )
        .roll(0.9 * tear)
        .size(SIZE * (1. - tear));
    let mut scene = Scene::new(pose);
    if tear > 0. {
        scene = scene.with(place(&PAPER).at(PAGE[0], PAGE[1], PAGE[2]).size(SIZE));
    }
    scene = scene.with(sheet);
    for (k, words) in WORDS.iter().enumerate() {
        let cells = (span(t, start(k), start(k) + 0.7) * width(k) / 1.2).round() as i32;
        let mut x = 0;
        for &word in *words {
            let n = word.min(cells - x);
            if n > 0 {
                let at = [LEFT + x as f64 * 1.2, row(k), 0.7];
                scene = scene.with(on(&sheet, &INK_BARS[n as usize], at));
            }
            x += word + 1;
        }
    }
    scene.with(
        place(&PENCIL)
            .at(
                PAGE[0] + point[0] * SIZE,
                PAGE[1] + point[1] * SIZE,
                PAGE[2] + point[2],
            )
            .roll(0.95)
            .size(1.1),
    )
}

/// It types on a laptop; code lines fill the screen and scroll up.
fn laptop(t: f64, _f: &Figure) -> Scene {
    const LINE: f64 = 0.75;
    const LENGTHS: [usize; 8] = [9, 6, 11, 7, 4, 10, 8, 5];
    const INDENTS: [f64; 8] = [0., 2., 2., 0., 2., 0., 2., 0.];
    const COLOURS: [u32; 8] = [
        0x79c0ff, 0x7ee787, 0xe6edf3, 0xffa657, 0x7ee787, 0xd2a8ff, 0xe6edf3, 0x79c0ff,
    ];
    let n = (t / LINE).floor() as i64;
    let local = t - n as f64 * LINE;
    let typed = span(local, 0.05, 0.6);
    let scroll = ease(span(local, 0., 0.12));
    let typing = typed > 0. && typed < 1.;
    let mut pose = idle(t);
    let (lift, squash) = hop(span(local, 0.6, 0.75));
    let tap = if typing { bump((t * 6.).fract()) } else { 0. };
    pose.x = 13.;
    pose.yaw = -0.55;
    pose.y = -lift * 5. - 1.2 * tap;
    pose.squash += squash * 0.7 + 0.04 * tap;
    pose.roll = -0.04 - 0.03 * tap;
    pose.eyes = if blinking(t, 3., 1.7) {
        Eyes::Blink
    } else if typing {
        Eyes::Focused
    } else {
        Eyes::look(-0.9, 0.2)
    };
    let base = place(&LAPTOP).at(-22., 0., 0.).yaw(0.55).size(1.6);
    let lid = Item {
        pitch: -0.2,
        ..on(&base, &LID, [0., -1.5, -6.])
    };
    let mut scene = Scene::new(pose).with(base).with(lid);
    let mut cursor = None;
    for back in 0..5 {
        let i = (n - back).rem_euclid(8) as usize;
        let row = 3. - back as f64 + (1. - scroll);
        if !(-0.2..=3.2).contains(&row) {
            continue;
        }
        let shown = if back == 0 {
            (typed * LENGTHS[i] as f64).floor() as usize
        } else {
            LENGTHS[i]
        };
        let at = [-6. + INDENTS[i], -9. + 2. * row, 0.6];
        if shown > 0 {
            scene = scene.with(on(&lid, &GLOW_BARS[shown], at).tint(COLOURS[i]));
        }
        if back == 0 {
            cursor = Some([at[0] + shown as f64, at[1], at[2]]);
        }
    }
    if let Some(at) = cursor
        && (t * 4.) as i32 % 2 == 0
    {
        scene = scene.with(on(&lid, &GLOW_BARS[1], at).tint(0xf0f6fc));
    }
    if typing {
        let key = n as usize * 16 + (typed * 12.) as usize;
        let at = [
            -6. + random(key, 1.) * 12.,
            -1.6,
            -3. + random(key, 2.) * 4.,
        ];
        scene = scene.with(on(&base, &KEY, at));
    }
    scene
}

/// A hammer drives a nail into a wooden block in three blows, with sparks.
fn hammer(t: f64, _f: &Figure) -> Scene {
    const NAIL_X: f64 = 25.;
    const HAMMER_SIZE: f64 = 1.15;
    const STRIKES: [f64; 3] = [0.85, 1.45, 2.05];
    // The top of the nail's head: as it lands, and after each blow.
    const HEAD: [f64; 4] = [-20.8, -18.2, -15.6, -13.];
    const RAISED: f64 = 0.2;
    let mut roll = RAISED;
    let mut impact: f64 = 0.;
    let mut windup: f64 = 0.;
    let mut head = HEAD[0];
    for (k, &s) in STRIKES.iter().enumerate() {
        windup += bump(span(t, s - 0.42, s - 0.12));
        let down = ease_in(span(t, s - 0.12, s));
        let up = ease(span(t, s + 0.1, s + 0.42));
        roll += (FRAC_PI_2 - RAISED) * (down - up) - 0.35 * bump(span(t, s - 0.42, s - 0.12));
        if t >= s {
            impact = impact.max(1. - span(t, s, s + 0.3));
        }
        head += (HEAD[k + 1] - HEAD[k]) * ease_out(span(t, s, s + 0.05));
    }
    // The nail drops in at the start and shrinks away at the end.
    let fall = ease_in(span(t, 0.05, 0.3));
    let nail_y = lerp(-42., head, fall);
    let nail_size = span(t, 0.05, 0.1) * (1. - ease_in(span(t, 2.55, 2.85)));
    // The handle's end sits where the face meets the nail at a blow. It
    // moves down with the nail and goes back up at the end.
    let target = |k: usize| HEAD[k + 1] - 5.85 * HAMMER_SIZE;
    let pivot_y = target(0)
        + (target(1) - target(0)) * ease(span(t, STRIKES[0] + 0.1, STRIKES[0] + 0.42))
        + (target(2) - target(1)) * ease(span(t, STRIKES[1] + 0.1, STRIKES[1] + 0.42))
        + (target(0) - target(2)) * ease(span(t, 2.45, 2.9));
    let mut pose = idle(t);
    pose.x = -9.;
    pose.yaw = 0.35;
    pose.roll = -0.07 * windup + 0.1 * impact;
    pose.squash += 0.16 * impact - 0.05 * windup;
    pose.eyes = if (2.12..2.65).contains(&t) {
        Eyes::Happy
    } else if blinking(t, 3., 2.9) {
        Eyes::Blink
    } else {
        Eyes::Focused
    };
    let mut scene = Scene::new(pose)
        .with(place(&WOOD_BLOCK).at(NAIL_X, 0., 0.))
        .with(place(&NAIL).at(NAIL_X, nail_y, 0.).size(nail_size))
        .with(
            place(&HAMMER)
                .at(NAIL_X - 16.25 * HAMMER_SIZE, pivot_y, 1.)
                .roll(roll)
                .size(HAMMER_SIZE),
        );
    for (k, &s) in STRIKES.iter().enumerate() {
        let u = span(t, s, s + 0.35);
        if u <= 0. || u >= 1. {
            continue;
        }
        let y = HEAD[k + 1];
        if u < 0.35 {
            scene = scene.with(place(&SPARK).at(NAIL_X - 5., y - 1., 5.).size(1.4));
        }
        for i in 0..5 {
            let a = -PI * (0.12 + 0.76 * i as f64 / 4.);
            scene = scene.with(
                place(&BIT)
                    .at(
                        NAIL_X + a.cos() * 16. * u,
                        y + a.sin() * 12. * u + 9. * u * u,
                        5.,
                    )
                    .size(1. - u)
                    .tint(if i % 2 == 0 { 0xffcf40 } else { 0xff8a3d }),
            );
        }
    }
    let shine = span(t, 2.55, 2.95);
    if shine > 0. && shine < 1. {
        scene = scene.with(
            place(&SPARK)
                .at(NAIL_X, HEAD[3] - 1., 3.)
                .size(1.4 * bump(shine)),
        );
    }
    scene
}

/// A brush paints three stripes around a turning egg; a puff wipes it clean.
fn egg(t: f64, _f: &Figure) -> Scene {
    const AT: [f64; 3] = [-26., -16., 0.];
    const SIZE: f64 = 1.15;
    const COLOURS: [u32; 3] = [0xff6fa8, 0xffd23f, 0x3fc4e8];
    // The bands' heights on the egg, in its cells.
    const HEIGHTS: [f64; 3] = [-3., 0., 3.];
    const BRUSH_AT: f64 = 0.8;
    let start = |k: usize| 0.5 + 1.45 * k as f64;
    let band = |k: usize| span(t, start(k), start(k) + 1.1);
    let turns: f64 = (0..3).map(band).sum();
    let yaw = (turns - turns.floor()) * TAU;
    let wiped = t >= 5.5;
    let mut pose = idle(t);
    let (lift, squash) = hop(span(t, 4.7, 5.15));
    pose.x = 12.;
    pose.yaw = -0.45;
    pose.y = -lift * 7.;
    pose.squash += squash;
    pose.roll = -0.03 + 0.03 * wave(t, 0.6);
    let painting = (0..3).any(|k| band(k) > 0. && band(k) < 1.);
    pose.eyes = if (4.7..5.25).contains(&t) {
        Eyes::Hearts
    } else if (5.3..5.8).contains(&t) {
        Eyes::Wide
    } else if blinking(t, 3., 1.7) {
        Eyes::Blink
    } else if painting {
        Eyes::Focused
    } else {
        Eyes::look(-0.9, 0.3)
    };
    let shell = place(&EGG).at(AT[0], AT[1], AT[2]).yaw(yaw).size(SIZE);
    let mut scene = Scene::new(pose)
        .with(place(&EGG_CUP).at(AT[0], 0., AT[2]).size(SIZE))
        .with(shell);
    if !wiped {
        for k in 0..3 {
            let u = band(k);
            if u <= 0. {
                continue;
            }
            let prop: &'static Prop = if k == 1 { &BAND_MID } else { &BAND_SIDE };
            for i in 0..8 {
                let mid = (i as f64 + 0.5) * FRAC_PI_4;
                if (mid - BRUSH_AT).rem_euclid(TAU) >= TAU * u {
                    continue;
                }
                scene = scene.with(
                    place(prop)
                        .at(AT[0], AT[1] + HEIGHTS[k] * 1.3 * SIZE, AT[2])
                        .yaw(yaw - i as f64 * FRAC_PI_4)
                        .size(SIZE)
                        .tint(COLOURS[k]),
                );
            }
        }
    }
    // The brush touches the front of the egg at each band in turn.
    let touch = |k: usize, out: f64| {
        let r = (if k == 1 { 6.4 } else { 6. } + 1.6 + out) * 1.3 * SIZE;
        [
            AT[0] + r * BRUSH_AT.cos(),
            AT[1] + HEIGHTS[k] * 1.3 * SIZE,
            AT[2] + r * BRUSH_AT.sin(),
        ]
    };
    let mut tip = touch(0, 3.);
    let mut colour = COLOURS[0];
    for k in 0..3 {
        let (a, b) = (start(k), start(k) + 1.1);
        if t < a - 0.12 {
            continue;
        }
        // In to the egg, along the band, and out again.
        let into = ease(span(t, a - 0.12, a)) * (1. - ease(span(t, b, b + 0.12)));
        let off = touch(k, 3.);
        tip = glide(off, touch(k, 0.), into, 0.);
        tip[1] += 0.6 * wave(t, 0.2) * into;
        colour = COLOURS[k];
        if t >= b + 0.12 {
            let (next, end) = if k < 2 {
                (touch(k + 1, 3.), start(k + 1) - 0.12)
            } else {
                (touch(0, 3.), 5.6)
            };
            let u = ease(span(t, b + 0.12, end));
            tip = glide(off, next, u, 0.);
            colour = COLOURS[if u > 0.5 { (k + 1) % 3 } else { k }];
        }
    }
    scene = scene.with(
        place(&BRUSH)
            .at(tip[0], tip[1], tip[2])
            .roll(2.29)
            .tint(colour),
    );
    // The puff: four clouds swell over the egg and go.
    let poof = span(t, 5.25, 5.85);
    if poof > 0. && poof < 1. {
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + 0.6;
            scene = scene.with(
                place(&PUFF)
                    .at(AT[0] + a.cos() * 7., AT[1] + a.sin() * 8., 9.)
                    .size(2.3 * bump(poof)),
            );
        }
    }
    scene
}

/// A wrench turns a big nut on a machine, one push at a time.
fn wrench(t: f64, _f: &Figure) -> Scene {
    const NUT: [f64; 3] = [-28., -14., 7.8];
    const FROM: f64 = -0.72;
    let step = (t.floor() as usize).min(5);
    let local = t - step as f64;
    let push = ease(span(local, 0.15, 0.55));
    let back = ease(span(local, 0.75, 1.));
    let angle = FROM + PI / 3. * (push - back);
    let out = ease(span(local, 0.6, 0.75)) - ease(span(local, 0.88, 1.));
    // Six pushes of a sixth of a turn each: a whole turn in the loop.
    let nut = if step == 5 && push >= 1. {
        0.
    } else {
        (step as f64 + push) * PI / 3.
    };
    let mut pose = idle(t);
    let effort = bump(span(local, 0.15, 0.6));
    pose.x = 13.;
    pose.yaw = -0.4;
    pose.roll = -0.1 * effort;
    pose.squash += 0.1 * effort;
    pose.y = -1.5 * bump(span(local, 0.7, 1.));
    let tight = step == 5 && (0.6..0.95).contains(&local);
    pose.eyes = if tight {
        Eyes::Happy
    } else if blinking(t, 3., 2.85) {
        Eyes::Blink
    } else if effort > 0.2 {
        Eyes::Focused
    } else {
        Eyes::look(-0.8, 0.)
    };
    pose.talk = effort > 0.5;
    // The spanner's ring sits on the nut; its handle reaches to the right.
    let mut scene = Scene::new(pose)
        .with(place(&MACHINE).at(NUT[0], 0., 0.))
        .with(place(&NUT_PROP).at(NUT[0], NUT[1], NUT[2]).roll(nut))
        .with(
            place(&SPANNER)
                .at(NUT[0], NUT[1], NUT[2] + 2.6 + 4. * out)
                .roll(angle),
        );
    if tight {
        let u = span(local, 0.6, 0.95);
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + 0.4;
            let r = 7. + 6. * u;
            scene = scene.with(
                place(&SPARK)
                    .at(NUT[0] + a.cos() * r, NUT[1] + a.sin() * r, NUT[2] + 3.)
                    .size(1. - u),
            );
        }
    }
    scene
}

/// Blocks fly in and stack on its head; the tower sways and topples.
fn tower(t: f64, f: &Figure) -> Scene {
    const COLOURS: [u32; 3] = [0xff6b6b, 0x4dabf7, 0xffd43b];
    const SIDE: f64 = 10.;
    const OFFSETS: [f64; 3] = [0.5, -1., 1.];
    let land = |j: usize| 0.8 + 1. * j as f64;
    let mut pose = idle(t);
    // Each block presses it down a little more, with a bump as it lands;
    // the tower sways after each landing.
    let mut squash: f64 = 0.;
    let mut sway = 0.;
    for j in 0..3 {
        let since = t - land(j);
        if since >= 0. {
            squash += 0.075 + 0.1 * (1. - ease_out(span(since, 0., 0.35)));
            sway += 0.1 * (-since * 3.).exp() * (since * TAU / 0.6).sin();
        }
    }
    // Free of the load, it springs back up.
    let free = span(t, 4.4, 4.9);
    squash = squash * (1. - free) - 0.12 * bump(free);
    // After the third block the sway grows; then it all tips to the right.
    let shaky = span(t, 2.9, 4.1);
    sway += 0.07 * shaky * ((t - 2.9) * TAU / 0.7).sin();
    let tip = ease_in(span(t, 4.1, 4.55));
    let lean = sway * (1. - tip) + 1.3 * tip;
    pose.squash += squash;
    pose.roll = -0.5 * sway * (1. - tip) - 0.08 * bump(span(t, 4.1, 4.8));
    let top = f.top * (1. - pose.squash);
    pose.eyes = if (4.1..4.9).contains(&t) {
        Eyes::Wide
    } else if (4.9..5.75).contains(&t) {
        Eyes::look(1., 0.7)
    } else if blinking(t, 3., 1.7) {
        Eyes::Blink
    } else if t > 2.8 && t < 4.1 {
        Eyes::Focused
    } else if t > 0.2 && t < 4.1 {
        Eyes::look(0., -1.)
    } else {
        Eyes::OPEN
    };
    let mut scene = Scene::new(pose);
    // The pivot of the lean: the head's top, at its right edge when it tips.
    let pivot = [8. * tip, top];
    let stacked = |j: usize| {
        let p = [
            OFFSETS[j] - pivot[0],
            top - SIDE * (j as f64 + 0.5) - pivot[1],
            0.,
        ];
        let p = turn(p, 0., 0., lean);
        [pivot[0] + p[0], pivot[1] + p[1], 0.]
    };
    for (j, &colour) in COLOURS.iter().enumerate() {
        let a = land(j) - 0.55;
        let u = span(t, a, land(j));
        if u <= 0. {
            continue;
        }
        let mut item = place(&TOY).tint(colour).held();
        if u < 1. {
            // In flight: from the side, in an arc, spinning.
            let side = if j % 2 == 0 { -1. } else { 1. };
            let to = stacked(j);
            let from = [side * 36., -20.];
            let mid = (from[1] + to[1]) / 2.;
            let high = (mid + 52.).clamp(0., 12.);
            item = item
                .at(
                    lerp(from[0], to[0], u),
                    lerp(from[1], to[1], u) - high * bump(u),
                    0.,
                )
                .roll(side * TAU * (1. - ease_out(u)))
                .size(span(u, 0., 0.2));
        } else if t < 4.55 {
            let p = stacked(j);
            item = item.at(p[0], p[1], p[2]).roll(lean);
        } else {
            // Off the head and onto the ground, then gone.
            let start = stacked(j);
            let ground = [18. + 10.5 * j as f64, -SIDE / 2., 4.];
            let u = span(t, 4.55, 5. + 0.1 * j as f64);
            let k = ease_in(u);
            item = item
                .at(
                    lerp(start[0], ground[0], u),
                    lerp(start[1], ground[1], k) - 6. * bump(u),
                    lerp(start[2], ground[2], u),
                )
                .roll(lerp(1.3, PI * 2., ease_out(u)))
                .size(1. - ease_in(span(t, 5.35 + 0.08 * j as f64, 5.75 + 0.08 * j as f64)));
        }
        scene = scene.with(item);
    }
    scene
}

/// Scissors snip a sheet in two from top to bottom; the left half falls away.
fn scissors(t: f64, _f: &Figure) -> Scene {
    const AT: [f64; 3] = [-24., -20., 0.];
    const SIZE: f64 = 1.15;
    const COLUMNS: usize = 6;
    const CUTTING: std::ops::Range<f64> = 0.45..1.9;
    let grow = pop(span(t, 0., 0.3));
    let cut_y = lerp(
        AT[1] - 13.,
        AT[1] + 12.4,
        span(t, CUTTING.start, CUTTING.end),
    );
    let cutting = CUTTING.contains(&t);
    let snip = if cutting {
        (t * TAU * 3.).sin().abs()
    } else {
        0.15
    };
    let fall = span(t, 1.95, 2.5);
    let gone = ease_in(span(t, 2.5, 2.85));
    // The sheet is built for a cut across; a quarter turn makes it a cut
    // down. Its top half is then the right half.
    let paper = place(&COLUMN_TOP)
        .at(AT[0], AT[1], AT[2])
        .roll(FRAC_PI_2)
        .size(SIZE * grow);
    let right = Item {
        size: SIZE * grow * (1. - gone),
        ..paper
    };
    let left = Item {
        at: [
            AT[0] - 6. * fall,
            AT[1] + 9. * fall * fall,
            AT[2] + 4. * fall,
        ],
        roll: FRAC_PI_2 - 0.6 * fall,
        size: SIZE * grow * (1. - span(fall, 0.4, 1.)),
        ..paper
    };
    let mut pose = idle(t);
    let (lift, squash) = hop(span(t, 1.95, 2.4));
    pose.x = 9.;
    pose.yaw = -0.4;
    pose.y = -lift * 6.;
    pose.squash += squash + if cutting { 0.05 * snip } else { 0. };
    pose.talk = cutting && snip > 0.6;
    pose.eyes = if (1.95..2.5).contains(&t) {
        Eyes::Happy
    } else if blinking(t, 3., 2.7) {
        Eyes::Blink
    } else if cutting {
        Eyes::Focused
    } else {
        Eyes::look(-0.9, -0.3)
    };
    let mut scene = Scene::new(pose);
    for c in 0..COLUMNS {
        let x = (c as f64 - 2.5) * 3.6;
        let cut = cut_y > AT[1] + x * SIZE;
        let gap = if cut { 1.1 } else { 0. };
        scene = scene
            .with(Item {
                roll: right.roll + if cut { -0.03 } else { 0. },
                ..on(&right, &COLUMN_TOP, [x, -gap, 0.])
            })
            .with(on(&left, &COLUMN_BOTTOM, [x, gap, 0.]));
    }
    // The scissors point down; the blades open and shut around the pivot.
    let rest = [AT[0], -40., 5.];
    let pivot = if t < CUTTING.start {
        glide(rest, [AT[0], AT[1] - 14., 5.], ease(span(t, 0.2, 0.45)), 0.)
    } else if cutting {
        [AT[0] + 0.3 * wave(t, 0.33), cut_y - 1., 5.]
    } else {
        glide(
            [AT[0], AT[1] + 11.4, 5.],
            rest,
            ease(span(t, 1.95, 2.7)),
            5.,
        )
    };
    let open = 0.06 + 0.42 * snip;
    scene
        .with(
            place(&BLADE_A)
                .at(pivot[0], pivot[1], pivot[2])
                .roll(-FRAC_PI_2 + open / 2.),
        )
        .with(
            place(&BLADE_B)
                .at(pivot[0], pivot[1], pivot[2] - 0.6)
                .roll(-FRAC_PI_2 - open / 2.),
        )
}

/// An eraser wipes the board above it; the dust makes it sneeze; chalk
/// writes it all again.
fn chalkboard(t: f64, _f: &Figure) -> Scene {
    const ROWS: [f64; 3] = [-50., -45., -40.];
    const WORDS: [&[(f64, i32)]; 3] = [
        &[(-27., 9), (-15., 5), (-7., 11), (7., 6), (16., 9)],
        &[(-27., 5), (-19., 12), (-4., 7), (6., 14)],
        &[(-27., 11), (-13., 4), (-6., 8), (5., 5), (13., 10)],
    ];
    const BOARD_Z: f64 = -14.;
    const FRONT: f64 = BOARD_Z + 3.;
    let wipe = |r: usize| (0.5 + 1.0 * r as f64, 1.35 + 1.0 * r as f64);
    let write = |r: usize| (4.45 + 0.45 * r as f64, 4.85 + 0.45 * r as f64);
    // The eraser rests on the tray at the right and wipes the rows in a zigzag.
    let eraser_rest = [23., -37.3, BOARD_Z + 2.5];
    let row_ends = |r: usize| {
        if r.is_multiple_of(2) {
            (30., -30.)
        } else {
            (-30., 30.)
        }
    };
    let eraser = |t: f64| -> [f64; 3] {
        if t < 0.5 {
            let (x, _) = row_ends(0);
            return glide(
                eraser_rest,
                [x, ROWS[0], FRONT],
                ease(span(t, 0.2, 0.5)),
                3.,
            );
        }
        for r in 0..3 {
            let (a, b) = wipe(r);
            let (from, to) = row_ends(r);
            if t < b {
                let u = span(t, a, b);
                return [lerp(from, to, u), ROWS[r] + 1.2 * wave(t, 0.16), FRONT];
            }
            if r < 2 && t < wipe(r + 1).0 {
                let u = ease(span(t, b, wipe(r + 1).0));
                return [to, lerp(ROWS[r], ROWS[r + 1], u), FRONT];
            }
        }
        glide(
            [-30., ROWS[2], FRONT],
            eraser_rest,
            ease(span(t, 3.35, 3.75)),
            4.,
        )
    };
    // The chalk rests at the left and writes the rows from left to right.
    let chalk_rest = [-23., -35.8, BOARD_Z + 2.5];
    let chalk = |t: f64| -> [f64; 3] {
        for r in 0..3 {
            let (a, b) = write(r);
            let from = if r == 0 {
                chalk_rest
            } else {
                [28., ROWS[r - 1], FRONT]
            };
            if t < a {
                return glide(from, [-28., ROWS[r], FRONT], ease(span(t, a - 0.25, a)), 2.);
            }
            if t < b {
                let u = span(t, a, b);
                return [lerp(-28., 28., u), ROWS[r] + 0.5 * wave(t, 0.08), FRONT];
            }
        }
        glide(
            [28., ROWS[2], FRONT],
            chalk_rest,
            ease(span(t, write(2).1, 5.97)),
            3.,
        )
    };
    let e = eraser(t);
    let c = chalk(t);
    let mut pose = idle(t);
    // The sneeze: a breath in, then the burst.
    let breath = ease(span(t, 3.75, 4.)) * (1. - span(t, 4., 4.06));
    let burst = span(t, 4., 4.06) * (1. - ease(span(t, 4.1, 4.45)));
    pose.pitch = -0.18 * breath + 0.3 * burst;
    pose.squash += -0.1 * breath + 0.2 * burst;
    pose.talk = breath > 0.3 || burst > 0.3;
    let tool = if t < 3.75 { e[0] } else { c[0] };
    let follow = Eyes::look((tool / 30.).clamp(-1., 1.) as f32, -1.);
    pose.eyes = if (3.75..4.12).contains(&t) {
        Eyes::Closed
    } else if (4.12..4.45).contains(&t) {
        Eyes::Wide
    } else if blinking(t, 3., 1.7) {
        Eyes::Blink
    } else if (0.2..3.75).contains(&t) {
        follow
    } else if (4.45..5.8).contains(&t) {
        Eyes::Focused
    } else {
        Eyes::look(0., -1.)
    };
    pose.roll = if (0.5..5.8).contains(&t) {
        0.05 * tool / 30.
    } else {
        0.
    };
    let mut scene = Scene::new(pose).with(place(&BOARD).at(0., -45., BOARD_Z));
    for r in 0..3 {
        let (wa, wb) = wipe(r);
        let (ca, cb) = write(r);
        // What is left of the row: a span of x, or nothing.
        let (from, to) = row_ends(r);
        let shown: Option<(f64, f64)> = if t < wa || t >= cb {
            Some((-40., 40.))
        } else if t < wb {
            let ex = lerp(from, to, span(t, wa, wb));
            Some(if from < to {
                (ex + 6., 40.)
            } else {
                (-40., ex - 6.)
            })
        } else if t < ca {
            None
        } else {
            Some((-40., lerp(-28., 28., span(t, ca, cb))))
        };
        let Some((lo, hi)) = shown else { continue };
        for &(x, n) in WORDS[r] {
            let a = x.max(lo);
            let b = (x + n as f64).min(hi);
            let cells = (b - a).round() as i32;
            if cells > 0 {
                scene = scene.with(
                    place(&INK_BARS[cells as usize])
                        .at(a, ROWS[r], BOARD_Z + 1.4)
                        .size(1. / 1.2)
                        .tint(0xe8efe6),
                );
            }
        }
    }
    scene = scene
        .with(place(&ERASER).at(e[0], e[1], e[2]))
        .with(place(&CHALK).at(c[0], c[1], c[2] + 1.).roll(0.9));
    // Dust falls from the eraser as it goes.
    for i in 0..15 {
        let born = 0.55 + i as f64 * 0.19;
        let u = span(t, born, born + 1.);
        if u <= 0. || u >= 1. {
            continue;
        }
        let p = eraser(born);
        scene = scene.with(
            place(&PUFF)
                .at(
                    p[0] + 2. * wave(i as f64, 3.7),
                    p[1] + 3. + 7. * u,
                    FRONT + 2.,
                )
                .size(0.55 * bump(u))
                .tint(0xdfe6dc),
        );
    }
    // The sneeze blows a puff out in front.
    let blow = span(t, 4.02, 4.5);
    if blow > 0. && blow < 1. {
        for i in 0..3 {
            let a = -0.7 + i as f64 * 0.7;
            scene = scene.with(
                place(&PUFF)
                    .at(
                        a.sin() * 16. * blow,
                        -14. + a.cos() * 3. - 4. * blow,
                        12. + 6. * blow,
                    )
                    .size(1.2 * bump(blow))
                    .tint(0xdfe6dc),
            );
        }
    }
    scene
}

/// The code symbol `</>` floats over its head; pairs of signs swap places,
/// one passing in front of the other.
fn shuffle(t: f64, f: &Figure) -> Scene {
    const SLOTS: [f64; 3] = [-14., 0., 14.];
    let y = f.top - 11.;
    let k = (t.floor() as usize) % 6;
    let local = t - t.floor();
    // Which sign is in each slot before this swap.
    let mut order = [0, 1, 2];
    for i in 0..k {
        order.swap(i % 2, i % 2 + 1);
    }
    let (a, b) = (k % 2, k % 2 + 1);
    let u = ease(span(local, 0.1, 0.6));
    let turn = u * PI;
    let middle = (SLOTS[a] + SLOTS[b]) / 2.;
    let mut pose = idle(t);
    let (lift, squash) = hop(span(local, 0.55, 0.95));
    pose.y = -lift * 5.;
    pose.squash += squash;
    let lean = middle / 7. * bump(span(local, 0., 0.7));
    pose.roll = 0.07 * lean;
    pose.yaw = 0.3 * lean;
    pose.eyes = if k == 5 && (0.62..0.94).contains(&local) {
        Eyes::Stars
    } else if blinking(t, 3., 1.85) {
        Eyes::Blink
    } else {
        Eyes::look((lean * 0.8) as f32, -1.)
    };
    let mut scene = Scene::new(pose);
    for (slot, &sign) in order.iter().enumerate() {
        let glyph: &'static Prop = match sign {
            0 => &LT,
            1 => &SLASH,
            _ => &GT,
        };
        // The pair turns round its middle: the left sign comes to the front.
        let item = if slot == a {
            place(glyph).at(
                middle - 7. * turn.cos(),
                y - 2. * turn.sin(),
                9. * turn.sin(),
            )
        } else if slot == b {
            place(glyph).at(
                middle + 7. * turn.cos(),
                y + 1. * turn.sin(),
                -9. * turn.sin(),
            )
        } else {
            place(glyph).at(SLOTS[slot], y + 0.8 * wave(t, 1.), 0.)
        };
        scene = scene.with(item.roll(0.12 * (2. * turn).sin()));
    }
    scene
}

/// A chisel knocks the corners off a turning stone; a heart is inside.
fn chisel(t: f64, _f: &Figure) -> Scene {
    const AT: [f64; 3] = [20., -19., 0.];
    const STRIKES: [f64; 4] = [0.75, 1.95, 3.15, 4.35];
    // The corners come off in this order as the stone turns right.
    const ORDER: [usize; 4] = [0, 2, 3, 1];
    let turns: f64 = STRIKES
        .iter()
        .map(|&s| ease(span(t, s + 0.3, s + 0.75)))
        .sum();
    let roll = if turns >= 4. { 0. } else { turns * FRAC_PI_2 };
    let renew = pop(span(t, 5.72, 5.98));
    let fresh = t >= 5.72;
    let reveal = (5.15..5.72).contains(&t);
    let heart_size = if fresh {
        renew
    } else {
        1. - ease_in(span(t, 5.5, 5.72))
    };
    let stone = place(&HEART_CORE).at(AT[0], AT[1], AT[2]).roll(roll);
    let mut scene_items: Vec<Item> = vec![Item {
        size: heart_size,
        tint: Some(if reveal { 0xff5f8a } else { STONE_GREY }),
        ..stone
    }];
    let mut jab: f64 = 0.;
    let mut windup: f64 = 0.;
    for (n, &s) in STRIKES.iter().enumerate() {
        windup += bump(span(t, s - 0.4, s - 0.08));
        if t >= s {
            jab = jab.max(1. - span(t, s, s + 0.25));
        }
        let chunk = &CHUNKS[ORDER[n]];
        let u = span(t, s, s + 0.65);
        let base = Item {
            size: if fresh { renew } else { 1. },
            ..stone
        };
        let mut item = on(&base, &chunk.0, chunk.1);
        if !fresh && u > 0. {
            if u >= 1. {
                continue;
            }
            item.at[0] += -13. * u;
            item.at[1] += -12. * u + 34. * u * u;
            item.at[2] += 6. * u;
            item.roll -= 4. * u;
            item.size = 1. - ease_in(span(u, 0.6, 1.));
        }
        scene_items.push(item);
        // Chips and dust where the chisel bites.
        if !fresh && u > 0. && u < 0.6 {
            let v = u / 0.6;
            for i in 0..4 {
                let a = -PI * (0.55 + 0.3 * i as f64 / 3.) - 0.2;
                scene_items.push(
                    place(&BIT)
                        .at(
                            AT[0] - 9. + a.cos() * 14. * v,
                            AT[1] - 9. + a.sin() * 12. * v + 18. * v * v,
                            6.,
                        )
                        .size(1. - v)
                        .tint(STONE_GREY),
                );
            }
            scene_items.push(
                place(&PUFF)
                    .at(AT[0] - 10. - 3. * v, AT[1] - 10. - 4. * v, 7.)
                    .size(1.1 * bump(v))
                    .tint(0xd9dce1),
            );
        }
    }
    // The chisel points at the top-left corner: back, then a quick jab.
    let target = [AT[0] - 8., AT[1] - 8.];
    let back = 2. + 5. * windup - 2.5 * jab;
    let chisel = place(&CHISEL)
        .at(target[0] - back * 0.7, target[1] - back * 0.7, 6.)
        .roll(FRAC_PI_4)
        .size(1. - ease(span(t, 4.7, 5.)) + ease(span(t, 5.75, 6.)));
    scene_items.push(chisel);
    if reveal {
        let u = span(t, 5.15, 5.72);
        for i in 0..5 {
            let a = i as f64 * TAU / 5. + u * 2.;
            scene_items.push(
                place(&SPARK)
                    .at(AT[0] + a.cos() * 15., AT[1] + a.sin() * 13., 6.)
                    .size(bump(u) * (0.8 + 0.3 * wave(t + i as f64 * 0.2, 0.3))),
            );
        }
    }
    let mut pose = idle(t);
    let (lift, squash) = hop(span(t, 5.15, 5.6));
    pose.x = -13.;
    pose.yaw = 0.4;
    pose.y = -lift * 7.;
    pose.squash += squash + 0.12 * jab - 0.04 * windup;
    pose.roll = 0.1 * jab - 0.06 * windup;
    pose.eyes = if reveal {
        Eyes::Hearts
    } else if blinking(t, 3., 2.6) {
        Eyes::Blink
    } else {
        Eyes::Focused
    };
    Scene::new(pose).with_all(scene_items)
}

/// 0 to 1 and back to 0, as `u` goes 0 to 1.
fn bump(u: f64) -> f64 {
    (u.clamp(0., 1.) * PI).sin()
}

/// From `a` to `b` as `u` goes 0 to 1, lifted toward the viewer and up by
/// `lift` in the middle.
fn glide(a: [f64; 3], b: [f64; 3], u: f64, lift: f64) -> [f64; 3] {
    let up = lift * bump(u);
    [
        lerp(a[0], b[0], u),
        lerp(a[1], b[1], u) - up * 0.6,
        lerp(a[2], b[2], u) + up,
    ]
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

/// Bars 0 to 24 cells long, for lines that grow. The origin is the first
/// cell. Tint: the colour.
fn bars(cube: f64, ink: Ink) -> Vec<Prop> {
    (0..=24)
        .map(|n| {
            let mut k = Kit::new(&[ink]);
            if n > 0 {
                k.block([0, 0, 0], [n - 1, 0, 0], 0);
            }
            k.build(cube, [0., 0., 0.])
        })
        .collect()
}

/// Dark ink lines, 1.2 a cell.
static INK_BARS: LazyLock<Vec<Prop>> = LazyLock::new(|| bars(1.2, Ink::Fixed(0x3a4250)));
/// Lines that give light, 1 a cell, for screens.
static GLOW_BARS: LazyLock<Vec<Prop>> = LazyLock::new(|| bars(1., Ink::Glow(0xe6edf3)));

/// A blank sheet with a red margin, 14 × 18 at 1.2; its origin is its middle.
static PAPER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xf6f3ea), Ink::Fixed(0xf0a0a0)]);
    k.block([-7, -9, 0], [6, 8, 0], 0);
    k.paint(1, |[x, _, _]| x == -5);
    k.build(1.2, [-0.5, -0.5, 0.])
});

/// A laptop lid with a dark, blank screen, 19 × 12; its origin is the hinge.
static LID: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xb4bcc6), Ink::Glow(0x16213a)]);
    k.block([-9, -12, -1], [9, 0, -1], 0);
    k.block([-8, -11, 0], [8, -1, 0], 1);
    k.build(1., [0., 0., 0.])
});

/// A key that lights up, 2 × 1.
static KEY: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0x9ee7ff)]);
    k.block([0, 0, 0], [1, 0, 0], 0);
    k.build(1., [0.5, 0., 0.])
});

/// A wooden block, 16 × 8 × 10 at 1.3, with grain on its front; its origin
/// is the middle of its bottom.
static WOOD_BLOCK: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc08a55), Ink::Fixed(0x94643a)]);
    k.block([-8, -8, -5], [7, -1, 4], 0);
    k.paint(1, |[x, y, z]| {
        z == 4 && ((y == -6 && (x + 9) % 7 > 1) || (y == -3 && (x + 3) % 6 > 1))
    });
    k.build(1.3, [-0.5, -0.5, -0.5])
});

/// A nail, 10 long at 1.3: a wide head and a thick shank; its origin is the
/// top of the head.
static NAIL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xb9c2cc), Ink::Fixed(0x8a939e)]);
    k.block([-2, 0, -2], [2, 1, 2], 0);
    k.block([-1, 2, -1], [1, 8, 1], 1);
    k.dot([0, 9, 0], 1);
    k.build(1.3, [0., -0.5, 0.])
});

/// An egg, 13 × 17 at 1.3; its origin is its middle.
static EGG: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xfbf3e2)]);
    k.blob([0., 0., 0.], [6.4, 8.4, 6.4], 0);
    k.build(1.3, [0., 0., 0.])
});

/// A cup for the egg; its origin is the middle of its bottom.
static EGG_CUP: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x5a8dee), Ink::Fixed(0x3f6fcc)]);
    k.disc([0., -3., 0.], Axis::Y, 5., 1.5, 0);
    k.disc([0., -1., 0.], Axis::Y, 2., 1., 1);
    k.disc([0., 0., 0.], Axis::Y, 3.5, 0.5, 1);
    k.build(1.3, [0., 0.5, 0.])
});

/// An eighth of a painted band around the egg: the cells from angle 0 to a
/// quarter of π, `r` from the middle.
fn band(r: f64) -> Prop {
    let mut k = Kit::new(&[Ink::Fixed(0xffffff)]);
    let reach = (r + 2.).ceil() as i32;
    for x in -reach..=reach {
        for z in -reach..=reach {
            let (fx, fz) = (x as f64, z as f64);
            let d = fx.hypot(fz);
            let a = fz.atan2(fx);
            if d >= r - 0.5 && d <= r + 0.9 && (-0.15..FRAC_PI_4 + 0.15).contains(&a) {
                k.dot([x, 0, z], 0).dot([x, 1, z], 0);
            }
        }
    }
    k.build(1.3, [0., 0.5, 0.])
}

static BAND_MID: LazyLock<Prop> = LazyLock::new(|| band(6.4));
static BAND_SIDE: LazyLock<Prop> = LazyLock::new(|| band(6.));

/// A paint brush along x, 17 long; its origin is the tip. Tint: the paint.
static BRUSH: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xff6fa8),
        Ink::Fixed(0xc3c9d1),
        Ink::Fixed(0x9a6a44),
    ]);
    for x in -4..=0 {
        let r = 0.6 + 0.35 * (-x) as f64;
        k.disc([x as f64, 0., 0.], Axis::X, r, 0.5, 0);
    }
    k.rod([-6., 0., 0.], [-5., 0., 0.], 1.5, 1);
    k.rod([-16., 0., 0.], [-7., 0., 0.], 0.9, 2);
    k.build(1.15, [0., 0., 0.])
});

/// A steel machine, 16 × 18 × 12 at 1.3, with rivets; its origin is the
/// middle of its bottom.
static MACHINE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x6f7f92),
        Ink::Fixed(0xc7d0da),
        Ink::Fixed(0x4f5c6c),
    ]);
    k.block([-8, -18, -6], [7, -1, 5], 0);
    k.paint(2, |[x, y, _]| y == -18 || y == -1 || x == -8 || x == 7);
    k.paint(1, |[x, y, z]| {
        z == 5 && (x == -6 || x == 5) && (y == -16 || y == -3)
    });
    k.build(1.3, [-0.5, -0.5, -0.5])
});

/// A brass nut with six sides, 11 across at 1.3, facing the viewer; its
/// origin is its middle at the back.
static NUT_PROP: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xe0ad4a), Ink::Fixed(0x6b5a3a)]);
    let r = 4.6;
    for x in -5..=5 {
        for y in -5..=5 {
            let (fx, fy) = (f64::from(x).abs(), f64::from(y).abs());
            let half = r * 3f64.sqrt() / 2.;
            if fy <= half && fx * 3f64.sqrt() / 2. + fy * 0.5 <= half {
                k.block([x, y, 0], [x, y, 1], 0);
            }
        }
    }
    k.block([-1, -1, 2], [1, 1, 2], 1);
    k.dot([0, 0, 2], 0);
    k.build(1.3, [0., 0., -0.5])
});

/// A spanner, 26 long at 1.3: a ring that fits round the nut, and a handle
/// along x; its origin is the ring's middle.
static SPANNER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc3cbd4), Ink::Fixed(0xe5484d)]);
    k.ring([0., 0., 0.], Axis::Z, 6.6, 4.7, 0.6, 0);
    k.rod([6., 0., 0.], [14., 0., 0.], 1.3, 0);
    k.rod([15., 0., 0.], [20., 0., 0.], 1.6, 1);
    k.build(1.3, [0., 0., 0.])
});

/// A toy block, 5 a side at 2, with a white ring on its front; its origin
/// is its middle. Tint: the block.
static TOY: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xff6b6b), Ink::Fixed(0xfdfcf7)]);
    k.block([-2, -2, -2], [2, 2, 2], 0);
    k.paint(1, |[x, y, z]| z == 2 && x.abs().max(y.abs()) == 1);
    k.build(2., [0., 0., 0.])
});

/// One column of the sheet for the scissors, 3 wide: the half above the cut
/// line, and the half below it. The origin is the middle of the cut.
fn column(top: bool) -> Prop {
    let mut k = Kit::new(&[Ink::Fixed(0xf6f3ea), Ink::Fixed(0x8f96a3)]);
    if top {
        k.block([-1, -8, 0], [1, 0, 0], 0);
        k.dot([0, 0, 0], 1);
    } else {
        k.block([-1, 1, 0], [1, 9, 0], 0);
        k.dot([0, 1, 0], 1);
    }
    k.build(1.2, [0., 0.5, 0.])
}

static COLUMN_TOP: LazyLock<Prop> = LazyLock::new(|| column(true));
static COLUMN_BOTTOM: LazyLock<Prop> = LazyLock::new(|| column(false));

/// One half of the scissors: a blade to the left of the pivot and a red
/// ring handle to the right. `upper` puts the blade above the line.
fn blade(upper: bool) -> Prop {
    let mut k = Kit::new(&[
        Ink::Fixed(0xd5dbe3),
        Ink::Fixed(0xe5484d),
        Ink::Fixed(0x3a3f47),
    ]);
    let side = if upper { -1 } else { 1 };
    for x in -11..=0 {
        let high = if x > -5 {
            3
        } else if x > -9 {
            2
        } else {
            1
        };
        for i in 0..high {
            k.block([x, side * i, -1], [x, side * i, 0], 0);
        }
    }
    let side = f64::from(side);
    k.rod([1., 0., 0.], [4., -side * 2.5, 0.], 0.8, 1);
    k.ring([6.5, -side * 4.5, 0.], Axis::Z, 3.2, 1.7, 0.5, 1);
    k.dot([0, 0, 1], 2);
    k.build(1.2, [0., 0., 0.])
}

static BLADE_A: LazyLock<Prop> = LazyLock::new(|| blade(true));
static BLADE_B: LazyLock<Prop> = LazyLock::new(|| blade(false));

/// A chalkboard, 64 × 24, in a wooden frame with a tray; its origin is its
/// middle.
static BOARD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x9a6a44), Ink::Fixed(0x2e5040)]);
    k.block([-32, -12, -1], [31, 11, 1], 0);
    k.clear([-30, -10, 1], [29, 9, 1]);
    k.block([-30, -10, 0], [29, 9, 0], 1);
    k.block([-30, 10, 2], [29, 11, 3], 0);
    k.build(1., [-0.5, -0.5, 0.])
});

/// A felt board eraser, 13 wide: a wooden top and grey felt; its origin is
/// its middle.
static ERASER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xb5835a), Ink::Fixed(0x8d939c)]);
    k.block([-4, -1, -1], [4, 0, 1], 0);
    k.block([-4, 1, -1], [4, 1, 1], 1);
    k.build(1.5, [0., 0., 0.])
});

/// A stick of chalk along x, 7 long; its origin is the tip.
static CHALK: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xf4f6f2)]);
    k.rod([-6., 0., 0.], [0., 0., 0.], 0.8, 0);
    k.build(1.1, [0., 0., 0.])
});

fn sign(rows: &[&str], colour: u32) -> Prop {
    let mut k = Kit::new(&[Ink::Fixed(colour)]);
    k.drawing(rows, [0, 0, 0], 2, |_| Some(0));
    k.build(1.8, [2., 3., -0.5])
}

/// The signs of `</>`, 5 × 7 at 1.8; their origin is their middle.
static LT: LazyLock<Prop> = LazyLock::new(|| {
    sign(
        &[
            "...##", "..##.", ".##..", "##...", ".##..", "..##.", "...##",
        ],
        0x79c0ff,
    )
});
static SLASH: LazyLock<Prop> = LazyLock::new(|| {
    sign(
        &[
            "....#", "...##", "..##.", "..#..", ".##..", "##...", "#....",
        ],
        0xff8fcf,
    )
});
static GT: LazyLock<Prop> = LazyLock::new(|| {
    sign(
        &[
            "##...", ".##..", "..##.", "...##", "..##.", ".##..", "##...",
        ],
        0x7ee787,
    )
});

const STONE_GREY: u32 = 0x9aa0a8;

/// The heart inside the stone, 14 × 11 cells; the stone is 14 × 14 × 8.
const HEART: [&str; 14] = [
    "..............",
    "..####..####..",
    ".############.",
    "##############",
    "##############",
    "##############",
    ".############.",
    "..##########..",
    "...########...",
    "....######....",
    ".....####.....",
    "......##......",
    "..............",
    "..............",
];

fn in_heart(c: i32, r: i32) -> bool {
    HEART[r as usize].as_bytes()[c as usize] == b'#'
}

/// The heart, 1.35 a cell; its origin is the stone's middle. Tint: the stone.
static HEART_CORE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(STONE_GREY)]);
    for r in 0..14 {
        for c in 0..14 {
            if in_heart(c, r) {
                k.block([c - 7, r - 7, -4], [c - 7, r - 7, 3], 0);
            }
        }
    }
    k.build(1.35, [-0.5, -0.5, -0.5])
});

/// The four corners of the stone around the heart: top left, top right,
/// bottom left, bottom right. Each has its origin at its own middle, and
/// the place of that middle on the stone.
static CHUNKS: LazyLock<Vec<(Prop, [f64; 3])>> = LazyLock::new(|| {
    (0..4)
        .map(|q| {
            let cells: Vec<(i32, i32)> = (0..14)
                .flat_map(|r| (0..14).map(move |c| (c, r)))
                .filter(|&(c, r)| {
                    !in_heart(c, r) && (c >= 7) == (q % 2 == 1) && (r >= 5) == (q >= 2)
                })
                .collect();
            let n = cells.len() as f64;
            let mid = [
                cells.iter().map(|&(c, _)| f64::from(c - 7)).sum::<f64>() / n,
                cells.iter().map(|&(_, r)| f64::from(r - 7)).sum::<f64>() / n,
            ];
            let mut k = Kit::new(&[Ink::Fixed(STONE_GREY), Ink::Fixed(0x80868f)]);
            for &(c, r) in &cells {
                k.block([c - 7, r - 7, -4], [c - 7, r - 7, 3], 0);
            }
            k.paint(1, |[x, y, _]| (x + y).rem_euclid(5) == 0);
            let origin = [mid[0], mid[1], -0.5];
            let at = [(mid[0] + 0.5) * 1.35, (mid[1] + 0.5) * 1.35, 0.];
            (k.build(1.35, origin), at)
        })
        .collect()
});

/// A chisel along x, 15 long: a steel blade and a wooden handle; its origin
/// is the edge.
static CHISEL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xc3c9d1), Ink::Fixed(0xc0763a)]);
    for x in -5..=0 {
        let h = 0.5 + 0.25 * (-x) as f64;
        k.rod([x as f64, -h * 0.5, 0.], [x as f64, h * 0.5, 0.], 0.6, 0);
    }
    k.rod([-6., 0., 0.], [-8., 0., 0.], 1., 0);
    k.rod([-15., 0., 0.], [-9., 0., 0.], 1.5, 1);
    k.build(1.2, [0., 0., 0.])
});
