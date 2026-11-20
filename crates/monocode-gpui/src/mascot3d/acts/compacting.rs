//! Compacting: the mascot squeezes a long conversation into a short summary.
use super::{Act, blinking, ease, ease_in, ease_out, hop, idle, lerp, pop, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{BIT, NOTE, PUFF, SPARK};
use crate::mascot3d::{Eyes, Figure, Item, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "screw press",
        length: 3.,
        play: press,
    },
    Act {
        name: "vacuum box",
        length: 6.,
        play: vacuum,
    },
    Act {
        name: "paper fold",
        length: 6.,
        play: fold,
    },
    Act {
        name: "chat squeeze",
        length: 6.,
        play: chat,
    },
    Act {
        name: "accordion",
        length: 3.,
        play: accordion,
    },
    Act {
        name: "spring",
        length: 3.,
        play: spring,
    },
    Act {
        name: "zip folder",
        length: 6.,
        play: zip,
    },
    Act {
        name: "pull together",
        length: 3.,
        play: gather,
    },
    Act {
        name: "suitcase",
        length: 6.,
        play: suitcase,
    },
    Act {
        name: "shrink ray",
        length: 6.,
        play: ray,
    },
];

/// A spark burst: four sparks fly out from `at` as `u` goes 0 to 1.
fn burst(at: [f64; 3], u: f64, reach: f64) -> Vec<Item> {
    if u <= 0. || u >= 1. {
        return Vec::new();
    }
    (0..4)
        .map(|i| {
            let a = i as f64 * TAU / 4. + PI / 4.;
            let r = 3. + reach * u;
            place(&SPARK)
                .at(at[0] + a.cos() * r, at[1] + a.sin() * r, at[2])
                .size(1. - u)
        })
        .collect()
}

/// A screw press comes down and flattens it; it springs back up.
fn press(t: f64, f: &Figure) -> Scene {
    const FLAT: f64 = 0.6;
    let rest = f.top - 9.;
    let low = f.top * (1. - FLAT);
    // The plate screws down, holds, and shoots back up.
    let down = if t < 1.9 {
        ease(span(t, 0.4, 1.3))
    } else {
        1. - ease_out(span(t, 1.9, 2.15))
    };
    let plate = lerp(rest, low, down);
    let squash = if t < 1.9 {
        if plate > f.top {
            1. - plate / f.top
        } else {
            0.
        }
    } else {
        // A boing: it overshoots tall, then settles.
        let u = span(t, 1.9, 2.6);
        FLAT * (u * 3. * PI).cos() * (1. - u).powi(2)
    };
    let mut pose = idle(t);
    pose.squash = squash;
    pose.eyes = if t < 0.4 || t >= 2.7 {
        Eyes::look(0., -1.)
    } else if squash > 0.15 && t < 2. {
        Eyes::Closed
    } else if t < 1.9 {
        Eyes::Wide
    } else {
        Eyes::Happy
    };
    let mut scene = Scene::new(pose)
        .with(place(&PLATE).at(0., plate, 0.))
        .with(place(&SCREW).at(0., plate - 4.5, 0.).yaw(down * TAU));
    // Air puffs out at both sides as it flattens.
    let u = span(t, 1., 1.7);
    if u > 0. && u < 1. {
        for side in [-1., 1.] {
            scene = scene.with(
                place(&PUFF)
                    .at(side * (20. + 8. * u), -3. - 2. * u, 2.)
                    .size(1.1 * (u * PI).sin())
                    .tint(0xdfe4ec),
            );
        }
    }
    scene
}

/// A clear box sucks out its air in three pulls and shrinks tight around
/// it; then the air rushes back in.
fn vacuum(t: f64, _f: &Figure) -> Scene {
    let pulls = [0.6, 1.4, 2.2];
    let pulled: f64 = pulls
        .iter()
        .map(|&p| ease(span(t, p, p + 0.3)))
        .sum::<f64>()
        / 3.;
    // At 3.9 s the air rushes back in: a fast spring back with a wobble.
    let back = span(t, 3.9, 4.6);
    let wobble = if back > 0. {
        (back * 2.5 * PI).sin() * (1. - back) * 0.12
    } else {
        0.
    };
    let squeezed = pulled * (1. - ease_out(back));
    let box_size = 1. - 0.42 * squeezed + wobble;
    let mut pose = idle(t);
    pose.size = 1. - 0.28 * squeezed + wobble * 0.8;
    pose.squash += 0.1 * squeezed;
    pose.x = if (2.6..3.9).contains(&t) {
        0.4 * wave(t, 0.1)
    } else {
        0.
    };
    pose.eyes = if squeezed > 0.3 && back < 0.1 {
        Eyes::Closed
    } else if (0.5..0.9).contains(&t) {
        Eyes::Wide
    } else if (3.9..4.8).contains(&t) {
        Eyes::Happy
    } else {
        pose.eyes
    };
    let top = -40. * box_size;
    let mut scene = Scene::new(pose).with(place(&GLASS_BOX).size(box_size));
    // A puff leaves the valve with each pull.
    for &p in &pulls {
        let u = span(t, p, p + 0.7);
        if u > 0. && u < 1. {
            scene = scene.with(
                place(&PUFF)
                    .at(2. + 4. * u, top - 4. - 12. * u, 0.)
                    .size(1.2 * (u * PI).sin())
                    .tint(0xdfe4ec),
            );
        }
    }
    // The air comes back in through the valve.
    for i in 0..3 {
        let u = span(t, 3.9 + i as f64 * 0.12, 4.4 + i as f64 * 0.12);
        if u > 0. && u < 1. {
            scene = scene.with(
                place(&PUFF)
                    .at(-6. + 6. * i as f64, top - 16. + 12. * u, 0.)
                    .size(0.9 * (1. - u))
                    .tint(0xdfe4ec),
            );
        }
    }
    scene
}

