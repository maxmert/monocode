//! Claude cloud sessions: the claude.ai/code sessions of one Claude account.
//!
//! A cloud session runs in Anthropic's cloud, in a self-hosted environment,
//! or, with Remote Control, on a computer where Claude Code runs. Monocode
//! reads these sessions with control requests on the Claude CLI's stream-json
//! pipe (`list_cloud_sessions`, `get_cloud_session`,
//! `get_cloud_session_transcript`). The CLI sends each request with its own
//! sign-in, so monocode never reads or refreshes a token.
//!
//! These requests are not in Claude's public documentation. The field names
//! come from Claude CLI 2.1.339 and the Claude Code IDE extension 2.1.341.
//! `connection_status` comes from the claude.ai app, which reads that word
//! of the service. The CLI 2.1.345 schema names a third status word beside
//! `lifecycle_status` and `worker_status`, but not its key. A later CLI can
//! change all of them, so every parser here accepts missing fields.
//!
//! Example: the GitHub repository `acme/web` has a cloud session that fixes
//! the login page. `list_cloud_sessions` gives its row, with `repository`
//! `{owner: "acme", name: "web"}` and `environment_kind` `anthropic_cloud`.
//! The project whose `origin` remote is `github.com/acme/web` shows that row
//! in its Sessions list.

use serde_json::Value;

mod follow;
mod local;
mod reader;
mod send;
mod transcript;
pub use follow::Follow;
pub use local::LocalBridges;
pub use reader::{debug_read, Reader, ReaderKey};
pub use send::{send_message, Sent};
pub use transcript::{history, History};

/// The most rows that one list request asks for. The CLI accepts 1 to 1000.
pub const LIST_LIMIT: u32 = 200;
/// The first transcript page holds this many entries, as in the IDE extension.
pub const TRANSCRIPT_LIMIT: u32 = 1000;
/// A smaller page for a retry, when a large page was too slow or too big.
pub const TRANSCRIPT_RETRY_LIMIT: u32 = 200;
/// Monocode stops after this many entries and sends the person to claude.ai.
pub const TRANSCRIPT_MAX_ENTRIES: usize = 100_000;

/// The state of a cloud session, as the CLI reports it in a list row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// A turn runs now.
    Running,
    /// The session waits for a person: a permission prompt or a question.
    NeedsInput,
    /// No turn runs. The CLI reports an unknown word as idle too.
    Idle,
    /// The session is archived. It takes no new messages.
    Archived,
}

impl Status {
    fn parse(word: Option<&str>) -> Self {
        match word {
            Some("running") => Self::Running,
            Some("requires_action") => Self::NeedsInput,
            Some("archived") => Self::Archived,
            _ => Self::Idle,
        }
    }
}

/// Whether the machine of a session is connected to the service now, as the
/// row's `connection_status` says. claude.ai shows a session as connected
/// when this word is `connected` and the session is not archived.
///
/// Example: a Remote Control session runs on the laptop "studio". While the
/// laptop is on and Claude Code runs there, the row has `connected`. When
/// the laptop sleeps, the row has `disconnected`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Connection {
    Connected,
    Disconnected,
    /// The row has no `connection_status`, or a word that monocode does not
    /// know.
    #[default]
    Unknown,
}

impl Connection {
    /// Reads `connected`, and also the service's long form
    /// `CONNECTION_STATUS_CONNECTED`.
    fn parse(word: Option<&str>) -> Self {
        let Some(word) = word else {
            return Self::Unknown;
        };
        let word = word.trim().to_ascii_lowercase();
        match word.strip_prefix("connection_status_").unwrap_or(&word) {
            "connected" => Self::Connected,
            "disconnected" => Self::Disconnected,
            _ => Self::Unknown,
        }
    }
}

/// A GitHub repository of a cloud session.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Repository {
    pub owner: String,
    pub name: String,
}

