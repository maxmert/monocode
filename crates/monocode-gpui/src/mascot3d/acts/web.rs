//! Web: the mascot browses the web.
use super::{Act, bounce, ease, ease_in, hop, idle, lerp, pop, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{BIT, CHECK, CLOUD, GLOBE, GLOW_BIT, PUFF, SHEET, SPARK};
use crate::mascot3d::{Eyes, Figure, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "globe walk",
        length: 6.,
        play: globe,
    },
    Act {
        name: "surfing",
        length: 3.,
        play: surf,
    },
    Act {
        name: "spider thread",
        length: 6.,
        play: spider,
    },
    Act {
        name: "satellite dish",
        length: 6.,
        play: dish,
    },
    Act {
        name: "loading page",
        length: 6.,
        play: browser,
    },
    Act {
        name: "wi-fi hunt",
        length: 6.,
        play: wifi,
    },
    Act {
        name: "plug in",
        length: 6.,
        play: plug,
    },
    Act {
        name: "balloon ride",
        length: 6.,
        play: balloon,
    },
    Act {
        name: "download",
        length: 6.,
        play: download,
    },
    Act {
        name: "drag and drop",
        length: 6.,
        play: cursor,
    },
];

/// `start`, then each move in turn: to `x` between `from` and `to`.
fn path(t: f64, start: f64, moves: &[(f64, f64, f64)]) -> f64 {
    moves.iter().fold(start, |x, &(from, to, target)| {
        lerp(x, target, ease(span(t, from, to)))
    })
}

/// It walks on top of a big globe, and the world turns under its feet.
fn globe(t: f64, _f: &Figure) -> Scene {
    // It turns to the right at 0 s and back to the left at 3 s.
    let facing = -1. + 2. * ease(span(t, 0., 0.5)) - 2. * ease(span(t, 3., 3.5));
    let (h1, s1) = hop(span(t, 0., 0.5));
    let (h2, s2) = hop(span(t, 3., 3.5));
    let walking = (0.5..3.).contains(&t) || (3.5..6.).contains(&t);
    // Half a turn each way, so the globe ends where it starts.
    let spin = -PI * ease(span(t, 0.5, 3.)) + PI * ease(span(t, 3.5, 6.));
    let r = 12.5;
    let mut pose = idle(t);
    pose.size = 0.75;
    pose.y = -2. * r - (h1 + h2) * 4.;
    if walking {
        pose.y -= bounce(t, 0.5) * 1.2;
    }
    pose.squash += s1 + s2;
    pose.yaw = 0.65 * facing;
    pose.roll = 0.07 * wave(t, 1.5);
    pose.talk = walking && (t * 4.) as i32 % 2 == 0;
    if !walking {
        pose.eyes = Eyes::Happy;
    } else if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(facing as f32 * 0.9, 0.3);
    }
    Scene::new(pose).with(place(&GLOBE).at(0., -r, 0.).roll(spin).size(1.25))
}

/// It surfs the rolling waves on a board, carving left and right.
fn surf(t: f64, _f: &Figure) -> Scene {
    let phase = t * TAU / 1.5;
    let sea = |x: f64| -5. + 3.2 * (phase - x * 0.15).sin();
    let slope = |x: f64| -0.48 * (phase - x * 0.15).cos();
    let x = 10. * wave(t, 3.);
    let heading = (t * TAU / 3.).cos();
    let mut pose = idle(t);
    pose.size = 0.8;
    pose.x = x;
    pose.y = sea(x) - 2.;
    pose.roll = slope(x).atan() * 0.8 + 0.1 * heading;
    pose.yaw = 0.45 * heading;
    pose.squash = 0.1 + 0.05 * wave(t, 0.75);
    if pose.eyes == Eyes::OPEN {
        pose.eyes = if heading.abs() < 0.5 {
            Eyes::Wide
        } else {
            Eyes::Happy
        };
    }
    let mut scene = Scene::new(pose).with(place(&BOARD).held());
    scene.shadow = false;
    for i in 0..14 {
        let cx = -39. + 6. * i as f64;
        scene = scene.with(place(&SEA).at(cx, sea(cx), 0.));
    }
    // Spray flies off the tail of the board.
    for i in 0..5 {
        let u = (t * 5. / 3. + i as f64 / 5.).fract();
        let tail = x - heading * 14.;
        scene = scene.with(
            place(&PUFF)
                .at(
                    tail - heading * 9. * u,
                    sea(tail) - 3. - 10. * u + 11. * u * u,
                    4.,
                )
                .size(0.8 * (1. - u) * heading.abs())
                .tint(FOAM),
        );
    }
    scene
}

