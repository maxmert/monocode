//! Claude Remote Control. The Claude CLI relays a local conversation to the
//! Claude app and claude.ai/code, and Claude still runs on this computer.
//!
//! A conversation with Remote Control keeps its Claude process open between
//! turns ("held"), outside the warm pool and its time limit. A watcher reads
//! every held process, so a turn that the Claude app starts reaches the app:
//! the watcher buffers its frames and asks the app to attach a turn to them.
use super::*;
use std::collections::{HashSet, VecDeque};
use std::sync::OnceLock;

static REQUEST_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
const WATCH_INTERVAL: Duration = Duration::from_millis(40);
const ENABLE_TIMEOUT: Duration = Duration::from_secs(60);
const SETTLE_TIMEOUT: Duration = Duration::from_secs(15);
/// The longest time that a stopped turn's last frames are dropped.
const MUTE_LIMIT: Duration = Duration::from_secs(30);
/// The phone's prompt is near the end of a long Claude transcript.
const TRANSCRIPT_TAIL: u64 = 8 * 1024 * 1024;
const PHONE_PROMPT: &str = "Message from the Claude app";

/// The relay link that Claude reports for one conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Opens this conversation in a browser or in the Claude app.
    pub session_url: String,
    pub bridge_session_id: String,
    /// Claude's relay state, such as `ready` or `connected`.
    pub state: String,
}

impl Link {
    fn parse(response: &Value) -> Option<Self> {
        let session_url = response["session_url"]
            .as_str()
            .filter(|url| url.starts_with("https://"))?;
        Some(Self {
            session_url: session_url.into(),
            bridge_session_id: response["bridge_session_id"]
                .as_str()
                .unwrap_or_default()
                .into(),
            state: "ready".into(),
        })
    }
}

/// What the watcher tells the app about a conversation it holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// The link changed. `None` means Remote Control is off; `error` says why.
    Link {
        session: i64,
        link: Option<Link>,
        error: Option<String>,
    },
    /// The Claude app started a turn. Attach to it with [`super::attach`].
    TurnStarted { session: i64 },
}

/// Remote Control state that one Claude process keeps across its turns.
#[derive(Default)]
pub(super) struct State {
    /// The link, once Claude confirms Remote Control.
    pub link: Option<Link>,
    /// The session's name in the Claude app.
    pub name: Option<String>,
    /// Remote Control requests that wait for Claude's reply: id, enabled.
    requests: HashMap<String, bool>,
    /// Live setting changes that Claude has not confirmed. The prompt waits.
    pub live_pending: HashSet<String>,
    /// Prompts that this app wrote. Any other prompt came from the Claude app.
    pub own_prompts: HashSet<String>,
    /// Claude's transcript for this conversation, once found.
    transcript: Option<PathBuf>,
    /// Why Claude refused the last Remote Control request.
    failure: Option<String>,
}

impl State {
    /// Remote Control is on, or Claude still has to answer a request for it.
    pub(super) fn active(&self) -> bool {
        self.link.is_some() || !self.requests.is_empty()
    }
    /// The state that a new turn on the same process continues with.
    pub(super) fn carry(&mut self) -> Self {
        Self {
            link: self.link.clone(),
            name: self.name.clone(),
            requests: std::mem::take(&mut self.requests),
            live_pending: HashSet::new(),
            own_prompts: std::mem::take(&mut self.own_prompts),
            transcript: self.transcript.clone(),
            failure: None,
        }
    }
}

/// A new id for a prompt or control request that this app writes to Claude.
pub(super) fn prompt_uuid(protocol: &mut Protocol) -> String {
    let id = lifecycle::claude_session_id();
    protocol.remote.own_prompts.insert(id.clone());
    id
}

impl Protocol {
    /// Asks Claude to turn Remote Control on or off. The reply is a frame.
    pub(super) fn request_remote_control(
        &mut self,
        enabled: bool,
        name: Option<String>,
        stdin: &mut impl Write,
    ) -> Result<String, String> {
        let id = format!(
            "native-rc-{}",
            REQUEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        let mut request = json!({"subtype":"remote_control","enabled":enabled});
        if enabled {
            let name = name
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty());
            if let Some(name) = &name {
                request["name"] = name.as_str().into();
            }
            self.remote.name = name;
        }
        write_json(
            stdin,
            json!({"type":"control_request","request_id":id,"request":request}),
        )?;
        self.remote.requests.insert(id.clone(), enabled);
        Ok(id)
    }

    /// Writes the control requests of a live setting switch. The prompt
    /// waits until Claude confirms all of them.
    pub(super) fn request_live_switch(
        &mut self,
        requests: Vec<Value>,
        stdin: &mut impl Write,
    ) -> Result<(), String> {
        for request in requests {
            let id = format!(
                "native-live-{}",
                REQUEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
            );
            write_json(
                stdin,
                json!({"type":"control_request","request_id":id,"request":request}),
            )?;
            self.remote.live_pending.insert(id);
        }
        Ok(())
    }

