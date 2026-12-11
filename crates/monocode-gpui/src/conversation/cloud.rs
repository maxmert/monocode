//! A claude.ai cloud session in a chat tab. The tab reads the session's
//! transcript, keeps it current, and sends the person's messages to it. The
//! session runs where it is: in Anthropic's cloud, or with Remote Control on
//! another computer. Monocode stores nothing of it.
//!
//! Example: the project `~/code/web` lists the cloud session "Fix the login
//! page". The person opens it, and the tab reads its transcript. While the
//! session runs, the tab reads it again every 3 seconds. The person types
//! "Also fix the logout page" and sends it. `claude -p --cloud` queues the
//! message in the session, and a later read shows the new turn.
use super::*;
use monocode_core::provider::cloud_sessions::{
    self as cloud, Connection, Follow, Reader, Status, Unavailable,
};
use std::collections::HashMap;
use std::time::Duration;

/// The read interval of a tab whose session runs, waits for input, changed a
/// short time ago, or got a message a short time ago.
const FAST_READ: Duration = Duration::from_secs(3);
/// The read interval of a tab whose session is quiet.
const SLOW_READ: Duration = Duration::from_secs(15);
/// The title, branch and status are read again after this time.
const DETAILS_EVERY: Duration = Duration::from_secs(30);
/// A change or a send keeps the fast reads for this time.
const ACTIVE_FOR: Duration = Duration::from_secs(60);
/// A line about a send goes away after this time. A change of the transcript
/// removes it before.
const NOTICE_FOR: Duration = Duration::from_secs(30);
const NO_FILES: &str = "A cloud session cannot get files from this computer.";

/// A cloud session as the shell lists it, and the reader of the account that
/// listed it. Reads and sends of the tab use that account.
#[derive(Clone)]
pub(crate) struct Link {
    pub(crate) session: cloud::Session,
    pub(crate) reader: Arc<Reader>,
}

pub(super) struct State {
    link: Link,
    /// The entries read so far. A read takes them to a worker and gives them
    /// back.
    follow: Option<Follow>,
    reading: bool,
    /// When the last read ended.
    read_at: Option<Instant>,
    details_at: Option<Instant>,
    /// When a read last found a change, or a send last ended.
    active_at: Option<Instant>,
    /// The `open` value of the rows that the transcript shows now.
    shown_open: Option<bool>,
    sending: bool,
    /// The last read error. When `can_retry` is false, the clock stops the
    /// reads until the person selects Try again.
    error: Option<Unavailable>,
    /// A line about the last send.
    notice: Option<SharedString>,
    /// When `notice` goes away. `None` keeps it, as for "Sending…".
    notice_until: Option<Instant>,
    /// Why the transcript has no rows after the last read that changed it.
    /// `None` while it has rows.
    empty: Option<Empty>,
    clock: Option<gpui::Task<()>>,
}

/// Why a read of a cloud session gave no chat rows. Each case has its own
/// line in the tab, and `MONOCODE_CLOUD_DEBUG` shows the counts.
///
/// Example: a Remote Control session on the laptop "studio" has turns on
/// claude.ai, but `get_cloud_session_transcript` gives no entries for it.
/// The tab says that, and does not stay blank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Empty {
    /// The service gave no entries.
    NoEntries,
    /// The service gave this many entries, but none had the shape of a
    /// `.jsonl` line.
    Unreadable(usize),
    /// Monocode kept this many entries, but they made no chat rows.
    NoRows(usize),
}

impl Empty {
    fn of(stored: usize, kept: usize, rows: usize) -> Option<Self> {
        match (stored, kept, rows) {
            (_, _, rows) if rows > 0 => None,
            (0, _, _) => Some(Self::NoEntries),
            (stored, 0, _) => Some(Self::Unreadable(stored)),
            (_, kept, _) => Some(Self::NoRows(kept)),
        }
    }

    fn text(self, remote_control: bool) -> SharedString {
        match self {
            Self::NoEntries if remote_control => "Claude Code gives no stored turns for this Remote Control session. Open it on claude.ai, or on the computer that runs it, to see its turns.".into(),
            Self::NoEntries => "This session has no stored turns yet.".into(),
            Self::Unreadable(stored) => format!(
                "Monocode cannot show the {stored} stored entries of this session. Open it on claude.ai to see its turns."
            )
            .into(),
            Self::NoRows(_) => {
                "Monocode cannot show the turns of this session. Open it on claude.ai to see them."
                    .into()
            }
        }
    }
}