/// A sheet of paper folds in half twice, squeezes small and flies into the
/// mascot's head; a new sheet appears.
fn fold(t: f64, f: &Figure) -> Scene {
    const SX: f64 = 18.;
    const SY: f64 = -27.;
    let fresh = t >= 4.5;
    let (f1, f2) = if fresh {
        (0., 0.)
    } else {
        (ease(span(t, 0.3, 1.1)), ease(span(t, 1.4, 2.2)))
    };
    let squeeze = if fresh { 0. } else { ease(span(t, 2.5, 3.1)) };
    let fly = if fresh { 0. } else { ease(span(t, 3.2, 3.9)) };
    let absorb = if fresh { 1. } else { 1. - span(t, 3.9, 4.1) };
    let size = if fresh {
        pop(span(t, 4.8, 5.3))
    } else {
        (1. - 0.7 * squeeze) * absorb
    };
    let (height, squash) = hop(span(t, 3.95, 4.6));
    let nod = (span(t, 1.05, 1.3) * PI).sin() + (span(t, 2.15, 2.4) * PI).sin();
    let mut pose = idle(t);
    pose.x = -14.;
    pose.y = -height * 6.;
    pose.squash += squash + 0.06 * nod;
    pose.eyes = if (3.95..4.7).contains(&t) {
        Eyes::Happy
    } else if (3.1..3.95).contains(&t) {
        Eyes::look((1. - 2. * fly) as f32, -1.)
    } else if (2.5..3.1).contains(&t) {
        Eyes::Focused
    } else if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else {
        Eyes::look(1., -0.4)
    };
    // The folded stack fills the bottom-right quarter; its middle stays put
    // as it squeezes, then it flies to the head.
    let (qw, qh) = (6. * 2., 8. * 2.);
    let stack = [SX + qw / 2. * f2, SY + qh / 2. * f1];
    let head = [-14., f.top - 6.];
    let mid = [
        lerp(stack[0], head[0], fly),
        lerp(stack[1], head[1], fly) - 14. * (fly * PI).sin(),
    ];
    let shift = [qw / 2. * f2 * size, qh / 2. * f1 * size];
    let (ox, oy) = (mid[0] - shift[0], mid[1] - shift[1]);
    let mut scene = Scene::new(pose);
    for (prop, pitch, yaw, z) in [
        (&*QUARTERS[3], 0., 0., 0.),
        (&*QUARTERS[1], f1 * PI, 0., 0.8 * f1),
        (&*QUARTERS[0], f1 * PI, f2 * PI, 0.8 * f1 + 1.2 * f2),
        (&*QUARTERS[2], 0., f2 * PI, 2.6 * f2),
    ] {
        scene = scene.with(
            place(prop)
                .at(ox, oy, 2. + z)
                .pitch(pitch)
                .yaw(yaw)
                .size(size),
        );
    }
    scene.with_all(burst([head[0], head[1], 4.], span(t, 3.95, 4.5), 14.))
}