/// It dangles from a silk thread under a web, and a little spider holds on.
fn spider(t: f64, f: &Figure) -> Scene {
    let (ax, ay) = (0., -57.);
    let swing = 0.3 * wave(t, 3.);
    let silk = 22. + 2. * wave(t, 1.5);
    let reach = silk - f.top;
    let speed = (t * TAU / 3.).cos();
    let mut pose = idle(t);
    pose.x = ax + reach * swing.sin();
    pose.y = ay + reach * swing.cos();
    pose.roll = -swing;
    pose.talk = (t * 8. / 3.) as i32 % 2 == 1;
    if pose.eyes == Eyes::OPEN {
        pose.eyes = if speed.abs() < 0.35 {
            Eyes::Happy
        } else {
            Eyes::look(speed as f32 * 0.8, 0.5)
        };
    }
    // The spider holds the thread just under the web.
    let hold = 16.5;
    Scene::new(pose)
        .with(place(&WEB).at(ax, ay, -3.))
        .with(place(&THREAD).at(ax, ay, -1.).roll(-swing))
        .with(
            place(&SPIDER)
                .at(ax + hold * swing.sin(), ay + hold * swing.cos(), 1.)
                .roll(-swing + 0.15 * wave(t, 0.75)),
        )
}

/// It turns a dish on its head to find a satellite, then beams arcs to it.
fn dish(t: f64, f: &Figure) -> Scene {
    let lock = ease(span(t, 1.8, 2.2)) * (1. - ease(span(t, 5.4, 5.9)));
    let aim = lerp(0.8 * wave(t, 2.), -0.9, lock);
    let (height, squash) = hop(span(t, 2.2, 2.8));
    let mut pose = idle(t);
    pose.yaw = aim * 0.6;
    pose.y = -height * 7.;
    pose.squash += squash;
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if lock < 0.5 {
        Eyes::Focused
    } else if t < 2.9 {
        Eyes::Wide
    } else {
        Eyes::Stars
    };
    let sat = [-22., -49. + 1.5 * wave(t, 3.)];
    let from = [0., f.top - 9. + pose.y];
    let mut scene = Scene::new(pose).with(
        place(&DISH)
            .at(0., f.top - 7., 0.)
            .yaw(aim * 0.4)
            .pitch(-0.7)
            .held(),
    );
    let mut blink = false;
    for k in 0..7 {
        let sent = 2.3 + 0.45 * k as f64;
        let u = (t - sent) / 0.7;
        if (1.0..1.3).contains(&u) {
            blink = true;
        }
        if !(0. ..1.).contains(&u) {
            continue;
        }
        let (dx, dy) = (sat[0] - from[0], sat[1] - from[1]);
        scene = scene.with(
            place(&SIGNAL)
                .at(from[0] + dx * u, from[1] + dy * u, 2.)
                .roll(dx.atan2(-dy))
                .size((0.9 + 0.5 * u) * (1. - span(u, 0.85, 1.))),
        );
    }
    scene
        .with(
            place(&SATELLITE)
                .at(sat[0], sat[1], 0.)
                .roll(0.15 * wave(t, 6.))
                .yaw(0.3),
        )
        .with(place(&GLOW_BIT).at(sat[0], sat[1] - 4., 1.).tint(if blink {
            0x7ee787
        } else {
            0x4a5262
        }))
}

/// A browser window loads a page bar by bar; it hops when the page shows.
fn browser(t: f64, _f: &Figure) -> Scene {
    let (wx, wy) = (17., -25. + wave(t, 3.));
    let filled = ((t - 0.4) / 0.28).floor().clamp(0., 9.) as usize;
    let bar = 1. - span(t, 3., 3.25);
    let content = pop(span(t, 3.1, 3.5)) * (1. - span(t, 5.4, 5.8));
    let (height, squash) = hop(span(t, 3.1, 3.8));
    let mut pose = idle(t);
    pose.x = -25.;
    pose.y = -height * 9.;
    pose.squash += squash;
    pose.roll = 0.06 * ease(span(t, 0., 0.4)) * (1. - ease(span(t, 2.9, 3.1)));
    if t < 3.1 {
        pose.talk = (t * 4.) as i32 % 2 == 1;
        if pose.eyes == Eyes::OPEN {
            pose.eyes = Eyes::look(1., 0.);
        }
    } else if t < 3.9 {
        pose.eyes = Eyes::Stars;
    } else if t < 5.5 && pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look((0.3 + 0.7 * wave(t, 0.8).abs()) as f32, 0.3);
    } else if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(1., 0.);
    }
    let mut scene = Scene::new(pose).with(place(&BROWSER).at(wx, wy, 0.));
    for j in 0..9 {
        let lit = if j < filled { 1. } else { 0. };
        scene = scene.with(
            place(&LOAD)
                .at(wx + (-8. + 2. * j as f64) * 1.4, wy + 1.4, 1.4)
                .size(lit * bar),
        );
    }
    scene.with(place(&CONTENT).at(wx, wy, 0.).size(content))
}