impl State {
    fn new(link: Link) -> Self {
        Self {
            link,
            follow: None,
            reading: false,
            read_at: None,
            details_at: None,
            active_at: None,
            shown_open: None,
            sending: false,
            error: None,
            notice: None,
            notice_until: None,
            empty: None,
            clock: None,
        }
    }

    /// Shows `text` above the composer. `for_time` `None` keeps it until a
    /// later notice or a change of the transcript.
    fn set_notice(&mut self, text: impl Into<SharedString>, for_time: Option<Duration>) {
        self.notice = Some(text.into());
        self.notice_until = for_time.map(|time| Instant::now() + time);
    }

    fn clear_notice(&mut self) {
        self.notice = None;
        self.notice_until = None;
    }

    /// Takes the fields of a newer row. A row without a status keeps the
    /// status that the tab knows, and an empty title keeps the old title.
    fn merge(&mut self, mut session: cloud::Session) {
        if !session.status_known {
            session.status = self.link.session.status;
            session.status_known = self.link.session.status_known;
        }
        if session.title.is_empty() {
            session.title = std::mem::take(&mut self.link.session.title);
        }
        if session.repository.is_none() {
            session.repository = self.link.session.repository.take();
        }
        session.environment_kind = session
            .environment_kind
            .or_else(|| self.link.session.environment_kind.take());
        session.branch = session.branch.or_else(|| self.link.session.branch.take());
        if session.connection == Connection::Unknown {
            session.connection = self.link.session.connection;
        }
        self.link.session = session;
    }

    fn open(&self) -> bool {
        matches!(
            self.link.session.status,
            Status::Running | Status::NeedsInput
        )
    }

    fn fast(&self) -> bool {
        self.open() || self.sending || self.active_at.is_some_and(|at| at.elapsed() < ACTIVE_FOR)
    }
}

/// What a read gives back to the tab.
struct Read {
    follow: Follow,
    details: Option<Result<cloud::Session, Unavailable>>,
    changed: Result<bool, Unavailable>,
    history: Option<(Rows, HashMap<usize, monocode_core::agent::TurnInfo>, bool)>,
    /// Why the new rows are empty. `None` when the read made no new rows.
    empty: Option<Option<Empty>>,
}

/// The transcript rows of a read.
enum Rows {
    /// The transcript has no rows yet: the worker parses the markdown of
    /// every row.
    Prepared(crate::transcript::PreparedHistory),
    /// A later read. The tab changes only the rows from the first row that
    /// differs, so a running session rebuilds only its last turn.
    Plain(Vec<monocode_core::transcript::Row>),
}

/// Puts the rows of a later read into the transcript. The scroll position and
/// the rows before the first change stay.
fn patch_changed_rows(
    view: &mut crate::transcript::TranscriptView,
    mut rows: Vec<monocode_core::transcript::Row>,
    cx: &mut Context<crate::transcript::TranscriptView>,
) {
    let old = view.source_rows();
    if rows.len() < old.len() {
        // Rare: the history is shorter than before. Replace all of it.
        view.replace_history(rows, cx);
        return;
    }
    let start = old
        .iter()
        .zip(&rows)
        .position(|(old, new)| old != new)
        .unwrap_or(old.len());
    if start < rows.len() {
        let changed = rows.split_off(start);
        view.patch(start, changed, cx);
    } else {
        // Only the turn receipts can differ.
        cx.notify();
    }
}

impl Conversation {
    /// Makes this tab show the cloud session of `link`. The shell calls this
    /// once, right after it makes the view.
    pub(crate) fn set_cloud(&mut self, link: Link, cx: &mut Context<Self>) {
        self.summary.provider_id = None;
        self.summary.has_messages = true;
        self.cloud = Some(State::new(link));
        self.transcript.update(cx, |view, _| view.foreign());
        cx.notify();
    }

    /// A cloud session cannot get files from this computer. A drop or a
    /// paste of files on a cloud tab attaches nothing and tells the person.
    /// False for a tab that is not a cloud tab.
    pub(super) fn refuse_cloud_files(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(state) = self.cloud.as_mut() else {
            return false;
        };
        state.set_notice(NO_FILES, Some(NOTICE_FOR));
        cx.notify();
        true
    }

    pub(crate) fn is_cloud(&self) -> bool {
        self.cloud.is_some()
    }

