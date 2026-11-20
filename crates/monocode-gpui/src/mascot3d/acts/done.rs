//! Done: the turn finished well, and the mascot celebrates.
use super::{Act, bounce, ease, ease_in, ease_out, hop, idle, lerp, pop, random, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{GLOW_BIT, HEART, NOTE, PUFF, SPARK, STAR, TROPHY};
use crate::mascot3d::{Eyes, Figure, Pose, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "confetti spin",
        length: 3.,
        play: spin,
    },
    Act {
        name: "trophy",
        length: 6.,
        play: trophy,
    },
    Act {
        name: "check mark",
        length: 3.,
        play: check,
    },
    Act {
        name: "fireworks",
        length: 6.,
        play: fireworks,
    },
    Act {
        name: "disco",
        length: 3.,
        play: disco,
    },
    Act {
        name: "finish flag",
        length: 6.,
        play: flag,
    },
    Act {
        name: "medal",
        length: 6.,
        play: medal,
    },
    Act {
        name: "backflip",
        length: 3.,
        play: backflip,
    },
    Act {
        name: "party",
        length: 6.,
        play: party,
    },
    Act {
        name: "heartbeat",
        length: 6.,
        play: heartbeat,
    },
];

/// Bright colours for confetti, lights and notes.
const PARTY: [u32; 6] = [0xff5f7a, 0xffd84a, 0x5ad1ff, 0x7ee787, 0xc792ff, 0xff9f43];

/// The sign of a pitch that nods the face down.
const NOD: f64 = -1.;

/// The height of the mascot's top in `pose`: a squash lowers it.
fn head(f: &Figure, pose: &Pose) -> f64 {
    f.top * (1. - pose.squash)
}

/// A bump that rises from 0 at `from` to 1, holds, and falls to 0 at `to`.
fn window(t: f64, from: f64, to: f64, edge: f64) -> f64 {
    ease(span(t, from, from + edge)) * (1. - ease(span(t, to - edge, to)))
}

/// It jumps, spins once in the air, and bursts into confetti.
fn spin(t: f64, f: &Figure) -> Scene {
    let (height, squash) = hop(span(t, 0.1, 1.5));
    let turn = span(t, 0.4, 1.2);
    let mut pose = idle(t);
    pose.y = -height * 14.;
    pose.squash += squash;
    pose.yaw = TAU * ease(turn);
    pose.eyes = Eyes::Happy;
    pose.talk = turn > 0. && turn < 1.;
    let mut scene = Scene::new(pose);
    let burst = t - 0.8;
    if burst <= 0. {
        return scene;
    }
    let (x0, y0) = (0., f.top - 10.);
    let flash = span(t, 0.8, 1.15);
    scene = scene.with(
        place(&SPARK)
            .at(x0, y0 - 4., 4.)
            .size(2. * pop(flash * 2.) * (1. - flash)),
    );
    let fade = 1. - span(t, 2.5, 2.95);
    for i in 0..24 {
        let a = -PI / 2. + (random(i, 1.) - 0.5) * 3.;
        let speed = 55. + 55. * random(i, 2.);
        let (vx, vy) = (a.cos() * speed, (a.sin() * speed).max(-30.));
        // Fast out, then a slow flutter down.
        let out = (1. - (-3. * burst).exp()) / 3.;
        let x = x0 + vx * out + 2. * (burst * 7. + i as f64).sin();
        let y = (y0 + vy * out + (16. + 16. * random(i, 5.)) * burst).min(-1.);
        scene = scene.with(
            place(&CONFETTI)
                .at(x, y, (random(i, 3.) - 0.5) * 18.)
                .pitch(burst * (4. + 5. * random(i, 4.)))
                .roll(burst * 3. + i as f64)
                .size(pop(burst * 6.) * fade)
                .tint(PARTY[i % PARTY.len()]),
        );
    }
    scene
}

