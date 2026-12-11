//! Claude Remote Control in a conversation. The Claude app and claude.ai/code
//! continue this conversation, and Claude still runs on this computer.
//!
//! The toggle works while a turn runs (through the turn's controls) and while
//! the conversation is idle (through its held process). A turn that the
//! Claude app starts arrives as a watcher notice, and this view attaches a
//! turn to it, so the transcript shows it like any other turn.
use super::*;
use crate::runtime::RemoteChange;
use monocode_core::provider::remote_control::{self as rc, Link, Notice};

/// How the sidebar and the tabs mark a conversation with Remote Control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RemoteMark {
    /// On, but the Claude app is not connected (or Claude has not answered).
    Waiting,
    Connected,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) link: Option<Link>,
    /// Claude still has to answer a request to turn it on or off.
    pub(super) pending: bool,
    pub(super) error: Option<String>,
    /// A conversation without a Claude session turns it on with its first turn.
    pub(super) on_first_turn: bool,
    /// The link card is open above the composer.
    pub(super) card: bool,
    qr: Option<(String, Arc<crate::settings::Qr>)>,
}

impl Conversation {
    /// Remote Control relays Claude sessions that run on this computer.
    pub(crate) fn remote_control_available(&self) -> bool {
        Kind::from_id(&self.summary.provider) == Kind::Claude
            && !self.is_remote()
            && self.settings.mono.is_none()
    }