    /// The status of a cloud tab, for the marks in the sidebar.
    pub(crate) fn cloud_status(&self) -> Option<Status> {
        self.cloud.as_ref().map(|state| state.link.session.status)
    }

    /// The row of a cloud tab, with the newest status and connection word
    /// that its reads found.
    pub(crate) fn cloud_session(&self) -> Option<&cloud::Session> {
        self.cloud.as_ref().map(|state| &state.link.session)
    }

    /// A newer list row from the shell.
    pub(crate) fn cloud_listed(&mut self, session: cloud::Session, cx: &mut Context<Self>) {
        let Some(state) = self.cloud.as_mut() else {
            return;
        };
        state.merge(session);
        if !state.link.session.title.is_empty() {
            self.summary.title = state.link.session.title.clone();
        }
        cx.notify();
    }

    pub(super) fn load_cloud(&mut self, cx: &mut Context<Self>) {
        self.start_cloud_clock(cx);
        if !self.loaded || self.history_unloaded {
            self.read_cloud(true, cx);
        }
    }

    /// Drops the entries of a tab whose rows the shell releases. The next
    /// load reads them again.
    pub(super) fn release_cloud_entries(&mut self) {
        if let Some(state) = self.cloud.as_mut() {
            state.follow = None;
            state.shown_open = None;
        }
    }

