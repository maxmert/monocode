//! Reading: the mascot reads files: books, scrolls, screens and folders.
use super::{Act, bounce, ease, ease_in, ease_out, hop, idle, lerp, pop, random, span, wave};
use crate::mascot3d::kit::{Axis, Ink, Kit, Prop};
use crate::mascot3d::props::{BOOK, LINE_3, LINE_5, LINE_7, PAGE, PUFF, SHEET, SPARK, TOME, ZED};
use crate::mascot3d::{Eyes, Figure, Item, Scene, place};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

pub(crate) const ACTS: &[Act] = &[
    Act {
        name: "page turner",
        length: 3.,
        play: pages,
    },
    Act {
        name: "scroll",
        length: 6.,
        play: scroll,
    },
    Act {
        name: "reading glasses",
        length: 6.,
        play: glasses,
    },
    Act {
        name: "tablet",
        length: 3.,
        play: tablet,
    },
    Act {
        name: "book stack",
        length: 6.,
        play: stack,
    },
    Act {
        name: "candlelight",
        length: 6.,
        play: candle,
    },
    Act {
        name: "speed reading",
        length: 3.,
        play: speed,
    },
    Act {
        name: "folder",
        length: 6.,
        play: folder,
    },
    Act {
        name: "peekaboo",
        length: 6.,
        play: peek,
    },
    Act {
        name: "bookworm",
        length: 6.,
        play: worm,
    },
    Act {
        name: "walk and read",
        length: 6.,
        play: walk,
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

/// The eyes run along `lines` lines of text as `u` goes 0 to 1: left to
/// right, then a quick jump back. It gives the look's x, and the line from
/// 0 (the first) to 1 (the last).
fn scan(u: f64, lines: f64) -> (f64, f64) {
    // At the end the eyes go back to the top, ready for the next page.
    if u >= 1. {
        return (-1., 0.);
    }
    let at = u.max(0.) * lines;
    let line = at.floor();
    let s = at - line;
    let x = if s < 0.8 {
        lerp(-1., 1., s / 0.8)
    } else {
        lerp(1., -1., ease((s - 0.8) / 0.2))
    };
    (x, line / (lines - 1.).max(1.))
}

/// One hop as `u` goes 0 to 1, `height` pixels high: the pose's y and its
/// squash.
fn jump(u: f64, height: f64) -> (f64, f64) {
    let (h, squash) = hop(u);
    (-h * height, squash)
}

/// An open book: the eyes read each line, then a page turns.
fn pages(t: f64, _: &Figure) -> Scene {
    let mut pose = idle(t);
    let turn = ease(span(t, 2.1, 2.8));
    let (x, y) = if t < 2.1 {
        let (x, line) = scan(t / 2.1, 3.);
        (x, 0.5 + 0.5 * line)
    } else {
        (1. - 2. * turn, 0.5)
    };
    pose.eyes = gaze(pose.eyes, x, y);
    pose.yaw = 0.15 * x;
    pose.roll = 0.04 * x;
    // A small nod as each line starts, and a hop as the page turns.
    let (high, squash) = jump(span(t, 2.05, 2.75), 4.);
    pose.y = 1. * (span(t % 0.7, 0., 0.3) * PI).sin() * f64::from(t < 2.1) + high;
    pose.squash += squash;
    pose.pitch = 0.06;
    let book = Mount::new([0., -1., 14.], 0., -0.85, 0., 1.6).held();
    let mut scene = Scene::new(pose).with(book.put(&BOOK, [0., 0., 0.], 0., 0., 0.));
    if turn > 0. && turn < 1. {
        // The page turns over its spine, from the right page to the left.
        let page = book.put(&PAGE, [0., -5., 0.6], -turn * PI, 0., 0.);
        scene = scene.with(page);
    }
    scene
}

/// It walks along with its nose in an open book: it reads each line, and
/// turns a page as it goes. On the composer it really walks along (see
/// [`Scene::pace`]).
fn walk(t: f64, _: &Figure) -> Scene {
    /// How fast it walks, in pixels a second: 11 a step.
    const PACE: f64 = 22.;
    let page = t % 3.;
    let turn = ease(span(page, 2.3, 2.9));
    let (x, y) = if page < 2.3 {
        let (x, line) = scan(page / 2.3, 3.);
        (x, 0.5 + 0.5 * line)
    } else {
        (1. - 2. * turn, 0.5)
    };
    let mut pose = idle(t);
    pose.eyes = gaze(pose.eyes, x, y);
    pose.yaw = 0.45 + 0.1 * x;
    pose.pitch = 0.08;
    // A step each half second, with a bob and a sway.
    pose.y = -bounce(t, 0.5) * 1.3;
    pose.roll = 0.05 * wave(t, 1.);
    pose.talk = (t * 2.) as i32 % 2 == 1;
    let book = Mount::new([0., -6., 12.], 0., -0.85, 0., 1.2).held();
    let mut scene = Scene::new(pose).with(book.put(&BOOK, [0., 0., 0.], 0., 0., 0.));
    if turn > 0. && turn < 1. {
        // The page turns over its spine, from the right page to the left.
        let page = book.put(&PAGE, [0., -5., 0.6], -turn * PI, 0., 0.);
        scene = scene.with(page);
    }
    scene.pace = PACE;
    scene
}

/// A scroll unrolls beside it; it reads to the end, and the scroll snaps shut.
fn scroll(t: f64, f: &Figure) -> Scene {
    let open = if t < 4.8 {
        ease_out(span(t, 0.3, 1.1))
    } else {
        1. - ease_in(span(t, 4.8, 5.1))
    };
    // The bottom rod overshoots and bounces once.
    let settle = span(t, 1.1, 1.7);
    let length = 32. * open + 3. * (settle * PI).sin() * (1. - settle);
    let top = f.top - 11.;
    let sheet = Mount::new([21., top, 2.], -0.35, 0., 0., 1.);
    let mut scene = Scene::new(Default::default());
    for k in 0..8 {
        if 4. * k as f64 + 2. > length {
            break;
        }
        let strip = match k {
            0 => &*SCROLL_TITLE,
            _ if random(k, 3.) < 0.4 => &*SCROLL_SHORT,
            _ => &*SCROLL_LONG,
        };
        scene = scene.with(sheet.put(strip, [0., 1. + 4. * k as f64, 0.], 0., 0., 0.));
    }
    scene = scene
        .with(sheet.put(&SCROLL_ROD, [0., 0., 1.], 0., 0., 0.))
        .with(sheet.put(&SCROLL_ROD, [0., length + 2., 1.], 0., 0., 0.));
    // It reads eight lines, from the top down, from 1.3 s to 4.7 s.
    let mut pose = idle(t);
    pose.x = -8.;
    pose.yaw = 0.35;
    let reading = span(t, 1.3, 4.7);
    let (sweep, line) = scan(reading, 8.);
    pose.eyes = gaze(pose.eyes, 0.75 + 0.25 * sweep, lerp(-0.9, 1., line));
    pose.roll = 0.06 * line;
    let (y, squash) = jump(span(t, 4.85, 5.45), 7.);
    pose.y = y;
    pose.squash += squash;
    if (4.85..5.35).contains(&t) {
        pose.eyes = Eyes::Wide;
    } else if (5.35..5.9).contains(&t) {
        pose.eyes = Eyes::Happy;
    }
    scene.pose = pose;
    scene
}

/// Reading glasses slide down its face; it twitches, and they jump back up.
fn glasses(t: f64, f: &Figure) -> Scene {
    let slip = 5. * ease_in(span(t, 0.6, 3.7)) * (1. - ease_out(span(t, 3.85, 4.05)));
    let (y, squash) = jump(span(t, 3.75, 4.3), 4.);
    let mut pose = idle(t);
    pose.y = y;
    pose.squash += squash;
    pose.yaw = 0.15;
    let (x, line) = scan(span(t % 3., 0., 3.), 4.);
    pose.eyes = if (1.8..3.75).contains(&t) {
        Eyes::Focused
    } else if (3.75..3.9).contains(&t) {
        Eyes::Closed
    } else if (3.9..4.4).contains(&t) {
        Eyes::Wide
    } else {
        gaze(pose.eyes, 0.5 + 0.4 * x, 0.6 + 0.3 * line)
    };
    let paper = Mount::new([12., -5., 12.], -0.45, -0.5, 0.15, 0.95).held();
    let lens = [f.eyes_x, f.eyes + slip, f.front + 1.];
    let mut scene = Scene::new(pose)
        .with(paper.put(&SHEET, [0., -8., 0.], 0., 0., 0.))
        .with(
            place(&GLASSES)
                .at(lens[0], lens[1], lens[2])
                .roll(0.06 * slip / 5.)
                .held(),
        );
    let glint = span(t, 3.95, 4.45);
    if glint > 0. && glint < 1. {
        scene = scene.with(
            place(&SPARK)
                .at(lens[0] + 9., lens[1] - 5., lens[2] + 1.)
                .size(1.2 * (glint * PI).sin())
                .held(),
        );
    }
    scene
}

/// It reads a tablet and flicks the text up, twice a loop.
fn tablet(t: f64, _: &Figure) -> Scene {
    let flicks = [0.5, 2.];
    let scrolled: f64 = flicks
        .iter()
        .map(|&at| 6. * ease_out(span(t, at, at + 0.3)))
        .sum();
    let tap: f64 = flicks
        .iter()
        .map(|&at| (span(t, at - 0.15, at + 0.1) * PI).sin())
        .sum();
    let mut pose = idle(t);
    pose.x = -9.;
    pose.yaw = 0.45;
    pose.squash += 0.07 * tap;
    // The eyes read down the screen, and jump back up at each flick.
    let since = flicks
        .iter()
        .map(|&at| (t - at).rem_euclid(3.))
        .fold(f64::MAX, f64::min);
    pose.eyes = gaze(pose.eyes, 0.9, lerp(-0.6, 0.7, span(since, 0.3, 1.5)));
    let screen = Mount::new([20., -19., 8.], -0.35, -0.12, 0.04 * tap, 1.3);
    let mut scene = Scene::new(pose).with(screen.put(&TABLET, [0., 0., 0.], 0., 0., 0.));
    // Lines repeat every four, so the text loops as it scrolls 12 px.
    let lines: [(&'static LazyLock<Prop>, f64, u32); 4] = [
        (&LINE_7, -6., 0x79c0ff),
        (&LINE_5, -6., 0xe6edf3),
        (&LINE_7, -4., 0xe6edf3),
        (&LINE_3, -4., 0x7ee787),
    ];
    for j in 0..10 {
        let y = -8. + 3. * j as f64 - scrolled;
        if !(-8.5..7.5).contains(&y) {
            continue;
        }
        let (line, x, color) = lines[j % 4];
        scene = scene.with(screen.put(line, [x, y, 0.6], 0., 0., 0.).tint(color));
    }
    scene
}

/// It sits on a stack of books and reads; the stack wobbles and settles.
fn stack(t: f64, _: &Figure) -> Scene {
    let shake = (span(t, 2.4, 4.4) * PI).sin();
    let lean = 0.07 * shake * wave(t - 2.4, 0.75);
    let colors = [0xc8524a, 0x4a78c8, 0x2bb38f, 0xe0a030];
    let turns = [0.08, -0.12, 0.15, -0.06];
    let mut scene = Scene::new(Default::default());
    let thick = 3. * 1.6;
    for k in 0..4 {
        let h = thick * k as f64;
        let tilt = lean * (1. + 0.4 * k as f64);
        scene = scene.with(
            place(&TOME)
                .at(h * tilt.sin(), -h * tilt.cos(), 0.)
                .yaw(turns[k])
                .roll(tilt)
                .size(1.6)
                .tint(colors[k]),
        );
    }
    let h = thick * 4.;
    let tilt = lean * 2.6;
    let mut pose = idle(t);
    pose.x = h * tilt.sin();
    pose.y = -h * tilt.cos();
    pose.roll = tilt * 1.4;
    pose.eyes = if shake > 0.15 {
        Eyes::Wide
    } else if (4.4..5.).contains(&t) {
        Eyes::Happy
    } else {
        let (x, line) = scan(t / 6., 6.);
        gaze(pose.eyes, x, 0.4 + 0.4 * line)
    };
    let book = Mount::new([0., -1., 13.], 0., -0.5, 0., 1.1).held();
    scene.pose = pose;
    scene.with(book.put(&BOOK, [0., 0., 0.], 0., 0., 0.).tint(0x7d4bb3))
}

/// It reads by a candle, nods off, and wakes when the flame flares.
fn candle(t: f64, f: &Figure) -> Scene {
    let drowsy = ease(span(t, 1.4, 2.4)) * (1. - ease(span(t, 3.9, 4.1)));
    let (y, squash) = jump(span(t, 4., 4.6), 6.);
    let mut pose = idle(t);
    pose.x = 6.;
    pose.yaw = -0.15;
    pose.pitch = 0.16 * drowsy + 0.03 * wave(t, 1.5) * drowsy;
    pose.y = y + 1.5 * drowsy;
    pose.squash += squash;
    // It reads from 4.6 s, across the loop's end, to 1.4 s.
    let (x, line) = scan((t + 1.4).rem_euclid(6.) / 2.8, 2.);
    pose.eyes = if (4.0..4.6).contains(&t) {
        Eyes::Wide
    } else if drowsy > 0.9 {
        Eyes::Closed
    } else if drowsy > 0.1 {
        Eyes::Focused
    } else {
        gaze(pose.eyes, x * 0.8, 0.8 + 0.2 * line)
    };
    let book = Mount::new([6., -1., 16.], 0., -1., 0., 1.3);
    let flare = (span(t, 3.9, 4.5) * PI).sin();
    let flicker = 1. + 0.1 * wave(t, 0.3) + 0.06 * wave(t, 0.5) + 0.7 * flare;
    let wick = [-26., -16., 6.];
    let mut scene = Scene::new(pose)
        .with(book.put(&BOOK, [0., 0., 0.], 0., 0., 0.).tint(0x3f6e5a))
        .with(place(&CANDLE).at(wick[0], 0., wick[2]).size(1.3))
        .with(
            place(&FLAME)
                .at(wick[0], wick[1], wick[2])
                .roll(0.12 * wave(t, 0.75))
                .size(1.2 * flicker),
        );
    if flare > 0. {
        for i in 0..4 {
            let a = i as f64 * TAU / 4. + PI / 4.;
            let r = 5. + 9. * span(t, 3.9, 4.5);
            scene = scene.with(
                place(&SPARK)
                    .at(wick[0] + a.cos() * r, wick[1] - 4. + a.sin() * r, wick[2])
                    .size(flare),
            );
        }
    }
    // Two Zs rise from the head while it sleeps.
    for i in 0..2 {
        let u = span(t, 2.3 + i as f64 * 0.6, 3.9 + i as f64 * 0.3);
        if u > 0. && u < 1. && t < 4. {
            scene = scene.with(
                place(&ZED)
                    .at(pose.x + 12. + 5. * u, f.top - 2. - 14. * u, 0.)
                    .size((0.7 + 0.3 * i as f64) * pop(u * 3.) * (1. - span(u, 0.8, 1.))),
            );
        }
    }
    scene
}

/// Speed reading: the eyes dart, and pages fly off the book to a pile.
fn speed(t: f64, f: &Figure) -> Scene {
    let mut pose = idle(t);
    let dart = (t * 8.).floor() as i32 % 2 == 0;
    pose.eyes = Eyes::look(if dart { -1. } else { 1. }, 0.6);
    pose.talk = (t * 12.).floor() as i32 % 2 == 0;
    pose.x = -12. + 0.6 * wave(t, 0.25);
    pose.yaw = 0.2;
    pose.pitch = 0.06;
    let book = Mount::new([0., -1.5, 14.], 0., -0.7, 0., 1.4).held();
    let pile = [27., 0., 6.];
    // The pile bumps as each page lands on it.
    let landed = (t / 0.375 - 2.).rem_euclid(1.);
    let mut scene = Scene::new(pose)
        .with(book.put(&BOOK, [0., 0., 0.], 0., 0., 0.).tint(0x2f8f6a))
        .with(
            place(&PILE)
                .at(pile[0], pile[1], pile[2])
                .yaw(-0.25)
                .size(1.4 + 0.08 * (1. - span(landed, 0., 0.4))),
        );
    // Eight pages a loop; each one flies for 0.75 s, from the book's right
    // page up and over to the pile.
    let start = [-6., -14., 18.];
    for i in 0..8 {
        let u = (t - i as f64 * 0.375).rem_euclid(3.) / 0.75;
        if u >= 1. {
            continue;
        }
        let x = lerp(start[0], pile[0] - 4., u);
        let y = lerp(start[1], pile[1] - 12., u) - 26. * (u * PI).sin();
        scene = scene.with(
            place(&PAGE)
                .at(x, y, lerp(start[2], pile[2], u))
                .yaw(0.5 * (u * TAU).sin())
                .roll(-u * TAU)
                .size(1.3 * pop(u * 4.)),
        );
    }
    // Steam puffs off the head.
    for i in 0..2 {
        let u = (t / 1.5 + i as f64 * 0.5).rem_euclid(1.);
        scene = scene.with(
            place(&PUFF)
                .at(-12. - 4. + 8. * i as f64, f.top - 2. - 12. * u, 0.)
                .size(0.9 * pop(u * 3.) * (1. - span(u, 0.7, 1.)))
                .tint(0xdfe5ee),
        );
    }
    scene
}

/// A folder opens, and three sheets pop out one by one to be read.
fn folder(t: f64, f: &Figure) -> Scene {
    let open = ease_out(span(t, 0.2, 0.6)) * (1. - ease_in(span(t, 4.9, 5.2)));
    let base = Mount::new([0., -1., 14.], 0., -0.25, 0., 1.);
    let mut scene = Scene::new(Default::default())
        .with(base.put(&FOLDER_BACK, [0., 0., 0.], 0., 0., 0.))
        .with(base.put(&FOLDER_FLAP, [0., 0., 2.], 0., 1.25 * open, 0.));
    let spots = [
        (-28., -38., -0.25),
        (0., f.top - 16., 0.),
        (28., -38., 0.25),
    ];
    let mut look = (0., 0.6);
    for (k, &(x, y, roll)) in spots.iter().enumerate() {
        let out = 0.7 + 0.7 * k as f64;
        let back = 4.3 + 0.15 * k as f64;
        let u = ease_out(span(t, out, out + 0.5)) * (1. - ease_in(span(t, back, back + 0.5)));
        if u <= 0. {
            continue;
        }
        let from = base.point([0., -8., 1.]);
        let bob = 1.2 * wave(t + k as f64, 2.) * u;
        scene = scene.with(
            place(&SHEET)
                .at(
                    lerp(from[0], x, u),
                    lerp(from[1], y, u) - 8. * (u * PI).sin() + bob,
                    lerp(from[2], 2., u),
                )
                .roll(roll * u)
                .size(0.8 * u.max(0.3)),
        );
        if t > out && t < out + 0.9 {
            look = (x / 28., -1.);
        }
    }
    let (y, squash) = jump(span(t, 5.15, 5.75), 6.);
    let mut pose = idle(t);
    pose.y = y;
    pose.squash += squash;
    if (2.9..4.3).contains(&t) {
        // It reads the three sheets again, left to right.
        let k = span(t, 2.9, 4.3);
        look = (lerp(-1., 1., k), -0.7 - 0.3 * (k * PI).sin());
    }
    pose.eyes = if t > 5.1 && t < 5.9 {
        Eyes::Happy
    } else {
        gaze(pose.eyes, look.0, look.1)
    };
    pose.yaw = 0.25 * look.0;
    scene.pose = pose;
    scene
}

/// It hides behind a giant book and peeks over it and round its side.
fn peek(t: f64, f: &Figure) -> Scene {
    // Over the top: the eyes clear the book's edge.
    let rise = f.eyes + 42.;
    let up = ease_out(span(t, 0.6, 0.95)) * (1. - ease_in(span(t, 2., 2.3)));
    let side = ease(span(t, 2.5, 2.9)) * (1. - ease(span(t, 3.9, 4.3)));
    let (high, squash) = hop(span(t, 4.5, 5.4));
    let mut pose = idle(t);
    pose.y = -rise * up - (f.top + 52.) * high;
    pose.squash += squash;
    // Round the side: it stays behind the book and leans out.
    pose.x = 13. * side;
    pose.z = -4. * side;
    pose.roll = 0.38 * side;
    pose.eyes = if up > 0.5 {
        let glance = if t < 1.5 { -1. } else { 1. };
        gaze(pose.eyes, glance, 0.)
    } else if side > 0.5 {
        if t < 3.4 {
            gaze(pose.eyes, -1., 0.2)
        } else {
            Eyes::Happy
        }
    } else if high > 0.05 {
        Eyes::Stars
    } else {
        pose.eyes
    };
    let rustle = 0.03 * wave(t, 1.5) * (1. - up) * (1. - side);
    Scene::new(pose)
        .with(
            place(&COVER_LEFT)
                .at(0., 0., 13.)
                .yaw(-0.25 + rustle)
                .size(1.3),
        )
        .with(
            place(&COVER_RIGHT)
                .at(0., 0., 13.)
                .yaw(0.25 - rustle)
                .size(1.3),
        )
}

/// A bookworm pops out of the book; they stare, smile, and it dives back.
fn worm(t: f64, _: &Figure) -> Scene {
    let book = Mount::new([21., 0., 8.], -0.35, -0.95, 0., 1.7);
    let gutter = book.point([0., -5., 1.]);
    let out = ease_out(span(t, 0.8, 1.4)) * (1. - ease_in(span(t, 4.4, 4.9)));
    let length = 25. * out;
    let sway = (span(t, 2.6, 4.4) * PI).sin();
    // The body curls toward the mascot, more as it sways.
    let bend = 0.05 + 0.04 * sway * wave(t - 2.6, 0.9);
    let mut scene = Scene::new(Default::default())
        .with(book.put(&BOOK, [0., 0., 0.], 0., 0., 0.).tint(0x5b6fd6));
    let point = |s: f64| {
        let (mut x, mut y) = (gutter[0], gutter[1]);
        for i in 0..(s / 0.5).ceil() as usize {
            let a = -PI / 2. - bend * i as f64 * 0.5;
            x += a.cos() * 0.5;
            y += a.sin() * 0.5;
        }
        (x, y)
    };
    // Segments from the tail to the head, so the head draws last.
    for k in (0..6).rev() {
        let s = length - 4.2 * k as f64;
        if s < 1.5 {
            continue;
        }
        let (x, y) = point(s);
        let wiggle = 1.4 * wave(t - k as f64 * 0.12, 0.75) * span(s, 1.5, 8.);
        let item = if k == 0 {
            let look = if t < 2.6 {
                0.6 * wave(t - 1.4, 1.2)
            } else {
                -0.5
            };
            place(&WORM_HEAD)
                .at(x + wiggle, y, gutter[2])
                .yaw(look)
                .size(1.2)
        } else {
            place(&WORM_BODY).at(x + wiggle, y, gutter[2] - 0.5 * k as f64)
        };
        scene = scene.with(item);
    }
    let startle = span(t, 1., 1.25) * (1. - span(t, 2.4, 2.8));
    let mut pose = idle(t);
    pose.x = -12. - 3. * startle;
    pose.yaw = 0.4;
    pose.roll = -0.14 * startle;
    pose.y = -2.5 * bounce(t - 2.6, 0.45) * sway;
    pose.eyes = if (1.0..1.5).contains(&t) {
        Eyes::Wide
    } else if (1.5..2.6).contains(&t) {
        gaze(pose.eyes, 1., -0.7)
    } else if sway > 0.1 {
        Eyes::Happy
    } else {
        // It reads from 5 s, across the loop's end, to 0.9 s.
        let (x, line) = scan((t + 1.).rem_euclid(6.) / 1.9, 2.);
        gaze(pose.eyes, 0.4 + 0.5 * x, 0.5 + 0.4 * line)
    };
    scene.pose = pose;
    scene
}

/// A turn as a 3 × 3 matrix: rows times a column point.
type Turn = [[f64; 3]; 3];

/// Two turns one after the other: `b` first, then `a`.
fn times(a: &Turn, b: &Turn) -> Turn {
    let mut o = [[0.; 3]; 3];
    for (r, row) in o.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    o
}

/// The turn of an item with `yaw`, `pitch` and `roll`: roll first, yaw last.
fn turn(yaw: f64, pitch: f64, roll: f64) -> Turn {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();
    let y = [[cy, 0., sy], [0., 1., 0.], [-sy, 0., cy]];
    let x = [[1., 0., 0.], [0., cp, sp], [0., -sp, cp]];
    let z = [[cr, -sr, 0.], [sr, cr, 0.], [0., 0., 1.]];
    times(&y, &times(&x, &z))
}

/// A tilted base that carries props: a book's pages, a screen. Points on it
/// are in its own pixels, before its size.
#[derive(Clone, Copy)]
struct Mount {
    at: [f64; 3],
    turn: Turn,
    size: f64,
    held: bool,
}

impl Mount {
    fn new(at: [f64; 3], yaw: f64, pitch: f64, roll: f64, size: f64) -> Self {
        Self {
            at,
            turn: turn(yaw, pitch, roll),
            size,
            held: false,
        }
    }

    /// The mount moves with the mascot.
    fn held(self) -> Self {
        Self { held: true, ..self }
    }

    /// A point on the mount, on the stage.
    fn point(&self, local: [f64; 3]) -> [f64; 3] {
        let m = &self.turn;
        let p = local.map(|v| v * self.size);
        [0, 1, 2].map(|r| self.at[r] + m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2])
    }

    /// `prop` at `local` on the mount, turned within it.
    fn put(&self, prop: &'static Prop, local: [f64; 3], yaw: f64, pitch: f64, roll: f64) -> Item {
        let [x, y, z] = self.point(local);
        let m = times(&self.turn, &turn(yaw, pitch, roll));
        let item = place(prop)
            .at(x, y, z)
            .yaw(m[0][2].atan2(m[2][2]))
            .pitch(m[1][2].clamp(-1., 1.).asin())
            .roll(m[1][0].atan2(m[1][1]))
            .size(self.size);
        if self.held { item.held() } else { item }
    }
}

const PARCHMENT: u32 = 0xf3e2b3;
const PAPER: u32 = 0xf4f1e8;

/// A scroll's wooden rod along x, 23 wide with gold knobs; its origin is
/// its middle.
static SCROLL_ROD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xa8693e), Ink::Fixed(0xe2b049)]);
    k.rod([-8., 0., 0.], [8., 0., 0.], 1.5, 0);
    k.ball([-10., 0., 0.], 1.9, 1);
    k.ball([10., 0., 0.], 1.9, 1);
    k.build(1., [0., 0., 0.])
});