    pub(crate) fn remote_control_mark(&self) -> Option<RemoteMark> {
        if !self.remote_control_available() {
            return None;
        }
        match &self.remote_control.link {
            Some(link) if link.state == "connected" => Some(RemoteMark::Connected),
            Some(_) => Some(RemoteMark::Waiting),
            None if self.remote_control.on_first_turn
                || (self.remote_control.pending && self.remote_control.card) =>
            {
                Some(RemoteMark::Waiting)
            }
            None => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn set_remote_control_link(&mut self, link: Option<Link>, cx: &mut Context<Self>) {
        self.remote_control.link = link;
        cx.emit(SessionChanged);
        cx.notify();
    }

    /// The Remote Control link of this chat while Remote Control is on.
    pub(crate) fn remote_control_link(&self) -> Option<&Link> {
        self.remote_control.link.as_ref()
    }

    pub(crate) fn remote_control_on(&self) -> bool {
        self.remote_control.link.is_some() || self.remote_control.on_first_turn
    }

    fn remote_control_name(&self) -> Option<String> {
        let title = self.summary.title.trim();
        (!title.is_empty()).then(|| title.to_owned())
    }

    /// `/remote-control` and `/rc`: no argument toggles; `on`, `off` and
    /// `status` do what they say.
    pub(super) fn remote_control_command(&mut self, argument: &str, cx: &mut Context<Self>) {
        match argument.trim().to_ascii_lowercase().as_str() {
            "" => {
                let enabled = !self.remote_control_on();
                self.set_remote_control(enabled, cx);
            }
            "on" | "start" => self.set_remote_control(true, cx),
            "off" | "stop" => self.set_remote_control(false, cx),
            "status" | "link" => {
                self.remote_control.card = true;
                cx.notify();
            }
            _ => {
                self.status = "Use /rc, /rc on, /rc off or /rc status.".into();
                cx.notify();
            }
        }
    }

    pub(super) fn set_remote_control(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if !self.remote_control_available() {
            self.status =
                "Remote Control works only in Claude conversations on this computer.".into();
            cx.notify();
            return;
        }
        if self.remote_control.pending || self.account_switching {
            return;
        }
        self.remote_control.error = None;
        self.remote_control.card = enabled;
        if self.busy {
            let sent = self.controls.as_ref().is_some_and(|controls| {
                controls
                    .send(Control {
                        id: String::new(),
                        decision: Decision::RemoteControl {
                            enabled,
                            name: self.remote_control_name(),
                        },
                    })
                    .is_ok()
            });
            if sent {
                self.remote_control.pending = true;
            } else {
                self.status = "Wait for the current turn, then try again.".into();
            }
            cx.emit(SessionChanged);
            cx.notify();
            return;
        }
        if self.summary.provider_id.is_none() {
            // Claude starts this conversation's session with the first turn.
            self.remote_control.on_first_turn = enabled;
            cx.emit(SessionChanged);
            cx.notify();
            return;
        }
        if self.stopping || !self.history_ready() {
            self.status = "Wait a moment, then try again.".into();
            cx.notify();
            return;
        }
        self.remote_control.pending = true;
        self.remote_control.on_first_turn = false;
        let summary = self.summary.clone();
        let settings = self.launch_settings(cx);
        let store = self.store.clone();
        let name = self.remote_control_name();
        let work = cx.background_executor().spawn(async move {
            crate::runtime::remote_control(summary, settings, store, enabled, name)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.remote_control.pending = false;
                match result {
                    Ok(link) => {
                        this.remote_control.link = link;
                        this.remote_control.error = None;
                    }
                    Err(error) => {
                        if enabled {
                            this.remote_control.link = None;
                        }
                        this.remote_control.error = Some(error);
                        this.remote_control.card = true;
                    }
                }
                // A turn from the Claude app can start before this reply.
                this.attach_remote_turn(cx);
                cx.emit(SessionChanged);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The first turn of a new conversation turns Remote Control on once
    /// Claude starts its session.
    pub(super) fn remote_control_with_first_turn(&mut self) {
        if !std::mem::take(&mut self.remote_control.on_first_turn) {
            return;
        }
        if let Some(controls) = &self.controls {
            let sent = controls.send(Control {
                id: String::new(),
                decision: Decision::RemoteControl {
                    enabled: true,
                    name: self.remote_control_name(),
                },
            });
            self.remote_control.pending = sent.is_ok();
        }
    }

    /// A change that the running turn reports.
    pub(super) fn apply_remote_change(&mut self, change: RemoteChange, cx: &mut Context<Self>) {
        self.remote_control.pending = false;
        match change {
            RemoteChange::Link(link) => {
                if link.is_none() && self.remote_control.link.is_some() {
                    self.remote_control.card = false;
                }
                self.remote_control.link = link;
                self.remote_control.error = None;
            }
            RemoteChange::Failed(error) => {
                self.remote_control.error = Some(error);
                self.remote_control.card = true;
            }
        }
        cx.emit(SessionChanged);
        cx.notify();
    }

    /// A notice from the watcher of this conversation's held process.
    pub(crate) fn remote_control_notice(&mut self, notice: Notice, cx: &mut Context<Self>) {
        match notice {
            Notice::Link { link, error, .. } => {
                let ended = link.is_none() && self.remote_control.link.is_some();
                self.remote_control.link = link;
                if let Some(error) = error {
                    self.remote_control.error = Some(error);
                    self.remote_control.card = ended || self.remote_control.card;
                }
                cx.emit(SessionChanged);
                cx.notify();
            }
            Notice::TurnStarted { .. } => self.attach_remote_turn(cx),
        }
    }

    /// Shows the turn that the Claude app started. A busy view checks again
    /// when its own turn ends.
    pub(super) fn attach_remote_turn(&mut self, cx: &mut Context<Self>) {
        if self.busy
            || self.stopping
            || self.account_switching
            || self.remote_control.pending
            || self.editing_last_turn.pending()
            || !rc::waiting(self.summary.id)
        {
            return;
        }
        if !self.history_ready() {
            self.defer_history_action(|this, cx| this.attach_remote_turn(cx), cx);
            return;
        }
        self.settings.usage_limit = None;
        self.attach_account(cx);
        let model_label = self.model_label();
        self.transcript
            .update(cx, |v, _| v.identity(&self.summary.provider, &model_label));
        self.begin_turn(cx);
        let generation = self.submission_generation;
        self.status = "Working…".into();
        self.cancel = Arc::new(AtomicBool::new(false));
        self.app_read_only = self.settings.plan || self.settings.access == AccessMode::ReadOnly;
        let mut settings = self.launch_settings(cx);
        settings.turn_model = Some(monocode_core::agent::TurnInfo {
            provider: self.summary.provider.clone(),
            model: model_label.to_string(),
            model_id: self
                .model_info()
                .map(|model| model.id.clone())
                .or(self.model.clone()),
            started_at: Some(monocode_core::time::now_ms()),
            ..Default::default()
        });
        let turn_model_id = settings
            .turn_model
            .as_ref()
            .and_then(|turn| turn.model_id.clone());
        let (controls, control_rx) = std::sync::mpsc::channel();
        self.controls = Some(controls);
        self.approvals.clear();
        self.questions.clear();
        let (tx, rx) = async_channel::bounded(8);
        let summary = self.summary.clone();
        let store = self.store.clone();
        let cancel = self.cancel.clone();
        cx.background_executor()
            .spawn(async move {
                crate::runtime::run_attached_turn(summary, settings, control_rx, store, cancel, tx);
            })
            .detach();
        self.consume_turn(
            rx,
            TurnContext {
                generation,
                source_provider: self.summary.provider.clone(),
                source_account: self.settings.account.id.clone(),
                worktree_message: String::new(),
                turn_model_id,
            },
            cx,
        );
        cx.emit(SessionChanged);
        cx.notify();
    }

    /// Gives the held process new settings at once, so a turn from the
    /// Claude app uses the model and access chosen here.
    pub(super) fn sync_remote_control(&mut self, cx: &mut Context<Self>) {
        if self.remote_control.link.is_none() || self.busy || self.stopping {
            return;
        }
        let summary = self.summary.clone();
        let settings = self.launch_settings(cx);
        let store = self.store.clone();
        cx.background_executor()
            .spawn(async move {
                // A difference that needs a new process waits for the next turn.
                let _ = crate::runtime::sync_remote_control(summary, settings, store);
            })
            .detach();
    }

    /// The account changes the Claude process, and a link belongs to one
    /// claude.ai account: Remote Control starts again on the new account.
    pub(super) fn restart_remote_control_for_account(&mut self, cx: &mut Context<Self>) {
        rc::forget(self.summary.id);
        if self.remote_control.link.take().is_some() {
            self.set_remote_control(true, cx);
        }
    }

    pub(super) fn remote_control_chip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.remote_control_available()
            || (!self.remote_control_on() && !self.remote_control.pending)
        {
            return None;
        }
        let state = self
            .remote_control
            .link
            .as_ref()
            .map(|link| link.state.as_str());
        let connected = state == Some("connected");
        let label = if self.remote_control.pending {
            "Remote…"
        } else {
            "Remote"
        };
        Some(
            tool_pill("composer-remote-control", "Remote Control")
                .aria_label(match state {
                    Some(state) => format!("Remote Control, {state}"),
                    None => "Remote Control, turns on with the first message".into(),
                })
                .aria_expanded(self.remote_control.card)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.remote_control.card = !this.remote_control.card;
                    cx.notify();
                }))
                .child(icon("smart-phone", 14.).text_color(if connected {
                    tint(EMERALD_400, 0.95)
                } else {
                    content(1.)
                }))
                .child(pill_label(label))
                .into_any_element(),
        )
    }

    /// The link, its QR code and the Remote Control actions.
    pub(super) fn remote_control_card(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.remote_control.card || !self.remote_control_available() {
            return None;
        }
        let link = self.remote_control.link.clone();
        if let Some(link) = &link
            && self
                .remote_control
                .qr
                .as_ref()
                .is_none_or(|(url, _)| url != &link.session_url)
        {
            self.remote_control.qr = crate::settings::qr(&link.session_url)
                .map(|qr| (link.session_url.clone(), Arc::new(qr)));
        }
        let qr = link
            .as_ref()
            .and(self.remote_control.qr.as_ref())
            .map(|(_, qr)| qr.clone());
        let (heading, detail) = match (&link, &self.remote_control.error) {
            (_, Some(error)) => ("Remote Control".to_owned(), error.clone()),
            (Some(link), None) => (
                format!("Remote Control · {}", link.state),
                "Open this conversation in the Claude app or at claude.ai/code. Claude still runs on this computer.".to_owned(),
            ),
            (None, None) if self.remote_control.on_first_turn => (
                "Remote Control".to_owned(),
                "Remote Control turns on with your first message.".to_owned(),
            ),
            (None, None) if self.remote_control.pending => (
                "Remote Control".to_owned(),
                "Waiting for Claude…".to_owned(),
            ),
            (None, None) => (
                "Remote Control is off".to_owned(),
                "Use /rc to continue this conversation from the Claude app.".to_owned(),
            ),
        };
        let pending = self.remote_control.pending;
        let mut actions = div().flex().flex_wrap().items_center().gap(px(6.));
        if let Some(link) = &link {
            let open = link.session_url.clone();
            let copy = link.session_url.clone();
            actions = actions
                .child(
                    tool_pill("remote-control-open", "Open in browser")
                        .child(icon("external-link", 13.))
                        .child(pill_label("Open"))
                        .on_click(move |_, _, cx| cx.open_url(&open)),
                )
                .child(
                    tool_pill("remote-control-copy", "Copy link")
                        .child(icon("response-copy", 13.))
                        .child(pill_label("Copy link"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()));
                            this.status = "Remote Control link copied.".into();
                            cx.notify();
                        })),
                );
        }
        let on = self.remote_control_on();
        actions = actions.child(
            tool_pill(
                "remote-control-toggle",
                if on {
                    "Turn off Remote Control"
                } else {
                    "Turn on Remote Control"
                },
            )
            .when(pending, |d| d.opacity(0.45))
            .child(pill_label(if on { "Turn off" } else { "Turn on" }))
            .when(!pending, |d| {
                d.on_click(cx.listener(move |this, _, _, cx| this.set_remote_control(!on, cx)))
            }),
        );
        Some(
            div()
                .id("remote-control-card")
                .debug_selector(|| "remote-control-card".into())
                .role(Role::Status)
                .aria_label(SharedString::from(heading.clone()))
                .mb(px(6.))
                .p(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(content(0.1))
                .bg(content(0.04))
                .flex()
                .gap(px(12.))
                .text_size(px(12.))
                .line_height(px(16.))
                .children(qr.map(|qr| {
                    div()
                        .flex_shrink_0()
                        .size(px(96.))
                        .rounded(px(6.))
                        .bg(gpui::rgb(0xffffff))
                        .child(crate::settings::qr_canvas(qr))
                }))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(icon("smart-phone", 14.).text_color(content(0.7)))
                                .child(
                                    div()
                                        .flex_1()
                                        .text_color(content(0.9))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .child(heading),
                                )
                                .child(
                                    div()
                                        .id("remote-control-close")
                                        .role(Role::Button)
                                        .aria_label("Close")
                                        .cursor_pointer()
                                        .child(icon("close", 14.).text_color(content(0.55)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.remote_control.card = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(div().text_color(content(0.6)).child(detail))
                        .children(link.as_ref().map(|link| {
                            div()
                                .truncate()
                                .text_color(content(0.45))
                                .child(link.session_url.clone())
                        }))
                        .child(actions),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, WindowHandle};
    use monocode_core::store::Store;
    use std::sync::Mutex;

    fn conversation(cx: &mut TestAppContext, provider: &str) -> WindowHandle<Conversation> {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create(provider, "/missing/remote-control").unwrap();
        cx.update(|cx| {
            input::bind(cx);
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                    view.loaded = true;
                    view
                })
            })
            .unwrap()
        })
    }

    fn command(view: &mut Conversation, text: &str, cx: &mut Context<Conversation>) -> bool {
        view.input
            .update(cx, |input, cx| input.set_text(text.into(), cx));
        view.handle_local_command(cx)
    }

    #[gpui::test]
    fn rc_waits_for_the_first_turn_of_a_new_claude_conversation(cx: &mut TestAppContext) {
        let window = conversation(cx, "claude");
        window
            .update(cx, |view, _, cx| {
                assert!(view.remote_control_chip(cx).is_none());
                assert!(command(view, "/rc", cx));
                assert!(
                    view.input.read(cx).content.is_empty(),
                    "the command is used"
                );
                assert!(view.remote_control.on_first_turn);
                assert!(view.remote_control_on());
                assert!(view.remote_control_chip(cx).is_some());
                // The first turn sends the request through its controls.
                let (send, receive) = std::sync::mpsc::channel();
                view.controls = Some(send);
                view.remote_control_with_first_turn();
                let control = receive.try_recv().unwrap();
                assert!(matches!(
                    control.decision,
                    Decision::RemoteControl { enabled: true, .. }
                ));
                assert!(view.remote_control.pending);
                assert!(!view.remote_control.on_first_turn);
                view.apply_remote_change(
                    RemoteChange::Link(Some(Link {
                        session_url: "https://claude.ai/code/session_1".into(),
                        bridge_session_id: "cse_1".into(),
                        state: "connected".into(),
                    })),
                    cx,
                );
                assert!(!view.remote_control.pending);
                assert!(view.remote_control_on());
            })
            .unwrap();
    }

    #[gpui::test]
    fn rc_during_a_turn_uses_the_turn_controls(cx: &mut TestAppContext) {
        let window = conversation(cx, "claude");
        window
            .update(cx, |view, _, cx| {
                let (send, receive) = std::sync::mpsc::channel();
                view.busy = true;
                view.controls = Some(send);
                view.summary.title = "fix login bug".into();
                assert!(command(view, "/remote-control on", cx));
                let control = receive.try_recv().unwrap();
                let Decision::RemoteControl { enabled, name } = control.decision else {
                    panic!("expected a Remote Control request");
                };
                assert!(enabled);
                assert_eq!(name.as_deref(), Some("fix login bug"));
                assert!(view.remote_control.pending);
                view.apply_remote_change(
                    RemoteChange::Failed("Remote Control requires a claude.ai subscription".into()),
                    cx,
                );
                assert!(!view.remote_control.pending);
                assert!(!view.remote_control_on());
                assert!(view.remote_control.card, "the card shows the reason");
            })
            .unwrap();
    }

    #[gpui::test]
    fn rc_is_only_for_claude(cx: &mut TestAppContext) {
        let window = conversation(cx, "codex");
        window
            .update(cx, |view, _, cx| {
                assert!(command(view, "/rc", cx));
                assert!(!view.remote_control_on());
                assert!(view.status.contains("only in Claude"));
                assert!(!command(view, "/rcx", cx), "another word is a prompt");
            })
            .unwrap();
    }
}
