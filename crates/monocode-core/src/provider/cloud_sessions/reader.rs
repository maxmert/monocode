//! A Claude CLI process that only answers cloud-session reads.
//!
//! The process runs in stream-json mode and never gets a prompt, so it starts
//! no model turn. Monocode writes `control_request` lines to it and matches
//! each `control_response` by its `request_id`. The process stays open
//! between reads, because a new CLI takes a few seconds to start, and stops
//! after [`IDLE_LIMIT`] without reads.
//!
//! Example: the project `acme/web` opens. Monocode asks the reader of the
//! project's Claude account for `list_cloud_sessions`. Three seconds later the
//! tab of a running cloud session asks the same reader for the next page of
//! that session's transcript, and the CLI answers from the same process.

use super::{
    parse_details, parse_list, parse_transcript, List, Session, TranscriptPage, Unavailable,
    COULD_NOT_READ, LIST_LIMIT, NEEDS_NEWER_CLI,
};
use crate::accounts::Profile;
use crate::process;
use crate::provider::Kind;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// A reader with no reads for this long stops its process.
pub const IDLE_LIMIT: Duration = Duration::from_secs(120);
/// A process this old is replaced at its next read, as in the IDE extension,
/// so that a long-lived process never keeps stale account state.
const AGE_LIMIT: Duration = Duration::from_secs(30 * 60);
const START_TIMEOUT: Duration = Duration::from_secs(45);
const READ_TIMEOUT: Duration = Duration::from_secs(60);
/// Waits before the second and the third try of a read that the person asked
/// for, when the CLI answers `temporarily_unavailable`.
const RETRY_WAITS: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(4)];

/// The Claude account and CLI that a reader uses. Two projects with one
/// account share one reader.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReaderKey {
    pub binary: PathBuf,
    pub account: Profile,
}

impl ReaderKey {
    /// The key of `account` with the Claude CLI that chats use, or `None`
    /// when the Claude CLI is not installed.
    pub fn for_account(account: Profile) -> Option<Self> {
        Some(Self {
            binary: crate::provider::resolve(Kind::Claude)?,
            account,
        })
    }

    /// The CLI command with this account's environment, as a chat gets it,
    /// and no arguments yet.
    pub fn command(&self) -> Result<Command, String> {
        let mut command = Command::new(&self.binary);
        crate::scm::shell::apply_gui_env(&mut command);
        self.account.apply(Kind::Claude, &mut command)?;
        Ok(command)
    }
}

/// Answers that the stdout thread gives to the waiting reads.
#[derive(Default)]
struct Mailbox {
    answers: HashMap<String, Value>,
    /// Set when the process closed its stdout.
    ended: bool,
}

/// The process's stdin. The read path and the stdout thread share it, and
/// each line goes out in one write, so two lines never mix.
type Input = Arc<Mutex<Option<ChildStdin>>>;

struct Live {
    child: Child,
    stdin: Input,
    mailbox: Arc<(Mutex<Mailbox>, Condvar)>,
    started: Instant,
    /// A sign-out of the account stops the process, as it stops chats.
    _tracked: crate::accounts::Tracked,
    _registration: process::Registration,
}

/// One reader process for one [`ReaderKey`]. All methods block: call them
/// from a worker, never from a render or input handler.
pub struct Reader {
    key: ReaderKey,
    live: Mutex<Option<Live>>,
    last_read: Mutex<Instant>,
    next_id: AtomicU64,
}

impl Reader {
    pub fn new(key: ReaderKey) -> Self {
        Self {
            key,
            live: Mutex::new(None),
            last_read: Mutex::new(Instant::now()),
            next_id: AtomicU64::new(1),
        }
    }

    pub fn key(&self) -> &ReaderKey {
        &self.key
    }

    /// One page of the account's cloud sessions, newest first.
    pub fn list(&self, cursor: Option<&str>, by_person: bool) -> Result<List, Unavailable> {
        let mut request = json!({"subtype": "list_cloud_sessions", "limit": LIST_LIMIT});
        if let Some(cursor) = cursor {
            request["cursor"] = Value::from(cursor);
        }
        if by_person {
            request["user_initiated"] = Value::Bool(true);
        }
        self.read(request, by_person, parse_list)
    }