/// It steps left, steps right, then goes up on its toes for full Wi-Fi.
fn wifi(t: f64, f: &Figure) -> Scene {
    let x = -12. * ease(span(t, 0.2, 1.2)) + 24. * ease(span(t, 1.6, 2.6))
        - 12. * ease(span(t, 4.8, 5.8));
    let walking = [(0.2, 1.2), (1.6, 2.6), (4.8, 5.8)]
        .iter()
        .any(|&(a, b)| t > a && t < b);
    let tiptoe = ease(span(t, 2.6, 2.9)) * (1. - ease(span(t, 4.4, 4.8)));
    let full = (2.8..4.6).contains(&t);
    let level = if full {
        3
    } else if x < -2. {
        0
    } else if x < 6. {
        1
    } else {
        2
    };
    let mut pose = idle(t);
    pose.x = x;
    pose.y = -tiptoe * 3.;
    pose.squash -= tiptoe * 0.14;
    if walking {
        pose.y -= bounce(t, 0.5) * 1.5;
        pose.talk = (t * 4.) as i32 % 2 == 0;
    }
    pose.roll = 0.1 * (-ease(span(t, 0.2, 0.7)) + ease(span(t, 0.9, 1.4)));
    pose.eyes = if pose.eyes == Eyes::Blink {
        Eyes::Blink
    } else if full {
        Eyes::Stars
    } else if x < -6. {
        Eyes::look(-0.6, -1.)
    } else if t > 4.6 && t < 5.8 {
        Eyes::Happy
    } else {
        Eyes::look(0., -1.)
    };
    let at = f.top - 4.;
    let flicker = (0.4..1.6).contains(&t) && (t * 8.) as i32 % 3 == 0;
    let mut scene = Scene::new(pose).with(place(&WIFI_DOT).at(0., at, 0.).held());
    let pulse = if full {
        ((t - 2.8) * 5.) as usize % 4
    } else {
        9
    };
    for (i, arc) in [&WIFI_1, &WIFI_2, &WIFI_3].into_iter().enumerate() {
        let on = i < level || (i == 0 && flicker);
        let color = if pulse == i {
            0xeaffef
        } else if on {
            0x5fe08a
        } else {
            0x6b7385
        };
        scene = scene.with(place(arc).at(0., at, 0.).tint(color).held());
    }
    if full {
        for i in 0..3 {
            let a = i as f64 * TAU / 3. + t * 2.;
            let twinkle = pop(span(t, 2.8, 3.1)) * (1. - span(t, 4.3, 4.6));
            scene = scene.with(
                place(&SPARK)
                    .at(a.cos() * 16., at - 8. + a.sin() * 6., 3.)
                    .size(twinkle * (0.7 + 0.3 * wave(t + i as f64 * 0.3, 0.6)))
                    .held(),
            );
        }
    }
    scene
}