/// Chat bubbles pile up beside it; it squeezes them into one gold summary.
fn chat(t: f64, _f: &Figure) -> Scene {
    const SLOTS: [f64; 4] = [-8., -19., -30., -41.];
    let born = [0.4, 1.1, 1.8];
    let squeeze = ease_in(span(t, 2.6, 3.4));
    let merged = t >= 3.4;
    let straining = (2.5..3.4).contains(&t);
    let (height, squash) = hop(span(t, 3.45, 4.15));
    let mut pose = idle(t);
    pose.x = -13.;
    pose.y = -height * 6.;
    let strain = ease(span(t, 2.5, 2.7)) * (1. - ease(span(t, 3.3, 3.45)));
    pose.squash += squash + 0.14 * strain;
    pose.x += 0.5 * strain * wave(t, 0.1);
    let newest = born.iter().filter(|&&b| t >= b && !merged).count();
    pose.eyes = if straining {
        Eyes::Closed
    } else if (3.4..4.3).contains(&t) {
        Eyes::Happy
    } else if (0.3..2.5).contains(&t) {
        Eyes::look(1., -0.3 - 0.25 * newest as f32)
    } else if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else {
        Eyes::look(1., -0.3)
    };
    let mut scene = Scene::new(pose);
    let jiggle = |i: usize| {
        if straining {
            0.6 * wave(t + i as f64 * 0.03, 0.12)
        } else {
            0.
        }
    };
    // The summary at the bottom: it gives a little as the others press on
    // it, then pops with a sparkle.
    let summary = if merged {
        let u = span(t, 3.4, 3.8);
        0.75 + 0.25 * ease_out(u) + 0.3 * (u * PI).sin()
    } else {
        1. - 0.25 * squeeze
    };
    scene = scene.with(
        place(&BUBBLE_L)
            .at(17. + jiggle(0), SLOTS[0], 0.)
            .size(summary)
            .tint(0xffcf40),
    );
    if !merged {
        for (i, &b) in born.iter().enumerate() {
            let slot = i + 1;
            let y = lerp(SLOTS[slot], SLOTS[0], squeeze);
            let size = pop(span(t, b, b + 0.35)) * (1. - 0.5 * squeeze);
            let (prop, x) = if slot % 2 == 1 {
                (&*BUBBLE_R, 23.)
            } else {
                (&*BUBBLE_L, 17.)
            };
            scene = scene.with(
                place(prop)
                    .at(x + jiggle(slot), y, 1. + slot as f64)
                    .size(size),
            );
        }
    }
    scene.with_all(burst([20., SLOTS[0] - 2., 6.], span(t, 3.4, 3.9), 12.))
}

/// It plays an accordion that squeezes shut and stretches open.
fn accordion(t: f64, f: &Figure) -> Scene {
    const PLEATS: usize = 8;
    const PANEL: f64 = 4.2;
    let open = 0.5 - 0.5 * (t * TAU / 1.5).cos();
    let bellows = lerp(8., 34., open);
    let mut pose = idle(t);
    pose.roll = 0.08 * wave(t, 3.);
    pose.squash = 0.07 * (1. - open) - 0.03;
    pose.talk = (t / 0.375) as i32 % 2 == 1;
    pose.eyes = if blinking(t, 1.5, 0.7) {
        Eyes::Closed
    } else {
        Eyes::Happy
    };
    let y = -7.5;
    let z = f.front + 5.;
    let mut scene = Scene::new(pose)
        .with(place(&BOX_L).at(-bellows / 2. - 2.1, y, z).held())
        .with(place(&BOX_R).at(bellows / 2. + 2.1, y, z).held());
    let gap = bellows / PLEATS as f64;
    let angle = (gap / PANEL).min(1.).acos();
    for i in 0..PLEATS {
        let side = if i % 2 == 0 { 1. } else { -1. };
        scene = scene.with(
            place(&PLEAT)
                .at(-bellows / 2. + (i as f64 + 0.5) * gap, y, z)
                .yaw(side * angle)
                .tint(if i % 2 == 0 { 0x2f3542 } else { 0xe8dcc0 })
                .held(),
        );
    }
    // A note rises from the bellows each time they shut: left, then right.
    for (born, side) in [(0., -1.), (1.5, 1.)] {
        let u = (t - born).rem_euclid(3.) / 1.4;
        if u >= 1. {
            continue;
        }
        scene = scene.with(
            place(&NOTE)
                .at(side * (14. + 6. * u), f.top + 2. - 16. * u, 4.)
                .roll(0.25 * wave(u, 1.))
                .size(0.85 * pop(u * 4.) * (1. - span(u, 0.7, 1.)))
                .tint(if side < 0. { 0xa8d8ff } else { 0xffb3d1 }),
        );
    }
    scene
}

/// It presses a big spring down, and the spring throws it up.
fn spring(t: f64, _f: &Figure) -> Scene {
    const PLATE: f64 = 1.6;
    let h = if t < 0.3 {
        14.
    } else if t < 1.2 {
        lerp(14., 5., ease(span(t, 0.3, 1.1)))
    } else if t < 1.3 {
        lerp(5., 18., ease_out(span(t, 1.2, 1.3)))
    } else if t < 2.1 {
        let v = span(t, 1.3, 2.1);
        14. + 4. * (v * 3. * PI).cos() * (1. - v).powi(2)
    } else {
        14. - 5. * (span(t, 2.1, 2.55) * PI).sin()
    };
    let air = 8. * (span(t, 1.3, 2.1) * PI).sin();
    let crouch = ease(span(t, 0.3, 1.1)) * (1. - span(t, 1.2, 1.3));
    let mut pose = idle(t);
    pose.y = -(2. * PLATE + h) - air;
    pose.squash = 0.2 * crouch - 0.08 * (span(t, 1.2, 1.5) * PI).sin()
        + 0.2 * (span(t, 2.1, 2.45) * PI).sin()
        + 0.02 * wave(t, 1.5);
    pose.x = if (0.9..1.2).contains(&t) {
        0.5 * wave(t, 0.1)
    } else {
        0.
    };
    pose.eyes = if crouch > 0.3 {
        Eyes::Closed
    } else if (1.2..1.5).contains(&t) {
        Eyes::Wide
    } else if (1.5..2.5).contains(&t) {
        Eyes::Happy
    } else {
        pose.eyes
    };
    let coil = (h.round() as usize).clamp(SPRING_MIN, SPRING_MAX) - SPRING_MIN;
    Scene::new(pose)
        .with(place(&SPRING_PLATE).at(0., 0., 0.))
        .with(place(&SPRINGS[coil]).at(0., -PLATE, 0.))
        .with(place(&SPRING_PLATE).at(0., -PLATE - h, 0.))
}