    /// The details of one cloud session.
    pub fn session(&self, id: &str, by_person: bool) -> Result<Session, Unavailable> {
        let request = json!({"subtype": "get_cloud_session", "session_id": id});
        self.read(request, by_person, |answer| parse_details(id, answer))
    }

    /// One page of a session's stored transcript, oldest entries first.
    /// `cursor` is the `next_cursor` of the page before.
    pub fn transcript(
        &self,
        id: &str,
        limit: u32,
        cursor: Option<&str>,
        by_person: bool,
    ) -> Result<TranscriptPage, Unavailable> {
        let mut request =
            json!({"subtype": "get_cloud_session_transcript", "session_id": id, "limit": limit});
        if let Some(cursor) = cursor {
            request["cursor"] = Value::from(cursor);
        }
        self.read(request, by_person, parse_transcript)
    }

    /// Stops the process when it had no reads for [`IDLE_LIMIT`]. This never
    /// waits: a read that starts the process holds the lock, and such a
    /// reader is not idle. So the UI thread can call it.
    pub fn retire_if_idle(&self) {
        if lock(&self.last_read).elapsed() < IDLE_LIMIT {
            return;
        }
        let live = match self.live.try_lock() {
            Ok(mut live) => live.take(),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner().take(),
            Err(std::sync::TryLockError::WouldBlock) => return,
        };
        if let Some(live) = live {
            retire(live);
        }
    }

    /// Stops the process now. The next read starts a new one.
    pub fn stop(&self) {
        if let Some(live) = lock(&self.live).take() {
            retire(live);
        }
    }

    fn read<T>(
        &self,
        request: Value,
        by_person: bool,
        parse: impl Fn(&Value) -> Result<T, Unavailable>,
    ) -> Result<T, Unavailable> {
        let mut waits = RETRY_WAITS.iter();
        loop {
            let answer = self.ask(request.clone())?;
            debug_shape(&request, &answer);
            match parse(&answer) {
                Err(refused) if refused.is_temporary() && by_person => match waits.next() {
                    Some(wait) => thread::sleep(*wait),
                    None => return Err(refused),
                },
                result => return result,
            }
        }
    }

    /// Sends one control request and gives the `response` of its answer.
    fn ask(&self, request: Value) -> Result<Value, Unavailable> {
        *lock(&self.last_read) = Instant::now();
        let id = format!("cloud-{}", self.next_id.fetch_add(1, Ordering::Relaxed));
        let mailbox = {
            let mut live = lock(&self.live);
            let stale = live.as_ref().is_some_and(|live| {
                live.started.elapsed() >= AGE_LIMIT || lock(&live.mailbox.0).ended
            });
            if stale {
                retire(live.take().expect("checked above"));
            }
            if live.is_none() {
                *live = Some(self.start()?);
            }
            let current = live.as_mut().expect("started above");
            let line = json!({"type": "control_request", "request_id": id, "request": request});
            if !write_line(&current.stdin, &line) {
                retire(live.take().expect("present above"));
                return Err(Unavailable::new("cannot_start", COULD_NOT_READ, true));
            }
            current.mailbox.clone()
        };
        let answer = wait_for(&mailbox, &id, READ_TIMEOUT)?;
        response_of(&answer)
    }