/// A band of a scroll's paper, 15 wide and 4 high, with one line of text
/// from `from` to `to`; its origin is the middle of its top.
fn scroll_band(from: i32, to: i32, ink: u32) -> Prop {
    let mut k = Kit::new(&[Ink::Fixed(PARCHMENT), Ink::Fixed(ink)]);
    k.block([-7, 0, 0], [7, 3, 0], 0);
    k.block([from, 2, 0], [to, 2, 0], 1);
    k.build(1., [0., 0., 0.])
}

static SCROLL_TITLE: LazyLock<Prop> = LazyLock::new(|| scroll_band(-3, 3, 0xc0392b));
static SCROLL_LONG: LazyLock<Prop> = LazyLock::new(|| scroll_band(-5, 5, 0x7a5c3e));
static SCROLL_SHORT: LazyLock<Prop> = LazyLock::new(|| scroll_band(-5, 1, 0x7a5c3e));

/// Round glasses, 24 wide, facing the viewer; the origin is the bridge.
static GLASSES: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x2c2a33)]);
    for x in [-7., 7.] {
        k.ring([x, 0., 0.], Axis::Z, 5., 3.4, 0.5, 0);
    }
    k.block([-2, -1, 0], [2, -1, 0], 0);
    k.build(1., [0., 0., 0.])
});