/// It walks a plug to the outlet, pushes it in, and charges up.
fn plug(t: f64, _f: &Figure) -> Scene {
    let x = path(t, -14., &[(0.9, 1.9, -6.), (4.9, 5.9, -14.)]);
    let walking = (0.9..1.9).contains(&t) || (4.9..5.9).contains(&t);
    let windup = ease(span(t, 1.9, 2.25)) * (1. - ease(span(t, 2.25, 2.45)));
    let push = ease(span(t, 2.25, 2.45)) * (1. - ease(span(t, 4.4, 4.9)));
    let plugged = (2.45..4.6).contains(&t);
    let charge = span(t, 2.85, 3.1) * (1. - span(t, 4.2, 4.4));
    let pull = ease(span(t, 4.4, 4.6)) * (1. - ease(span(t, 4.6, 4.9)));
    let mut pose = idle(t);
    pose.x = x;
    pose.yaw = 0.55;
    pose.roll = -0.15 * windup + 0.12 * push * (1. - span(t, 2.6, 2.9)) - 0.15 * pull;
    pose.squash += 0.1 * windup;
    if walking {
        pose.y = -bounce(t, 0.5) * 1.5;
        pose.talk = (t * 4.) as i32 % 2 == 0;
    }
    if charge > 0. {
        pose.ripple = 2. * charge;
        pose.ripple_phase = t * 14.;
        pose.y = -bounce(t, 0.4) * 2. * charge;
    }
    pose.eyes = if (2.45..2.85).contains(&t) {
        Eyes::Wide
    } else if charge > 0. {
        Eyes::Stars
    } else if pose.eyes == Eyes::OPEN {
        Eyes::look(1., 0.2)
    } else {
        pose.eyes
    };
    let (ox, oy) = (35., -14.);
    let tip = x + 36. - 3. * windup + 3. * push;
    let bob = 0.8 * wave(t, 1.5) * (1. - push);
    let mut scene = Scene::new(pose)
        .with(place(&OUTLET).at(ox, 0., 0.))
        .with(
            place(&GLOW_BIT)
                .at(ox, -26., 6.)
                .tint(if plugged { 0x7ee787 } else { 0xff5a5a }),
        )
        .with(place(&PLUG).at(tip, oy + bob, 0.));
    // The cable sags from the plug to the mascot's back.
    let start = [tip - 17., oy + bob, 0.];
    let end = [x - 2., -12., -7.];
    let bend = [(start[0] + end[0]) / 2., 1., -6.];
    let along = |u: f64| -> [f64; 3] {
        let v = 1. - u;
        [0, 1, 2].map(|k| v * v * start[k] + 2. * v * u * bend[k] + u * u * end[k])
    };
    for i in 0..14 {
        let [cx, cy, cz] = along(i as f64 / 13.);
        scene = scene.with(place(&BIT).at(cx, cy, cz).size(0.8).tint(0x2f3542));
    }
    // Power runs down the cable into the mascot.
    if charge > 0. {
        for i in 0..3 {
            let u = (t * 2. + i as f64 / 3.).fract();
            let [cx, cy, cz] = along(u);
            scene = scene.with(place(&GLOW_BIT).at(cx, cy - 0.5, cz + 0.5).tint(0xffe14d));
        }
    }
    let spark = span(t, 2.45, 2.85);
    if spark > 0. && spark < 1. {
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + PI / 4.;
            let r = 3. + 9. * spark;
            scene = scene.with(
                place(&SPARK)
                    .at(ox - 6. + a.cos() * r, oy + a.sin() * r, 6.)
                    .size(1.2 * (1. - spark)),
            );
        }
    }
    scene
}

/// It rides a hot-air balloon above drifting clouds.
fn balloon(t: f64, _f: &Figure) -> Scene {
    let burn = span(t, 1.4, 1.5) * (1. - span(t, 2.5, 2.7));
    let rise = ease(span(t, 1.5, 3.)) * (1. - ease(span(t, 3.4, 5.8)));
    let mut pose = idle(t);
    pose.size = 0.56;
    pose.x = 4. * wave(t, 6.);
    pose.y = 1.5 - rise * 5. + wave(t, 2.);
    pose.roll = 0.05 * wave(t, 3.);
    pose.eyes = if burn > 0. {
        Eyes::Wide
    } else if rise > 0.3 {
        Eyes::Happy
    } else if pose.eyes == Eyes::OPEN {
        Eyes::look(wave(t, 6.) as f32, 0.8)
    } else {
        pose.eyes
    };
    let flame = 0.6 + 0.6 * burn + 0.15 * wave(t, 0.2).abs();
    let mut scene = Scene::new(pose)
        .with(place(&BASKET).held())
        .with(place(&BALLOON).at(0., -15., 0.).held())
        .with(place(&FLAME).at(0., -36., 0.).size(flame).held());
    scene.shadow = false;
    for (i, (y, z)) in [(-4., 12.), (-22., -20.), (-38., -20.), (-14., 14.)]
        .into_iter()
        .enumerate()
    {
        let u = (t / 6. + i as f64 / 4. + 0.1).fract();
        let x = 34. - 68. * u;
        // A cloud shrinks away near each side of the stage.
        let edge = span(x, -34., -24.) * (1. - span(x, 24., 34.));
        scene = scene.with(place(&CLOUD).at(x, y, z).size(0.7 * edge * edge));
    }
    scene
}