/// A zipper closes a stuffed folder, and the folder squeezes thin.
fn zip(t: f64, _f: &Figure) -> Scene {
    const FX: f64 = 20.;
    const FY: f64 = -21.;
    const ROWS: usize = 11;
    // The pull goes down from 0.4 to 2 s and back up from 4.4 to 5.2 s.
    let along = ease(span(t, 0.4, 2.)) * (1. - ease(span(t, 4.4, 5.2)));
    let thin = ease(span(t, 2.1, 2.5)) * (1. - ease(span(t, 4.9, 5.5)));
    let wobble = (span(t, 2.1, 2.7) * 2. * PI).sin() * (1. - span(t, 2.1, 2.7)) * 0.06;
    let size = 1.08 - 0.25 * thin + wobble;
    let mut pose = idle(t);
    pose.x = -15.;
    let squeezing = (2.05..2.5).contains(&t);
    let (height, squash) = hop(span(t, 2.55, 3.2));
    pose.y = -height * 6.;
    pose.squash += squash + 0.12 * (span(t, 2.05, 2.5) * PI).sin();
    let half = 11.9 * size;
    let pull_y = FY - half + 2. * half * along;
    pose.eyes = if squeezing {
        Eyes::Closed
    } else if (2.5..3.4).contains(&t) {
        Eyes::Happy
    } else if (0.3..2.05).contains(&t) || (4.3..5.3).contains(&t) {
        Eyes::look(1., ((pull_y - FY) / half * 0.8) as f32)
    } else if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else {
        Eyes::look(1., -0.2)
    };
    let mut scene = Scene::new(pose).with(place(&FOLDER).at(FX, FY, 0.).size(size));
    // The teeth meet above the pull and spread apart below it.
    let front = 3.6 * size;
    for r in 0..ROWS {
        let y = FY - half + 2. * half * (r as f64 + 0.5) / ROWS as f64;
        let open = ((y - pull_y) / (2. * half) * 6.).clamp(0., 2.2) * size;
        let side = if r % 2 == 0 { -1. } else { 1. };
        scene = scene.with(
            place(&TOOTH)
                .at(FX + side * (0.8 * size + open), y, front)
                .size(size),
        );
        // The stuffing shows through where it is open.
        if open > 0.6 && r % 2 == 1 {
            scene = scene.with(
                place(&BIT)
                    .at(FX, y, front - 0.4)
                    .size(open / 2.2)
                    .tint(0xf4f1e8),
            );
        }
    }
    scene = scene.with(place(&PULL).at(FX + 0.5, pull_y, front + 1.).size(size));
    scene.with_all(burst([FX + 14., FY - 13., 6.], span(t, 2.3, 2.8), 9.))
}

/// It bursts into cubes, which swirl back in; it pulls tight and pops.
fn gather(t: f64, f: &Figure) -> Scene {
    let apart = ease_out(span(t, 0.25, 0.55));
    let back = ease(span(t, 0.7, 1.9));
    let squeeze = (span(t, 1.85, 2.4) * PI).sin();
    let mut pose = idle(t);
    pose.scatter = apart * (1. - back);
    pose.yaw = TAU * back;
    pose.size = 1. - 0.12 * squeeze;
    pose.squash = 0.18 * squeeze - 0.12 * (span(t, 2.4, 2.7) * PI).sin();
    pose.eyes = if (1.85..2.4).contains(&t) {
        Eyes::Closed
    } else if (2.4..2.85).contains(&t) {
        Eyes::Happy
    } else {
        pose.eyes
    };
    let mut scene = Scene::new(pose);
    // Loose bits spiral in with the cubes.
    let colours = [0x7ee787, 0x79c0ff, 0xff9bd2, 0xffd84a];
    for i in 0..10 {
        let g = ease(span(t, 0.55 + i as f64 * 0.05, 1.9));
        if g <= 0. || g >= 1. {
            continue;
        }
        let a = i as f64 * TAU / 10. + 5. * g;
        let r = 36. * (1. - g);
        scene = scene.with(
            place(&BIT)
                .at(
                    a.cos() * r,
                    f.top / 2. + a.sin() * r * 0.4,
                    a.sin() * r * 0.5,
                )
                .size(1.4 * pop(g * 5.) * (1. - g * 0.6))
                .tint(colours[i % 4]),
        );
    }
    // A poof as it bursts.
    let u = span(t, 0.25, 0.75);
    if u > 0. && u < 1. {
        for i in 0..5 {
            let a = i as f64 * TAU / 5. + 0.3;
            scene = scene.with(
                place(&PUFF)
                    .at(
                        a.cos() * (8. + 16. * u),
                        f.top / 2. + a.sin() * (6. + 10. * u),
                        4.,
                    )
                    .size(1.2 * (u * PI).sin())
                    .tint(0xdfe4ec),
            );
        }
    }
    scene
}

