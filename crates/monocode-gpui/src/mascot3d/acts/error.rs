//! Error: the turn failed. The mascot takes the hit with a wobble and a
//! grin; nothing here is scary.
use super::{Act, bounce, ease, ease_in, ease_out, hop, idle, lerp, pop, random, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{BOLT, CLOUD, DROP, GLOW_BIT, PUFF, QUESTION, SPARK, STAR, WARNING};
use crate::mascot3d::{Eyes, Figure, Item, Pose, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "dizzy",
        length: 3.,
        play: dizzy,
    },
    Act {
        name: "falls apart",
        length: 6.,
        play: crumble,
    },
    Act {
        name: "overheated",
        length: 6.,
        play: overheat,
    },
    Act {
        name: "own rain cloud",
        length: 6.,
        play: rain,
    },
    Act {
        name: "bug and swatter",
        length: 6.,
        play: bug,
    },
    Act {
        name: "panic",
        length: 6.,
        play: panic,
    },
    Act {
        name: "banana peel",
        length: 6.,
        play: banana,
    },
    Act {
        name: "zapped",
        length: 3.,
        play: zapped,
    },
    Act {
        name: "glitch and reboot",
        length: 6.,
        play: reboot,
    },
    Act {
        name: "oops",
        length: 3.,
        play: oops,
    },
];

/// The height of the mascot's top in `pose`: a squash lowers it.
fn head(f: &Figure, pose: &Pose) -> f64 {
    f.top * (1. - pose.squash)
}

/// A bump that rises from 0 at `from` to 1, holds, and falls to 0 at `to`.
fn window(t: f64, from: f64, to: f64, edge: f64) -> f64 {
    ease(span(t, from, from + edge)) * (1. - ease(span(t, to - edge, to)))
}

/// A fast shiver, -1 to 1.
fn shiver(t: f64) -> f64 {
    (t * 47.).sin() * 0.7 + (t * 31.).sin() * 0.3
}

/// A stream of puffs, one every `every` seconds between `from` and `to`.
/// Each puff lives `life` seconds, rises `rise` pixels and grows as it goes.
struct Steam {
    from: f64,
    to: f64,
    every: f64,
    life: f64,
    rise: f64,
    size: f64,
    color: u32,
}

impl Steam {
    /// The puffs alive at `t`, rising from (x, y).
    fn at(&self, t: f64, (x, y): (f64, f64)) -> Vec<Item> {
        let count = ((self.to - self.from) / self.every).floor() as usize;
        (0..=count)
            .filter_map(|k| {
                let u = (t - self.from - k as f64 * self.every) / self.life;
                let side = if k % 2 == 0 { 1. } else { -1. };
                (0. ..1.).contains(&u).then(|| {
                    place(&PUFF)
                        .at(x + side * (2. + 5. * u), y - self.rise * ease_out(u), 1.)
                        .size(self.size * (0.6 + 0.8 * u) * pop(u * 5.) * (1. - span(u, 0.6, 1.)))
                        .tint(self.color)
                })
            })
            .collect()
    }
}

/// It wobbles in a daze while stars circle its head.
fn dizzy(t: f64, f: &Figure) -> Scene {
    let a = t * TAU / 1.5;
    let mut pose = idle(t);
    pose.roll = 0.13 * a.sin();
    pose.x = 2.5 * a.sin();
    pose.yaw = 0.25 * a.cos();
    pose.squash += 0.04 * (2. * a).cos();
    pose.eyes = Eyes::Crossed;
    pose.talk = (t / 0.75) as i32 % 2 == 1;
    let mut scene = Scene::new(pose);
    for i in 0..3 {
        let b = -t * TAU + i as f64 * TAU / 3.;
        scene = scene.with(
            place(&STAR)
                .at(b.cos() * 15., f.top - 3. + b.sin() * 4., b.sin() * 10.)
                .roll(t * TAU)
                .size(0.8)
                .held(),
        );
    }
    scene
}