/// A tablet, 17 wide and 23 high, its screen to the viewer; its origin is
/// its middle. The screen runs from y -9 to 8.
static TABLET: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x2a2f3a),
        Ink::Glow(0x15233a),
        Ink::Fixed(0x59606e),
    ]);
    k.block([-8, -11, -1], [8, 11, 0], 0);
    k.block([-7, -9, 0], [7, 8, 0], 1);
    k.dot([0, 10, 0], 2);
    k.build(1., [0., 0., 0.])
});

/// A candle in a brass dish, 13 across and 16 high; its origin is the
/// middle of the dish's bottom.
static CANDLE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf4ead2),
        Ink::Fixed(0xd9a441),
        Ink::Fixed(0x2f2a26),
    ]);
    k.disc([0., -6., 0.], Axis::Y, 2.6, 4.5, 0);
    k.disc([0., -0.5, 0.], Axis::Y, 5., 0.5, 1);
    k.ring([6., -2., 0.], Axis::Z, 2.2, 1.1, 0.5, 1);
    k.block([0, -12, 0], [0, -11, 0], 2);
    k.build(1.3, [0., 0., 0.])
});

/// A flame, 5 wide and 8 high, that gives light; its origin is its foot.
static FLAME: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Glow(0xff9f2e), Ink::Glow(0xfff1a8)]);
    k.drawing(
        &[
            "..#..", "..#..", ".###.", ".#o#.", "##o##", "#ooo#", "#ooo#", ".###.",
        ],
        [0, 0, 0],
        1,
        |ch| Some(if ch == 'o' { 1 } else { 0 }),
    );
    k.build(1., [2., 7., 0.])
});