    /// Remote Control and live-setting frames. `None` leaves the frame to
    /// the turn's normal handling.
    pub(super) fn remote_frame(
        &mut self,
        v: &Value,
        stdin: &mut impl Write,
    ) -> Result<Option<Vec<Event>>, String> {
        match v["type"].as_str() {
            Some("control_response") => {
                let response = &v["response"];
                let id = response["request_id"].as_str().unwrap_or_default();
                let success = response["subtype"] == "success";
                if let Some(enabled) = self.remote.requests.remove(id) {
                    let event = if !success {
                        let error = failure(response);
                        self.remote.failure = Some(error.clone());
                        Event::RemoteControlFailed(error)
                    } else if !enabled {
                        self.remote.link = None;
                        Event::RemoteControl(None)
                    } else if let Some(link) = Link::parse(&response["response"]) {
                        self.remote.link = Some(link.clone());
                        Event::RemoteControl(Some(link))
                    } else {
                        let error = "Claude did not return a Remote Control link.".to_owned();
                        self.remote.failure = Some(error.clone());
                        Event::RemoteControlFailed(error)
                    };
                    return Ok(Some(vec![event]));
                }
                if self.remote.live_pending.remove(id) {
                    let mut events = Vec::new();
                    if !success {
                        events.push(Event::Status(format!(
                            "Claude did not apply the new setting: {}",
                            failure(response)
                        )));
                    }
                    if self.remote.live_pending.is_empty() {
                        self.claude_prompt(stdin)?;
                    }
                    return Ok(Some(events));
                }
                Ok(None)
            }
            Some("system") if v["subtype"] == "bridge_state" => Ok(Some(
                self.bridge_state(v)
                    .map(|link| vec![Event::RemoteControl(Some(link))])
                    .unwrap_or_default(),
            )),
            Some("command_lifecycle") => {
                let Some(id) = v["command_uuid"].as_str() else {
                    return Ok(Some(Vec::new()));
                };
                if v["state"] != "started" {
                    if v["state"] == "completed" {
                        self.remote.own_prompts.remove(id);
                    }
                    return Ok(Some(Vec::new()));
                }
                if self.remote.own_prompts.contains(id) {
                    return Ok(Some(Vec::new()));
                }
                Ok(Some(vec![Event::RemotePrompt(self.phone_prompt(id))]))
            }
            _ => Ok(None),
        }
    }

    fn bridge_state(&mut self, v: &Value) -> Option<Link> {
        let link = self.remote.link.as_mut()?;
        let state = v["state"].as_str().filter(|state| !state.is_empty())?;
        if link.state == state {
            return None;
        }
        link.state = state.into();
        Some(link.clone())
    }

    /// The text of a prompt from the Claude app. Claude does not echo it on
    /// the stream, but it writes the prompt to its transcript first.
    fn phone_prompt(&mut self, id: &str) -> String {
        let Some(session) = self.request.provider_id.clone() else {
            return PHONE_PROMPT.into();
        };
        if self.remote.transcript.is_none() {
            self.remote.transcript = self
                .request
                .settings
                .account
                .home(Kind::Claude)
                .ok()
                .and_then(|home| find_transcript(&home, &session));
        }
        self.remote
            .transcript
            .as_deref()
            .and_then(|path| prompt_text(path, id))
            .unwrap_or_else(|| PHONE_PROMPT.into())
    }
}

fn failure(response: &Value) -> String {
    response["error"]
        .as_str()
        .or_else(|| response["error"]["message"].as_str())
        .filter(|error| !error.trim().is_empty())
        .unwrap_or("Claude refused the request.")
        .to_owned()
}

fn find_transcript(home: &Path, session: &str) -> Option<PathBuf> {
    let name = format!("{session}.jsonl");
    std::fs::read_dir(home.join("projects"))
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(&name))
        .find(|path| path.is_file())
}