    fn start_cloud_clock(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let Some(state) = self.cloud.as_mut() else {
            return;
        };
        if state.clock.is_some() {
            return;
        }
        state.clock = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |this, cx| this.tick_cloud(cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// Reads again when the interval is over. A tab that no pane shows does
    /// not read.
    fn tick_cloud(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = self.cloud.as_mut()
            && state
                .notice_until
                .is_some_and(|until| Instant::now() >= until)
        {
            state.clear_notice();
            cx.notify();
        }
        if !self.loaded || self.history_unloaded || !self.transcript.read(cx).is_visible() {
            return;
        }
        let Some(state) = self.cloud.as_ref() else {
            return;
        };
        if state.reading || state.error.as_ref().is_some_and(|error| !error.can_retry) {
            return;
        }
        let wait = if state.fast() { FAST_READ } else { SLOW_READ };
        if state.read_at.is_none_or(|at| at.elapsed() >= wait) {
            self.read_cloud(false, cx);
        }
    }

    /// Reads the details when they are due, then the new transcript entries,
    /// on a worker. `by_person` is true when the person opened the tab or
    /// selected Try again.
    pub(super) fn read_cloud(&mut self, by_person: bool, cx: &mut Context<Self>) {
        let initial = !self.loaded || self.history_unloaded;
        let prepare = initial || self.transcript.read(cx).source_rows().is_empty();
        let Some(state) = self.cloud.as_mut() else {
            return;
        };
        if state.reading {
            return;
        }
        state.reading = true;
        let mut follow = state
            .follow
            .take()
            .unwrap_or_else(|| Follow::new(&state.link.session.id));
        let reader = state.link.reader.clone();
        let session_id = state.link.session.id.clone();
        let details_due = initial
            || state
                .details_at
                .is_none_or(|at| at.elapsed() >= DETAILS_EVERY);
        let known = state.link.session.status;
        let kind = state.link.session.environment_kind.clone();
        let shown_open = state.shown_open;
        self.loading = initial;
        let work = cx.background_executor().spawn(async move {
            let details = details_due.then(|| reader.session(&session_id, by_person));
            let status = match &details {
                Some(Ok(session)) if session.status_known => session.status,
                _ => known,
            };
            // A session that waits for input has an open turn: its step that
            // asks for permission has no result yet, and it is not cancelled.
            let open = matches!(status, Status::Running | Status::NeedsInput);
            let changed = follow.read(&reader, by_person);
            let render = match &changed {
                Ok(changed) => *changed || initial || shown_open != Some(open),
                Err(_) => false,
            };
            let mut empty = None;
            let history = render.then(|| {
                let history = cloud::history(follow.entries(), open);
                let count = history.rows.len();
                cloud::debug_read(kind.as_deref(), &follow, count);
                empty = Some(Empty::of(follow.stored(), follow.entries().len(), count));
                let rows = if prepare {
                    Rows::Prepared(crate::transcript::PreparedHistory::new(history.rows, false))
                } else {
                    Rows::Plain(history.rows)
                };
                (rows, history.turns, open)
            });
            Read {
                follow,
                details,
                changed,
                history,
                empty,
            }
        });
        cx.spawn(async move |this, cx| {
            let read = work.await;
            let _ = this.update(cx, |this, cx| this.cloud_read_done(read, cx));
        })
        .detach();
    }

    fn cloud_read_done(&mut self, read: Read, cx: &mut Context<Self>) {
        let Read {
            follow,
            details,
            changed,
            history,
            empty,
        } = read;
        self.loading = false;
        let Some(state) = self.cloud.as_mut() else {
            return;
        };
        let now = Instant::now();
        state.reading = false;
        state.read_at = Some(now);
        state.follow = Some(follow);
        let mut error = None;
        match details {
            Some(Ok(session)) => {
                state.details_at = Some(now);
                state.merge(session);
            }
            // A missing session is the one details error that the person must see.
            Some(Err(missing)) if missing.reason == "not_found" => error = Some(missing),
            Some(Err(_)) | None => {}
        }
        match changed {
            Ok(true) => {
                state.active_at = Some(now);
                if !state.sending {
                    state.clear_notice();
                }
            }
            Ok(false) => {}
            Err(failed) => error = Some(failed),
        }
        state.error = error;
        if let Some(empty) = empty {
            state.empty = empty;
        }
        if !state.link.session.title.is_empty() {
            self.summary.title = state.link.session.title.clone();
        }
        if let Some((rows, turns, open)) = history {
            state.shown_open = Some(open);
            self.settings.turns = turns.clone();
            self.transcript.update(cx, |view, cx| {
                view.set_turns(turns);
                match rows {
                    Rows::Prepared(prepared) => view.install_prepared_history(prepared, cx),
                    Rows::Plain(rows) => patch_changed_rows(view, rows, cx),
                }
            });
        }
        self.loaded = true;
        self.history_unloaded = false;
        self.status = "Ready".into();
        if let Some((row, query)) = self.pending_search.take() {
            self.reveal_search(row, query, cx);
        }
        self.run_history_actions(cx);
        cx.emit(SessionChanged);
        cx.notify();
    }

    fn retry_cloud(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = self.cloud.as_mut() {
            state.error = None;
            state.read_at = None;
        }
        self.read_cloud(true, cx);
        cx.notify();
    }

    /// Sends the composer text to the session with `claude -p --cloud`. The
    /// text goes back into an empty composer when the send fails.
    pub(super) fn send_cloud(&mut self, cx: &mut Context<Self>) {
        if self.input.read(cx).is_composing() {
            return;
        }
        let refusal: Option<&str> = match self.cloud.as_ref() {
            None => return,
            Some(state) if state.sending => return,
            Some(state) if state.link.session.status == Status::Archived => {
                Some("This session is archived. It takes no new messages.")
            }
            // The cloud composer shows no files, so the person cannot remove
            // them. Remove them here, and keep the text for the next send.
            Some(_) if !self.attachments.is_empty() => Some(
                "A cloud session cannot get files from this computer. Monocode removed the files. Send again to send the text.",
            ),
            Some(_) => None,
        };
        if let Some(refusal) = refusal {
            self.attachments.clear();
            if let Some(state) = self.cloud.as_mut() {
                state.set_notice(refusal, Some(NOTICE_FOR));
            }
            cx.notify();
            return;
        }
        if !self.input.read(cx).has_message_text() {
            return;
        }
        let text = self
            .input
            .update(cx, |input, cx| input.take(cx))
            .unwrap_or_default();
        if text.trim().is_empty() {
            return;
        }
        let Some(state) = self.cloud.as_mut() else {
            return;
        };
        state.sending = true;
        state.set_notice("Sending…", None);
        let key = state.link.reader.key().clone();
        let id = state.link.session.id.clone();
        let work = cx.background_executor().spawn(async move {
            cloud::send_message(&key, &id, &text).map_err(|error| (error, text))
        });
        cx.spawn(async move |this, cx| {
            let sent = work.await;
            let _ = this.update(cx, |this, cx| this.cloud_sent(sent, cx));
        })
        .detach();
        cx.notify();
    }

    fn cloud_sent(&mut self, sent: Result<cloud::Sent, (String, String)>, cx: &mut Context<Self>) {
        let Some(state) = self.cloud.as_mut() else {
            return;
        };
        state.sending = false;
        state.active_at = Some(Instant::now());
        match sent {
            Ok(_) => {
                // A session without stored turns shows no new turn here.
                let text = if state.empty.is_some() {
                    "Sent. Open the session on claude.ai to see the answer."
                } else {
                    "Sent. The new turn shows here when the session stores it."
                };
                state.set_notice(text, Some(NOTICE_FOR));
                // Read soon, so that the new turn shows.
                state.read_at = None;
            }
            Err((error, text)) => {
                state.set_notice(error, Some(NOTICE_FOR));
                if self.input.read(cx).content.trim().is_empty() {
                    self.input.update(cx, |input, cx| input.set_text(text, cx));
                }
            }
        }
        cx.notify();
    }

    pub(super) fn cloud_sending(&self) -> bool {
        self.cloud.as_ref().is_some_and(|state| state.sending)
    }

    fn cloud_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.cloud.as_ref()?;
        // A status that needs the person comes before the reason for an
        // empty transcript.
        let status: Option<SharedString> = match state.link.session.status {
            Status::NeedsInput => Some(
                "This session waits for an answer to a question or a permission prompt. Answer it on claude.ai."
                    .into(),
            ),
            Status::Archived => Some("This session is archived. It takes no new messages.".into()),
            Status::Running | Status::Idle => None,
        };
        let (text, retry): (SharedString, bool) = if let Some(error) = &state.error {
            (error.message.clone().into(), true)
        } else if let Some(notice) = &state.notice {
            (notice.clone(), false)
        } else if let Some(status) = status {
            (status, false)
        } else {
            (
                state.empty?.text(state.link.session.is_remote_control()),
                false,
            )
        };
        Some(
            div()
                .debug_selector(|| "cloud-notice".into())
                .mx_2()
                .my_2()
                .p_3()
                .rounded_lg()
                .bg(content(0.04))
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().text_size(px(12.)).child(text))
                .when(retry, |d| {
                    d.child(
                        crate::settings::widgets::secondary_button(
                            "cloud-retry",
                            "Try again",
                            false,
                            false,
                        )
                        .debug_selector(|| "cloud-retry".into())
                        .child("Try again")
                        .on_click(cx.listener(|this, _, _, cx| this.retry_cloud(cx))),
                    )
                })
                .into_any_element(),
        )
    }