/// It bursts into cubes, builds itself again, and a stray cube bonks it.
fn crumble(t: f64, f: &Figure) -> Scene {
    let shake = span(t, 0.3, 1.3);
    let apart = ease_out(span(t, 1.3, 1.6)) * (1. - ease(span(t, 3.3, 4.3)));
    let settle = (t - 4.3).max(0.);
    let landed = span(t, 4.9, 5.3);
    let mut pose = idle(t);
    if t < 1.3 {
        pose.x = shiver(t) * 1.5 * shake;
        pose.squash += 0.03 * shiver(t + 0.3) * shake;
        if shake > 0. {
            pose.eyes = Eyes::Wide;
        }
    }
    pose.scatter = apart * (1. + 0.06 * wave(t, 1.5));
    pose.yaw = 0.35 * (span(t, 1.3, 4.3) * TAU).sin();
    if t > 4.3 && t < 4.9 {
        pose.squash += 0.16 * (-6. * settle).exp() * (settle * 22.).cos();
        pose.eyes = Eyes::Blink;
    }
    // The stray cube bonks the head.
    pose.squash += 0.18 * (landed * PI).sin() * (1. - landed);
    if (4.9..5.8).contains(&t) {
        pose.eyes = if landed < 0.4 {
            Eyes::Closed
        } else {
            Eyes::look(0.3, -1.)
        };
    }
    let mut scene = Scene::new(pose);
    let burst = span(t, 1.3, 1.9);
    if burst > 0. && burst < 1. {
        for i in 0..6 {
            let a = i as f64 * TAU / 6. + 0.4;
            scene = scene.with(
                place(&PUFF)
                    .at(
                        a.cos() * (10. + 14. * ease_out(burst)),
                        -16. + a.sin() * 12. * ease_out(burst),
                        2.,
                    )
                    .size(1.1 * pop(burst * 3.) * (1. - span(burst, 0.5, 1.))),
            );
        }
    }
    let wonder = span(t, 1.9, 2.2) * (1. - span(t, 3., 3.3));
    scene = scene.with(
        place(&QUESTION)
            .at(0., -18. + wave(t, 1.5), 4.)
            .yaw(0.4 * wave(t, 1.5))
            .size(1.3 * pop(wonder)),
    );
    let fall = ease_in(span(t, 4.5, 4.9));
    let top = head(f, &pose);
    let sink = span(t, 5.4, 5.8);
    scene.with(
        place(&STRAY)
            .at(2., lerp(-56., top - 2., fall) + 4. * sink, 0.)
            .roll((1. - fall) * PI)
            .size(span(t, 4.5, 4.55) * (1. - sink))
            .held(),
    )
}

/// It heats up, whistles steam like a kettle, and cools down.
fn overheat(t: f64, f: &Figure) -> Scene {
    let heat = ease(span(t, 0.3, 3.)) * (1. - ease(span(t, 3.7, 5.4)));
    let boil = window(t, 3., 3.8, 0.1);
    let sag = window(t, 3.8, 5.6, 0.3);
    let mut pose = idle(t);
    pose.x = shiver(t) * 2. * heat * (1. - boil);
    pose.squash += 0.03 * shiver(t + 0.2) * heat * (1. - boil);
    pose.squash += -0.14 * boil + 0.07 * (t * 40.).sin() * boil + 0.1 * sag;
    pose.talk = boil > 0.3;
    pose.eyes = if boil > 0.3 {
        Eyes::Crossed
    } else if sag > 0.3 {
        Eyes::Closed
    } else if heat > 0.7 {
        Eyes::Wide
    } else if heat > 0.25 {
        Eyes::Focused
    } else {
        pose.eyes
    };
    let top = head(f, &pose);
    let puffs = [
        Steam {
            from: 1.4,
            to: 2.9,
            every: 0.45,
            life: 1.1,
            rise: 14.,
            size: 1.2,
            color: 0xe6e9ef,
        },
        Steam {
            from: 3.,
            to: 3.7,
            every: 0.1,
            life: 0.7,
            rise: 14.,
            size: 1.6,
            color: 0xffffff,
        },
        Steam {
            from: 3.8,
            to: 4.6,
            every: 0.4,
            life: 1.2,
            rise: 14.,
            size: 1.3,
            color: 0xd7dce6,
        },
    ];
    let mut scene = Scene::new(pose).with_all(puffs.iter().flat_map(|p| p.at(t, (0., top))));
    // Heat shimmers over its head while it warms up.
    let shimmer = window(t, 0.9, 3.1, 0.3);
    if shimmer > 0. {
        for c in 0..3 {
            for k in 0..4 {
                let u = (t * 1.5 + k as f64 * 0.25).rem_euclid(1.);
                let x = (c as f64 - 1.) * 9. + 1.6 * (u * TAU * 1.5 + c as f64).sin();
                scene = scene.with(
                    place(&GLOW_BIT)
                        .at(x, top - 3. - 12. * u, 2.)
                        .size(0.8 * shimmer * (1. - span(u, 0.7, 1.)))
                        .tint(0xff9f43),
                );
            }
        }
    }
    // The thermometer at its side; the red rises with the heat.
    let (x, y) = (27., -6.);
    let show = pop(span(t, 0., 0.3)) * (1. - ease(span(t, 5.5, 5.9)));
    let scale = 1.3 * show;
    scene = scene.with(place(&THERMOMETER).at(x, y, 0.).size(scale));
    let level = (2. + 13. * heat + boil * 1.5 * (t * 30.).sin()).round() as i32;
    for k in 1..=level.min(15) {
        scene = scene.with(
            place(&MERCURY)
                .at(x, y - k as f64 * MERCURY_STEP * scale, 1.5 * scale)
                .size(scale),
        );
    }
    if boil > 0.3 {
        scene = scene.with(
            place(&SPARK)
                .at(x, y - 28., 2.)
                .size(1.4 * (0.7 + 0.3 * (t * 30.).sin())),
        );
    }
    scene
}