/// The user text of one transcript entry, read from the end of the file.
pub(super) fn prompt_text(path: &Path, uuid: &str) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(TRANSCRIPT_TAIL)))
        .ok()?;
    let needle = format!("\"uuid\":\"{uuid}\"");
    BufReader::new(file)
        .split(b'\n')
        .map_while(Result::ok)
        .filter(|line| {
            line.windows(needle.len())
                .any(|window| window == needle.as_bytes())
        })
        .filter_map(|line| serde_json::from_slice::<Value>(&line).ok())
        .find(|entry| entry["uuid"] == uuid && entry["type"] == "user")
        .and_then(|entry| {
            let content = &entry["message"]["content"];
            let text = match content.as_str() {
                Some(text) => text.to_owned(),
                None => content
                    .as_array()?
                    .iter()
                    .filter(|block| block["type"] == "text")
                    .filter_map(|block| block["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
            };
            (!text.trim().is_empty()).then_some(text)
        })
}

/// The control requests that move a running Claude process from `from` to
/// `to`. `None` means only a new process can apply the difference.
pub(super) fn live_switch(from: &Request, to: &Request) -> Option<Vec<Value>> {
    if from.kind != Kind::Claude || to.kind != Kind::Claude {
        return None;
    }
    let read_only = |r: &Request| r.settings.access == AccessMode::ReadOnly;
    let mode = |r: &Request| {
        if r.settings.plan {
            "plan"
        } else {
            r.settings.access.claude()
        }
    };
    // Read-only access limits the tools at launch, and Claude accepts
    // bypassPermissions only from a process that started with it.
    if read_only(from) != read_only(to)
        || (mode(to) == "bypassPermissions" && mode(from) != "bypassPermissions")
    {
        return None;
    }
    let mut patched = from.clone();
    patched.model = to.model.clone();
    {
        let (s, t) = (&mut patched.settings, &to.settings);
        s.model = t.model.clone();
        s.effort = t.effort.clone();
        s.fast = t.fast;
        s.thinking = t.thinking;
        s.plan = t.plan;
        s.access = t.access;
        s.model_settings = t.model_settings.clone();
        // These change the next prompt, not the Claude launch.
        s.operator = t.operator;
        s.operator_enabled = t.operator_enabled;
        s.orchestrator = t.orchestrator;
        s.usage_limit = t.usage_limit.clone();
        s.service_tier = t.service_tier.clone();
        s.new_worktree = t.new_worktree;
        s.worktree_base = t.worktree_base.clone();
    }
    if parked::key(&patched) != parked::key(to) {
        return None;
    }
    let mut requests = Vec::new();
    let (from_model, to_model) = (claude_model(from), claude_model(to));
    if from_model != to_model {
        requests.push(
            json!({"subtype":"set_model","model":to_model.unwrap_or_else(|| "default".into())}),
        );
    }
    if mode(from) != mode(to) {
        requests.push(json!({"subtype":"set_permission_mode","mode":mode(to)}));
    }
    let mut flags = serde_json::Map::new();
    let from_effort = claude_effort(from.model.as_deref(), from.settings.effort.as_deref());
    let to_effort = claude_effort(to.model.as_deref(), to.settings.effort.as_deref());
    if from_effort != to_effort {
        // Claude has no request that returns effort to its own default.
        let (level, ultracode) = to_effort?;
        flags.insert("effortLevel".into(), level.into());
        flags.insert("ultracode".into(), ultracode.into());
    }
    if from.settings.fast != to.settings.fast {
        flags.insert("fastMode".into(), to.settings.fast.into());
    }
    let thinking = |r: &Request| r.settings.thinking == Some(true);
    if thinking(from) != thinking(to) {
        flags.insert("alwaysThinkingEnabled".into(), thinking(to).into());
    }
    if !flags.is_empty() {
        // Repeat the launch's own flags, so a replacing update keeps them.
        if to.settings.disable_claude_hooks {
            flags.insert("disableAllHooks".into(), true.into());
        }
        if to.settings.fast {
            flags.insert("fastMode".into(), true.into());
        }
        if thinking(to) {
            flags.insert("alwaysThinkingEnabled".into(), true.into());
        }
        if let Some((level, ultracode)) = to_effort {
            flags.insert("effortLevel".into(), level.into());
            flags.insert("ultracode".into(), ultracode.into());
        }
        requests.push(json!({"subtype":"apply_flag_settings","settings":flags}));
    }
    Some(requests)
}

/// A Claude process with Remote Control, between turns.
pub(super) struct Held {
    pub wire: parked::Wire,
    pub protocol: Protocol,
    /// Frames of a turn that the Claude app started, before a turn attached.
    pub buffer: VecDeque<Vec<u8>>,
    announced: bool,
    /// After a Stop, the stopped turn's last frames still arrive. They are
    /// dropped up to its result (or for a short time), so they never look
    /// like a new turn.
    muted: Option<Instant>,
}

impl Held {
    fn read(&mut self, session: i64, line: Vec<u8>, notices: &mut Vec<Notice>) {
        let Ok(value) = serde_json::from_slice::<Value>(&line) else {
            return;
        };
        if let Some(since) = self.muted {
            if claude_turn_result(&value) || since.elapsed() >= MUTE_LIMIT {
                self.muted = None;
            }
            if self.muted.is_some() || claude_turn_result(&value) {
                return;
            }
        }
        if value["type"] == "control_response"
            || (value["type"] == "system" && value["subtype"] == "bridge_state")
        {
            // Replies to this app's requests and relay state: never a turn.
            let events = self
                .protocol
                .remote_frame(&value, &mut self.wire.stdin)
                .ok()
                .flatten()
                .unwrap_or_default();
            for event in events {
                match event {
                    Event::RemoteControl(link) => notices.push(Notice::Link {
                        session,
                        link,
                        error: None,
                    }),
                    Event::RemoteControlFailed(error) => notices.push(Notice::Link {
                        session,
                        link: self.protocol.remote.link.clone(),
                        error: Some(error),
                    }),
                    _ => {}
                }
            }
            return;
        }
        if !self.announced {
            if !starts_turn(&value) {
                // A host request between turns still needs its answer.
                if value["type"] == "control_request" {
                    let _ = write_json(
                        &mut self.wire.stdin,
                        json!({"type":"control_response","response":{"subtype":"error","request_id":value["request_id"],"error":"Unsupported host request"}}),
                    );
                }
                return;
            }
            self.announced = true;
            notices.push(Notice::TurnStarted { session });
        }
        self.buffer.push_back(line);
    }

    /// Reads frames until `done` holds or the time runs out. Remote Control
    /// replies reach the protocol; a turn that starts meanwhile is buffered.
    fn settle(
        &mut self,
        session: i64,
        timeout: Duration,
        done: impl Fn(&Protocol) -> bool,
        notices: &mut Vec<Notice>,
    ) -> Result<(), String> {
        let started = Instant::now();
        while !done(&self.protocol) {
            if started.elapsed() >= timeout {
                return Err("Claude did not answer in time.".into());
            }
            let line = match self.wire.rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Ok(line)) => line,
                Ok(Err(error)) => return Err(error),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("Claude stopped.".into());
                }
            };
            self.read(session, line, notices);
        }
        Ok(())
    }
}

