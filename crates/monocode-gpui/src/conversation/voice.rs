//! Voice dictation in the composer (see [`crate::voice`]).
//!
//! ⌥Space down starts to listen at once, so the first word is not lost.
//! Held past [`voice::HOLD`], it talks until the key comes up, and the
//! words stay for Enter (or go, with "Send when I release" on). A shorter
//! press listens hands-free until the next press, which sends the prompt
//! when the dictation has three words or more. The mic button listens
//! hands-free too; a second click stops and keeps the words.
//!
//! Esc cancels and puts the prompt back. Typing, a send, the window going
//! to the back, ten minutes, or a minute with no new words ends it.
use super::*;
use crate::voice::{self, Heard, Problem, ui::Meter};
use gpui::{App, Task};
use std::rc::Rc;
use std::time::Duration;

/// `a` and `b` with a space between them, when both have words.
fn join(a: &str, b: &str) -> String {
    match (a.trim(), b.trim()) {
        ("", b) => b.to_owned(),
        (a, "") => a.to_owned(),
        (a, b) => format!("{a} {b}"),
    }
}

/// The app's clock: the window's in the app, and one the tests move.
fn clock(cx: &App) -> Instant {
    cx.background_executor().now()
}

/// How a dictation listens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// While the user holds ⌥Space.
    Hold,
    /// Until the next press.
    HandsFree,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The user answers the permission prompts.
    Asking,
    Listening,
    /// The microphone stopped; the last words are on their way.
    Finishing {
        send: bool,
        since: Instant,
    },
}

/// The dictation that fills the composer.
pub(crate) struct Dictation {
    mode: Mode,
    phase: Phase,
    ear: Box<dyn voice::Ear>,
    /// When ⌥Space went down, for a hold or a tap.
    pressed: Instant,
    /// The words so far, the words before the last change, and when they
    /// changed. The words are the earlier passages (`earlier`) and the
    /// recognizer's current passage (`passage`).
    words: String,
    previous: String,
    changed: Instant,
    earlier: String,
    passage: String,
    /// All the words show solid.
    settled: bool,
    /// The microphone gave a sound.
    heard_sound: bool,
    pub(crate) meter: Rc<Meter>,
    strip: Entity<voice::ui::VoiceStrip>,
    glow: Entity<voice::ui::VoiceGlow>,
    _heard: Task<()>,
    _tick: Task<()>,
}

impl Conversation {
    /// The composer can take dictation: the engine and the setting allow it.
    pub(crate) fn voice_available(&self, cx: &App) -> bool {
        (voice::engine(cx).available)()
            && !cx
                .try_global::<crate::settings::Preferences>()
                .is_some_and(|p| !p.voice_dictation)
    }

    /// The mascot, the strip and the glow read this while a dictation runs.
    pub(crate) fn voice_meter(&self) -> Option<Rc<Meter>> {
        self.voice.as_ref().map(|v| v.meter.clone())
    }

