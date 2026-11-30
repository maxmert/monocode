//! Acts: short looping animations of a mascot with props, about ten for
//! each thing a turn can be doing.
//!
//! An act is a function from a moment in its loop to a [`Scene`]. It plays
//! on any mascot; [`Figure`] tells it where that mascot's eyes and top are.
//! A loop is 2, 3 or 6 seconds long, so any mix of acts lines up every six
//! seconds.
use super::{Eyes, Figure, Pose, Scene};
pub(crate) use listening::is_wave;
use std::f64::consts::TAU;

mod compacting;
mod delegating;
mod done;
mod editing;
mod error;
mod listening;
mod reading;
mod running;
mod searching;
mod thinking;
mod waiting;
mod web;

/// What a turn is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum State {
    Thinking,
    Reading,
    Searching,
    Editing,
    Running,
    Web,
    Delegating,
    Waiting,
    Compacting,
    Done,
    Error,
    /// The user dictates into the composer.
    Listening,
    /// A dictation ended: act 0 when its words stay, act 1 for a cancel.
    Heard,
}

impl State {
    #[cfg(test)]
    pub(crate) const ALL: [State; 13] = [
        State::Thinking,
        State::Reading,
        State::Searching,
        State::Editing,
        State::Running,
        State::Web,
        State::Delegating,
        State::Waiting,
        State::Compacting,
        State::Done,
        State::Error,
        State::Listening,
        State::Heard,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            State::Thinking => "thinking",
            State::Reading => "reading",
            State::Searching => "searching",
            State::Editing => "editing",
            State::Running => "running",
            State::Web => "web",
            State::Delegating => "delegating",
            State::Waiting => "waiting",
            State::Compacting => "compacting",
            State::Done => "done",
            State::Error => "error",
            State::Listening => "listening",
            State::Heard => "heard",
        }
    }

    /// The acts for this state.
    pub(crate) fn acts(self) -> &'static [Act] {
        match self {
            State::Thinking => thinking::ACTS,
            State::Reading => reading::ACTS,
            State::Searching => searching::ACTS,
            State::Editing => editing::ACTS,
            State::Running => running::ACTS,
            State::Web => web::ACTS,
            State::Delegating => delegating::ACTS,
            State::Waiting => waiting::ACTS,
            State::Compacting => compacting::ACTS,
            State::Done => done::ACTS,
            State::Error => error::ACTS,
            State::Listening => listening::ACTS,
            State::Heard => listening::HEARD,
        }
    }
}

/// One looping animation.
pub(crate) struct Act {
    pub name: &'static str,
    /// The loop's length in seconds: 2, 3 or 6.
    pub length: f64,
    /// The scene at `t` seconds into the loop (0 to `length`).
    pub play: fn(t: f64, figure: &Figure) -> Scene,
}

/// `u` (0 to 1) eased in and out.
pub(crate) fn ease(u: f64) -> f64 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

/// `u` (0 to 1), fast at first and slow at the end.
pub(crate) fn ease_out(u: f64) -> f64 {
    1. - (1. - u.clamp(0., 1.)).powi(3)
}

/// `u` (0 to 1), slow at first and fast at the end.
pub(crate) fn ease_in(u: f64) -> f64 {
    u.clamp(0., 1.).powi(3)
}

/// How far `t` is from `from` to `to`, 0 to 1.
pub(crate) fn span(t: f64, from: f64, to: f64) -> f64 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

pub(crate) fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

/// A sine wave of `period` seconds, -1 to 1.
pub(crate) fn wave(t: f64, period: f64) -> f64 {
    (t / period * TAU).sin()
}

/// A bounce of `period` seconds, 0 (down) to 1 (up).
pub(crate) fn bounce(t: f64, period: f64) -> f64 {
    (t / period * TAU / 2.).sin().abs()
}

/// A size that pops in: 0 to a little over 1, then 1, as `u` goes 0 to 1.
pub(crate) fn pop(u: f64) -> f64 {
    let u = u.clamp(0., 1.);
    if u < 0.7 {
        ease_out(u / 0.7) * 1.15
    } else {
        lerp(1.15, 1., ease((u - 0.7) / 0.3))
    }
}

/// One hop as `u` goes 0 to 1: the height (0 to 1) and the squash. It
/// crouches, stretches up, and lands squashed.
pub(crate) fn hop(u: f64) -> (f64, f64) {
    let u = u.clamp(0., 1.);
    if u < 0.2 {
        (0., 0.22 * (u / 0.2 * std::f64::consts::PI).sin())
    } else if u < 0.8 {
        let air = (u - 0.2) / 0.6;
        let height = (air * std::f64::consts::PI).sin();
        (height, -0.14 * height)
    } else {
        (0., 0.22 * ((u - 0.8) / 0.2 * std::f64::consts::PI).sin())
    }
}

/// A steady pseudo-random number in [0, 1) for `i`.
pub(crate) fn random(i: usize, salt: f64) -> f64 {
    let v = (i as f64 * 12.9898 + salt * 78.233).sin() * 43758.5453;
    v - v.floor()
}

/// A short blink every `every` seconds, `at` seconds into the cycle.
pub(crate) fn blinking(t: f64, every: f64, at: f64) -> bool {
    let u = (t - at).rem_euclid(every);
    u < 0.12
}

/// The mascot at ease: breathing, and a blink every three seconds.
pub(crate) fn idle(t: f64) -> Pose {
    Pose {
        squash: 0.025 * wave(t, 2.),
        eyes: if blinking(t, 3., 1.7) {
            Eyes::Blink
        } else {
            Eyes::OPEN
        },
        ..Pose::default()
    }
}