/// A rain cloud hangs over it. It steps aside twice; the cloud follows.
fn rain(t: f64, f: &Figure) -> Scene {
    let step = |a: f64, b: f64| ease(span(t, a, b));
    let me = 13. * (step(1., 1.35) - 2. * step(2.1, 2.55) + step(3.4, 3.75));
    let sky = 13. * (step(1.5, 2.) - 2. * step(2.7, 3.3) + step(3.9, 4.3));
    let dodge = [(1., 1.35), (2.1, 2.55), (3.4, 3.75)]
        .iter()
        .map(|&(a, b)| hop(span(t, a - 0.05, b + 0.05)))
        .fold((0., 0.), |acc, h| (acc.0 + h.0, acc.1 + h.1));
    let droop = window(t, 4.3, 5.6, 0.4);
    let shake = window(t, 5.35, 5.95, 0.1);
    let mut pose = idle(t);
    pose.x = me;
    pose.y = -dodge.0 * 5.;
    pose.squash += dodge.1 + 0.14 * droop;
    pose.yaw = 0.45 * (t * 38.).sin() * shake;
    let looks = [
        (0.5, 1., Eyes::look(0., -1.)),
        (1., 1.5, Eyes::look(-1., -0.6)),
        (1.5, 2.1, Eyes::Focused),
        (2.1, 2.7, Eyes::look(1., -0.6)),
        (2.7, 3.4, Eyes::Focused),
        (3.4, 3.9, Eyes::look(-1., -0.6)),
        (3.9, 4.3, Eyes::Focused),
        (4.3, 5.9, Eyes::Closed),
    ];
    if let Some(&(_, _, eyes)) = looks.iter().find(|(a, b, _)| (*a..*b).contains(&t)) {
        pose.eyes = eyes;
    }
    let top = head(f, &pose) + pose.y;
    let size = pop(span(t, 0., 0.5)) * (1. - ease(span(t, 4.9, 5.4)));
    let cloud_y = f.top - 9. + wave(t, 2.);
    let mut scene = Scene::new(pose).with(
        place(&CLOUD)
            .at(sky, cloud_y, 0.)
            .size(0.85 * size)
            .tint(0x8f98ab),
    );
    if size > 0.6 && t < 5. {
        for i in 0..5 {
            let u = (t * 2. + i as f64 * 0.37).rem_euclid(1.);
            let x = sky + (i as f64 - 2.) * 4.5;
            let floor = if (x - me).abs() < 14. { top } else { -1. };
            scene = scene.with(
                place(&DROP)
                    .at(x, lerp(cloud_y, floor, u), 1.)
                    .size(1. - span(u, 0.85, 1.)),
            );
        }
    }
    // The puddle grows while it sulks and dries as it shakes off.
    let puddle = ease(span(t, 4.1, 5.)) * (1. - ease(span(t, 5.4, 5.95)));
    scene = scene.with(place(&PUDDLE).at(0., -0.3, 3.).size(puddle));
    let fling = span(t, 5.4, 5.9);
    if fling > 0. && fling < 1. {
        for i in 0..6 {
            let a = -PI + (i as f64 + 0.5) * PI / 6.;
            let r = 14. + 14. * ease_out(fling);
            scene = scene.with(
                place(&DROP)
                    .at(
                        a.cos() * r,
                        -16. + a.sin() * r * 0.7 + 14. * fling * fling,
                        2.,
                    )
                    .size(1. - span(fling, 0.6, 1.)),
            );
        }
    }
    scene
}