/// It lifts a gold cup over its head and pumps it, among sparkles.
fn trophy(t: f64, f: &Figure) -> Scene {
    let rise = ease_out(span(t, 0.2, 0.9));
    let size = 0.9 * pop(span(t, 0.2, 0.6)) * (1. - ease(span(t, 5.4, 5.9)));
    // Four pumps, one a second, to alternate sides.
    let pumping = (1. ..5.).contains(&t);
    let u = (t - 1.).rem_euclid(1.);
    let side = if (t - 1.).floor() as i32 % 2 == 0 {
        1.
    } else {
        -1.
    };
    let lift = if pumping { (u * PI).sin() } else { 0. };
    let (height, squash) = if pumping { hop(u) } else { (0., 0.) };
    let mut pose = idle(t);
    pose.y = -height * 3.;
    pose.squash += squash;
    pose.roll = 0.08 * side * lift;
    pose.eyes = if pumping {
        Eyes::Stars
    } else if (5. ..5.6).contains(&t) {
        Eyes::Happy
    } else {
        Eyes::look(0., -(rise * (1. - span(t, 5.6, 5.9))) as f32)
    };
    let base = lerp(f.top + 14., f.top - 0.5, rise) - lift * 2.;
    let mut scene = Scene::new(pose).with(
        place(&TROPHY)
            .at(0., base, -4.)
            .roll(0.15 * side * lift)
            .size(size)
            .held(),
    );
    let shine = span(t, 1., 1.3) * (1. - span(t, 5., 5.3));
    for (i, (x, y)) in [(-12., -4.), (12., -7.), (-11., 5.), (12., 5.)]
        .into_iter()
        .enumerate()
    {
        let twinkle = (t * TAU + i as f64 * 1.6).sin().max(0.);
        scene = scene.with(
            place(&SPARK)
                .at(x, base - 8. + y, 2.)
                .size(1.1 * twinkle * shine)
                .held(),
        );
    }
    scene
}

/// A big check mark draws itself beside it; stars burst, and it nods.
fn check(t: f64, f: &Figure) -> Scene {
    let turn = ease(span(t, 0., 0.5)) * (1. - ease(span(t, 1., 1.4)));
    let (height, squash) = hop(span(t, 0.7, 1.3));
    let nod = (span(t, 1.45, 2.35) * 2. * TAU).sin();
    let mut pose = idle(t);
    pose.yaw = 0.45 * turn;
    pose.y = -height * 6.;
    pose.squash += squash;
    pose.pitch = NOD * 0.16 * nod.max(0.);
    pose.eyes = if t < 0.75 {
        let look = ease(span(t, 0., 0.4)) as f32;
        Eyes::look(look, -0.3 * look)
    } else if t < 2.45 {
        Eyes::Happy
    } else {
        Eyes::OPEN
    };
    let mut scene = Scene::new(pose);
    // The stroke: down to the corner, then a long way up.
    let center = [27., f.top + 10., 2.];
    let path: [(f64, f64); 3] = [(-10., -1.), (-4., 5.), (11., -11.)];
    let first = (path[1].0 - path[0].0).hypot(path[1].1 - path[0].1);
    let length = first + (path[2].0 - path[1].0).hypot(path[2].1 - path[1].1);
    let pen = ease(span(t, 0.15, 0.7)) * (length + 4.);
    let bump = 1. + 0.2 * (span(t, 0.7, 1.) * PI).sin();
    let fade = 1. - ease(span(t, 2.45, 2.85));
    let point = |s: f64| {
        let (a, b, u) = if s < first {
            (path[0], path[1], s / first)
        } else {
            (path[1], path[2], (s - first) / (length - first))
        };
        (lerp(a.0, b.0, u), lerp(a.1, b.1, u))
    };
    let dots = 14;
    for k in 0..dots {
        let s = k as f64 * length / (dots - 1) as f64;
        let (x, y) = point(s);
        let size = pop((pen - s) / 4.) * bump * fade;
        scene = scene.with(
            place(&CHECK_DOT)
                .at(center[0] + x * bump, center[1] + y * bump, center[2])
                .size(size),
        );
    }
    if (0.15..0.75).contains(&t) {
        let (x, y) = point(pen.min(length));
        scene = scene.with(
            place(&SPARK)
                .at(center[0] + x, center[1] + y, center[2] + 3.)
                .size(0.9),
        );
    }
    let burst = span(t, 0.7, 1.4);
    if burst > 0. && burst < 1. {
        for i in 0..6 {
            let a = i as f64 * TAU / 6. + 0.3;
            let r = 8. + 8. * ease_out(burst);
            scene = scene.with(
                place(&STAR)
                    .at(center[0] + a.cos() * r * 0.75, center[1] + a.sin() * r, 4.)
                    .roll(burst * 2.)
                    .size(0.6 * pop(burst * 3.) * (1. - span(burst, 0.6, 1.))),
            );
        }
    }
    scene
}

