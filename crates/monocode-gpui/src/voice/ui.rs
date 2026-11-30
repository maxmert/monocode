//! What a dictation shows in the composer: a strip in the toolbar (a red
//! dot, a live waveform, the time and a hint) and a glow around the box
//! that breathes with the voice. Both are small views, mounted cached, so
//! the shared clock redraws only them, not the conversation.
use crate::theme::*;
use gpui::{
    BoxShadow, Context, Hsla, IntoElement, Render, SharedString, Window, div, point, prelude::*,
    px, rgb,
};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Instant;

/// Bars in the waveform.
const BARS: usize = 28;

/// A dictation's live state, shared by the composer, the strip, the glow
/// and the mascot.
#[derive(Default)]
pub(crate) struct Meter {
    /// The voice level, smoothed, 0 to 1.
    pub level: Cell<f32>,
    /// The last levels, oldest first, one for each bar.
    pub history: RefCell<VecDeque<f32>>,
    /// When the microphone opened (none while the user answers a prompt).
    pub started: Cell<Option<Instant>>,
    /// The hint beside the time.
    pub hint: RefCell<SharedString>,
}

impl Meter {
    /// Takes a level from the microphone: the meter rises fast and falls
    /// slowly, as a VU meter does.
    pub(crate) fn hear(&self, level: f32) {
        let old = self.level.get();
        let k = if level > old { 0.5 } else { 0.12 };
        self.level.set(old + (level - old) * k);
    }

    /// Moves the waveform on by one bar.
    pub(crate) fn step(&self) {
        let mut history = self.history.borrow_mut();
        history.push_back(self.level.get());
        while history.len() > BARS {
            history.pop_front();
        }
    }

    pub(crate) fn set_hint(&self, hint: impl Into<SharedString>) {
        *self.hint.borrow_mut() = hint.into();
    }
}

/// `m:ss` for `seconds`.
fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The red of the recording dot.
fn red() -> Hsla {
    rgb(0xff4d5e).into()
}

/// The strip that takes the toolbar's place while a dictation listens.
pub(crate) struct VoiceStrip {
    meter: Rc<Meter>,
}

impl VoiceStrip {
    pub(crate) fn new(meter: Rc<Meter>) -> Self {
        Self { meter }
    }
}

impl Render for VoiceStrip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let still = cx.reduce_motion();
        if !still {
            crate::pulse::request(crate::pulse::Rate::Smooth, window, cx);
        }
        let t = crate::pulse::elapsed(cx).as_secs_f32();
        let listening = self.meter.started.get();
        let history = self.meter.history.borrow();
        let bars = (0..BARS).map(|i| {
            // The newest bar is on the right; missing ones are flat.
            let level = history
                .len()
                .checked_sub(BARS - i)
                .and_then(|at| history.get(at))
                .copied()
                .unwrap_or(0.);
            let level = if still { 0.3 } else { level };
            let tall = 2. + 14. * level;
            div()
                .w(px(2.))
                .h(px(tall))
                .rounded(px(1.))
                .bg(accent_color().opacity(0.35 + 0.65 * level))
        });
        let dot = 0.55 + 0.45 * (t * std::f32::consts::TAU / 1.4).sin().abs();
        let now = cx.background_executor().now();
        let time = listening.map(|at| clock(now.saturating_duration_since(at).as_secs()));
        div()
            .id("voice-strip")
            .debug_selector(|| "voice-strip".into())
            .size_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(4.))
            .text_size(px(12.))
            .child(
                div()
                    .size(px(7.))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(red().opacity(if still || listening.is_none() {
                        1.
                    } else {
                        dot
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .h(px(18.))
                    .children(bars),
            )
            .children(time.map(|time| {
                div()
                    .flex_shrink_0()
                    .text_color(content(0.75))
                    .font_family(crate::fonts::mono())
                    .child(time)
            }))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(content(0.45))
                    .child(self.meter.hint.borrow().clone()),
            )
    }
}

/// The glow around the composer box while a dictation listens.
pub(crate) struct VoiceGlow {
    meter: Rc<Meter>,
    radius: f32,
}

impl VoiceGlow {
    pub(crate) fn new(meter: Rc<Meter>, radius: f32) -> Self {
        Self { meter, radius }
    }
}

impl Render for VoiceGlow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let still = cx.reduce_motion();
        if !still {
            crate::pulse::request(crate::pulse::Rate::Smooth, window, cx);
        }
        let level = if still { 0.4 } else { self.meter.level.get() };
        let t = crate::pulse::elapsed(cx).as_secs_f32();
        // A slow breath under the voice, so the glow lives while it waits.
        let breath = if still {
            0.5
        } else {
            0.5 + 0.5 * (t * std::f32::consts::TAU / 2.6).sin()
        };
        let accent = accent_color();
        div()
            .debug_selector(|| "voice-glow".into())
            .size_full()
            .rounded(px(self.radius))
            .border_1()
            .border_color(accent.opacity(0.45 + 0.4 * level.max(0.25 * breath)))
            .shadow(vec![BoxShadow {
                color: accent.opacity(0.18 + 0.32 * level + 0.06 * breath),
                offset: point(px(0.), px(0.)),
                blur_radius: px(8. + 18. * level + 4. * breath),
                spread_radius: px(1. + 2. * level),
                inset: false,
            }])
    }
}

/// The mic button's tooltip: what it does, and the shortcut.
pub(crate) struct VoiceTooltip {
    pub on: bool,
}

impl Render for VoiceTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (title, detail) = if self.on {
            ("Stop dictation", "Your words stay in the prompt")
        } else {
            ("Dictate", "Hold to talk · tap to listen hands-free")
        };
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(pane_fill())
            .border_1()
            .border_color(content(0.15))
            .text_size(px(12.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(content(1.))
                    .child(title)
                    .child(
                        div()
                            .px(px(5.))
                            .rounded(px(4.))
                            .bg(content(0.08))
                            .text_color(content(0.7))
                            .child("⌥Space"),
                    ),
            )
            .child(div().text_color(content(0.55)).child(detail))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_meter_rises_fast_falls_slowly_and_keeps_one_level_a_bar() {
        let meter = Meter::default();
        meter.hear(1.);
        let up = meter.level.get();
        assert!(up >= 0.5);
        meter.hear(0.);
        assert!(meter.level.get() > up * 0.8, "it falls slowly");
        for _ in 0..BARS + 5 {
            meter.step();
        }
        assert_eq!(meter.history.borrow().len(), BARS);
    }

    #[test]
    fn the_clock_shows_minutes_and_seconds() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(75), "1:15");
        assert_eq!(clock(600), "10:00");
    }
}