/// A bug climbs onto its head; a swatter misses the bug and flattens it.
fn bug(t: f64, f: &Figure) -> Scene {
    let smack = span(t, 3.6, 4.6);
    let mut pose = idle(t);
    // Ticklish while the bug climbs.
    let tickle = window(t, 1.6, 2.6, 0.1);
    pose.x = shiver(t) * 1.2 * tickle;
    pose.talk = tickle > 0.5 && (t * 8.) as i32 % 2 == 0;
    pose.squash += if t >= 3.6 {
        0.34 * (1. - ease_out(smack)) + 0.05 * (smack * 14.).sin() * (1. - smack)
    } else {
        0.
    };
    let top = head(f, &pose);
    // Where the bug is, how it turns, and whether it flies.
    let (bx, by, broll, flying) = if t < 1.6 {
        let u = ease(span(t, 0.3, 1.6));
        (
            lerp(33., 20., u),
            -0.2 - 0.4 * (t * 20.).sin().abs(),
            0.,
            false,
        )
    } else if t < 2.4 {
        let u = ease(span(t, 1.6, 2.4));
        (
            20.,
            lerp(-2., f.top + 2., u),
            PI / 2. * ease(span(t, 1.6, 1.8)),
            false,
        )
    } else if t < 3.45 {
        let u = ease(span(t, 2.4, 2.8));
        (
            lerp(20., 8., u),
            lerp(f.top + 2., top - 2.5, u),
            PI / 2. * (1. - u),
            false,
        )
    } else if t < 5.2 {
        // It buzzes off in a loop above, and out to the left.
        let u = span(t, 3.45, 5.2);
        let a = u * TAU;
        (
            8. - 30. * u + 8. * a.sin(),
            top - 6. - 14. * (u * PI).sin() + 4. * (1. - a.cos()),
            0.15 * a.cos(),
            true,
        )
    } else {
        let u = ease_in(span(t, 5.2, 5.8));
        (-22. - 16. * u, -44. + 6. * u, 0., true)
    };
    let bug_size = pop(span(t, 0.1, 0.4)) * (1. - span(t, 5.5, 5.8));
    pose.eyes = if (3.6..4.8).contains(&t) {
        Eyes::Crossed
    } else if tickle > 0.5 {
        Eyes::Wide
    } else if (2.6..3.6).contains(&t) {
        Eyes::look(0.5, -1.)
    } else if (0.4..1.6).contains(&t) {
        Eyes::look(1., 0.6)
    } else if (4.8..5.6).contains(&t) {
        Eyes::look(-1., -0.8)
    } else {
        pose.eyes
    };
    let mut scene =
        Scene::new(pose).with(place(&BUG).at(bx, by, 4.).roll(broll).size(1.15 * bug_size));
    if flying && bug_size > 0.05 {
        let flap = 0.5 + 0.45 * (t * 50.).sin();
        for side in [-1., 1.] {
            scene = scene.with(
                place(&WING)
                    .at(bx + side * 1.5, by - 4., 3.)
                    .roll(side * flap)
                    .size(bug_size),
            );
        }
    }
    // The swatter: up, then down hard on the head, then away.
    let raise = pop(span(t, 2.8, 3.2)) * (1. - ease(span(t, 4.3, 4.7)));
    let swing = ease_in(span(t, 3.45, 3.6)) * (1. - ease(span(t, 4.1, 4.5)));
    // The handle's end floats at its right. The swing lays the mesh on its top.
    scene = scene.with(
        place(&SWATTER)
            .at(24., f.top * 0.66 + 1., 6.)
            .roll(lerp(0.15, -1.2, swing))
            .size(raise),
    );
    let hit = span(t, 3.6, 3.95);
    if hit > 0. && hit < 1. {
        for i in 0..4 {
            let a = -PI / 2. + (i as f64 - 1.5) * 0.7;
            let r = 10. + 10. * ease_out(hit);
            scene = scene.with(
                place(&STAR)
                    .at(a.cos() * r * 1.4, top - 4. + a.sin() * r, 6.)
                    .size(0.5 * (1. - hit)),
            );
        }
    }
    scene
}

/// A warning sign flashes over its head, and it runs to and fro in a panic.
fn panic(t: f64, f: &Figure) -> Scene {
    // Two laps, each 1.8 s, from the middle out and back.
    let run = span(t, 0.6, 4.2);
    let phase = run * 2. * TAU;
    let running = run > 0. && run < 1.;
    let pant = window(t, 4.2, 5.6, 0.2);
    let mut pose = idle(t);
    let (jump, squash) = hop(span(t, 0.1, 0.6));
    pose.x = 18. * phase.sin();
    pose.yaw = 0.95 * phase.cos() * window(t, 0.5, 4.3, 0.15);
    pose.y = -jump * 5. - if running { bounce(t, 0.25) * 2. } else { 0. };
    pose.squash += squash + 0.06 * (t * TAU * 1.5).sin() * pant;
    pose.talk = (running && (t * 8.) as i32 % 2 == 0) || (pant > 0.5 && (t * 3.) as i32 % 2 == 0);
    pose.eyes = if pant > 0.5 {
        Eyes::Closed
    } else if t > 0.1 && t < 4.3 {
        Eyes::Wide
    } else {
        pose.eyes
    };
    let flash = (t * 6.) as i32 % 2 == 0;
    let size = pop(span(t, 0.1, 0.4)) * (1. - ease(span(t, 4.6, 5.1)));
    let mut scene = Scene::new(pose).with(
        place(&WARNING)
            .at(pose.x, f.top - 12. + pose.y, 2.)
            .roll(0.12 * (phase * 2.).sin())
            .size(1.25 * size * if flash && running { 1.08 } else { 1. })
            .tint(if flash && running { 0xffe14d } else { 0xffb13d }),
    );
    // Sweat flies off behind it.
    if running {
        let back = -phase.cos().signum();
        for k in 0..2 {
            let u = (t * 2. + k as f64 * 0.5).rem_euclid(1.);
            scene = scene.with(
                place(&DROP)
                    .at(
                        pose.x + back * (14. + 8. * u),
                        f.top + 6. - 6. * (u * PI).sin() + 6. * u,
                        2.,
                    )
                    .size(0.9 * (1. - span(u, 0.7, 1.))),
            );
        }
    }
    scene
}