/// It sits on an overfull suitcase until the lid shuts and the latches
/// click; then the suitcase bursts open again.
fn suitcase(t: f64, _f: &Figure) -> Scene {
    const CX: f64 = 10.;
    const HOME: f64 = -23.;
    const OPEN: f64 = 1.;
    let shut = [1.1, 1.7, 2.3];
    // How far the lid is open, 0 to 1: each landing shuts it a third.
    let closing: f64 = shut
        .iter()
        .map(|&s| ease(span(t, s, s + 0.15)))
        .sum::<f64>()
        / 3.;
    let burst_open = span(t, 4.4, 4.75);
    let lid = if t < 4.4 {
        1. - closing
    } else {
        ease_out(burst_open) * (1. + 0.3 * (1. - span(t, 4.75, 5.2)))
    };
    let angle = OPEN * lid;
    let deck = 15. + angle.sin() * 6.;
    let arc = |u: f64| (u * PI).sin();
    let (x, y, squash) = if t < 0.5 {
        (HOME, 0., 0.15 * arc(span(t, 0.3, 0.5)))
    } else if t < 1.1 {
        let u = span(t, 0.5, 1.1);
        (
            lerp(HOME, CX, ease(u)),
            -deck * u - 6. * arc(u),
            -0.08 * arc(u),
        )
    } else if t < 3.6 {
        let bounce = if t < 2.3 {
            4. * arc(((t - 1.1) / 0.6).fract())
        } else {
            0.
        };
        let land = shut.iter().map(|&s| arc(span(t, s, s + 0.2))).sum::<f64>();
        (CX, -deck - bounce, 0.15 * land)
    } else if t < 4.2 {
        let u = span(t, 3.6, 4.2);
        (
            lerp(CX, HOME, ease(u)),
            -deck * (1. - u) - 6. * arc(u),
            -0.08 * arc(u),
        )
    } else {
        (
            HOME,
            -4. * arc(span(t, 4.45, 4.85)),
            0.15 * arc(span(t, 4.2, 4.4)),
        )
    };
    let mut pose = idle(t);
    pose.x = x;
    pose.y = y;
    pose.squash += squash;
    pose.talk = (2.9..3.4).contains(&t);
    pose.eyes = if (1.1..2.4).contains(&t) {
        Eyes::Closed
    } else if (2.4..3.6).contains(&t) {
        Eyes::Happy
    } else if (4.4..4.9).contains(&t) {
        Eyes::Wide
    } else if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else {
        Eyes::look(1., 0.3)
    };
    let stuff = 1. - (1. - lid).powi(2);
    let mut scene = Scene::new(pose)
        .with(place(&CASE).at(CX, 0., 0.))
        .with(
            place(&STUFF)
                .at(CX, -9. - 7. * stuff, 0.)
                .size(0.6 + 0.4 * stuff),
        )
        .with(place(&LID).at(CX, -12., -8.25).pitch(-angle));
    // A sock is caught in the shut lid.
    let sock = pop(span(t, 2.3, 2.5)) * (1. - span(t, 4.4, 4.5));
    scene = scene.with(
        place(&SOCK)
            .at(CX - 9., -12., 8.6)
            .roll(0.2 * wave(t, 1.))
            .size(sock),
    );
    for (i, at) in [2.5, 2.7].into_iter().enumerate() {
        let side = if i == 0 { -1. } else { 1. };
        scene = scene.with_all(burst(
            [CX + side * 6., -11., 10.],
            span(t, at, at + 0.4),
            6.,
        ));
    }
    scene
}