fn starts_turn(v: &Value) -> bool {
    match v["type"].as_str() {
        Some("command_lifecycle") => matches!(v["state"].as_str(), Some("queued" | "started")),
        Some("assistant" | "user" | "stream_event") => true,
        Some("system") => v["subtype"] == "init",
        Some("control_request") => v["request"]["subtype"] == "can_use_tool",
        _ => false,
    }
}

fn registry() -> &'static Mutex<HashMap<i64, Held>> {
    static HELD: OnceLock<Mutex<HashMap<i64, Held>>> = OnceLock::new();
    HELD.get_or_init(Default::default)
}

type Notifier = Box<dyn Fn(Notice) + Send + Sync>;
fn notifier() -> &'static Mutex<Option<Notifier>> {
    static NOTIFIER: OnceLock<Mutex<Option<Notifier>>> = OnceLock::new();
    NOTIFIER.get_or_init(Default::default)
}

/// The app receives held conversations' notices here, on a worker thread.
pub fn set_notifier(notify: impl Fn(Notice) + Send + Sync + 'static) {
    *notifier().lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(notify));
}

fn notify(notices: Vec<Notice>) {
    if notices.is_empty() {
        return;
    }
    if let Some(notify) = &*notifier().lock().unwrap_or_else(|e| e.into_inner()) {
        for notice in notices {
            notify(notice);
        }
    }
}

fn busy() -> &'static Mutex<HashSet<i64>> {
    static BUSY: OnceLock<Mutex<HashSet<i64>>> = OnceLock::new();
    BUSY.get_or_init(Default::default)
}

/// Marks a conversation whose held process an idle request uses.
struct Busy(i64);
impl Busy {
    fn new(session: i64) -> Self {
        busy().lock().unwrap().insert(session);
        Self(session)
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        busy().lock().unwrap().remove(&self.0);
    }
}

/// The held process for a turn. An idle request of the same conversation
/// (turning Remote Control on, a settings sync) finishes first.
pub(super) fn take_for_turn(session: i64) -> Option<Held> {
    let deadline = Instant::now() + ENABLE_TIMEOUT + SETTLE_TIMEOUT;
    loop {
        if let Some(held) = take(session) {
            return Some(held);
        }
        if !busy().lock().unwrap().contains(&session) || Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(25));
    }
}

/// The held process of a conversation, for its next turn.
pub(super) fn take(session: i64) -> Option<Held> {
    let mut held = registry().lock().unwrap().remove(&session)?;
    if !matches!(held.wire.child.try_wait(), Ok(None)) {
        drop(held);
        notify(vec![stopped(session)]);
        return None;
    }
    process::mark_idle(held.wire.child.id(), false);
    held.protocol.remote.live_pending.clear();
    Some(held)
}

/// Keeps a conversation's Claude process open after a turn.
pub(super) fn put(session: i64, wire: parked::Wire, mut protocol: Protocol, muted: bool) {
    let muted = muted.then(Instant::now);
    protocol.emitted.clear();
    protocol.tools.clear();
    protocol.active_compaction = None;
    protocol.claude_tools.clear();
    protocol.request.prompt.clear();
    protocol.request.settings.attachments.clear();
    protocol.request.settings.turns.clear();
    protocol.remote_attached = false;
    process::mark_idle(wire.child.id(), true);
    insert(
        session,
        Held {
            wire,
            protocol,
            buffer: VecDeque::new(),
            announced: false,
            muted,
        },
    );
}

fn insert(session: i64, held: Held) {
    let replaced = registry().lock().unwrap().insert(session, held);
    // Dropping a process can wait on its threads; never under the lock.
    drop(replaced);
    static WATCH: OnceLock<()> = OnceLock::new();
    WATCH.get_or_init(|| {
        thread::spawn(|| loop {
            thread::sleep(WATCH_INTERVAL);
            watch();
        });
    });
}