/// A pile of loose paper, 11 wide and 7 high; its origin is the middle of
/// its bottom.
static PILE: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(PAPER), Ink::Fixed(0xb9b3a3)]);
    // Sheets a little askew, one on another.
    for (y, dx) in [
        (-1, 0),
        (-2, 1),
        (-3, 0),
        (-4, -1),
        (-5, 0),
        (-6, 1),
        (-7, 0),
    ] {
        k.block(
            [-5 + dx, y, -4],
            [5 + dx, y, 4],
            if y % 2 == 0 { 1 } else { 0 },
        );
    }
    k.paint(0, |[_, _, z]| z.abs() < 4);
    k.build(1., [0., 0., 0.])
});

/// A folder's back, 20 wide and 17 high with a tab; its origin is the
/// middle of its bottom.
static FOLDER_BACK: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0xd9a85a), Ink::Fixed(PAPER)]);
    k.block([-10, -14, -1], [9, 0, -1], 0);
    k.block([-9, -16, -1], [-3, -15, -1], 0);
    // Sheets stick out of the folder.
    k.block([-8, -13, 0], [7, -1, 0], 1);
    k.build(1., [-0.5, 0., 0.])
});

/// A folder's front flap, 20 wide and 12 high with a label; its origin is
/// the hinge at its bottom, so a pitch opens it.
static FOLDER_FLAP: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0xf0c46e),
        Ink::Fixed(0xfbfaf6),
        Ink::Fixed(0x8a8f99),
    ]);
    k.block([-10, -11, 0], [9, 0, 0], 0);
    k.block([-6, -9, 1], [1, -5, 1], 1);
    k.block([-5, -7, 2], [0, -7, 2], 2);
    k.build(1., [-0.5, 0., 0.])
});