/// A shrink ray zaps it small; the ray flips to grow, and zaps it back.
fn ray(t: f64, _f: &Figure) -> Scene {
    const GX: f64 = 30.;
    const HOME: f64 = -10.;
    let shrink = zap_step(span(t, 0.8, 1.6));
    let grow = span(t, 3.7, 4.5);
    let size = if t < 3.7 {
        1. - 0.55 * shrink
    } else {
        let over = (grow * PI).sin() * 0.15 * (1. - grow);
        lerp(0.45, 1., zap_step(grow)) + over
    };
    let tiny = (1.6..3.7).contains(&t);
    let hops = if tiny {
        (span(t, 1.9, 2.4) * PI).sin() + (span(t, 2.6, 3.1) * PI).sin()
    } else {
        0.
    };
    let (height, squash) = hop(span(t, 4.6, 5.3));
    let mut pose = idle(t);
    pose.x = HOME;
    pose.size = size;
    pose.y = -5. * hops - 7. * height;
    pose.squash += squash;
    pose.talk = tiny && hops > 0.3;
    pose.eyes = if (0.75..3.7).contains(&t) {
        Eyes::Wide
    } else if (4.5..5.4).contains(&t) {
        Eyes::Happy
    } else if (3.7..4.5).contains(&t) {
        Eyes::Closed
    } else if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else {
        Eyes::look(1., 0.)
    };
    // The gun turns over once to switch from shrink to grow, and once back.
    let turn = ease(span(t, 3., 3.5)) + ease(span(t, 5.3, 5.8));
    let growing = (3.25..5.55).contains(&t);
    let colour = if growing { 0x57e08a } else { 0xff5fa2 };
    let firing = (0.8..1.6).contains(&t) || (3.7..4.5).contains(&t);
    // The gun shakes back while it fires.
    let push = (span(t, 0.8, 1.6) * PI).sin() + (span(t, 3.7, 4.5) * PI).sin();
    let kick = push * (1.2 + 0.6 * wave(t, 0.1));
    let gy = -30. + 1.5 * wave(t, 3.);
    let charge = (span(t, 0.4, 0.8) * PI)
        .sin()
        .max((span(t, 3.4, 3.7) * PI).sin());
    let mut scene = Scene::new(pose)
        .with(place(&RAYGUN).at(GX + kick, gy, 0.).pitch(turn * TAU))
        .with(
            place(&TIP)
                .at(GX + kick - 11.6, gy, 0.)
                .size(if firing { 1.3 } else { 0.8 + 0.6 * charge })
                .tint(colour),
        );
    if firing {
        let target = HOME + 2.;
        for i in 0..4 {
            let u = (t / 0.4 + i as f64 / 4.).fract();
            let x = lerp(GX - 12., target, u);
            scene = scene.with(
                place(&BEAM_RING)
                    .at(x, gy + (-16. * size - gy) * u, 0.)
                    .yaw(0.5)
                    .size(0.6 + 0.6 * u)
                    .tint(colour),
            );
        }
    }
    scene
}

/// A zap's change as `u` goes 0 to 1: in three steps, each with a flicker.
fn zap_step(u: f64) -> f64 {
    let step = (u * 3.).floor();
    let within = u * 3. - step;
    ((step + ease(span(within, 0.6, 1.))) / 3.).min(1.)
}

/// A press plate, 31 wide, 3 high and 9 deep, with warning stripes on its
/// front; its origin is the middle of its bottom.
static PLATE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x9aa3ad),
        Ink::Fixed(0x2f3542),
        Ink::Fixed(0xffcf40),
    ]);
    k.block([-15, -2, -4], [15, 0, 4], 0);
    k.paint(2, |[x, y, z]| {
        z == 4 && y >= -1 && (x + y).rem_euclid(4) < 2
    });
    k.paint(1, |[x, y, z]| {
        z == 4 && y >= -1 && (x + y).rem_euclid(4) >= 2
    });
    k.build(1.5, [0., 0.5, 0.])
});

/// The press's screw: a threaded rod with a bar across its top, 17 wide;
/// its origin is the rod's foot, so a yaw turns it.
static SCREW: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x9aa3ad),
        Ink::Fixed(0x2f3542),
        Ink::Fixed(0xe5534b),
    ]);
    k.block([-1, -4, -1], [1, 0, 1], 1);
    k.paint(0, |[_, y, _]| y == -3 || y == -1);
    k.rod([-8., -5., 0.], [8., -5., 0.], 0.6, 0);
    k.ball([-8., -5., 0.], 1.3, 2);
    k.ball([8., -5., 0.], 1.3, 2);
    k.build(1.5, [0., 0.5, 0.])
});

/// A clear box, 21 wide, 20 high and 11 deep, drawn by its edges, with a
/// valve on top and two glints on its front; its origin is the middle of
/// its bottom.
static GLASS_BOX: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xa9dcf5),
        Ink::Glow(0xeaf6ff),
        Ink::Fixed(0x6b7280),
    ]);
    let (x, y, z) = (10, 19, 5);
    for sx in [-x, x] {
        for sz in [-z, z] {
            k.block([sx, -y, sz], [sx, 0, sz], 0);
        }
    }
    for sy in [-y, 0] {
        for sz in [-z, z] {
            k.block([-x, sy, sz], [x, sy, sz], 0);
        }
        for sx in [-x, x] {
            k.block([sx, sy, -z], [sx, sy, z], 0);
        }
    }
    for i in 0..4 {
        k.dot([-7 + i, -14 - i, z], 1);
        k.dot([-7 + i, -11 - i, z], 1);
    }
    k.block([-1, -21, -1], [1, -20, 1], 2);
    k.build(2., [0., 0.5, 0.])
});