/// Fireworks burst behind it; it watches each one and cheers.
fn fireworks(t: f64, f: &Figure) -> Scene {
    // Launch time, x, burst height, colour.
    let shows: [(f64, f64, f64, u32); 3] = [
        (0.2, -25., -42., 0xff6ad5),
        (1.9, 24., -43., 0x5ee8ff),
        (3.6, -2., f.top - 10., 0xffd84a),
    ];
    let mut pose = idle(t);
    let mut scene_items = Vec::new();
    let mut look = (0_f64, 0_f64);
    let mut yaw = 0.;
    let mut cheer = (0., 0.);
    let mut wide = false;
    for (i, &(launch, x, y, color)) in shows.iter().enumerate() {
        let watch = window(t, launch - 0.1, launch + 1.6, 0.3);
        let side = x.signum() * span(x.abs(), 2., 10.);
        yaw += 0.3 * side * watch;
        look.0 += side * watch;
        look.1 -= watch;
        let up = span(t, launch, launch + 0.5);
        let blast = span(t, launch + 0.5, launch + 1.8);
        if up > 0. && up < 1. {
            // The rocket climbs with a short trail.
            for k in 0..3 {
                let v = (up - k as f64 * 0.08).max(0.);
                scene_items.push(
                    place(&GLOW_BIT)
                        .at(x, lerp(-2., y, ease_out(v)), -6.)
                        .size(1.2 - k as f64 * 0.3)
                        .tint(if k == 0 { 0xfff2a8 } else { color }),
                );
            }
        }
        if blast > 0. && blast < 1. {
            if blast < 0.25 {
                wide = true;
            }
            let flash = 1. - span(blast, 0., 0.25);
            scene_items.push(place(&SPARK).at(x, y, -5.).size(2.2 * flash));
            let r = 13. * ease_out(blast);
            let drop = 7. * blast * blast;
            let fade = (1. - blast).sqrt();
            // Ten rays, each a bright head and a dim tail.
            for k in 0..10 {
                let a = k as f64 * TAU / 10. + i as f64;
                let twinkle = 0.75 + 0.25 * (blast * 40. + k as f64).sin();
                for (reach, size) in [(1., 1.6 * twinkle), (0.7, 1.)] {
                    scene_items.push(
                        place(&GLOW_BIT)
                            .at(x + a.cos() * r * reach, y + a.sin() * r * reach + drop, -6.)
                            .size(size * fade)
                            .tint(color),
                    );
                }
            }
            // A ring of white inside.
            for k in 0..6 {
                let a = k as f64 * TAU / 6. + i as f64 + 0.3;
                scene_items.push(
                    place(&GLOW_BIT)
                        .at(x + a.cos() * r * 0.4, y + a.sin() * r * 0.4 + drop, -6.)
                        .size(1.1 * fade),
                );
            }
        }
        let (h, s) = hop(span(t, launch + 0.75, launch + 1.35));
        cheer.0 += h;
        cheer.1 += s;
    }
    pose.yaw = yaw;
    pose.y = -cheer.0 * 5.;
    pose.squash += cheer.1;
    pose.eyes = if wide {
        Eyes::Wide
    } else if cheer.0 > 0.01 || cheer.1 > 0.01 {
        Eyes::Happy
    } else if pose.eyes == Eyes::OPEN {
        Eyes::look(look.0 as f32, look.1 as f32)
    } else {
        pose.eyes
    };
    Scene::new(pose).with_all(scene_items)
}