impl Repository {
    fn parse(value: &Value) -> Option<Self> {
        let owner = value["owner"].as_str()?.trim();
        let name = value["name"].as_str()?.trim();
        (!owner.is_empty() && !name.is_empty()).then(|| Self {
            owner: owner.to_owned(),
            name: name.to_owned(),
        })
    }

    /// `owner/name`, in the case that the service sent.
    pub fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    /// GitHub names ignore case, so `Acme/Web` and `acme/web` are one repository.
    pub fn matches(&self, slug: &str) -> bool {
        self.slug().eq_ignore_ascii_case(slug)
    }
}

/// One row of `list_cloud_sessions`.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// `session_…` or `cse_…`. [`is_session_id`] is true for it.
    pub id: String,
    /// Empty when the session has no title.
    pub title: String,
    pub status: Status,
    /// False when the answer had no `status`. Then `status` is `Idle` only as
    /// a default, and it must not replace a status that a list gave.
    pub status_known: bool,
    /// Where the session runs: `anthropic_cloud`, `byoc`, `snap` or `bridge`.
    /// `bridge` is a Remote Control session. `None` when the CLI did not say.
    pub environment_kind: Option<String>,
    /// The repository of the session's first git source.
    pub repository: Option<Repository>,
    /// The repositories of the session's later git sources.
    pub other_repositories: Vec<Repository>,
    /// The branch that the session works on. Text from the service: use it
    /// only as a label, never as a git argument.
    pub branch: Option<String>,
    /// The last change, in milliseconds since the epoch.
    pub updated_at_ms: Option<i64>,
    pub connection: Connection,
}

impl Session {
    fn parse(value: &Value) -> Option<Self> {
        let id = value["id"].as_str().filter(|id| is_session_id(id))?;
        let text = |key: &str| {
            value[key]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        Some(Self {
            id: id.to_owned(),
            title: text("title").unwrap_or_default(),
            status: Status::parse(value["status"].as_str()),
            status_known: value["status"].is_string(),
            environment_kind: text("environment_kind"),
            repository: Repository::parse(&value["repository"]),
            other_repositories: value["other_repositories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Repository::parse)
                .collect(),
            branch: text("branch"),
            updated_at_ms: value["updated_at"].as_str().and_then(parse_time),
            connection: Connection::parse(value["connection_status"].as_str()),
        })
    }

    /// A Remote Control session runs on a computer, not in the cloud.
    pub fn is_remote_control(&self) -> bool {
        self.environment_kind.as_deref() == Some("bridge")
    }

    /// True when the machine of the session is connected now, as claude.ai
    /// shows it. A row without `connection_status` counts as connected only
    /// while a turn runs, because a running turn needs a connected machine.
    pub fn is_connected(&self) -> bool {
        match (self.status, self.connection) {
            (Status::Archived, _) => false,
            (_, Connection::Connected) => true,
            (Status::Running, Connection::Unknown) => true,
            _ => false,
        }
    }

    /// True when the session uses the repository `owner/name`.
    pub fn uses_repository(&self, slug: &str) -> bool {
        self.repository
            .iter()
            .chain(&self.other_repositories)
            .any(|repo| repo.matches(slug))
    }

    /// The page of the session on claude.ai.
    pub fn url(&self) -> String {
        session_url(&self.id)
    }
}

/// One page of `list_cloud_sessions`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub sessions: Vec<Session>,
    /// True when the service has more sessions than this page.
    pub truncated: bool,
    pub next_cursor: Option<String>,
}

/// One page of a session's stored transcript.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TranscriptPage {
    /// Transcript entries in the shape of a Claude `.jsonl` line. Each one has
    /// a `type`, a `uuid` and a `sessionId`.
    pub entries: Vec<Value>,
    /// Entries that did not have that shape, which monocode leaves out.
    pub left_out: usize,
    /// Present when a later page exists.
    pub next_cursor: Option<String>,
}

/// Why the CLI gave no data. `message` is for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unavailable {
    /// The CLI's word, such as `not_signed_in`, or a word of monocode's own
    /// (`unsupported`, `no_answer`, `cannot_start`).
    pub reason: String,
    pub message: String,
    /// False when a retry cannot help, for example under an organization policy.
    pub can_retry: bool,
}