/// One quarter of a sheet of paper, 6 wide and 8 high, with lines; `qx`
/// and `qy` (-1 or 1) say which quarter. The origin of all four is the
/// sheet's middle, so a pitch or a yaw folds a quarter over a middle line.
fn quarter(qx: i32, qy: i32) -> Prop {
    let mut k = Kit::new(&[Ink::Fixed(0xf4f1e8), Ink::Fixed(0x9a9aa6)]);
    let xs = if qx < 0 { -6..=-1 } else { 0..=5 };
    let ys = if qy < 0 { -8..=-1 } else { 0..=7 };
    k.block([*xs.start(), *ys.start(), 0], [*xs.end(), *ys.end(), 0], 0);
    for y in [-6, -4, -2, 1, 3, 5] {
        let end = if y == 5 || y == -2 { 1 } else { 4 };
        for x in -5..=end {
            if xs.contains(&x) && ys.contains(&y) {
                k.dot([x, y, 0], 1);
            }
        }
    }
    k.build(2., [-0.5, -0.5, 0.])
}

/// The four quarters: top left, top right, bottom left, bottom right.
static QUARTERS: [LazyLock<Prop>; 4] = [
    LazyLock::new(|| quarter(-1, -1)),
    LazyLock::new(|| quarter(1, -1)),
    LazyLock::new(|| quarter(-1, 1)),
    LazyLock::new(|| quarter(1, 1)),
];

fn bubble(tail_left: bool, body: u32, lines: u32) -> Prop {
    let rows = [
        ".bbbbbbbbbb.",
        "bbllllllllbb",
        "bbbbbbbbbbbb",
        "bbllllllbbbb",
        ".bbbbbbbbbb.",
        ".bb.........",
        "b...........",
    ];
    let mut k = Kit::new(&[Ink::Fixed(body), Ink::Fixed(lines)]);
    let rows: Vec<String> = rows
        .iter()
        .map(|r| {
            if tail_left {
                r.to_string()
            } else {
                r.chars().rev().collect()
            }
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    k.drawing(&rows, [0, 0, 0], 2, |ch| {
        Some(if ch == 'l' { 1 } else { 0 })
    });
    k.build(1.4, [5.5, 2., -0.5])
}

/// A chat bubble, 12 wide and 7 high, its tail down to the left; its
/// origin is the middle of its body. Tint: the body.
static BUBBLE_L: LazyLock<Prop> = LazyLock::new(|| bubble(true, 0xe6e8ee, 0x9a9aa6));
/// A blue chat bubble with its tail to the right.
static BUBBLE_R: LazyLock<Prop> = LazyLock::new(|| bubble(false, 0x4f7bff, 0xcfe0ff));

/// The accordion's left end, 3 wide and 10 high, with buttons; its origin
/// is its middle.
static BOX_L: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xd94848), Ink::Fixed(0xf4f1e8)]);
    k.block([-1, -5, -2], [1, 4, 2], 0);
    for y in [-3, -1, 1, 3] {
        k.dot([0, y, 3], 1);
    }
    k.build(1.4, [0., -0.5, 0.])
});

/// The accordion's right end, 3 wide and 10 high, with keys; its origin is
/// its middle.
static BOX_R: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xd94848),
        Ink::Fixed(0xf4f1e8),
        Ink::Fixed(0x2f3542),
    ]);
    k.block([-1, -5, -2], [1, 4, 2], 0);
    k.block([-1, -4, 3], [0, 3, 3], 1);
    for y in [-3, -1, 2] {
        k.dot([-1, y, 3], 2);
    }
    k.build(1.4, [0., -0.5, 0.])
});

/// One pleat of the bellows, 3 wide and 9 high; its origin is its middle.
/// Tint: its colour.
static PLEAT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x2f3542)]);
    k.block([-1, -4, 0], [1, 4, 0], 0);
    k.build(1.4, [0., 0., 0.])
});

/// A flat round plate for the spring's ends, 15 across and 1 high; its
/// origin is the middle of its bottom.
static SPRING_PLATE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x3a3f4b)]);
    k.disc([0., 0., 0.], Axis::Y, 7., 0.4, 0);
    k.build(1.6, [0., 0.5, 0.])
});

/// The spring's shortest and tallest heights, in pixels.
const SPRING_MIN: usize = 4;
const SPRING_MAX: usize = 20;

/// Steel springs of three turns, 18 across, one for each height from 4 to
/// 20; the origin of each is the middle of its bottom.
static SPRINGS: LazyLock<Vec<Prop>> = LazyLock::new(|| {
    (SPRING_MIN..=SPRING_MAX)
        .map(|h| {
            let mut k = Kit::new(&[Ink::Fixed(0xc3c9d1)]);
            let at = |s: f64| {
                let a = s * 3. * TAU + PI / 2.;
                [8. * a.cos(), -(h as f64 - 1.) * s - 0.5, 8. * a.sin()]
            };
            const STEPS: usize = 90;
            for i in 0..STEPS {
                let (a, b) = (
                    at(i as f64 / STEPS as f64),
                    at((i + 1) as f64 / STEPS as f64),
                );
                k.rod(a, b, 0.8, 0);
            }
            k.build(1., [0., 0., 0.])
        })
        .collect()
});