/// It grooves side to side under a turning disco ball.
fn disco(t: f64, f: &Figure) -> Scene {
    let beat = 0.75;
    let sway = t * TAU / (2. * beat);
    let mut pose = idle(t);
    pose.x = 6. * sway.sin();
    pose.y = -bounce(t, beat) * 4.;
    pose.roll = 0.12 * sway.cos();
    pose.yaw = 0.3 * (2. * sway).sin();
    pose.squash += 0.06 * (1. - bounce(t, beat) * 2.);
    pose.talk = (t / beat) as i32 % 2 == 0;
    pose.eyes = Eyes::Happy;
    let mut scene = Scene::new(pose).with(place(&DISCO).at(0., f.top - 14., -6.).yaw(t * TAU / 3.));
    // Spots of light sweep the floor.
    for i in 0..8 {
        let a = i as f64 * TAU / 8. + t * TAU / 3.;
        scene = scene.with(
            place(&GLOW_BIT)
                .at(a.cos() * 36., -0.5, a.sin() * 12.)
                .size(1.4)
                .tint(PARTY[i % PARTY.len()]),
        );
    }
    // A note pops out on each beat, on alternate sides.
    for k in 0..4 {
        let age = (t - k as f64 * beat).rem_euclid(3.);
        if age > 1.4 {
            continue;
        }
        let side = if k % 2 == 0 { 1. } else { -1. };
        let u = age / 1.4;
        scene = scene.with(
            place(&NOTE)
                .at(
                    side * (17. + 2. * (u * TAU).sin()),
                    f.top + 2. - 14. * u,
                    3.,
                )
                .roll(-0.2 * side)
                .size(1.1 * pop(u * 4.) * (1. - span(u, 0.7, 1.)))
                .tint(PARTY[k % PARTY.len()]),
        );
    }
    scene
}

/// It jumps with a finish flag and plants it in the ground beside it.
fn flag(t: f64, _f: &Figure) -> Scene {
    let (height, squash) = hop(span(t, 0.4, 1.4));
    let away = ease(span(t, 1.5, 2.1)) * (1. - ease(span(t, 5.2, 5.9)));
    let stepping = (1.5..2.1).contains(&t) || (5.2..5.9).contains(&t);
    let turn = window(t, 1.5, 3.7, 0.5);
    let proud = window(t, 3.5, 5.3, 0.4);
    let mut pose = idle(t);
    pose.x = -6. * away;
    pose.y = -height * 10. - if stepping { bounce(t, 0.3) * 1.5 } else { 0. };
    pose.squash += squash - 0.06 * proud;
    pose.yaw = 0.5 * turn;
    pose.pitch = -NOD * 0.08 * proud;
    pose.talk = stepping && (t * 6.) as i32 % 2 == 0;
    pose.eyes = if proud > 0.5 {
        Eyes::Happy
    } else if turn > 0.1 {
        Eyes::look(turn as f32, -0.4 * turn as f32)
    } else if pose.eyes == Eyes::OPEN {
        Eyes::look(
            0.6 * span(t, 0., 0.4) as f32 * (1. - span(t, 1.2, 1.5)) as f32,
            0.,
        )
    } else {
        pose.eyes
    };
    // Carried at its side, then driven into the ground on landing.
    let x = 18.;
    let planted = t >= 1.2;
    let foot = if planted {
        2.
    } else {
        -8. + 10. * ease_in(span(t, 1.05, 1.2)) + pose.y
    };
    let w = (t - 1.2).max(0.);
    let wobble = if planted {
        0.22 * (-4. * w).exp() * (w * 18.).sin()
    } else {
        0.
    };
    let size = pop(span(t, 0., 0.4)) * (1. - ease(span(t, 5.2, 5.6)));
    let frame = if planted { (t * 8.) as usize % 4 } else { 1 };
    let mut scene = Scene::new(pose).with(
        place(&FINISH[frame])
            .at(x, foot, 2.)
            .roll(wobble)
            .size(size),
    );
    let dust = span(t, 1.2, 1.75);
    if dust > 0. && dust < 1. {
        for side in [-1., 1.] {
            scene = scene.with(
                place(&PUFF)
                    .at(x + side * (3. + 9. * ease_out(dust)), -2. - 3. * dust, 4.)
                    .size(1.2 * pop(dust * 3.) * (1. - span(dust, 0.6, 1.)))
                    .tint(0xd9c7a8),
            );
        }
    }
    let twinkle = (t * TAU).sin().max(0.) * proud;
    scene.with(place(&SPARK).at(x - 2., foot - 28., 3.).size(1.1 * twinkle))
}