/// Pages drop from a cloud, and it runs to catch each one in a box.
fn download(t: f64, f: &Figure) -> Scene {
    const DROPS: [(f64, f64); 4] = [(0.5, -8.), (1.5, 7.), (2.5, -3.), (3.5, 6.)];
    let sky = path(
        t,
        0.,
        &[
            (0., 0.4, -8.),
            (1., 1.4, 7.),
            (2., 2.4, -3.),
            (3., 3.4, 6.),
            (4.6, 5.4, 0.),
        ],
    );
    let x = path(
        t,
        0.,
        &[
            (0.15, 0.85, -8.),
            (1.15, 1.85, 7.),
            (2.15, 2.85, -3.),
            (3.15, 3.85, 6.),
            (4.8, 5.6, 0.),
        ],
    );
    let (height, squash) = hop(span(t, 4.1, 4.7));
    let mut pose = idle(t);
    pose.x = x;
    pose.y = -height * 8.;
    pose.squash += squash;
    let moving = (0.15..3.85).contains(&t) && (t % 1. - 0.15) < 0.7;
    if moving {
        pose.talk = (t * 6.) as i32 % 2 == 0;
        pose.roll = 0.08 * (sky - x).signum() * (sky - x).abs().min(1.);
    }
    pose.eyes = if (4.1..5.).contains(&t) {
        Eyes::Happy
    } else if pose.eyes == Eyes::OPEN {
        Eyes::look(((sky - x) / 10.).clamp(-1., 1.) as f32, -0.8)
    } else {
        pose.eyes
    };
    let front = f.front + 7.;
    let rim = -12.;
    let gone = 1. - span(t, 5.1, 5.5);
    let mut scene = Scene::new(pose).with(place(&BIN).at(0., -1., front).held());
    for (k, &(drop, dx)) in DROPS.iter().enumerate() {
        let u = span(t, drop, drop + 0.5);
        if t < drop || gone <= 0. {
            continue;
        }
        let tilt = (k as f64 - 1.5) * 0.15;
        if u < 1. {
            let y = lerp(-39., rim - 2., ease_in(u));
            scene = scene.with(
                place(&SHEET)
                    .at(dx, y, front)
                    .roll(tilt * u)
                    .size(0.6 * pop(span(t, drop, drop + 0.15))),
            );
        } else {
            let sink = ease(span(t, drop + 0.5, drop + 0.65));
            scene = scene.with(
                place(&SHEET)
                    .at(
                        (k as f64 - 1.5) * 2.,
                        rim - 2. + sink * 3.,
                        front - 1. - k as f64 * 0.8,
                    )
                    .roll(tilt)
                    .size(0.6 * gone)
                    .held(),
            );
        }
    }
    let press = DROPS
        .iter()
        .map(|&(drop, _)| (1. - (t - drop).abs() / 0.25).max(0.))
        .fold(0., f64::max);
    let check = pop(span(t, 4.2, 4.5)) * (1. - span(t, 5., 5.3));
    scene
        .with(place(&CLOUD).at(sky, -47., -2.).size(0.85).tint(0xe9f1ff))
        .with(place(&ARROW).at(sky, -46. + 2. * press, 5.))
        .with(place(&CHECK).at(0., f.top - 8., 2.).size(check).held())
}

/// A big pointer clicks the mascot, drags it across, and drops it.
fn cursor(t: f64, f: &Figure) -> Scene {
    let (side, u) = if t < 3. { (1., t) } else { (-1., t - 3.) };
    let (x0, x1) = (-12. * side, 12. * side);
    let grab = ease(span(u, 0., 0.6));
    let press = span(u, 0.6, 0.8);
    let drag = ease(span(u, 0.8, 2.2));
    let lift = 7. * span(u, 0.8, 1.).min(1. - span(u, 2.2, 2.35)) + 3. * (drag * PI).sin();
    let back = ease(span(u, 2.45, 3.));
    let x = lerp(x0, x1, drag);
    // The last part of a hop: the squash when it lands.
    let (_, land) = hop(span(u, 2.2, 2.6).max(0.8));
    let mut pose = idle(t);
    pose.x = x;
    pose.y = -lift.max(0.);
    pose.squash += 0.18 * (press * PI).sin() + land;
    pose.roll = -side * 0.18 * (drag * PI).sin();
    let dragging = (0.8..2.3).contains(&u);
    if dragging {
        pose.talk = (u * 6.) as i32 % 2 == 0;
        pose.eyes = Eyes::Happy;
    } else if (0.6..0.8).contains(&u) {
        pose.eyes = Eyes::Wide;
    } else if pose.eyes == Eyes::OPEN {
        pose.eyes = Eyes::look(0.4, -1.);
    }
    let head = [x + 2., f.top + 2. + pose.y];
    let rest = [lerp(x0, x1, back) + 6., -50.];
    let (cx, cy) = if u < 0.6 {
        (lerp(rest[0], head[0], grab), lerp(rest[1], head[1], grab))
    } else if u < 2.45 {
        (head[0], head[1] + 1.5 * (press * PI).sin())
    } else {
        (lerp(head[0], rest[0], back), lerp(head[1], rest[1], back))
    };
    let mut scene = Scene::new(pose).with(place(&CURSOR).at(cx, cy, 6.));
    if press > 0. && press < 1. || (0.8..1.).contains(&u) {
        let ring = span(u, 0.6, 1.);
        scene = scene.with(
            place(&RING)
                .at(head[0], head[1], 5.)
                .size((0.8 + 1.8 * ring) * (1. - ring * ring)),
        );
    }
    scene
}