fn watch() {
    let mut notices = Vec::new();
    let ended = {
        let mut held = registry().lock().unwrap();
        let mut ended = Vec::new();
        for (session, entry) in held.iter_mut() {
            loop {
                match entry.wire.rx.try_recv() {
                    Ok(Ok(line)) => entry.read(*session, line, &mut notices),
                    Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected) => {
                        ended.push(*session);
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
            if !ended.contains(session) && !matches!(entry.wire.child.try_wait(), Ok(None)) {
                ended.push(*session);
            }
        }
        ended
            .into_iter()
            .filter_map(|session| held.remove(&session).map(|entry| (session, entry)))
            .collect::<Vec<_>>()
    };
    for (session, entry) in ended {
        drop(entry);
        notices.push(stopped(session));
    }
    notify(notices);
}

fn stopped(session: i64) -> Notice {
    Notice::Link {
        session,
        link: None,
        error: Some("Claude stopped, so Remote Control is off.".into()),
    }
}

/// The current link of a conversation whose process is held.
pub fn link(session: i64) -> Option<Link> {
    registry()
        .lock()
        .unwrap()
        .get(&session)
        .and_then(|held| held.protocol.remote.link.clone())
}

/// Whether the Claude app started a turn that no turn attached to yet.
pub fn waiting(session: i64) -> bool {
    registry()
        .lock()
        .unwrap()
        .get(&session)
        .is_some_and(|held| held.announced)
}

/// Closes a conversation's held process, for example with its tab.
pub fn forget(session: i64) {
    let held = registry().lock().unwrap().remove(&session);
    drop(held);
}

/// A held process that the next turn replaces: Remote Control off, closed.
pub(super) fn release(mut held: Held) {
    let _ = held
        .protocol
        .request_remote_control(false, None, &mut held.wire.stdin);
}

/// Turns Remote Control on or off while no turn runs in the conversation.
/// Blocks up to a minute: call it from a worker.
pub fn set(
    session: i64,
    request: Request,
    enabled: bool,
    name: Option<String>,
) -> Result<Option<Link>, String> {
    if request.kind != Kind::Claude {
        return Err("Remote Control works only with Claude.".into());
    }
    process::owned_by(session, || {
        let _busy = Busy::new(session);
        let mut notices = Vec::new();
        let result = set_owned(session, request, enabled, name, &mut notices);
        notify(notices);
        result
    })
}

fn set_owned(
    session: i64,
    request: Request,
    enabled: bool,
    name: Option<String>,
    notices: &mut Vec<Notice>,
) -> Result<Option<Link>, String> {
    let held = take(session);
    if !enabled {
        let Some(mut held) = held else {
            return Ok(None);
        };
        let id = held
            .protocol
            .request_remote_control(false, None, &mut held.wire.stdin)?;
        let settled = held.settle(
            session,
            SETTLE_TIMEOUT,
            |p| !p.remote.requests.contains_key(&id),
            notices,
        );
        if held.announced {
            // The Claude app started a turn first; it still needs a viewer.
            put_back(session, held, notices);
        } else if settled.is_ok() {
            held.protocol.remote.link = None;
            parked::put(held.wire, held.protocol);
        }
        return Ok(None);
    }
    if let Some(link) = held
        .as_ref()
        .and_then(|held| held.protocol.remote.link.clone())
    {
        if let Some(held) = held {
            put_back(session, held, notices);
        }
        return Ok(Some(link));
    }
    if request.provider_id.is_none() {
        if let Some(held) = held {
            put_back(session, held, notices);
        }
        return Err("Send a first message, then turn on Remote Control.".into());
    }
    // Start from the held process, the conversation's warm process, or a new one.
    let mut held = match held {
        Some(held) => held,
        None => match parked::take(&parked::key(&request)) {
            Some(parked) => Held {
                wire: parked.wire,
                protocol: parked.protocol,
                buffer: VecDeque::new(),
                announced: false,
                muted: None,
            },
            None => start(session, request, notices)?,
        },
    };
    held.protocol.claude_prompt_sent = true;
    held.protocol.follow_up_ready = true;
    let id = held
        .protocol
        .request_remote_control(true, name, &mut held.wire.stdin)?;
    held.protocol.remote.failure = None;
    let failure = match held.settle(
        session,
        ENABLE_TIMEOUT,
        |p| !p.remote.requests.contains_key(&id),
        notices,
    ) {
        Err(error) => Some(error),
        Ok(()) => held.protocol.remote.failure.take(),
    };
    // The reply comes back here, not as a notice.
    notices.retain(|notice| !matches!(notice, Notice::Link { .. }));
    match (held.protocol.remote.link.clone(), failure) {
        (Some(link), _) => {
            put_back(session, held, notices);
            Ok(Some(link))
        }
        (None, error) => {
            if held.announced {
                put_back(session, held, notices);
            } else {
                parked::put(held.wire, held.protocol);
            }
            Err(error.unwrap_or_else(|| "Claude did not turn on Remote Control.".into()))
        }
    }
}

/// A new Claude process for an idle conversation, initialized, with no prompt.
fn start(session: i64, request: Request, notices: &mut Vec<Notice>) -> Result<Held, String> {
    parked::discard_session(&request);
    let mut command = provider_command(&request, false, false, None)?;
    let wire = parked::Wire::spawn(&mut command, &request)?;
    let mut held = Held {
        wire,
        protocol: Protocol::new(request),
        buffer: VecDeque::new(),
        announced: false,
        muted: None,
    };
    // This process has no prompt to send when Claude is ready.
    held.protocol.claude_prompt_sent = true;
    write_json(
        &mut held.wire.stdin,
        json!({"type":"control_request","request_id":"native-init","request":{"subtype":"initialize"}}),
    )?;
    // The initialize reply settles like a live setting would.
    held.protocol
        .remote
        .live_pending
        .insert("native-init".into());
    held.settle(
        session,
        SETTLE_TIMEOUT,
        |p| !p.remote.live_pending.contains("native-init"),
        notices,
    )?;
    Ok(held)
}

/// Returns a process to the registry. A turn from the Claude app that
/// started meanwhile is announced again: the app may have missed it.
fn put_back(session: i64, held: Held, notices: &mut Vec<Notice>) {
    if held.announced
        && !notices
            .iter()
            .any(|notice| matches!(notice, Notice::TurnStarted { .. }))
    {
        notices.push(Notice::TurnStarted { session });
    }
    process::mark_idle(held.wire.child.id(), true);
    insert(session, held);
}

/// Applies the conversation's current settings to its held process while no
/// turn runs, so a turn from the Claude app uses them too. A difference that
/// needs a new process waits for the next turn from this app.
pub fn sync(session: i64, request: Request) -> Result<(), String> {
    process::owned_by(session, || {
        let _busy = Busy::new(session);
        let mut notices = Vec::new();
        let result = sync_owned(session, request, &mut notices);
        notify(notices);
        result
    })
}

fn sync_owned(session: i64, request: Request, notices: &mut Vec<Notice>) -> Result<(), String> {
    let Some(mut held) = take(session) else {
        return Ok(());
    };
    let requests = (!held.announced)
        .then(|| live_switch(&held.protocol.request, &request))
        .flatten()
        .filter(|requests| !requests.is_empty());
    let Some(requests) = requests else {
        put_back(session, held, notices);
        return Ok(());
    };
    let result = held
        .protocol
        .request_live_switch(requests, &mut held.wire.stdin)
        .and_then(|_| {
            held.settle(
                session,
                SETTLE_TIMEOUT,
                |p| p.remote.live_pending.is_empty(),
                notices,
            )
        });
    if result.is_ok() {
        let prompt = std::mem::take(&mut held.protocol.request.prompt);
        held.protocol.request = Request { prompt, ..request };
    }
    put_back(session, held, notices);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(model: &str) -> Request {
        Request {
            kind: Kind::Claude,
            binary: "claude".into(),
            cwd: "/work".into(),
            prompt: String::new(),
            provider_id: Some("thread".into()),
            model: Some(model.into()),
            settings: Default::default(),
        }
    }

    #[test]
    fn model_effort_and_mode_switch_live_but_read_only_needs_a_new_process() {
        let from = request("claude-sonnet-5-5");
        assert_eq!(live_switch(&from, &from), Some(Vec::new()));
        let mut to = request("claude-opus-5-5");
        to.settings.model = Some("claude-opus-5-5".into());
        to.settings.effort = Some("high".into());
        to.settings.plan = true;
        let requests = live_switch(&from, &to).unwrap();
        assert_eq!(
            requests[0],
            json!({"subtype":"set_model","model":"claude-opus-5-5"})
        );
        assert_eq!(
            requests[1],
            json!({"subtype":"set_permission_mode","mode":"plan"})
        );
        assert_eq!(requests[2]["subtype"], "apply_flag_settings");
        assert_eq!(requests[2]["settings"]["effortLevel"], "high");
        let mut read_only = from.clone();
        read_only.settings.access = AccessMode::ReadOnly;
        assert_eq!(live_switch(&from, &read_only), None);
        let mut bypass = from.clone();
        bypass.settings.access = AccessMode::FullAccess;
        assert_eq!(live_switch(&from, &bypass), None);
        let mut cwd = from.clone();
        cwd.cwd = "/elsewhere".into();
        assert_eq!(live_switch(&from, &cwd), None);
        let mut back_to_default = to.clone();
        back_to_default.settings.effort = None;
        assert_eq!(live_switch(&to, &back_to_default), None);
    }

    #[test]
    fn a_one_million_context_switch_keeps_the_model_suffix() {
        let from = request("claude-opus-5-5");
        let mut to = from.clone();
        to.settings
            .model_settings
            .insert("context".into(), "1m".into());
        assert_eq!(
            live_switch(&from, &to).unwrap(),
            vec![json!({"subtype":"set_model","model":"claude-opus-5-5[1m]"})]
        );
    }

    fn protocol() -> Protocol {
        let mut protocol = Protocol::new(request("claude-sonnet-5-5"));
        protocol.claude_prompt_sent = true;
        protocol
    }

    #[test]
    fn the_link_follows_claude_replies_and_relay_state() {
        let mut p = protocol();
        let mut out = Vec::new();
        let id = p
            .request_remote_control(true, Some(" fix login bug ".into()), &mut out)
            .unwrap();
        let written: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(written["request"]["name"], "fix login bug");
        let events = p
            .frame(
                json!({"type":"control_response","response":{"subtype":"success","request_id":id,"response":{"session_url":"https://claude.ai/code/session_1","bridge_session_id":"cse_1"}}}),
                &mut out,
            )
            .unwrap();
        let link = Link {
            session_url: "https://claude.ai/code/session_1".into(),
            bridge_session_id: "cse_1".into(),
            state: "ready".into(),
        };
        assert_eq!(events, vec![Event::RemoteControl(Some(link.clone()))]);
        let events = p
            .frame(
                json!({"type":"system","subtype":"bridge_state","state":"connected"}),
                &mut out,
            )
            .unwrap();
        assert_eq!(
            events,
            vec![Event::RemoteControl(Some(Link {
                state: "connected".into(),
                ..link
            }))]
        );
        let id = p.request_remote_control(false, None, &mut out).unwrap();
        let events = p
            .frame(
                json!({"type":"control_response","response":{"subtype":"success","request_id":id}}),
                &mut out,
            )
            .unwrap();
        assert_eq!(events, vec![Event::RemoteControl(None)]);
        assert!(p.remote.link.is_none());
    }

    #[test]
    fn a_refusal_reaches_the_app() {
        let mut p = protocol();
        let id = p
            .request_remote_control(true, None, &mut Vec::new())
            .unwrap();
        let events = p
            .frame(
                json!({"type":"control_response","response":{"subtype":"error","request_id":id,"error":"Remote Control requires a claude.ai subscription"}}),
                &mut Vec::new(),
            )
            .unwrap();
        assert_eq!(
            events,
            vec![Event::RemoteControlFailed(
                "Remote Control requires a claude.ai subscription".into()
            )]
        );
    }

    #[test]
    fn the_prompt_waits_for_every_live_setting() {
        let mut p = Protocol::new(Request {
            prompt: "run the tests".into(),
            ..request("claude-sonnet-5-5")
        });
        let mut out = Vec::new();
        p.request_live_switch(
            vec![
                json!({"subtype":"set_model","model":"opus"}),
                json!({"subtype":"set_permission_mode","mode":"plan"}),
            ],
            &mut out,
        )
        .unwrap();
        let ids: Vec<String> = String::from_utf8(out.clone())
            .unwrap()
            .lines()
            .map(|line| {
                serde_json::from_str::<Value>(line).unwrap()["request_id"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        out.clear();
        p.frame(
            json!({"type":"control_response","response":{"subtype":"success","request_id":ids[0]}}),
            &mut out,
        )
        .unwrap();
        assert!(out.is_empty(), "the prompt waits for the second reply");
        p.frame(
            json!({"type":"control_response","response":{"subtype":"success","request_id":ids[1]}}),
            &mut out,
        )
        .unwrap();
        let prompt: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(prompt["type"], "user");
        assert!(p
            .remote
            .own_prompts
            .contains(prompt["uuid"].as_str().unwrap()));
    }

    #[test]
    fn a_phone_prompt_is_read_from_the_claude_transcript() {
        let home = tempfile::tempdir().unwrap();
        let project = home.path().join("projects/-work");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("thread.jsonl"),
            concat!(
                "{\"type\":\"user\",\"uuid\":\"local\",\"message\":{\"role\":\"user\",\"content\":\"from the desktop\"}}\n",
                "{\"type\":\"user\",\"uuid\":\"phone\",\"clientPlatform\":\"web_claude_ai\",\"message\":{\"role\":\"user\",\"content\":[{\"type\":\"text\",\"text\":\"now run the tests\"}]}}\n",
            ),
        )
        .unwrap();
        let mut p = protocol();
        p.remote.transcript = find_transcript(home.path(), "thread");
        p.remote.own_prompts.insert("local".into());
        let events = p
            .frame(
                json!({"type":"command_lifecycle","command_uuid":"local","state":"started"}),
                &mut Vec::new(),
            )
            .unwrap();
        assert!(events.is_empty());
        let events = p
            .frame(
                json!({"type":"command_lifecycle","command_uuid":"phone","state":"started"}),
                &mut Vec::new(),
            )
            .unwrap();
        assert_eq!(
            events,
            vec![Event::RemotePrompt("now run the tests".into())]
        );
        let events = p
            .frame(
                json!({"type":"command_lifecycle","command_uuid":"unknown","state":"started"}),
                &mut Vec::new(),
            )
            .unwrap();
        assert_eq!(events, vec![Event::RemotePrompt(PHONE_PROMPT.into())]);
    }

    /// A fake Claude: it answers the app's prompt, then the Claude app
    /// sends a prompt of its own 300 ms after the first turn.
    #[cfg(unix)]
    const FAKE_CLAUDE: &str = r#"#!/usr/bin/env python3
import json, sys, threading, time
def out(o):
    sys.stdout.write(json.dumps(o) + "\n")
    sys.stdout.flush()
def phone():
    time.sleep(0.3)
    out({"type": "command_lifecycle", "command_uuid": "phone-1", "state": "queued"})
    out({"type": "command_lifecycle", "command_uuid": "phone-1", "state": "started"})
    out({"type": "system", "subtype": "init", "session_id": "thread"})
    out({"type": "assistant", "session_id": "thread", "parent_tool_use_id": None,
         "message": {"content": [{"type": "text", "text": "phone answer"}]}})
    out({"type": "result", "subtype": "success", "session_id": "thread"})
    out({"type": "command_lifecycle", "command_uuid": "phone-1", "state": "completed"})
for line in sys.stdin:
    v = json.loads(line)
    if v.get("type") == "control_request":
        r, rid = v["request"], v["request_id"]
        if r["subtype"] == "remote_control" and r.get("enabled"):
            assert r.get("name") == "fix login bug"
            out({"type": "control_response", "response": {"subtype": "success", "request_id": rid,
                 "response": {"session_url": "https://claude.ai/code/session_x", "bridge_session_id": "cse_x"}}})
            out({"type": "system", "subtype": "bridge_state", "state": "connected"})
        else:
            out({"type": "control_response", "response": {"subtype": "success", "request_id": rid}})
    elif v.get("type") == "user":
        out({"type": "command_lifecycle", "command_uuid": v["uuid"], "state": "started"})
        out({"type": "assistant", "session_id": "thread", "parent_tool_use_id": None,
             "message": {"content": [{"type": "text", "text": "local answer"}]}})
        out({"type": "result", "subtype": "success", "session_id": "thread"})
        threading.Thread(target=phone).start()
"#;

    #[cfg(unix)]
    #[test]
    fn a_turn_from_the_claude_app_reaches_an_attached_turn() {
        use std::os::unix::fs::PermissionsExt;
        if std::process::Command::new("python3")
            .arg("--version")
            .output()
            .is_err()
        {
            return;
        }
        const SESSION: i64 = 9_001;
        let tmp = tempfile::tempdir().unwrap();
        let binary = tmp.path().join("claude");
        std::fs::write(&binary, FAKE_CLAUDE).unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
        let request = Request {
            kind: Kind::Claude,
            binary,
            cwd: tmp.path().into(),
            prompt: "hello".into(),
            provider_id: Some("thread".into()),
            model: None,
            settings: Default::default(),
        };
        let (sender, notices) = mpsc::channel();
        let sender = Mutex::new(sender);
        set_notifier(move |notice| {
            let _ = sender.lock().unwrap().send(notice);
        });
        // The app turns Remote Control on while its own turn runs.
        let (controls_tx, controls) = mpsc::channel();
        controls_tx
            .send(Control {
                id: String::new(),
                decision: Decision::RemoteControl {
                    enabled: true,
                    name: Some("fix login bug".into()),
                },
            })
            .unwrap();
        let mut events = Vec::new();
        process::owned_by(SESSION, || {
            run_with_controls(
                request.clone(),
                Arc::new(AtomicBool::new(false)),
                Some(controls),
                |batch| {
                    events.extend(batch);
                    Ok(())
                },
            )
        })
        .unwrap();
        assert!(events.iter().any(|event| matches!(
            event,
            Event::RemoteControl(Some(link)) if link.session_url == "https://claude.ai/code/session_x"
        )));
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::RemotePrompt(_))),
            "this app's own prompt is not a phone prompt"
        );
        assert!(link(SESSION).is_some(), "the process stays open");
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match notices.recv_timeout(left) {
                Ok(Notice::TurnStarted { session }) if session == SESSION => break,
                Ok(_) => {}
                Err(_) => panic!("the Claude app's turn was not announced"),
            }
        }
        assert!(waiting(SESSION));
        let (_controls_tx, controls) = mpsc::channel();
        let mut attached = Vec::new();
        process::owned_by(SESSION, || {
            attach(
                request.clone(),
                Arc::new(AtomicBool::new(false)),
                controls,
                |batch| {
                    attached.extend(batch);
                    Ok(())
                },
            )
        })
        .unwrap();
        assert!(attached.contains(&Event::RemotePrompt(PHONE_PROMPT.into())));
        assert!(attached.contains(&Event::Text("phone answer".into())));
        assert!(attached.contains(&Event::Done));
        assert!(link(SESSION).is_some(), "the process stays open after it");
        assert!(!waiting(SESSION));
        forget(SESSION);
        assert!(link(SESSION).is_none());
    }

    #[test]
    fn only_turn_frames_wake_the_app() {
        assert!(starts_turn(
            &json!({"type":"command_lifecycle","state":"queued","command_uuid":"x"})
        ));
        assert!(starts_turn(&json!({"type":"system","subtype":"init"})));
        assert!(!starts_turn(
            &json!({"type":"command_lifecycle","state":"completed","command_uuid":"x"})
        ));
        assert!(!starts_turn(
            &json!({"type":"system","subtype":"commands_changed"})
        ));
        assert!(!starts_turn(&json!({"type":"result","subtype":"success"})));
        assert!(!starts_turn(&json!({"type":"rate_limit_event"})));
    }
}