/// A medal comes down on a ribbon; it bows to take it and stands proud.
fn medal(t: f64, f: &Figure) -> Scene {
    let bow = window(t, 1., 1.9, 0.4);
    let proud = window(t, 1.8, 5.4, 0.4);
    let show = window(t, 4.1, 5.4, 0.3);
    let mut pose = idle(t);
    pose.pitch = NOD * 0.32 * bow - NOD * 0.08 * proud;
    pose.squash += -0.1 * proud;
    pose.yaw = 0.35 * (t * TAU / 1.3).sin() * show;
    pose.eyes = if proud > 0.4 && t < 5.2 {
        Eyes::Stars
    } else if bow > 0.3 {
        Eyes::Closed
    } else if t < 1.2 {
        let down = ease(span(t, 0.2, 1.1)) as f32;
        Eyes::look(0., 1.6 * down - span(t, 0., 0.3) as f32)
    } else if t < 5.6 {
        Eyes::Happy
    } else {
        Eyes::OPEN
    };
    // The ribbon starts beside the eyes; the gold hangs on the chest.
    let rest = (f.eyes - 1.) * (1. - pose.squash);
    let y = lerp(-56., rest, ease_out(span(t, 0., 1.2)));
    let settle = (t - 1.6).max(0.);
    let swing = if t < 1.6 {
        0.25 * (t * 5.).sin()
    } else {
        0.45 * (-2.5 * settle).exp() * (settle * 9.).sin()
    };
    let size = pop(span(t, 0., 0.3)) * (1. - ease(span(t, 5.6, 5.95)));
    let mut scene = Scene::new(pose).with(
        place(&MEDAL)
            .at(0., y, f.front + 3.)
            .roll(swing)
            .size(size)
            .held(),
    );
    // A glint crosses the gold now and then.
    for at in [2.4, 3.6, 4.8] {
        let g = span(t, at, at + 0.5);
        if g > 0. && g < 1. {
            scene = scene.with(
                place(&SPARK)
                    .at(-4. + 8. * g, y + 13. - 4. * g, f.front + 6.)
                    .size(1.2 * (g * PI).sin())
                    .held(),
            );
        }
    }
    scene
}

/// It crouches, does a backflip, lands, and strikes a pose.
fn backflip(t: f64, f: &Figure) -> Scene {
    let crouch = ease(span(t, 0., 0.45));
    let air = span(t, 0.45, 1.35);
    let land = span(t, 1.35, 1.65);
    let pose_up = window(t, 1.6, 2.85, 0.25);
    let mut pose = idle(t);
    if air <= 0. {
        pose.squash = 0.28 * crouch;
        if crouch > 0.3 {
            pose.eyes = Eyes::Focused;
        }
    } else if air < 1. {
        pose.y = -(air * PI).sin() * 18.;
        pose.pitch = -NOD * TAU * ease(air);
        pose.squash = -0.12 * (1. - air);
        pose.eyes = Eyes::Closed;
    } else {
        pose.squash += 0.3 * (land * PI).sin() * (1. - land) - 0.07 * pose_up;
        pose.roll = 0.12 * pose_up;
        pose.talk = pose_up > 0.5;
        pose.eyes = if pose_up > 0.2 {
            Eyes::Stars
        } else {
            pose.eyes
        };
    }
    let mut scene = Scene::new(pose);
    for (from, to) in [(0.45, 0.95), (1.35, 1.85)] {
        let u = span(t, from, to);
        if u > 0. && u < 1. {
            for side in [-1., 1.] {
                scene = scene.with(
                    place(&PUFF)
                        .at(side * (14. + 10. * ease_out(u)), -2. - 2. * u, 3.)
                        .size(1.1 * pop(u * 3.) * (1. - span(u, 0.6, 1.)))
                        .tint(0xd9c7a8),
                );
            }
        }
    }
    for (i, (x, y)) in [(-24., f.top + 2.), (25., f.top + 10.)]
        .into_iter()
        .enumerate()
    {
        let twinkle = 0.8 + 0.2 * (t * 12. + i as f64 * 2.).sin();
        scene = scene.with(place(&SPARK).at(x, y, 2.).size(
            1.4 * twinkle * pop(span(t, 1.6 + i as f64 * 0.12, 1.9)) * (1. - span(t, 2.6, 2.85)),
        ));
    }
    scene
}