// The props.

const FOAM: u32 = 0xeaf6ff;

/// One column of the sea, 6 wide, 6 high and 11 deep, foam on top; its
/// origin is the middle of its top.
static SEA: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x2f7fe0), Ink::Fixed(FOAM), Ink::Fixed(0x5aa9ff)]);
    k.block([0, 0, -5], [5, 5, 5], 0);
    k.paint(2, |[_, y, _]| y == 1);
    k.paint(1, |[_, y, _]| y == 0);
    k.build(1., [2.5, -0.5, 0.])
});

/// A surfboard along x, 43 long and 2 thick, with a stripe; its origin is
/// the middle of its top.
static BOARD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xffc94a), Ink::Fixed(0xff5d73)]);
    for x in -15i32..=15 {
        let w = (5.5 * (1. - (x as f64 / 15.6).powi(2)).sqrt()).round() as i32;
        k.block([x, 0, -w], [x, 1, w], 0);
    }
    k.paint(1, |[x, y, z]| y == 0 && z == 0 && x.abs() < 12);
    k.build(1.4, [0., -0.5, 0.])
});

/// A spider web that hangs from the top: half a disc, 31 wide and 15
/// high, facing the viewer; its origin is its hub, in the middle of its top.
static WEB: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xd3dbe8)]);
    for x in -15i32..=15 {
        for y in 0i32..=15 {
            let (fx, fy) = (x as f64, y as f64);
            let round = (fx * fx + fy * fy).sqrt();
            if round > 15.4 {
                continue;
            }
            // Five spokes fan down from the hub.
            let a = fy.atan2(fx);
            let spoke = (0..5).any(|i| {
                let b = i as f64 * PI / 4.;
                (fx * b.sin() - fy * b.cos()).abs() < 0.5
            });
            // Two rings that sag between the spokes, and the rim.
            let sag = 1.2 * (a * 4.).sin().abs();
            let ring = [6., 11.].iter().any(|r| (round - r - sag).abs() < 0.5);
            if spoke || ring || (round - 15.).abs() < 0.5 {
                k.dot([x, y, 0], 0);
            }
        }
    }
    k.build(1., [0., 0., 0.])
});

/// A silk thread, 32 long, down from its origin.
static THREAD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xe3e8f0)]);
    k.block([0, 0, 0], [0, 31, 0], 0);
    k.build(1., [0., -0.5, 0.])
});

/// A small round spider with eight legs and white eyes, 17 across; its
/// origin is its body's middle.
static SPIDER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x9a7be0),
        Ink::Fixed(0xffffff),
        Ink::Fixed(0x6a55a8),
    ]);
    for side in [-1., 1.] {
        for dy in [-1.5, -0.5, 0.5, 1.5] {
            let knee = [side * 4.5, dy * 1.6 - 1.5, 0.];
            k.rod([side * 1.5, dy, 0.], knee, 0.5, 2);
            k.rod(knee, [side * 6.5, dy * 1.8 + 1., 0.], 0.5, 2);
        }
    }
    k.ball([0., 0., 0.], 2.7, 0);
    k.dot([-1, -1, 3], 1).dot([1, -1, 3], 1);
    k.build(1.25, [0., 0., 0.])
});

/// A satellite dish, 13 across, its bowl to the viewer; its origin is the
/// middle of the bowl.
static DISH: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xeef1f6),
        Ink::Fixed(0xa9b1bd),
        Ink::Fixed(0xe5534b),
    ]);
    for x in -6i32..=6 {
        for y in -6i32..=6 {
            let r2 = (x * x + y * y) as f64;
            if r2 > 42. {
                continue;
            }
            let z = (r2 / 13.).round() as i32;
            k.dot([x, y, z], 0).dot([x, y, z - 1], 1);
        }
    }
    k.rod([0., 5.5, 3.5], [0., 0., 6.], 0.45, 1);
    k.ball([0., 0., 6.5], 1.1, 2);
    k.block([-1, -1, -3], [1, 1, -2], 1);
    k.build(1.25, [0., 0., 0.])
});

/// A signal arc that gives light, 11 wide; its origin is the middle of the
/// arc, and it bulges up.
static SIGNAL: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0x79c0ff)]);
    for x in -7i32..=7 {
        for y in -7i32..=0 {
            let (fx, fy) = (x as f64, y as f64);
            let d = (fx * fx + fy * fy).sqrt();
            if (d - 5.).abs() <= 0.75 && fy < 0. && fx.abs() <= -fy * 1.2 {
                k.dot([x, y, 0], 0);
            }
        }
    }
    k.build(1.2, [0., -5., 0.])
});