    fn voice_hint(mode: Mode, phase: Phase) -> &'static str {
        match (phase, mode) {
            (Phase::Asking, _) => "Allow the microphone and speech recognition",
            (Phase::Finishing { .. }, _) => "Finishing…",
            (_, Mode::Hold) => "Release to finish · Esc to cancel",
            (_, Mode::HandsFree) => "⌥Space to send · Esc to cancel",
        }
    }

    fn update_voice_hint(&self) {
        if let Some(v) = &self.voice {
            v.meter.set_hint(Self::voice_hint(v.mode, v.phase));
        }
    }

    /// Starts to listen.
    pub(crate) fn start_voice(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        if self.voice.is_some() || !self.voice_available(cx) {
            return;
        }
        let branch = self.git.as_ref().and_then(|git| git.current.clone());
        let options = voice::Options {
            hints: voice::hints(&self.summary.cwd, branch.as_deref()),
        };
        let listening = match (voice::engine(cx).listen)(options) {
            Ok(listening) => listening,
            Err(problem) => {
                self.voice_problem(problem, cx);
                return;
            }
        };
        self.voice_notice = None;
        window.focus(&self.input.focus_handle(cx), cx);
        self.input.update(cx, |input, cx| input.begin_voice(cx));
        let now = clock(cx);
        let meter = Rc::new(Meter::default());
        let phase = if listening.asking {
            Phase::Asking
        } else {
            meter.started.set(Some(now));
            Phase::Listening
        };
        meter.set_hint(Self::voice_hint(mode, phase));
        let heard = listening.heard;
        let heard_task = cx.spawn(async move |this, cx| {
            while let Ok(heard) = heard.recv().await {
                if this
                    .update(cx, |this, cx| this.on_heard(heard, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let tick_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                if this.update(cx, |this, cx| this.voice_tick(cx)).is_err() {
                    break;
                }
            }
        });
        let strip = cx.new(|_| voice::ui::VoiceStrip::new(meter.clone()));
        let glow = cx.new(|_| voice::ui::VoiceGlow::new(meter.clone(), COMPOSER_RADIUS));
        self.voice = Some(Dictation {
            mode,
            phase,
            ear: listening.ear,
            pressed: now,
            words: String::new(),
            previous: String::new(),
            changed: now,
            earlier: String::new(),
            passage: String::new(),
            settled: true,
            heard_sound: false,
            meter,
            strip,
            glow,
            _heard: heard_task,
            _tick: tick_task,
        });
        self.voice_heard = None;
        self.sync_stage(cx);
        cx.notify();
    }

    fn on_heard(&mut self, heard: Heard, cx: &mut Context<Self>) {
        let now = clock(cx);
        let Some(v) = &mut self.voice else { return };
        match heard {
            Heard::Allowed => {
                if v.phase == Phase::Asking {
                    v.phase = Phase::Listening;
                    v.changed = now;
                    v.meter.started.set(Some(now));
                    v.ear.resume();
                    self.update_voice_hint();
                }
            }
            Heard::Level(level) => {
                v.meter.hear(level);
                v.heard_sound |= level > 0.;
            }
            Heard::Words { text, last } => {
                // After a pause, Apple's recognizer can start a new passage
                // and send only its words. The earlier words stay.
                let restarted = !v.passage.is_empty()
                    && !text.is_empty()
                    && now - v.changed >= Duration::from_secs(1)
                    && voice::settled(&v.passage, &text) == 0
                    && !v.passage.starts_with(&text)
                    && !text.starts_with(v.passage.as_str());
                if restarted {
                    let passage = std::mem::take(&mut v.passage);
                    v.earlier = join(&v.earlier, &passage);
                }
                v.passage = text;
                let text = join(&v.earlier, &v.passage);
                if text != v.words {
                    v.previous = std::mem::replace(&mut v.words, text);
                    v.changed = now;
                    v.settled = false;
                }
                let settled = if last {
                    v.words.len()
                } else {
                    voice::settled(&v.previous, &v.words)
                };
                let words = v.words.clone();
                self.input
                    .update(cx, |input, cx| input.set_voice_words(&words, settled, cx));
                if last {
                    self.complete_voice(cx);
                }
            }
            Heard::Failed(problem) => {
                let finishing = matches!(v.phase, Phase::Finishing { .. });
                if v.words.trim().is_empty() {
                    self.cancel_voice(cx);
                    // A tap and a tap with nothing said ends quietly.
                    if finishing {
                        return;
                    }
                } else {
                    self.complete_voice(cx);
                    if finishing {
                        return;
                    }
                }
                self.voice_problem(problem, cx);
            }
        }
    }

    /// Moves the waveform, settles quiet words, and keeps the limits.
    fn voice_tick(&mut self, cx: &mut Context<Self>) {
        let now = clock(cx);
        let Some(v) = &mut self.voice else { return };
        v.meter.step();
        let level = v.meter.level.get();
        self.input
            .update(cx, |input, cx| input.set_voice_level(level, cx));
        let Some(v) = &self.voice else { return };
        let started = v.meter.started.get();
        match v.phase {
            Phase::Finishing { since, .. } if now - since >= voice::FINISH => {
                self.complete_voice(cx);
            }
            Phase::Listening => {
                if !v.settled && now - v.changed >= voice::SETTLE {
                    let (words, all) = (v.words.clone(), v.words.len());
                    if let Some(v) = &mut self.voice {
                        v.settled = true;
                    }
                    self.input
                        .update(cx, |input, cx| input.set_voice_words(&words, all, cx));
                }
                let Some(v) = &self.voice else { return };
                if started.is_some_and(|at| now - at >= Duration::from_secs(3)) && !v.heard_sound {
                    self.cancel_voice(cx);
                    self.voice_problem(Problem::NoAudio, cx);
                } else if started.is_some_and(|at| now - at >= voice::LIMIT) {
                    self.finish_voice(false, cx);
                    self.voice_notice = Some("Dictation stopped at its 10m limit".into());
                } else if now - v.changed >= voice::QUIET {
                    self.finish_voice(false, cx);
                    self.voice_notice = Some("Dictation stopped after 1m with no new words".into());
                }
            }
            _ => {}
        }
    }

    /// Closes the microphone; the dictation ends when the last words come.
    pub(crate) fn finish_voice(&mut self, send: bool, cx: &mut Context<Self>) {
        let now = clock(cx);
        let Some(v) = &mut self.voice else { return };
        match v.phase {
            Phase::Listening => {
                v.phase = Phase::Finishing { send, since: now };
                v.ear.stop();
                self.update_voice_hint();
                cx.notify();
            }
            // Nothing was said yet.
            Phase::Asking => self.cancel_voice(cx),
            Phase::Finishing { .. } => {}
        }
    }

    /// Ends the dictation, keeps its words, and sends them if asked.
    fn complete_voice(&mut self, cx: &mut Context<Self>) {
        let Some(mut v) = self.voice.take() else {
            return;
        };
        v.ear.cancel();
        let send = matches!(v.phase, Phase::Finishing { send: true, .. });
        let words = self.input.update(cx, |input, cx| input.finish_voice(cx));
        self.voice_heard = Some(!words.is_empty());
        self.sync_stage(cx);
        cx.notify();
        if send && voice::words(&words) >= voice::SEND_WORDS {
            self.send(cx);
        }
    }

    /// Ends the dictation and puts the prompt back as it was.
    pub(crate) fn cancel_voice(&mut self, cx: &mut Context<Self>) {
        let Some(mut v) = self.voice.take() else {
            return;
        };
        v.ear.cancel();
        self.input.update(cx, |input, cx| input.cancel_voice(cx));
        self.voice_heard = Some(false);
        self.sync_stage(cx);
        cx.notify();
    }

    /// The user typed while the dictation listened: its words stay.
    pub(super) fn voice_edited(&mut self, cx: &mut Context<Self>) {
        if let Some(mut v) = self.voice.take() {
            v.ear.cancel();
            self.voice_heard = Some(true);
            self.sync_stage(cx);
            cx.notify();
        }
    }

    /// A send takes the words as they are now.
    pub(super) fn voice_before_send(&mut self, cx: &mut Context<Self>) {
        if let Some(mut v) = self.voice.take() {
            v.ear.cancel();
            self.input.update(cx, |input, cx| {
                input.finish_voice(cx);
            });
        }
        self.voice_heard = None;
    }

    fn voice_problem(&mut self, problem: Problem, cx: &mut Context<Self>) {
        self.voice_notice = Some(problem.message().into());
        self.voice_settings = problem.settings_pane();
        cx.notify();
    }

    /// The composer or the window lost focus: the dictation ends and keeps
    /// its words. Not while the user answers a permission prompt, which
    /// takes the focus.
    pub(super) fn voice_blurred(&mut self, cx: &mut Context<Self>) {
        self.voice_key = false;
        if self
            .voice
            .as_ref()
            .is_some_and(|v| v.phase != Phase::Asking)
        {
            self.finish_voice(false, cx);
        }
    }

    /// ⌥Space went down.
    pub(super) fn voice_key_down(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The key repeats while the user holds it.
        if self.voice_key {
            return;
        }
        self.voice_key = true;
        match self.voice.as_ref().map(|v| v.mode) {
            None => self.start_voice(Mode::Hold, window, cx),
            // The second press of a hands-free dictation sends it.
            Some(Mode::HandsFree) => self.finish_voice(true, cx),
            Some(Mode::Hold) => self.finish_voice(false, cx),
        }
        let now = clock(cx);
        if let Some(v) = &mut self.voice {
            v.pressed = now;
        }
    }

    /// ⌥Space came up: a short press listens on, hands-free.
    pub(super) fn voice_key_up(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.voice_key) {
            return;
        }
        let send_on_release = cx
            .try_global::<crate::settings::Preferences>()
            .is_some_and(|p| p.voice_send_on_release);
        let now = clock(cx);
        let Some(v) = &mut self.voice else { return };
        if v.mode != Mode::Hold || matches!(v.phase, Phase::Finishing { .. }) {
            return;
        }
        if now - v.pressed < voice::HOLD {
            v.mode = Mode::HandsFree;
            self.update_voice_hint();
            cx.notify();
        } else {
            self.finish_voice(send_on_release, cx);
        }
    }

    /// ⌥Space down and up, and Esc while a dictation listens.
    pub(super) fn voice_listeners<E: InteractiveElement>(element: E, cx: &mut Context<Self>) -> E {
        element
            .on_action(cx.listener(|this, _: &voice::ToggleVoice, window, cx| {
                // With dictation off, the key goes on to other uses.
                if this.voice.is_none() && !this.voice_available(cx) {
                    cx.propagate();
                    return;
                }
                this.voice_key_down(window, cx)
            }))
            // The shell takes Esc as DismissMenu before any key listener;
            // while a dictation listens, Esc cancels it and nothing else.
            .capture_action(cx.listener(|this, _: &crate::shell::DismissMenu, _, cx| {
                if this.voice.is_some() {
                    this.voice_key = false;
                    this.cancel_voice(cx);
                    cx.stop_propagation();
                }
            }))
            .capture_key_up(cx.listener(|this, event: &gpui::KeyUpEvent, _, cx| {
                if event.keystroke.key == "space" {
                    this.voice_key_up(cx);
                }
            }))
            .on_modifiers_changed(cx.listener(
                |this, event: &gpui::ModifiersChangedEvent, _, cx| {
                    if !event.modifiers.alt {
                        this.voice_key_up(cx);
                    }
                },
            ))
            .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if this.voice.is_some() && event.keystroke.key == "escape" {
                    this.voice_key = false;
                    this.cancel_voice(cx);
                    cx.stop_propagation();
                }
            }))
    }

    /// The mic button: listen hands-free, or stop and keep the words.
    pub(super) fn voice_button_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.voice.is_some() {
            self.finish_voice(false, cx);
        } else {
            self.start_voice(Mode::HandsFree, window, cx);
        }
    }

    /// The mic button beside Send, while dictation is available.
    pub(super) fn voice_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.voice_available(cx) {
            return None;
        }
        let on = self.voice.is_some();
        let accent = accent_color();
        Some(
            div()
                .id("composer-voice")
                .debug_selector(|| "composer-voice".into())
                .role(Role::Button)
                .aria_label(if on {
                    "Stop dictation"
                } else {
                    "Dictate (⌥Space): hold to talk, tap to listen hands-free"
                })
                .aria_keyshortcuts("Alt+Space")
                .aria_toggled(if on {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .group("composer-voice")
                .size(px(28.))
                .flex_shrink_0()
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(on, |d| d.bg(accent.opacity(0.18)))
                .when(!on, |d| d.hover(|s| s.bg(content(0.08))))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(|this, _, window, cx| this.voice_button_clicked(window, cx)))
                .tooltip(move |_, cx| cx.new(|_| voice::ui::VoiceTooltip { on }).into())
                .child(
                    icon("mic", 15.)
                        .text_color(if on { accent } else { content(0.55) })
                        .group_hover("composer-voice", |s| {
                            s.text_color(if on { accent } else { content(1.) })
                        }),
                )
                .into_any_element(),
        )
    }

    /// The strip that replaces the toolbar's pills while a dictation runs.
    pub(super) fn voice_strip(&self) -> Option<AnyElement> {
        let v = self.voice.as_ref()?;
        Some(
            v.strip
                .clone()
                .cached(gpui::StyleRefinement::default().absolute().inset_0())
                .into_any_element(),
        )
    }

    /// The glow around the composer box while a dictation runs.
    pub(super) fn voice_glow(&self) -> Option<AnyElement> {
        let v = self.voice.as_ref()?;
        Some(
            v.glow
                .clone()
                .cached(gpui::StyleRefinement::default().absolute().inset(px(-1.)))
                .into_any_element(),
        )
    }

    /// A problem or a stop message above the composer, until dismissed.
    pub(super) fn voice_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notice = self.voice_notice.clone()?;
        let pane = self.voice_settings;
        Some(
            div()
                .id("voice-notice")
                .debug_selector(|| "voice-notice".into())
                .role(Role::Status)
                .mb(px(6.))
                .px(px(12.))
                .py(px(8.))
                .rounded(px(10.))
                .bg(content(0.05))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.))
                .text_color(content(0.7))
                .child(icon("mic", 14.))
                .child(div().min_w_0().flex_1().child(notice))
                .children(pane.map(|pane| {
                    tool_pill("voice-open-settings", "Open System Settings")
                        .child("Open System Settings")
                        .on_click(move |_, _, cx| cx.open_url(pane))
                }))
                .child(
                    tool_pill("voice-dismiss", "Dismiss")
                        .child(icon("close", 12.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.voice_notice = None;
                            this.voice_settings = None;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }
}