/// It slips on a banana peel, lands on its side, and gets up again.
fn banana(t: f64, _f: &Figure) -> Scene {
    let peel_x = 20.;
    let walk_in = span(t, 0.3, 1.4);
    let fall = ease_in(span(t, 1.4, 1.85));
    let rise = ease(span(t, 3.3, 3.9));
    let lean = fall * (1. - rise);
    let walk_out = span(t, 4.6, 5.5);
    let mut pose = idle(t);
    let base_x = lerp(-14., 10., walk_in) + 4. * ease_out(span(t, 1.4, 1.7)) - 28. * walk_out;
    // It tips over its back foot, so it rests on its side above the ground.
    let roll = -1.45 * lean;
    let (s, c) = roll.sin_cos();
    pose.roll = roll;
    pose.x = base_x + (-16. + 16. * c);
    pose.y = 16. * s - 9. * (span(t, 1.4, 1.85) * PI).sin();
    let facing = ease(span(t, 0., 0.3)) * (1. - ease(span(t, 1.4, 1.7)))
        - ease(span(t, 4.4, 4.6)) * (1. - ease(span(t, 5.5, 5.9)));
    pose.yaw = 0.8 * facing;
    let walking = (walk_in > 0. && walk_in < 1.) || (walk_out > 0. && walk_out < 1.);
    pose.talk = walking && (t * 5.) as i32 % 2 == 0;
    if walking {
        pose.y -= bounce(t, 0.2) * 1.5;
    }
    let thud = span(t, 1.85, 2.2);
    pose.squash += 0.15 * (thud * PI).sin() * (1. - thud);
    let dust = window(t, 4., 4.5, 0.05);
    pose.squash += 0.05 * (t * 40.).sin() * dust;
    pose.eyes = if (1.4..1.85).contains(&t) {
        Eyes::Wide
    } else if (1.85..3.3).contains(&t) {
        Eyes::Crossed
    } else if (3.9..4.6).contains(&t) {
        Eyes::Happy
    } else if (4.9..5.5).contains(&t) {
        Eyes::look(1., 0.)
    } else if walk_in > 0. && walk_in < 1. && pose.eyes == Eyes::OPEN {
        Eyes::look(0.6, 0.)
    } else {
        pose.eyes
    };
    let mut scene = Scene::new(pose);
    // The first peel shoots away; the next one drops in its place.
    let shot = span(t, 1.4, 2.);
    let drop = ease_in(span(t, 4.9, 5.3));
    let (px, py, yaw, size) = if t < 3. {
        (
            peel_x + 12. * ease_out(shot),
            -3. * (shot * PI).sin(),
            shot * TAU * 2.,
            1. - span(shot, 0.6, 1.),
        )
    } else {
        (
            peel_x,
            lerp(-50., 0., drop),
            (1. - drop) * TAU,
            span(t, 4.9, 4.95),
        )
    };
    scene = scene.with(place(&PEEL).at(px, py, 4.).yaw(yaw).size(size));
    // Twinkles over its head while it lies there.
    let daze = window(t, 1.9, 3.3, 0.15);
    for i in 0..3 {
        let a = t * 4. + i as f64 * TAU / 3.;
        scene = scene.with(
            place(&SPARK)
                .at(pose.x - 32. + a.cos() * 6., -24. + a.sin() * 3., 4.)
                .size(0.8 * daze),
        );
    }
    let puff = span(t, 1.85, 2.4);
    if puff > 0. && puff < 1. {
        for side in [-1., 1.] {
            scene = scene.with(
                place(&PUFF)
                    .at(
                        pose.x - 16. + side * (10. + 12. * ease_out(puff)),
                        -2. - 2. * puff,
                        4.,
                    )
                    .size(1.1 * pop(puff * 3.) * (1. - span(puff, 0.6, 1.)))
                    .tint(0xd9c7a8),
            );
        }
    }
    scene
}