impl Unavailable {
    pub(crate) fn new(reason: &str, message: impl Into<String>, can_retry: bool) -> Self {
        Self {
            reason: reason.to_owned(),
            message: message.into(),
            can_retry,
        }
    }

    /// The CLI refused for a reason that a retry soon can fix.
    pub fn is_temporary(&self) -> bool {
        self.reason == "temporarily_unavailable"
    }
}

impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub(crate) const COULD_NOT_READ: &str = "Claude could not read your cloud sessions.";
pub(crate) const NEEDS_NEWER_CLI: &str =
    "Cloud sessions need a newer Claude Code. Update Claude Code, then try again.";

/// The person's message for each reason that the CLI can give.
fn reason_message(reason: &str) -> Option<(&'static str, bool)> {
    Some(match reason {
        "temporarily_unavailable" => (
            "Claude cannot read your cloud sessions now. Try again in a moment.",
            true,
        ),
        "failed" => (COULD_NOT_READ, true),
        "not_signed_in" => (
            "Cloud sessions need a sign-in with a claude.ai account. Sign in to Claude, then try again.",
            true,
        ),
        "sign_in_expired" => (
            "Claude did not accept the sign-in. Sign in to Claude again, then try again.",
            true,
        ),
        "provider" => (
            "Cloud sessions need a claude.ai account. They are not available with this API provider.",
            false,
        ),
        "nonessential_traffic" => (
            "Cloud sessions are not available while CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC is set. Open them on claude.ai/code.",
            false,
        ),
        "policy" => (
            "Your organization's policy does not allow cloud sessions.",
            false,
        ),
        "policy_unverified" => (
            "Claude could not check your organization's policy, so cloud sessions are not available. Try again.",
            true,
        ),
        "forbidden" => (
            "The service does not let this sign-in read cloud sessions on this computer. Open them on claude.ai/code.",
            false,
        ),
        "not_found" => (
            "Claude did not find that cloud session for this sign-in.",
            true,
        ),
        "started_by_session" => (
            "Claude refuses cloud sessions when monocode starts inside a Claude Code session. Start monocode outside that session, then try again.",
            false,
        ),
        "evaluation_run" => (
            "Cloud sessions are not available through this connection to Claude Code. Open them on claude.ai/code.",
            false,
        ),
        _ => return None,
    })
}