    /// The composer of a cloud tab: the text, a link to the session on
    /// claude.ai, and Send. A cloud session takes text only: it has its own
    /// model, access mode and files.
    pub(super) fn cloud_composer(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let radius = COMPOSER_RADIUS;
        let has_value = self.input.read(cx).has_message_text();
        let Some(state) = self.cloud.as_ref() else {
            return div().into_any_element();
        };
        let remote_control = state.link.session.is_remote_control();
        let url = state.link.session.url();
        let branch = state.link.session.branch.clone();
        let (glyph, label, aria) = if remote_control {
            (
                "globe",
                "Remote Control",
                "Remote Control session on another computer. Open it on claude.ai",
            )
        } else {
            (
                "cloud",
                "Cloud session",
                "Cloud session. Open it on claude.ai",
            )
        };
        div()
            .relative()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(self.composer_anchor.probe())
            .children(self.cloud_notice(cx))
            .child(
                div()
                    .id("composer-box")
                    .debug_selector(|| "composer-box".into())
                    .relative()
                    .rounded(px(radius))
                    .border_1()
                    .border_color(composer_border(
                        self.input.focus_handle(cx).is_focused(window),
                    ))
                    .shadow(composer_shadow())
                    .flex()
                    .flex_col()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            window.focus(&this.input.focus_handle(cx), cx);
                            window.prevent_default();
                        }),
                    )
                    .child(self.completion.read(cx).composer_probe())
                    .child(composer_surface(radius))
                    .child(
                        div()
                            .px_3()
                            .pt(px(10.))
                            .pb(px(14.))
                            .child(self.completion.clone()),
                    )
                    .child(
                        div()
                            .debug_selector(|| "composer-toolbar".into())
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .pb(px(10.))
                            .child(
                                tool_pill("cloud-open", "Open on claude.ai")
                                    .aria_label(aria)
                                    .debug_selector(|| "cloud-open".into())
                                    .child(icon(glyph, 14.))
                                    .child(pill_label(label))
                                    .child(icon("external-link", 12.).text_color(content(0.5)))
                                    .on_click(move |_, _, cx| cx.open_url(&url)),
                            )
                            .children(branch.map(|branch| {
                                div()
                                    .min_w_0()
                                    .flex_shrink(1.)
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .px(px(6.))
                                    .text_color(content(0.5))
                                    .child(icon("git-branch", 12.))
                                    .child(pill_label(branch))
                            }))
                            .child(div().flex_1())
                            .child(self.action(has_value, window, cx)),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use gpui::{TestAppContext, WindowHandle};
    use monocode_core::accounts::Profile;
    use monocode_core::store::{Store, cloud_session_handle};
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    /// A fake `claude`. As a reader, it answers the details and the
    /// transcript of "Fix the login page". As a send, it writes the message
    /// to `sent.txt`, and it refuses a message that has the word "fail". The
    /// next transcript read has each sent message and an answer to it.
    ///
    /// In the mode `empty`, the session is a connected Remote Control session
    /// whose turns the service did not store. In the mode `shapeless`, no
    /// entry has a `sessionId`.
    const FAKE_CLAUDE: &str = r#"#!/usr/bin/env python3
import json, sys
MODE = "TRANSCRIPT_MODE"
if "--cloud" in sys.argv:
    text = sys.stdin.read()
    if "fail" in text:
        print(json.dumps({"ok": False, "error": "Error: This session takes no messages now."}))
        sys.exit(1)
    with open(SENT_LOG, "a") as log:
        log.write(sys.argv[sys.argv.index("--cloud") + 1] + ": " + text + "\n")
    print(json.dumps({"ok": True, "url": "https://claude.ai/code/session_01Web"}))
    sys.exit(0)
def out(value):
    print(json.dumps(value), flush=True)
def ok(rid, response):
    out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": response}})
entries = [
    {"type": "user", "uuid": "u1", "sessionId": "s", "timestamp": "2026-12-10T10:00:00Z",
     "message": {"role": "user", "content": "Fix the login page"}},
    {"type": "assistant", "uuid": "a1", "sessionId": "s", "timestamp": "2026-12-10T10:00:05Z",
     "message": {"id": "m1", "role": "assistant", "model": "claude-test-model",
                 "content": [{"type": "text", "text": "Done. The login page posts to the new route."}]}},
]
for line in sys.stdin:
    message = json.loads(line)
    if message.get("type") != "control_request":
        continue
    rid = message["request_id"]
    subtype = message["request"]["subtype"]
    if subtype == "initialize":
        ok(rid, {})
    elif subtype == "get_cloud_session":
        session = {"id": "session_01Web", "title": "Fix the login page",
                   "status": "idle", "environment_kind": "anthropic_cloud"}
        if MODE == "empty":
            session["environment_kind"] = "bridge"
            session["connection_status"] = "connected"
        ok(rid, {"status": "ok", "session": session})
    elif subtype == "get_cloud_session_transcript":
        # The session runs each message that a send gave it.
        page = list(entries)
        try:
            with open(SENT_LOG) as log:
                sent = [line.split(": ", 1)[1] for line in log.read().splitlines()]
        except FileNotFoundError:
            sent = []
        for n, text in enumerate(sent):
            page.append({"type": "user", "uuid": "s%d" % n, "sessionId": "s",
                         "timestamp": "2026-12-10T10:01:00Z",
                         "message": {"role": "user", "content": text}})
            page.append({"type": "assistant", "uuid": "r%d" % n, "sessionId": "s",
                         "timestamp": "2026-12-10T10:01:05Z",
                         "message": {"id": "m%d" % (n + 2), "role": "assistant", "model": "claude-test-model",
                                     "content": [{"type": "text", "text": "Done: " + text}]}})
        if MODE == "empty":
            page = []
        elif MODE == "shapeless":
            page = [{key: value for key, value in entry.items() if key != "sessionId"} for entry in page]
        ok(rid, {"status": "ok", "entries": page})
    else:
        out({"type": "control_response", "response": {"subtype": "error", "request_id": rid,
             "error": "Unsupported control request subtype: " + subtype}})
"#;

    /// The folder of one test's fake `claude`. The drop removes it.
    struct Folder(std::path::PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fake_claude(name: &str, mode: &str) -> (Folder, cloud::ReaderKey) {
        let dir =
            std::env::temp_dir().join(format!("monocode-cloud-tab-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("claude");
        let log = format!("{:?}", dir.join("sent.txt").display().to_string());
        let script_text = FAKE_CLAUDE
            .replace("SENT_LOG", &log)
            .replace("TRANSCRIPT_MODE", mode);
        std::fs::write(&script, script_text).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let key = cloud::ReaderKey {
            binary: script,
            account: Profile::default(),
        };
        (Folder(dir), key)
    }

    /// A tab of the cloud session "Fix the login page" in the project
    /// `/work/web`.
    fn cloud_tab(cx: &mut TestAppContext, key: cloud::ReaderKey) -> WindowHandle<Conversation> {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = Session {
            id: cloud_session_handle("/work/web", "session_01Web"),
            title: "Fix the login page".into(),
            provider: "claude".into(),
            cwd: "/work/web".into(),
            provider_id: None,
            has_messages: true,
            updated_at: 0,
            archived: false,
            pinned: false,
            work_item: None,
        };
        let session = cloud::Session {
            id: "session_01Web".into(),
            title: "Fix the login page".into(),
            status: Status::Idle,
            status_known: true,
            environment_kind: Some("anthropic_cloud".into()),
            repository: Some(cloud::Repository {
                owner: "acme".into(),
                name: "web".into(),
            }),
            other_repositories: Vec::new(),
            branch: Some("fix-login".into()),
            updated_at_ms: None,
            connection: Connection::Unknown,
        };
        cx.update(|cx| {
            input::bind(cx);
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                    view.set_cloud(
                        Link {
                            session,
                            reader: Arc::new(Reader::new(key)),
                        },
                        cx,
                    );
                    view
                })
            })
            .unwrap()
        })
    }

    fn type_and_send(window: WindowHandle<Conversation>, text: &str, cx: &mut TestAppContext) {
        window
            .update(cx, |view, _, cx| {
                view.input
                    .update(cx, |input, cx| input.set_text(text.into(), cx));
                view.send_follow_up(false, cx);
            })
            .unwrap();
    }

    /// The tab reads "Fix the login page" from claude.ai. Then the person
    /// sends "Also fix the logout page", and `claude -p --cloud` takes it.
    /// No local turn starts, and the store keeps no row.
    #[gpui::test]
    fn a_cloud_tab_reads_the_session_and_sends_a_message(cx: &mut TestAppContext) {
        let (_folder, key) = fake_claude("send", "");
        let sent = key.binary.with_file_name("sent.txt");
        let window = cloud_tab(cx, key);
        window.update(cx, |view, _, cx| view.load(cx)).unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                assert!(view.loaded);
                let state = view.cloud.as_ref().unwrap();
                assert!(state.error.is_none(), "{:?}", state.error);
                let rows: Vec<_> = view
                    .transcript
                    .read(cx)
                    .history_rows()
                    .iter()
                    .map(|row| (row.role.clone(), row.text.clone()))
                    .collect();
                assert_eq!(
                    rows,
                    [
                        ("user".to_string(), "Fix the login page".to_string()),
                        (
                            "assistant".to_string(),
                            "Done. The login page posts to the new route.".to_string()
                        ),
                    ]
                );
            })
            .unwrap();
        type_and_send(window, "Also fix the logout page", cx);
        window
            .update(cx, |view, _, cx| {
                assert!(view.cloud_sending());
                assert!(!view.busy);
                assert!(view.input.read(cx).content.is_empty());
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                let state = view.cloud.as_ref().unwrap();
                assert!(!state.sending);
                assert_eq!(
                    state.notice.as_deref(),
                    Some("Sent. The new turn shows here when the session stores it.")
                );
                assert_eq!(state.empty, None);
                assert!(!view.busy);
                // A later read shows the new turn. The tab adds no row itself.
                assert_eq!(view.transcript.read(cx).history_rows().len(), 2);
                view.read_cloud(false, cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                let rows: Vec<_> = view
                    .transcript
                    .read(cx)
                    .history_rows()
                    .iter()
                    .map(|row| (row.role.clone(), row.text.clone()))
                    .collect();
                assert_eq!(rows.len(), 4, "{rows:?}");
                assert_eq!(rows[0].1, "Fix the login page");
                assert_eq!(
                    rows[2],
                    ("user".to_string(), "Also fix the logout page".to_string())
                );
                assert_eq!(
                    rows[3],
                    (
                        "assistant".to_string(),
                        "Done: Also fix the logout page".to_string()
                    )
                );
                // The new turn replaces the line about the send.
                assert_eq!(view.cloud.as_ref().unwrap().notice, None);
                let store = locked(&view.store).unwrap();
                assert!(store.load(view.summary.id).unwrap().rows.is_empty());
            })
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(sent).unwrap(),
            "session_01Web: Also fix the logout page\n"
        );
    }

    /// A send that Claude refuses shows the reason and puts the text back
    /// into the composer. Files never block a send: a drop attaches nothing,
    /// and a send removes files. An archived session takes no message.
    #[gpui::test]
    fn a_refused_send_keeps_the_text(cx: &mut TestAppContext) {
        let (_folder, key) = fake_claude("refuse", "");
        let window = cloud_tab(cx, key);
        window.update(cx, |view, _, cx| view.load(cx)).unwrap();
        cx.run_until_parked();
        type_and_send(window, "Please fail", cx);
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                let state = view.cloud.as_mut().unwrap();
                assert_eq!(
                    state.notice.as_deref(),
                    Some("This session takes no messages now.")
                );
                assert_eq!(view.input.read(cx).content, "Please fail");
                assert!(!view.busy);
                // A dropped screenshot attaches nothing on a cloud tab.
                view.add_attachments(vec!["/tmp/login-page.png".into()], cx);
                assert!(view.attachments.is_empty() && view.pending_attachments.is_empty());
                assert_eq!(
                    view.cloud.as_ref().unwrap().notice.as_deref(),
                    Some(NO_FILES)
                );
                // Files from another path are removed at the send, so the
                // next send can go.
                view.attachments = vec!["/tmp/login-page.png".into()];
                view.send_follow_up(false, cx);
                assert!(view.attachments.is_empty());
                assert!(!view.cloud_sending());
                assert_eq!(view.input.read(cx).content, "Please fail");
                view.cloud.as_mut().unwrap().link.session.status = Status::Archived;
            })
            .unwrap();
        window
            .update(cx, |view, _, cx| view.send_follow_up(false, cx))
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                assert_eq!(
                    view.cloud.as_ref().unwrap().notice.as_deref(),
                    Some("This session is archived. It takes no new messages.")
                );
                assert_eq!(view.input.read(cx).content, "Please fail");
            })
            .unwrap();
    }

    /// A Remote Control session whose turns the service did not store gives
    /// no entries. The tab says why and does not stay blank. The line about
    /// a send points to claude.ai, and it goes away after its time.
    #[gpui::test]
    fn an_empty_transcript_says_why(cx: &mut TestAppContext) {
        let (_folder, key) = fake_claude("empty", "empty");
        let window = cloud_tab(cx, key);
        window.update(cx, |view, _, cx| view.load(cx)).unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                let state = view.cloud.as_ref().unwrap();
                assert!(state.error.is_none(), "{:?}", state.error);
                assert_eq!(state.empty, Some(Empty::NoEntries));
                assert!(view.transcript.read(cx).history_rows().is_empty());
                assert!(
                    Empty::NoEntries
                        .text(true)
                        .starts_with("Claude Code gives no stored turns")
                );
                // The details made the tab a connected Remote Control session.
                let session = view.cloud_session().unwrap();
                assert!(session.is_remote_control() && session.is_connected());
            })
            .unwrap();
        type_and_send(window, "Also fix the logout page", cx);
        cx.run_until_parked();
        window
            .update(cx, |view, _, cx| {
                let state = view.cloud.as_mut().unwrap();
                assert_eq!(
                    state.notice.as_deref(),
                    Some("Sent. Open the session on claude.ai to see the answer.")
                );
                state.notice_until = Some(Instant::now());
                view.tick_cloud(cx);
                let state = view.cloud.as_ref().unwrap();
                assert_eq!(state.notice, None);
                assert_eq!(state.empty, Some(Empty::NoEntries));
            })
            .unwrap();
        cx.run_until_parked();
    }

    /// Entries without the shape of a `.jsonl` line make no rows. The tab
    /// gives their count.
    #[gpui::test]
    fn unreadable_entries_give_their_count(cx: &mut TestAppContext) {
        let (_folder, key) = fake_claude("shapeless", "shapeless");
        let window = cloud_tab(cx, key);
        window.update(cx, |view, _, cx| view.load(cx)).unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, _| {
                let state = view.cloud.as_ref().unwrap();
                assert_eq!(state.empty, Some(Empty::Unreadable(2)));
                assert_eq!(
                    Empty::Unreadable(2).text(false),
                    "Monocode cannot show the 2 stored entries of this session. Open it on claude.ai to see its turns."
                );
                assert_eq!(Empty::of(5, 5, 0), Some(Empty::NoRows(5)));
                assert_eq!(Empty::of(5, 5, 3), None);
            })
            .unwrap();
    }
}