/// One half of a giant book, held open, seen from the outside: the cover,
/// 16 wide and 30 high, with the pages behind it. `side` is 1 for the
/// front cover (to the right) and -1 for the back cover. The origin is the
/// foot of the spine.
fn cover(side: i32) -> Prop {
    let mut k = Kit::new(&[
        Ink::Fixed(0x8e3b46),
        Ink::Fixed(0xf0c75e),
        Ink::Fixed(PAPER),
    ]);
    let x = |v: i32| v * side;
    k.block([x(0), -29, 0], [x(15), 0, 0], 0);
    k.block([x(1), -29, -5], [x(14), -1, -1], 2);
    // A ribbon marks the page.
    k.block([x(1), -33, -2], [x(1), -30, -2], 1);
    // Gold bands across the spine.
    for y in [-26, -3] {
        k.block([x(0), y, 1], [x(2), y + 1, 1], 1);
    }
    if side > 0 {
        // A title on the front cover.
        k.block([4, -23, 1], [12, -21, 1], 1);
        k.block([6, -18, 1], [10, -18, 1], 1);
    } else {
        k.block([x(6), -16, 1], [x(9), -13, 1], 1);
    }
    k.build(1., [0., 0., 0.])
}

static COVER_LEFT: LazyLock<Prop> = LazyLock::new(|| cover(-1));
static COVER_RIGHT: LazyLock<Prop> = LazyLock::new(|| cover(1));

/// A bookworm's body ring, 7 across.
static WORM_BODY: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[Ink::Fixed(0x8fd16a)]);
    k.ball([0., 0., 0.], 3.1, 0);
    k.build(1., [0., 0., 0.])
});

/// A bookworm's head, 9 across, with eyes and pink cheeks on its front.
static WORM_HEAD: LazyLock<Prop> = LazyLock::new(|| {
    let mut k = Kit::new(&[
        Ink::Fixed(0x8fd16a),
        Ink::Fixed(0x1d2326),
        Ink::Fixed(0xff8fa3),
    ]);
    k.ball([0., 0., 0.], 4., 0);
    for x in [-2, 2] {
        k.block([x, -1, 4], [x, 0, 4], 1);
        k.dot([x + x / 2, 1, 3], 2);
    }
    k.build(1., [0., 0., 0.])
});