/// It wears a party hat and toots a party blower.
fn party(t: f64, f: &Figure) -> Scene {
    // Three toots, then a jump for joy.
    let toots = [1.3, 2.2, 3.1];
    let blow = toots
        .iter()
        .map(|&at| window(t, at, at + 0.6, 0.15))
        .fold(0., f64::max);
    let (height, squash) = hop(span(t, 3.9, 4.9));
    let mut pose = idle(t);
    pose.squash += -0.08 * blow + squash;
    pose.y = -height * 6.;
    pose.roll = 0.06 * wave(t, 1.2) * (1. - blow) * span(t, 0.6, 1.) * (1. - span(t, 3.8, 4.));
    pose.eyes = if blow > 0.3 {
        Eyes::Closed
    } else if t > 0.5 && t < 5.4 {
        Eyes::Happy
    } else {
        pose.eyes
    };
    pose.talk = height > 0.2;
    // The hat drops on and sits tilted; it lags a little in the jump.
    let drop = ease_in(span(t, 0., 0.45));
    let lag = height * 2. * (1. - span(t, 4.4, 4.9));
    let hat_y = head(f, &pose) + 1. - (1. - drop) * 6. - lag;
    let mut scene = Scene::new(pose).with(
        place(&PARTY_HAT)
            .at(2., hat_y, 0.)
            .roll(0.25)
            .size(pop(span(t, 0., 0.3)) * (1. - ease(span(t, 5.4, 5.9))))
            .held(),
    );
    // The blower: a coil that unrolls to a straight tube.
    let shown = pop(span(t, 0.8, 1.15)) * (1. - ease(span(t, 3.7, 4.)));
    if shown > 0.01 {
        let mouth = [3., (f.eyes + 8.) * (1. - pose.squash), f.front + 1.5];
        let n = 13;
        let (mut x, mut y) = (mouth[0], mouth[1]);
        let ds = 1.7 * shown;
        for i in 0..n {
            let s = i as f64 / (n - 1) as f64;
            let heading = -0.6 + (1. - blow) * s.powf(1.4) * 3.6 * PI;
            scene = scene.with(
                place(&BLOWER_BIT)
                    .at(x, y, mouth[2])
                    .size(shown)
                    .tint(if i < 2 {
                        0xf5f6fa
                    } else if (i / 2) % 2 == 0 {
                        0xff5f7a
                    } else {
                        0xffd84a
                    })
                    .held(),
            );
            x += heading.cos() * ds;
            y += heading.sin() * ds;
        }
        if blow > 0.8 {
            for k in 0..2 {
                let a = -0.6 + k as f64 * 1.2 + t * 3.;
                scene = scene.with(
                    place(&SPARK)
                        .at(x + 4. + a.cos() * 2., y + a.sin() * 5., mouth[2])
                        .size(1.2)
                        .held(),
                );
            }
        }
    }
    scene
}

/// Its heart thumps out of its chest, and little hearts float up.
fn heartbeat(t: f64, f: &Figure) -> Scene {
    // Ba-dum: a strong beat and a soft one, once a second.
    let phase = t.rem_euclid(1.);
    let thump = |at: f64| (1. - (phase - at).abs() / 0.09).max(0.);
    let beat = thump(0.).max(thump(1.)).max(0.7 * thump(0.2));
    let mut pose = idle(t);
    pose.roll = 0.07 * wave(t, 3.);
    pose.yaw = 0.12 * wave(t, 6.);
    pose.squash += 0.05 * beat;
    pose.eyes = Eyes::Hearts;
    let mut scene = Scene::new(pose).with(
        place(&HEART)
            .at(
                0.,
                (f.eyes + 10.) * (1. - pose.squash),
                f.front + 3. + 7. * beat,
            )
            .size(1.35 + 0.55 * beat)
            .held(),
    );
    for i in 0..5 {
        let u = (t / 3. + i as f64 / 5.).rem_euclid(1.);
        let x = (random(i, 7.) - 0.5) * 34. + 3. * (u * TAU * 1.5 + i as f64).sin();
        scene = scene.with(
            place(&HEART)
                .at(x, f.top + 6. - 20. * u, -2. + 6. * random(i, 8.))
                .roll(0.3 * (u * TAU + i as f64).sin())
                .size(0.6 * pop(u * 4.) * (1. - span(u, 0.7, 1.)))
                .tint([0xff5f7a, 0xff8fb1, 0xff4d6d][i % 3]),
        );
    }
    scene
}