    fn start(&self) -> Result<Live, Unavailable> {
        let mut command = self
            .key
            .command()
            .map_err(|error| Unavailable::new("cannot_start", error, true))?;
        command
            .args([
                "--print",
                "--verbose",
                // A reader runs no turn: it needs no saved session, no MCP
                // server and no hook, as the model catalog query.
                "--no-session-persistence",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--strict-mcp-config",
                "--mcp-config",
                "{\"mcpServers\":{}}",
                "--settings",
                "{\"disableAllHooks\":true}",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(home) = home_dir() {
            // No project folder, so no project settings or hooks load.
            command.current_dir(home);
        }
        process::isolate(&mut command);
        let mut child = command.spawn().map_err(|error| {
            Unavailable::new(
                "cannot_start",
                format!("Could not start Claude Code to read cloud sessions: {error}"),
                true,
            )
        })?;
        let registration = process::register(child.id());
        let tracked = crate::accounts::track(child.id(), Kind::Claude, &self.key.account);
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            process::terminate(&mut child);
            return Err(Unavailable::new("cannot_start", COULD_NOT_READ, true));
        };
        let mailbox = Arc::new((Mutex::new(Mailbox::default()), Condvar::new()));
        let stdin: Input = Arc::new(Mutex::new(Some(stdin)));
        let live = Live {
            child,
            stdin: stdin.clone(),
            mailbox: mailbox.clone(),
            started: Instant::now(),
            _tracked: tracked,
            _registration: registration,
        };
        thread::spawn(move || pump(stdout, mailbox, stdin));
        let init = json!({"type": "control_request", "request_id": "cloud-init", "request": {"subtype": "initialize"}});
        let ready = if write_line(&live.stdin, &init) {
            wait_for(&live.mailbox, "cloud-init", START_TIMEOUT)
        } else {
            Err(Unavailable::new("cannot_start", COULD_NOT_READ, true))
        };
        match ready {
            Ok(_) => Ok(live),
            Err(error) => {
                retire(live);
                Err(error)
            }
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop();
    }
}

/// True when `MONOCODE_CLOUD_DEBUG` is set.
fn debugging() -> bool {
    std::env::var_os("MONOCODE_CLOUD_DEBUG").is_some()
}

/// A word of the service, such as `user` or `connected`, for a debug line.
/// Any other text becomes `?`, so a debug line never shows content.
fn word(value: &Value) -> &str {
    value
        .as_str()
        .filter(|word| {
            !word.is_empty()
                && word.len() <= 40
                && word
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
        .unwrap_or("?")
}

/// Counts the words of `key` in `rows`, as `user:3,assistant:5`.
fn word_counts<'a>(rows: impl IntoIterator<Item = &'a Value>, key: &str) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for row in rows {
        let word = word(&row[key]);
        match counts.iter_mut().find(|(known, _)| known == word) {
            Some((_, count)) => *count += 1,
            None => counts.push((word.to_owned(), 1)),
        }
    }
    counts
        .iter()
        .map(|(word, count)| format!("{word}:{count}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// With `MONOCODE_CLOUD_DEBUG` set, writes the shape of each answer to
/// stderr: its keys, the length of its lists, the keys of its first row, and
/// the service's words in the rows, never their text. The requests have no
/// public documentation, so this shows what a newer CLI sends.
///
/// Example: `monocode cloud: get_cloud_session_transcript status=ok
/// reason=- keys=[entries,status] entries=2 first=[message,sessionId,type,
/// uuid] types=[user:1,assistant:1]`.
fn debug_shape(request: &Value, answer: &Value) {
    if !debugging() {
        return;
    }
    let keys = |value: &Value| {
        value
            .as_object()
            .map(|object| object.keys().cloned().collect::<Vec<_>>().join(","))
            .unwrap_or_default()
    };
    let lists = answer
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| value.as_array().map(|list| format!("{key}={}", list.len())))
        .collect::<Vec<_>>()
        .join(" ");
    let first = [
        &answer["sessions"][0],
        &answer["entries"][0],
        &answer["session"],
    ]
    .into_iter()
    .find(|row| row.is_object())
    .map(keys)
    .unwrap_or_default();
    let mut words = String::new();
    if let Some(entries) = answer["entries"].as_array() {
        words = format!(" types=[{}]", word_counts(entries, "type"));
    }
    let rows: Vec<&Value> = answer["sessions"]
        .as_array()
        .map(|rows| rows.iter().collect())
        .unwrap_or_else(|| {
            [&answer["session"]]
                .into_iter()
                .filter(|row| row.is_object())
                .collect()
        });
    if !rows.is_empty() {
        for key in [
            "environment_kind",
            "status",
            "connection_status",
            "worker_status",
            "lifecycle_status",
        ] {
            words.push_str(&format!(
                " {key}=[{}]",
                word_counts(rows.iter().copied(), key)
            ));
        }
    }
    eprintln!(
        "monocode cloud: {} status={} reason={} keys=[{}] {lists} first=[{first}]{words}",
        request["subtype"].as_str().unwrap_or("?"),
        answer["status"].as_str().unwrap_or("?"),
        answer["reason"].as_str().unwrap_or("-"),
        keys(answer),
    );
}

/// With `MONOCODE_CLOUD_DEBUG` set, writes what one read of a tab gave: the
/// entries that the service stored, the entries that monocode kept, the
/// chat rows that they made, and the entry types. It writes no text.
///
/// Example: `monocode cloud: read kind=bridge stored=0 kept=0 rows=0
/// types=[]` says that the service stored no entries for that Remote
/// Control session.
pub fn debug_read(environment_kind: Option<&str>, follow: &super::Follow, rows: usize) {
    if !debugging() {
        return;
    }
    let kind = Value::from(environment_kind.unwrap_or("?"));
    let kind = word(&kind);
    eprintln!(
        "monocode cloud: read kind={kind} stored={} kept={} rows={rows} types=[{}]",
        follow.stored(),
        follow.entries().len(),
        word_counts(follow.entries(), "type"),
    );
}

/// Writes one JSON line. False when the process closed its stdin.
fn write_line(stdin: &Input, value: &Value) -> bool {
    let line = format!("{value}\n");
    lock(stdin).as_mut().is_some_and(|pipe| {
        pipe.write_all(line.as_bytes())
            .and_then(|_| pipe.flush())
            .is_ok()
    })
}

/// Reads the process's stdout until it closes. The CLI sends its own control
/// requests to the host only during a turn. A reader has no turn, so it
/// refuses any such request at once, and the CLI never waits for an answer.
fn pump(stdout: impl std::io::Read, mailbox: Arc<(Mutex<Mailbox>, Condvar)>, stdin: Input) {
    let reader = BufReader::new(stdout);
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let Ok(frame) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match frame["type"].as_str() {
            Some("control_response") => {
                if let Some(id) = frame["response"]["request_id"].as_str() {
                    let (lock_, ready) = &*mailbox;
                    lock(lock_)
                        .answers
                        .insert(id.to_owned(), frame["response"].clone());
                    ready.notify_all();
                }
            }
            Some("control_request") => {
                let reply = json!({"type": "control_response", "response": {
                    "subtype": "error",
                    "request_id": frame["request_id"],
                    "error": "This Claude Code process only reads cloud sessions."
                }});
                write_line(&stdin, &reply);
            }
            _ => {}
        }
    }
    let (lock_, ready) = &*mailbox;
    lock(lock_).ended = true;
    ready.notify_all();
}

fn wait_for(
    mailbox: &Arc<(Mutex<Mailbox>, Condvar)>,
    id: &str,
    timeout: Duration,
) -> Result<Value, Unavailable> {
    let (lock_, ready) = &**mailbox;
    let deadline = Instant::now() + timeout;
    let mut state = lock(lock_);
    loop {
        if let Some(answer) = state.answers.remove(id) {
            return Ok(answer);
        }
        if state.ended {
            return Err(Unavailable::new("cannot_start", COULD_NOT_READ, true));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Unavailable::new(
                "no_answer",
                "Claude Code did not answer in time. Try again in a moment.",
                true,
            ));
        }
        state = ready
            .wait_timeout(state, left)
            .map(|(state, _)| state)
            .unwrap_or_else(|poisoned| poisoned.into_inner().0);
    }
}

/// The `response` of a successful answer. An error answer means that this
/// CLI does not know the request, or that it refused the request's fields.
fn response_of(answer: &Value) -> Result<Value, Unavailable> {
    if answer["subtype"] == "success" {
        return Ok(answer["response"].clone());
    }
    let error = answer["error"].as_str().unwrap_or_default();
    let lower = error.to_ascii_lowercase();
    if lower.contains("unsupported") || lower.contains("unknown") || lower.contains("not supported")
    {
        Err(Unavailable::new("unsupported", NEEDS_NEWER_CLI, true))
    } else if error.trim().is_empty() {
        Err(Unavailable::new("failed", COULD_NOT_READ, true))
    } else {
        Err(Unavailable::new("failed", error.trim(), true))
    }
}

/// Stops the process without cutting off a sign-in write: see [`process::retire`].
/// Stop a reader process on a background thread.
fn retire(live: Live) {
    let Live {
        child,
        stdin,
        _tracked: tracked,
        _registration: registration,
        ..
    } = live;
    drop(lock(&stdin).take());
    retire_child(child, (tracked, registration));
}

/// Stops `child` on a background thread, as [`process::retire`] does. `held`
/// is the child's registration and account tracking: they stay until the
/// process is gone, so that a quit or a sign-out still finds it.
pub(super) fn retire_child(child: Child, held: impl Send + 'static) {
    #[cfg(unix)]
    {
        let mut child = child;
        drop(child.stdin.take());
        let pid = child.id();
        // std never reaps a dropped Child; `retire_pid` waits for it.
        drop(child);
        std::thread::spawn(move || {
            process::retire_pid(pid, || {});
            drop(held);
        });
    }
    #[cfg(not(unix))]
    std::thread::spawn(move || {
        let mut child = child;
        process::terminate(&mut child);
        drop(held);
    });
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A fake `claude` that answers `initialize`, a list and one transcript
    /// page, and records the requests that it got.
    pub(crate) fn fake_cli(dir: &std::path::Path, body: &str) -> ReaderKey {
        let script = dir.join("claude");
        std::fs::write(
            &script,
            format!(
                r#"#!/usr/bin/env python3
import json, sys
log = open({log:?}, "a")
def out(v):
    print(json.dumps(v), flush=True)
for line in sys.stdin:
    m = json.loads(line)
    if m.get("type") != "control_request":
        continue
    log.write(json.dumps(m["request"]) + "\n"); log.flush()
    rid = m["request_id"]; r = m["request"]; s = r["subtype"]
{body}
"#,
                log = dir.join("requests.jsonl").display().to_string()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        ReaderKey {
            binary: script,
            account: Profile::default(),
        }
    }

    const ANSWERS: &str = r#"
    if s == "initialize":
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": {}}})
    elif s == "list_cloud_sessions":
        out({"type": "control_request", "request_id": "cli-1", "request": {"subtype": "can_use_tool"}})
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": {
            "status": "ok", "sessions": [{"id": "session_1", "title": "Fix login", "status": "running",
            "repository": {"owner": "acme", "name": "web"}}]}}})
    elif s == "get_cloud_session_transcript":
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": {
            "status": "ok", "entries": [{"type": "user", "uuid": "u1", "sessionId": "x"}], "next_cursor": "c2"}}})
    else:
        out({"type": "control_response", "response": {"subtype": "error", "request_id": rid, "error": "Unsupported control request subtype: " + s}})