/// Lightning strikes it; it buzzes, smokes, coughs, and shakes it off.
fn zapped(t: f64, f: &Figure) -> Scene {
    let strike = (0.55..0.8).contains(&t);
    let buzz = window(t, 0.55, 1.15, 0.02);
    let fried = window(t, 1.1, 2.55, 0.1);
    let cough = window(t, 1.8, 2.1, 0.05);
    let shake = window(t, 2.5, 2.9, 0.05);
    let flicker = (t * 12.) as i32 % 2 == 0;
    let mut pose = idle(t);
    pose.scatter = if buzz > 0.5 && flicker { 0.12 } else { 0. };
    pose.x = shiver(t) * 1.3 * buzz;
    pose.squash += -0.1 * buzz + 0.06 * fried - 0.08 * cough;
    pose.yaw = 0.4 * (t * 30.).sin() * shake;
    pose.talk = cough > 0.5;
    pose.eyes = if buzz > 0.5 {
        if flicker { Eyes::Wide } else { Eyes::Crossed }
    } else if fried > 0.5 {
        Eyes::Crossed
    } else if shake > 0.3 {
        Eyes::Closed
    } else {
        pose.eyes
    };
    let cloud = pop(span(t, 0., 0.35)) * (1. - ease(span(t, 1.2, 1.6)));
    let cloud_y = f.top - 13.;
    let top = head(f, &pose);
    let smoke = Steam {
        from: 1.1,
        to: 2.3,
        every: 0.3,
        life: 0.9,
        rise: 14.,
        size: 1.6,
        color: 0xa3a9b4,
    };
    let mut scene = Scene::new(pose)
        .with(
            place(&CLOUD)
                .at(shiver(t * 0.3) * (1. - span(t, 0.5, 0.55)), cloud_y, -2.)
                .size(0.9 * cloud)
                .tint(0x737b8c),
        )
        .with_all(smoke.at(t, (0., top)));
    if strike {
        scene = scene
            .with(place(&BOLT).at(1., (cloud_y + top) / 2., 3.).size(1.05))
            .with(place(&SPARK).at(0., top, 6.).size(2.));
    }
    if buzz > 0.3 {
        for i in 0..5 {
            let g = (t * 12.) as usize + i * 7;
            scene = scene.with(
                place(&GLOW_BIT)
                    .at((random(g, 1.) - 0.5) * 40., -random(g, 2.) * 34., 8.)
                    .size(1.2)
                    .tint(0xfff06a),
            );
        }
    }
    let puff = span(t, 1.85, 2.4);
    if puff > 0. && puff < 1. {
        scene = scene.with(
            place(&PUFF)
                .at(
                    4. + 8. * ease_out(puff),
                    f.eyes + 9. - 3. * puff,
                    f.front + 3. + 6. * puff,
                )
                .size(1.6 * pop(puff * 3.) * (1. - span(puff, 0.6, 1.)))
                .tint(0xa3a9b4),
        );
    }
    scene
}