/// A yellow folder, 18 wide, 14 high and 3 deep, with a tab and a zipper
/// tape down its middle; its origin is its middle.
static FOLDER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf2c14e),
        Ink::Fixed(0xd99a2b),
        Ink::Fixed(0x3a3f4b),
    ]);
    k.block([-9, -7, -1], [8, 6, 1], 0);
    k.block([-9, -8, -1], [-3, -8, 1], 1);
    k.block([-2, -7, 1], [1, 6, 1], 2);
    k.build(1.7, [-0.5, -0.5, 0.])
});

/// One zipper tooth, a small steel cube.
static TOOTH: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xd5dae1)]);
    k.dot([0, 0, 0], 0);
    k.build(1.6, [0., 0., 0.])
});

/// The zipper's pull: a tab 3 wide and 4 high; its origin is its top.
static PULL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xb4bcc6), Ink::Fixed(0x6b7280)]);
    k.drawing(&["###", "#.#", "###", ".#."], [-1, 0, 0], 1, |_| Some(0));
    k.dot([0, -1, 0], 1);
    k.build(1.7, [0., 0., 0.])
});

/// A brown suitcase without its lid, 21 wide, 8 high and 11 deep; its
/// origin is the middle of its bottom.
static CASE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x9a6a44),
        Ink::Fixed(0x6b4430),
        Ink::Fixed(0xffcf40),
    ]);
    k.block([-10, -7, -5], [10, 0, 5], 0);
    k.paint(1, |[x, y, _]| x.abs() == 10 || y == 0);
    k.block([-7, -6, 6], [-5, -6, 6], 2);
    k.block([5, -6, 6], [7, -6, 6], 2);
    k.block([-2, -3, 6], [2, -3, 6], 1);
    k.block([-2, -2, 6], [-2, -2, 6], 1);
    k.block([2, -2, 6], [2, -2, 6], 1);
    k.build(1.5, [0., 0.5, 0.])
});

/// The suitcase's lid, 21 wide, 2 thick and 11 deep, lined inside; its
/// origin is the hinge along its back bottom edge, so a negative pitch
/// opens it.
static LID: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x9a6a44),
        Ink::Fixed(0x6b4430),
        Ink::Fixed(0xffcf40),
        Ink::Fixed(0xe9b8c8),
    ]);
    k.block([-10, -1, 0], [10, 0, 10], 0);
    k.paint(1, |[x, y, _]| x.abs() == 10 || y == -1);
    k.paint(3, |[x, y, z]| y == 0 && x.abs() < 10 && z < 10);
    k.block([-7, 0, 11], [-5, 0, 11], 2);
    k.block([5, 0, 11], [7, 0, 11], 2);
    k.build(1.5, [0., 0.5, -0.5])
});

/// Clothes piled in the suitcase: a red shirt, blue jeans and a yellow
/// duck, 18 wide; its origin is the middle of the pile's bottom.
static STUFF: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xe5534b),
        Ink::Fixed(0x4f7bff),
        Ink::Fixed(0xffd84a),
        Ink::Fixed(0xf4f1e8),
    ]);
    k.blob([-4., -2., 1.], [4.5, 2.5, 3.5], 0);
    k.paint(3, |[x, y, _]| x < 0 && y == -2);
    k.blob([4., -2., -1.], [4.5, 2.2, 3.5], 1);
    k.ball([0., -4., 2.], 2., 2);
    k.build(1.5, [0., 0., 0.])
});

/// A striped sock, 3 wide and 5 high, hanging from its top.
static SOCK: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x4f7bff), Ink::Fixed(0xf4f1e8)]);
    k.drawing(&["##.", "##.", "##.", "###", "###"], [0, 0, 0], 1, |_| {
        Some(0)
    });
    k.paint(1, |[_, y, _]| y == 1 || y == 3);
    k.build(1.5, [0.5, 0., 0.])
});

/// A ray gun, 16 long, its muzzle to the left; its origin is the middle of
/// its barrel, so a pitch turns it over.
static RAYGUN: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xe5534b),
        Ink::Fixed(0xc3c9d1),
        Ink::Fixed(0x3a3f4b),
    ]);
    k.ball([3., 0., 0.], 3.4, 0);
    k.rod([-7., 0., 0.], [0., 0., 0.], 1.2, 1);
    for x in [-6., -4., -2.] {
        k.disc([x, 0., 0.], Axis::X, 2.2, 0.4, 1);
    }
    k.block([4, -5, 0], [7, -4, 0], 0);
    k.block([4, 4, 0], [7, 5, 0], 0);
    k.block([5, 2, -1], [7, 7, 1], 2);
    k.build(1.4, [0., 0., 0.])
});

/// The ray gun's glowing tip, 3 across. Tint: its colour.
static TIP: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xff5fa2)]);
    k.ball([0., 0., 0.], 1.4, 0);
    k.build(1.4, [0., 0., 0.])
});

/// A ring of light around the x axis, 7 across: one pulse of the ray.
/// Tint: its colour.
static BEAM_RING: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xff5fa2)]);
    k.ring([0., 0., 0.], Axis::X, 3.5, 2.4, 0., 0);
    k.build(1.4, [0., 0., 0.])
});