"#;

    #[test]
    fn one_process_answers_several_reads() {
        let dir = tempfile::tempdir().unwrap();
        let reader = Reader::new(fake_cli(dir.path(), ANSWERS));
        let list = reader.list(None, true).unwrap();
        assert_eq!(list.sessions[0].title, "Fix login");
        let page = reader
            .transcript("session_1", 1000, Some("c1"), false)
            .unwrap();
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.next_cursor.as_deref(), Some("c2"));
        let unknown = reader.session("session_1", false).unwrap_err();
        assert_eq!(unknown.reason, "unsupported");
        reader.stop();
        let requests = std::fs::read_to_string(dir.path().join("requests.jsonl")).unwrap();
        let requests: Vec<Value> = requests
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(requests[0]["subtype"], "initialize");
        assert_eq!(requests[1]["subtype"], "list_cloud_sessions");
        assert_eq!(requests[1]["user_initiated"], true);
        assert_eq!(requests[2]["cursor"], "c1");
        // One initialize: the three reads used one process.
        assert_eq!(
            requests
                .iter()
                .filter(|r| r["subtype"] == "initialize")
                .count(),
            1
        );
    }

    #[test]
    fn a_temporary_refusal_is_tried_again_only_for_the_person() {
        let dir = tempfile::tempdir().unwrap();
        let body = r#"
    if s == "initialize":
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": {}}})
    else:
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": {
            "status": "unavailable", "reason": "temporarily_unavailable"}}})
"#;
        let reader = Reader::new(fake_cli(dir.path(), body));
        let refused = reader.list(None, false).unwrap_err();
        assert!(refused.is_temporary());
        reader.stop();
        let requests = std::fs::read_to_string(dir.path().join("requests.jsonl")).unwrap();
        assert_eq!(
            requests.lines().count(),
            2,
            "a background read has no retry"
        );
    }

    #[test]
    fn a_cli_that_exits_gives_cannot_start() {
        let dir = tempfile::tempdir().unwrap();
        let reader = Reader::new(fake_cli(dir.path(), "    sys.exit(0)"));
        assert_eq!(reader.list(None, false).unwrap_err().reason, "cannot_start");
    }
}