/// It glitches, powers off like an old screen, and boots up again.
fn reboot(t: f64, f: &Figure) -> Scene {
    let glitch = span(t, 0.5, 0.8) * (1. - span(t, 2.1, 2.2));
    let off = ease(span(t, 2.2, 2.45));
    let shrink = ease_in(span(t, 2.45, 2.65));
    let boot = span(t, 4.1, 4.6);
    let g = (t * 12.) as usize;
    let mut pose = idle(t);
    if glitch > 0. {
        if random(g, 1.) > 0.55 {
            pose.x = (random(g, 2.) - 0.5) * 12. * glitch;
        }
        if random(g, 3.) > 0.7 {
            pose.yaw = (random(g, 4.) - 0.5) * 0.9 * glitch;
        }
        pose.ripple = 3. * glitch;
        pose.ripple_phase = t * 25.;
        pose.eyes = [
            Eyes::Crossed,
            Eyes::Wide,
            Eyes::Blink,
            Eyes::look(1., 0.),
            Eyes::look(-1., 1.),
        ][(random(g, 5.) * 5.) as usize % 5];
        pose.talk = random(g, 6.) > 0.5;
    }
    // Off: flat to a line, then in to a dot.
    if (2.2..4.1).contains(&t) {
        pose.squash = 0.92 * off;
        pose.y = -16. * 0.92 * off;
        pose.size = 1. - shrink;
        pose.eyes = Eyes::Closed;
    }
    if t >= 4.1 {
        pose.size = pop(boot);
        pose.eyes = if t < 4.7 {
            Eyes::Closed
        } else if t < 4.85 {
            Eyes::Blink
        } else if t < 5.2 {
            Eyes::look(-1., 0.)
        } else if t < 5.5 {
            Eyes::look(1., 0.)
        } else if t < 5.85 {
            Eyes::Happy
        } else {
            Eyes::OPEN
        };
    }
    let mut scene = Scene::new(pose);
    scene.shadow = pose.size > 0.3;
    if glitch > 0. {
        for i in 0..5 {
            let k = g * 5 + i;
            if random(k, 7.) < 0.35 {
                continue;
            }
            scene = scene.with(
                place(&GLITCH_BAR)
                    .at((random(k, 8.) - 0.5) * 36., -random(k, 9.) * 30. - 2., 8.)
                    .size(0.6 + random(k, 10.))
                    .tint([0xff4fd8, 0x4ff0ff, 0x7dff6a][i % 3]),
            );
        }
    }
    let dot = span(t, 2.6, 2.95);
    if dot > 0. && dot < 1. {
        scene = scene.with(
            place(&GLOW_BIT)
                .at(0., -16., 6.)
                .size(1.6 * (1. - dot))
                .tint(0xffffff),
        );
    }
    // The power button: it waits, gets pressed, and turns green.
    let shown = pop(span(t, 2.9, 3.3)) * (1. - ease(span(t, 4.2, 4.5)));
    let pressed = span(t, 3.85, 4.05);
    let pulse = 1. - 0.25 * (pressed * PI).sin();
    let glow = if t < 3.95 { 0x8aa0b8 } else { 0x7ee787 };
    let blink = if t < 3.85 {
        0.92 + 0.08 * (t * TAU * 1.5).sin()
    } else {
        1.
    };
    scene.with(
        place(&POWER)
            .at(0., f.top + 14., 4.)
            .size(1.4 * shown * pulse * blink)
            .tint(glow),
    )
}

/// A big red X stamps down; it cringes, sweats, glances around, and grins.
fn oops(t: f64, f: &Figure) -> Scene {
    let stamp = span(t, 0.05, 0.3);
    let flinch = span(t, 0.3, 0.7);
    let nervous = window(t, 0.45, 2.6, 0.1);
    let mut pose = idle(t);
    pose.squash += 0.2 * (flinch * PI).sin() * (1. - flinch * 0.5);
    pose.x = shiver(t) * 0.7 * nervous;
    pose.talk = nervous > 0.5 && t < 1.7 && (t * 10.) as i32 % 2 == 0;
    pose.roll = -0.06 * window(t, 1.7, 2.6, 0.2);
    pose.eyes = if (0.3..0.7).contains(&t) {
        Eyes::Closed
    } else if (0.7..1.15).contains(&t) {
        Eyes::look(-1., 0.)
    } else if (1.15..1.7).contains(&t) {
        Eyes::look(1., 0.)
    } else if (1.7..2.6).contains(&t) {
        Eyes::Happy
    } else {
        pose.eyes
    };
    let gone = 1. - ease(span(t, 2.5, 2.85));
    let size = if stamp <= 0. {
        0.
    } else {
        lerp(1.5, 1., ease_in(stamp)) * gone
    };
    let mut scene = Scene::new(pose).with(
        place(&STAMP_X)
            .at(25., f.top - 2., lerp(18., 2., ease_in(stamp)))
            .roll(0.15 + 0.08 * (t * 5.).sin() * nervous)
            .size(size),
    );
    // Two drops spring off; a big one hangs by its head while it grins.
    let fling = span(t, 0.4, 1.1);
    if fling > 0. && fling < 1. {
        for side in [-1., 1.] {
            scene = scene.with(
                place(&DROP)
                    .at(
                        side * (12. + 10. * fling),
                        f.top + 2. - 10. * (fling * PI).sin() + 8. * fling,
                        3.,
                    )
                    .size(1. - span(fling, 0.7, 1.))
                    .held(),
            );
        }
    }
    let grin = window(t, 1.7, 2.6, 0.15);
    scene.with(
        place(&DROP)
            .at(-13., f.top + 5. + 3. * span(t, 1.8, 2.5), f.front)
            .size(1.6 * grin)
            .held(),
    )
}

/// A cube the colour of the mascot, the same size as its own cubes.
static STRAY: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Body(0.)]);
    k.dot([0, 0, 0], 0);
    k.build(4., [0., 0.5, 0.])
});

/// The step between two cells of [`MERCURY`].
const MERCURY_STEP: f64 = 1.44;