/// The refusal in a read's answer, or `None` when its `status` is `ok`.
fn refusal(answer: &Value) -> Option<Unavailable> {
    if answer["status"] == "ok" {
        return None;
    }
    let reason = answer["reason"].as_str().unwrap_or("failed");
    Some(match reason_message(reason) {
        Some((message, can_retry)) => Unavailable::new(reason, message, can_retry),
        // A reason that this version does not know: the CLI's own words.
        None => Unavailable::new(
            reason,
            answer["message"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(COULD_NOT_READ),
            true,
        ),
    })
}

/// Parses the `response` of a `list_cloud_sessions` control response.
pub fn parse_list(answer: &Value) -> Result<List, Unavailable> {
    if let Some(refused) = refusal(answer) {
        return Err(refused);
    }
    let rows = answer["sessions"]
        .as_array()
        .ok_or_else(|| Unavailable::new("no_answer", COULD_NOT_READ, true))?;
    Ok(List {
        sessions: rows.iter().filter_map(Session::parse).collect(),
        truncated: answer["truncated"] == true,
        next_cursor: cursor(answer),
    })
}

/// Parses the `response` of a `get_cloud_session` control response. The
/// title, branch, kind and connection word at the top win over the same
/// fields of the row, which an older service API does not send.
pub fn parse_details(id: &str, answer: &Value) -> Result<Session, Unavailable> {
    if let Some(refused) = refusal(answer) {
        return Err(refused);
    }
    let mut row = answer
        .get("session")
        .filter(|row| row.is_object())
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    if !row["id"].is_string() {
        row["id"] = Value::from(id);
    }
    for key in ["title", "branch", "environment_kind", "connection_status"] {
        if answer[key].is_string() {
            row[key] = answer[key].clone();
        }
    }
    Session::parse(&row).ok_or_else(|| Unavailable::new("no_answer", COULD_NOT_READ, true))
}

/// Parses the `response` of a `get_cloud_session_transcript` control response.
pub fn parse_transcript(answer: &Value) -> Result<TranscriptPage, Unavailable> {
    if let Some(mut refused) = refusal(answer) {
        if refused.reason == "forbidden" {
            refused.message =
                "This session cannot open here. Continue it on claude.ai, or where it started."
                    .into();
        }
        return Err(refused);
    }
    let rows = answer["entries"]
        .as_array()
        .ok_or_else(|| Unavailable::new("no_answer", COULD_NOT_READ, true))?;
    let entries: Vec<Value> = rows
        .iter()
        .filter(|row| {
            row["type"].is_string() && row["uuid"].is_string() && row["sessionId"].is_string()
        })
        .cloned()
        .collect();
    Ok(TranscriptPage {
        left_out: rows.len() - entries.len(),
        entries,
        next_cursor: cursor(answer),
    })
}

fn cursor(answer: &Value) -> Option<String> {
    answer["next_cursor"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 2048)
        .map(str::to_owned)
}

/// True for an id that the cloud-session requests accept: `session_…` or
/// `cse_…`, then letters, digits, `_` or `-`. Monocode checks an id before it
/// puts the id in a request or on a command line.
pub fn is_session_id(id: &str) -> bool {
    let rest = id
        .strip_prefix("session_")
        .or_else(|| id.strip_prefix("cse_"));
    rest.is_some_and(|rest| {
        !rest.is_empty()
            && rest.len() <= 128
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

/// The claude.ai page of a session. [`is_session_id`] ids need no escapes.
pub fn session_url(id: &str) -> String {
    format!("https://claude.ai/code/{id}")
}

/// True when `a` and `b` name one session. The service gives a session two
/// ids, `session_…` in its claude.ai address and `cse_…` in other places,
/// and both end with the same text.
///
/// Example: a monocode chat turns on Remote Control and gets the link
/// `https://claude.ai/code/session_01ABC` with `bridge_session_id`
/// `cse_01ABC`. The list row `cse_01ABC` is that chat, so the project's
/// Sessions list does not show it a second time.
pub fn same_session(a: &str, b: &str) -> bool {
    fn tail(id: &str) -> Option<&str> {
        id.strip_prefix("session_")
            .or_else(|| id.strip_prefix("cse_"))
            .filter(|tail| !tail.is_empty())
    }
    matches!((tail(a), tail(b)), (Some(a), Some(b)) if a == b)
}

/// The session id at the end of a claude.ai/code address, such as
/// `session_01ABC` in `https://claude.ai/code/session_01ABC?from=cli`.
pub fn id_from_url(url: &str) -> Option<&str> {
    let path = url.split(['?', '#']).next()?;
    let id = path.trim_end_matches('/').rsplit('/').next()?;
    is_session_id(id).then_some(id)
}

/// `owner/name` of a GitHub remote URL, or `None` for another host.
///
/// Accepts `https://github.com/acme/web.git`, `git@github.com:acme/web.git`
/// and `ssh://git@github.com/acme/web`.
pub fn github_slug(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let path = if let Some(rest) = remote.strip_prefix("git@github.com:") {
        rest.to_owned()
    } else {
        let url = url::Url::parse(remote).ok()?;
        if !url.host_str()?.eq_ignore_ascii_case("github.com") {
            return None;
        }
        url.path().trim_start_matches('/').to_owned()
    };
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let valid = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    (parts.next().is_none() && valid(owner) && valid(name)).then(|| format!("{owner}/{name}"))
}

fn parse_time(text: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|at| at.timestamp_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(id: &str) -> Value {
        json!({
            "id": id,
            "title": "Fix the login page",
            "status": "running",
            "environment_kind": "anthropic_cloud",
            "repository": {"owner": "acme", "name": "web"},
            "other_repositories": [{"owner": "acme", "name": "docs"}],
            "branch": "claude/fix-login",
            "updated_at": "2026-12-10T09:30:00.000Z"
        })
    }

    #[test]
    fn two_ids_of_one_session_match() {
        assert!(same_session("cse_01ABC", "session_01ABC"));
        assert!(same_session("session_01ABC", "session_01ABC"));
        assert!(!same_session("cse_01ABC", "cse_01ABD"));
        assert!(!same_session("cse_", "session_"));
        assert!(!same_session("01ABC", "cse_01ABC"));
        assert_eq!(
            id_from_url("https://claude.ai/code/session_01ABC?from=cli&m=0"),
            Some("session_01ABC")
        );
        assert_eq!(id_from_url("https://claude.ai/code/"), None);
    }

    #[test]
    fn a_list_keeps_rows_with_a_cloud_session_id() {
        let answer = json!({
            "status": "ok",
            "sessions": [row("session_01ABC"), row("not-an-id"), row("cse_x-1"), 5],
            "truncated": true,
            "next_cursor": "c2"
        });
        let list = parse_list(&answer).unwrap();
        assert_eq!(list.sessions.len(), 2);
        assert!(list.truncated);
        assert_eq!(list.next_cursor.as_deref(), Some("c2"));
        let first = &list.sessions[0];
        assert_eq!(first.title, "Fix the login page");
        assert_eq!(first.status, Status::Running);
        assert_eq!(first.repository.as_ref().unwrap().slug(), "acme/web");
        assert_eq!(first.branch.as_deref(), Some("claude/fix-login"));
        assert_eq!(first.updated_at_ms, Some(1_796_895_000_000));
        assert!(first.uses_repository("ACME/Docs"));
        assert!(!first.uses_repository("acme/api"));
        assert_eq!(first.url(), "https://claude.ai/code/session_01ABC");
    }

    #[test]
    fn status_words_map_as_the_cli_reads_them() {
        for (word, status) in [
            ("running", Status::Running),
            ("requires_action", Status::NeedsInput),
            ("archived", Status::Archived),
            ("idle", Status::Idle),
            ("a_later_word", Status::Idle),
        ] {
            let mut value = row("session_1");
            value["status"] = json!(word);
            assert_eq!(Session::parse(&value).unwrap().status, status);
        }
    }

    #[test]
    fn a_bridge_row_is_a_remote_control_session() {
        let mut value = row("cse_1");
        value["environment_kind"] = json!("bridge");
        assert!(Session::parse(&value).unwrap().is_remote_control());
        assert!(!Session::parse(&row("cse_2")).unwrap().is_remote_control());
    }

    #[test]
    fn the_connection_word_gives_the_connected_mark() {
        // `row` is running and has no connection word.
        let parse = |status: &str, connection: Option<&str>| {
            let mut value = row("cse_1");
            value["status"] = json!(status);
            if let Some(word) = connection {
                value["connection_status"] = json!(word);
            }
            Session::parse(&value).unwrap()
        };
        for word in ["connected", "CONNECTION_STATUS_CONNECTED", " Connected "] {
            let session = parse("idle", Some(word));
            assert_eq!(session.connection, Connection::Connected, "{word}");
            assert!(session.is_connected());
        }
        assert_eq!(
            parse("idle", Some("CONNECTION_STATUS_DISCONNECTED")).connection,
            Connection::Disconnected
        );
        assert_eq!(
            parse("idle", Some("later_word")).connection,
            Connection::Unknown
        );
        // A running turn needs a connected machine, but a sleeping laptop
        // says so in the word.
        assert!(parse("running", None).is_connected());
        assert!(!parse("running", Some("disconnected")).is_connected());
        assert!(!parse("idle", None).is_connected());
        assert!(!parse("requires_action", None).is_connected());
        assert!(!parse("archived", Some("connected")).is_connected());
    }

    #[test]
    fn missing_fields_give_an_untitled_idle_row() {
        let session = Session::parse(&json!({"id": "session_1"})).unwrap();
        assert_eq!(session.title, "");
        assert_eq!(session.status, Status::Idle);
        assert_eq!(session.repository, None);
        assert_eq!(session.updated_at_ms, None);
    }

    #[test]
    fn a_refusal_gives_the_reason_and_a_message() {
        let refused = parse_list(&json!({
            "status": "unavailable",
            "reason": "started_by_session",
            "message": "Cloud sessions cannot be used from a program that was started inside a Claude Code session."
        }))
        .unwrap_err();
        assert_eq!(refused.reason, "started_by_session");
        assert!(!refused.can_retry);
        assert!(refused.message.contains("outside that session"));

        let later =
            parse_list(&json!({"status": "unavailable", "reason": "temporarily_unavailable"}))
                .unwrap_err();
        assert!(later.is_temporary() && later.can_retry);

        let unknown = parse_list(&json!({"status": "unavailable", "reason": "new_word", "message": "Words from the CLI."}))
            .unwrap_err();
        assert_eq!(unknown.message, "Words from the CLI.");
    }

    #[test]
    fn an_ok_answer_without_sessions_is_no_answer() {
        assert_eq!(
            parse_list(&json!({"status": "ok"})).unwrap_err().reason,
            "no_answer"
        );
    }

    #[test]
    fn details_merge_the_top_fields_into_the_row() {
        let session = parse_details(
            "session_1",
            &json!({
                "status": "ok",
                "title": "New title",
                "branch": "claude/b",
                "environment_kind": "bridge",
                "session": {"repository": {"owner": "acme", "name": "web"}, "status": "requires_action"}
            }),
        )
        .unwrap();
        assert_eq!(session.id, "session_1");
        assert_eq!(session.title, "New title");
        assert_eq!(session.status, Status::NeedsInput);
        assert!(session.is_remote_control());
        assert!(session.uses_repository("acme/web"));
    }

    #[test]
    fn a_transcript_page_keeps_entries_of_the_jsonl_shape() {
        let page = parse_transcript(&json!({
            "status": "ok",
            "entries": [
                {"type": "user", "uuid": "u1", "sessionId": "s", "message": {"role": "user", "content": "hi"}},
                {"type": "summary", "summary": "no uuid"},
                {"type": "assistant", "uuid": "a1", "sessionId": "s", "message": {"role": "assistant", "content": []}}
            ],
            "next_cursor": "next"
        }))
        .unwrap();
        assert_eq!(page.entries.len(), 2);
        assert_eq!(page.left_out, 1);
        assert_eq!(page.next_cursor.as_deref(), Some("next"));
        let refused =
            parse_transcript(&json!({"status": "unavailable", "reason": "forbidden"})).unwrap_err();
        assert!(refused.message.contains("claude.ai"));
    }

    #[test]
    fn session_ids_are_checked_before_use() {
        assert!(is_session_id("session_01HJKLMNOPQRSTUVWXYZ"));
        assert!(is_session_id("cse_abc-DEF_1"));
        for bad in [
            "",
            "session_",
            "cse_a b",
            "session_x;rm",
            "sesn_1",
            "--cloud",
            "cse_ä",
        ] {
            assert!(!is_session_id(bad), "{bad}");
        }
    }

    #[test]
    fn github_slug_reads_https_ssh_and_scp_remotes() {
        for remote in [
            "https://github.com/acme/web.git",
            "https://github.com/acme/web",
            "git@github.com:acme/web.git",
            "ssh://git@github.com/acme/web.git",
            "https://GitHub.com/acme/web/",
        ] {
            assert_eq!(github_slug(remote).as_deref(), Some("acme/web"), "{remote}");
        }
        for remote in [
            "https://gitlab.com/acme/web.git",
            "https://github.com/acme",
            "https://github.com/acme/web/tree/main",
            "/local/path",
            "https://github.com/-x/web",
        ] {
            assert_eq!(github_slug(remote), None, "{remote}");
        }
    }
}