/// A flat scrap of confetti, 3 long. Tint: its colour.
static CONFETTI: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xffd84a)]);
    k.block([0, 0, 0], [1, 0, 0], 0);
    k.build(1.6, [0.5, 0., 0.])
});

/// One fat cell of a check mark's stroke, 4 a side.
static CHECK_DOT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x3fcf6a)]);
    k.block([0, 0, 0], [1, 1, 1], 0);
    k.build(2., [0.5, 0.5, 0.5])
});

/// A mirror ball, 14 across, on a short cord; its origin is its middle.
static DISCO: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xc9d1dc),
        Ink::Fixed(0x8a94a6),
        Ink::Glow(0xffffff),
        Ink::Fixed(0x4d5563),
    ]);
    k.ball([0., 0., 0.], 5., 0);
    k.paint(1, |[x, y, z]| (x + y + z).rem_euclid(2) == 0);
    k.paint(2, |[x, y, z]| (x * 7 + y * 3 + z * 5).rem_euclid(9) == 0);
    k.block([0, -8, 0], [0, -6, 0], 3);
    k.build(1.3, [0., 0., 0.])
});

/// A finish flag on a pole, the cloth checked black and white, in four
/// steps of a wave. 29 high; the origin is the pole's foot.
static FINISH: [LazyLock<Prop>; 4] = [
    LazyLock::new(|| finish_flag(0)),
    LazyLock::new(|| finish_flag(1)),
    LazyLock::new(|| finish_flag(2)),
    LazyLock::new(|| finish_flag(3)),
];

fn finish_flag(step: usize) -> Prop {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf5f6fa),
        Ink::Fixed(0x2b2d33),
        Ink::Fixed(0xd9dde3),
        Ink::Fixed(0xffcf40),
    ]);
    k.block([0, -17, 0], [0, 0, 0], 2);
    k.ball([0., -18.5, 0.], 1.2, 3);
    for x in 1..=12 {
        let wave = (x as f64 * 0.7 - step as f64 * PI / 2.).sin() * x as f64 / 12. * 1.3;
        let dy = wave.round() as i32;
        for y in 0..8 {
            let ink = if ((x - 1) / 2 + y / 2) % 2 == 0 { 0 } else { 1 };
            k.dot([x, -17 + y + dy, 0], ink);
        }
    }
    k.build(1.4, [0., 0., 0.])
}

/// A gold medal on a red and blue ribbon, 21 high and 21 wide; its origin
/// is the top of the ribbon, so a roll swings it.
static MEDAL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xffc83d),
        Ink::Fixed(0xe5534b),
        Ink::Fixed(0x3d6fe0),
        Ink::Fixed(0xfff0a0),
    ]);
    k.rod([-8., 0., -1.], [-2., 7., -1.], 1.2, 1);
    k.rod([8., 0., -1.], [2., 7., -1.], 1.2, 2);
    k.disc([0., 12., 0.], Axis::Z, 5.6, 0.6, 0);
    k.drawing(
        &["..#..", ".###.", "#####", ".###.", ".#.#."],
        [-2, 10, 1],
        1,
        |_| Some(3),
    );
    k.build(1.1, [0., 0., 0.])
});

/// A striped party hat with a pompom, 17 high; its origin is the middle
/// of its brim.
static PARTY_HAT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xff5fa2),
        Ink::Fixed(0xffd84a),
        Ink::Fixed(0xf5f6fa),
    ]);
    for y in 0..12 {
        let r = 4.6 * (1. - y as f64 / 12.) + 0.4;
        k.disc(
            [0., -(y as f64), 0.],
            Axis::Y,
            r,
            0.5,
            if (y / 3) % 2 == 0 { 0 } else { 1 },
        );
    }
    k.ball([0., -13., 0.], 1.6, 2);
    k.build(1.1, [0., 0., 0.])
});

/// One link of a party blower's paper tube, 3.4 a side. Tint: its colour.
static BLOWER_BIT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xff5f7a)]);
    k.block([0, 0, 0], [1, 1, 1], 0);
    k.build(1.7, [0.5, 0.5, 0.5])
});