/// A satellite: a gold body with two blue panels, 21 wide; its origin is
/// its middle.
static SATELLITE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xd9a441),
        Ink::Fixed(0x3b6fd6),
        Ink::Fixed(0x9aa3ad),
    ]);
    k.block([-2, -2, -2], [2, 2, 2], 0);
    k.block([-10, -2, 0], [-5, 2, 0], 1);
    k.block([5, -2, 0], [10, 2, 0], 1);
    k.paint(2, |[x, y, _]| x.abs() >= 5 && (y == 0 || x.abs() == 7));
    k.rod([-5., 0., 0.], [5., 0., 0.], 0.5, 2);
    k.build(1.3, [0., 0., 0.])
});

/// A browser window, 24 × 18, with a title bar, three dots and an address
/// bar; its origin is its middle.
static BROWSER: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x4b5563),
        Ink::Fixed(0xf5f6fa),
        Ink::Fixed(0xff5f57),
        Ink::Fixed(0xffbd2e),
        Ink::Fixed(0x28c840),
        Ink::Fixed(0xd5dae3),
    ]);
    k.block([-12, -9, -1], [11, 8, 0], 0);
    k.block([-11, -5, 0], [10, 7, 0], 1);
    for (x, ink) in [(-10, 2), (-7, 3), (-4, 4)] {
        k.block([x, -8, 1], [x + 1, -7, 1], ink);
    }
    k.block([-1, -8, 1], [9, -7, 1], 5);
    k.build(1.4, [-0.5, -0.5, 0.])
});

/// One step of a loading bar, 2 × 2, that gives light.
static LOAD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0x4f9cff)]);
    k.block([0, 0, 0], [1, 1, 0], 0);
    k.build(1.4, [0.5, 0.5, 0.])
});

/// A loaded page for the browser window: a picture and lines of text. It
/// shares the window's origin.
static CONTENT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x9ed8ff),
        Ink::Fixed(0x52c46b),
        Ink::Fixed(0xffcf40),
        Ink::Fixed(0x8b93a3),
    ]);
    k.block([-10, -4, 1], [-3, 1, 1], 0);
    k.block([-10, 0, 1], [-3, 1, 1], 1);
    k.block([-9, -1, 1], [-6, -1, 1], 1);
    k.block([-5, -3, 1], [-4, -2, 1], 2);
    for (y, end) in [(-4, 8), (-2, 6), (0, 8)] {
        k.block([-1, y, 1], [end, y, 1], 3);
    }
    for (y, end) in [(3, 8), (5, 4)] {
        k.block([-10, y, 1], [end, y, 1], 3);
    }
    k.build(1.4, [-0.5, -0.5, 0.])
});

/// A Wi-Fi arc of radius `r` that gives light; its origin is the middle of
/// its circle, and it bulges up.
fn wifi_arc(r: f64) -> Prop {
    let mut k = Kit::new(&[Ink::Glow(0x5fe08a)]);
    let n = r.ceil() as i32 + 1;
    for x in -n..=n {
        for y in -n..=0 {
            let (fx, fy) = (x as f64, y as f64);
            let d = (fx * fx + fy * fy).sqrt();
            if (d - r).abs() <= 0.6 && fx.abs() <= -fy * 1.1 {
                k.dot([x, y, 0], 0);
            }
        }
    }
    k.build(1.45, [0., 0., 0.])
}

static WIFI_1: LazyLock<Prop> = LazyLock::new(|| wifi_arc(3.));
static WIFI_2: LazyLock<Prop> = LazyLock::new(|| wifi_arc(6.));
static WIFI_3: LazyLock<Prop> = LazyLock::new(|| wifi_arc(9.));

/// The dot under the Wi-Fi arcs.
static WIFI_DOT: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0x5fe08a)]);
    k.ball([0., 0., 0.], 1.2, 0);
    k.build(1.45, [0., 0., 0.])
});

/// A plug with two brass prongs to +x, 15 long; its origin is the prongs'
/// tips.
static PLUG: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf0f2f5),
        Ink::Fixed(0xd9b54a),
        Ink::Fixed(0x2f3542),
    ]);
    k.block([-6, -3, -3], [-1, 3, 3], 0);
    k.block([-8, -1, -1], [-7, 1, 1], 2);
    k.block([0, -2, 0], [3, -2, 0], 1);
    k.block([0, 2, 0], [3, 2, 0], 1);
    k.build(1.7, [3.5, 0., 0.])
});