/// A thermometer's glass, 23 high, with a red bulb; its origin is the
/// bulb's middle.
static THERMOMETER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xe8eef5),
        Ink::Fixed(0xe5534b),
        Ink::Fixed(0x8a94a6),
    ]);
    k.block([-1, -16, -1], [1, -1, 0], 0);
    k.ball([0., 0., 0.], 2.4, 1);
    for y in (-14..=-3).step_by(3) {
        k.dot([2, y, 0], 2);
    }
    k.build(1.2, [0., 0., 0.])
});

/// One step of a thermometer's red column.
static MERCURY: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xff4d4d)]);
    k.dot([0, 0, 0], 0);
    k.build(MERCURY_STEP, [0., 0., 0.])
});

/// A flat blue puddle on the ground, 22 across; its origin is its middle.
static PUDDLE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x5aa9e6), Ink::Fixed(0x9fd4ff)]);
    k.blob([0., 0., 0.], [8.5, 0.4, 4.], 0);
    k.paint(1, |[x, _, z]| (x == -3 || x == 4) && z == -1);
    k.build(1.3, [0., 0., 0.])
});

/// A ladybird, 14 long, facing left; its origin is the middle of its feet.
static BUG: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xe5484d),
        Ink::Fixed(0x2b2d33),
        Ink::Fixed(0xf5f6fa),
    ]);
    k.blob([0.5, -2.5, 0.], [3.5, 2.5, 2.5], 0);
    k.paint(1, |[x, y, z]| {
        (x == -1 && y == -3)
            || (x == 2 && y == -2)
            || (x == 1 && y == -4 && z == 0)
            || (x == 0 && z == 0 && y < -1)
    });
    k.ball([-3.5, -2., 0.], 1.6, 1);
    k.dot([-4, -2, 1], 2);
    for x in [-2, 0, 2] {
        k.dot([x, 0, 2], 1);
        k.dot([x, 0, -2], 1);
    }
    k.dot([-5, -4, 0], 1);
    k.build(1.4, [0., 0., 0.])
});

/// A bug's wing, pale blue, 3 wide and 7 long; its origin is its root.
static WING: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xdff3ff)]);
    k.blob([0., -2.5, 0.], [1.2, 2.5, 0.3], 0);
    k.build(1.3, [0., 0., 0.])
});

/// A fly swatter, 26 long: a wooden handle and a red mesh head pointing
/// up; its origin is the end of the handle, so a roll swings it.
static SWATTER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xe5534b), Ink::Fixed(0x9a6a44)]);
    k.rod([0., 0., 0.], [0., -10., 0.], 0.8, 1);
    k.drawing(
        &[
            ".#######.",
            "#########",
            "##.#.#.##",
            "#########",
            "##.#.#.##",
            "#########",
            "##.#.#.##",
            "#########",
            ".#######.",
        ],
        [-4, -19, 0],
        1,
        |_| Some(0),
    );
    k.build(1.3, [0., 0., 0.])
});

/// A banana peel lying open, 18 across; its origin is the middle of its
/// bottom.
static PEEL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xffd84a),
        Ink::Fixed(0x7a5230),
        Ink::Fixed(0xfff1b0),
    ]);
    k.ball([0., -1.5, 0.], 1.8, 0);
    k.rod([0., -1., 0.], [-5., 0., 2.], 1., 0);
    k.rod([0., -1., 0.], [5., 0., 2.], 1., 0);
    k.rod([0., -1., 0.], [1., 0., -4.], 1., 0);
    k.rod([0., -1., 0.], [-2., 0., 4.], 1., 2);
    k.rod([0., -2., 0.], [0.5, -4.5, 0.], 0.7, 1);
    k.build(1.4, [0., 0., 0.])
});

/// A short bar of light, 8 wide and 1 high, for a glitch. Tint: its colour.
static GLITCH_BAR: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xff4fd8)]);
    k.block([0, 0, 0], [7, 0, 0], 0);
    k.build(1.5, [3.5, 0., 0.])
});

/// A power symbol, 14 across, that gives light: a ring open at the top
/// and a bar. Its origin is its middle. Tint: its colour.
static POWER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0x7ee787)]);
    k.ring([0., 0., 0.], Axis::Z, 5., 3.5, 0.6, 0);
    k.clear([-1, -6, -1], [1, -2, 1]);
    k.block([0, -6, 0], [0, -1, 0], 0);
    k.build(1.3, [0., 0., 0.])
});

/// A big red X, 18 a side, in cells large enough to stamp it close to the
/// viewer; its origin is its middle.
static STAMP_X: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xff5a5a)]);
    k.drawing(
        &["##..##", "###.##", ".####.", ".####.", "##.###", "##..##"],
        [0, 0, 0],
        1,
        |_| Some(0),
    );
    k.build(3., [2.5, 2.5, 0.])
});