/// An outlet box on the ground, 8 wide and 19 high, with a bolt on its
/// front; its origin is the middle of its foot.
static OUTLET: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xe9edf3),
        Ink::Fixed(0xffcf40),
        Ink::Fixed(0x9aa3ad),
    ]);
    k.block([-3, -15, -3], [3, -1, 3], 0);
    k.block([-4, 0, -4], [4, 0, 4], 2);
    k.drawing(
        &["..#", ".#.", "###", ".#.", "#.."],
        [-1, -10, 4],
        1,
        |_| Some(1),
    );
    k.build(1.5, [0., 0.5, 0.])
});

/// A hot-air balloon with red and yellow stripes and four ropes, made for a
/// mascot at about half size; its origin is the ropes' lower ends.
static BALLOON: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xff5d5d),
        Ink::Fixed(0xffd84a),
        Ink::Fixed(0x8a5a2e),
    ]);
    k.blob([0., -7., 0.], [8.5, 8., 8.5], 0);
    for y in 0..=4 {
        let r = 7.5 - y as f64 * 1.1;
        k.disc([0., y as f64, 0.], Axis::Y, r, 0.5, 0);
    }
    k.paint(1, |[x, _, z]| {
        let a = (z as f64).atan2(x as f64 + 0.5);
        ((a / (TAU / 10.)).floor() as i32).rem_euclid(2) == 0
    });
    for (x, z) in [(-2.5, -2.5), (2.5, -2.5), (-2.5, 2.5), (2.5, 2.5)] {
        k.rod([x, 4., z], [x * 2., 11., z * 1.6], 0.4, 2);
    }
    k.build(2.6, [0., 11., 0.])
});

/// A wicker basket, open on top, made for a mascot at about half size; its
/// origin is the middle of its floor.
static BASKET: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xb07a45),
        Ink::Fixed(0x7a4f2a),
        Ink::Fixed(0xd9a86a),
    ]);
    k.block([-7, -5, -5], [6, 0, 4], 0);
    k.clear([-6, -5, -4], [5, -1, 3]);
    k.paint(1, |[_, y, _]| y == -3);
    k.paint(2, |[_, y, _]| y == -5);
    k.build(2.6, [-0.5, 0.5, -0.5])
});

/// A burner flame that gives light, 5 × 7; its origin is its foot.
static FLAME: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xff8a3d), Ink::Glow(0xffe066)]);
    k.drawing(
        &["..#..", ".###.", ".#o#.", "##o##", "#ooo#", ".###."],
        [0, 0, 0],
        2,
        |ch| Some(if ch == 'o' { 1 } else { 0 }),
    );
    k.build(2.4, [2., 5.5, -0.5])
});

/// An open cardboard box with a down arrow on its front, 13 wide and 9
/// high; its origin is the middle of its bottom.
static BIN: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xc98f55),
        Ink::Fixed(0x8f5f33),
        Ink::Fixed(0xf4e3bd),
    ]);
    k.block([-6, -8, -4], [6, 0, 4], 0);
    k.clear([-4, -8, -2], [4, -1, 2]);
    k.paint(1, |[x, y, z]| x.abs() <= 5 && z.abs() <= 3 && y > -8);
    k.drawing(&[".#.", ".#.", "###", ".#."], [-1, -6, 5], 1, |_| Some(2));
    k.build(1.3, [0., 0.5, 0.])
});

/// A down arrow that gives light, 7 × 6; its origin is its middle.
static ARROW: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0x58e07b)]);
    k.drawing(
        &[
            "..###..", "..###..", "#######", ".#####.", "..###..", "...#...",
        ],
        [0, 0, 0],
        2,
        |_| Some(0),
    );
    k.build(1.6, [3., 2.5, -0.5])
});

/// A mouse pointer, white with a dark edge, 11 × 17; its origin is its tip.
static CURSOR: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xffffff), Ink::Fixed(0x1d2326)]);
    k.drawing(
        &[
            "#..........",
            "##.........",
            "#w#........",
            "#ww#.......",
            "#www#......",
            "#wwww#.....",
            "#wwwww#....",
            "#wwwwww#...",
            "#wwwwwww#..",
            "#wwwwwwww#.",
            "#wwwww####.",
            "#ww#ww#....",
            "#w#.#ww#...",
            "##..#ww#...",
            "#....#ww#..",
            ".....#ww#..",
            "......##...",
        ],
        [0, 0, 0],
        2,
        |ch| Some(if ch == 'w' { 0 } else { 1 }),
    );
    k.build(1.15, [-0.5, -0.5, -0.5])
});

/// A click ring that gives light, 9 across; its origin is its middle.
static RING: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xffffff)]);
    k.ring([0., 0., 0.], Axis::Z, 4.5, 3.3, 0.5, 0);
    k.build(1., [0., 0., 0.])
});
