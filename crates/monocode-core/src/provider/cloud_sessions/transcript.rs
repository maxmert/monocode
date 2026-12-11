//! Turns a cloud session's stored transcript into monocode chat rows.
//!
//! `get_cloud_session_transcript` gives entries in the shape of a Claude
//! `.jsonl` line: `{type, uuid, sessionId, parentUuid, isSidechain, message}`.
//! A prompt of a person becomes a `user` row. The answer becomes `reasoning`,
//! `tool` and `assistant` rows, as a live Claude turn writes them.
//!
//! Example: a cloud session that fixes the login page has the entries
//! `user "Fix the login page"`, `assistant tool_use Edit`, `user tool_result`
//! and `assistant "Done."`. That gives three rows: the prompt, the Edit step
//! with its result, and the answer "Done.".

use crate::agent::TurnInfo;
use crate::provider::Kind;
use crate::tool::{ToolCall, ToolState};
use crate::transcript::{Row, Transcript};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// A cloud session's transcript as chat rows.
#[derive(Clone, Debug, Default)]
pub struct History {
    pub rows: Vec<Row>,
    /// The receipt of each turn, keyed by the row after its prompt, as the
    /// store keys them.
    pub turns: HashMap<usize, TurnInfo>,
}

/// Converts `entries`, oldest first. `running` is true while the session runs
/// a turn: then the last turn stays open, and its steps without a result run.
pub fn history(entries: &[Value], running: bool) -> History {
    let mut builder = Builder::default();
    for entry in entries {
        // A subagent's own entries. Its Agent step shows its result.
        if entry["isSidechain"] == true {
            continue;
        }
        let at = entry["timestamp"].as_str().and_then(time_ms);
        match entry["type"].as_str() {
            Some("user") => builder.user(entry, at),
            Some("assistant") => builder.assistant(entry, at),
            Some("system") if entry["subtype"] == "compact_boundary" => {
                builder.compaction(entry, at)
            }
            _ => {}
        }
    }
    builder.finish(running)
}

/// A tool step and the turn that it belongs to.
struct Step {
    row: usize,
    call: ToolCall,
    turn: usize,
}

/// The turn that the builder fills now.
struct Turn {
    /// The row after the prompt.
    key: usize,
    started_at: Option<u64>,
    last_at: Option<u64>,
    model: Option<String>,
    stopped: bool,
}

#[derive(Default)]
struct Builder {
    transcript: Transcript,
    turns: HashMap<usize, TurnInfo>,
    steps: Vec<Step>,
    /// The index in `steps` of each tool call id.
    step_ids: HashMap<String, usize>,
    /// The `message.id` that the last assistant row shows.
    message: Option<String>,
    /// Blocks of each message that a row shows already, as a hash. The CLI
    /// can write one message in more than one entry.
    shown: HashSet<(String, u64)>,
    turn: Option<Turn>,
    /// The number of prompts so far. A step keeps the number of its turn.
    prompts: usize,
}

impl Builder {
    fn begin(&mut self, role: &str, at: Option<u64>) -> usize {
        let ix = self.transcript.begin(role);
        // A stored row keeps the time of its entry, never the time of the read.
        self.transcript.rows[ix].sent_at = at;
        ix
    }

    fn touch(&mut self, at: Option<u64>) {
        if let (Some(turn), Some(at)) = (self.turn.as_mut(), at) {
            turn.last_at = Some(turn.last_at.map_or(at, |last| last.max(at)));
        }
    }

    fn user(&mut self, entry: &Value, at: Option<u64>) {
        if entry["isMeta"] == true
            || entry["isCompactSummary"] == true
            || entry["isVisibleInTranscriptOnly"] == true
        {
            return;
        }
        let content = &entry["message"]["content"];
        if let Some(text) = content.as_str() {
            self.prompt(text, 0, at);
            return;
        }
        let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
        if blocks.iter().any(|block| block["type"] == "tool_result") {
            // The results of tool calls. Text beside them is for the model.
            for block in blocks.iter().filter(|block| block["type"] == "tool_result") {
                self.tool_result(block);
            }
            self.touch(at);
            return;
        }
        let text = blocks
            .iter()
            .filter(|block| block["type"] == "text")
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let images = blocks
            .iter()
            .filter(|block| block["type"] == "image")
            .count();
        self.prompt(&text, images, at);
    }

    fn prompt(&mut self, text: &str, images: usize, at: Option<u64>) {
        if text
            .trim_start()
            .starts_with("[Request interrupted by user")
        {
            if let Some(turn) = self.turn.as_mut() {
                turn.stopped = true;
            }
            self.touch(at);
            return;
        }
        let Some(prompt) = prompt_text(text, images) else {
            return;
        };
        self.close_turn(true);
        self.prompts += 1;
        self.message = None;
        self.begin("user", at);
        self.transcript.append(&prompt);
        self.turn = Some(Turn {
            key: self.transcript.rows.len(),
            started_at: at,
            last_at: at,
            model: None,
            stopped: false,
        });
    }

    fn assistant(&mut self, entry: &Value, at: Option<u64>) {
        let message = &entry["message"];
        if let Some(turn) = self.turn.as_mut().filter(|turn| turn.model.is_none()) {
            // `<synthetic>` marks a message that the CLI wrote, not a model.
            turn.model = message["model"]
                .as_str()
                .map(str::trim)
                .filter(|model| !model.is_empty() && !model.starts_with('<'))
                .map(str::to_owned);
        }
        let id = message["id"].as_str().map(str::to_owned);
        if let Some(text) = message["content"].as_str() {
            self.answer(text, id.as_deref(), at);
        }
        for block in message["content"].as_array().into_iter().flatten() {
            if let Some(id) = &id {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                block.to_string().hash(&mut hasher);
                if !self.shown.insert((id.clone(), hasher.finish())) {
                    continue;
                }
            }
            match block["type"].as_str() {
                Some("text") => {
                    self.answer(block["text"].as_str().unwrap_or(""), id.as_deref(), at)
                }
                Some("thinking") => self.reasoning(block["thinking"].as_str().unwrap_or(""), at),
                Some("tool_use" | "server_tool_use" | "mcp_tool_use") => self.tool_use(block, at),
                // The result of a tool that runs on the service, such as web search.
                Some(kind) if kind.ends_with("_tool_result") => self.tool_result(block),
                _ => {}
            }
        }
        self.touch(at);
    }

    fn answer(&mut self, text: &str, message: Option<&str>, at: Option<u64>) {
        if text.is_empty() {
            return;
        }
        let same_message = message.is_some()
            && self.message.as_deref() == message
            && self
                .transcript
                .rows
                .last()
                .is_some_and(|row| row.role == "assistant");
        if !same_message {
            self.begin("assistant", at);
        }
        self.message = message.map(str::to_owned);
        self.transcript.append(text);
    }

    fn reasoning(&mut self, text: &str, at: Option<u64>) {
        if text.trim().is_empty() {
            return;
        }
        if self
            .transcript
            .rows
            .last()
            .is_some_and(|row| row.role == "reasoning")
        {
            self.transcript.append("\n\n");
        } else {
            self.begin("reasoning", at);
        }
        self.transcript.append(text);
    }

    fn tool_use(&mut self, block: &Value, at: Option<u64>) {
        let input = serde_json::to_string_pretty(&block["input"]).unwrap_or_default();
        let id = block["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("cloud-step-{}", self.steps.len()));
        if let Some(&ix) = self.step_ids.get(&id) {
            let call = &mut self.steps[ix].call;
            call.input = input;
            call.refresh_agent_input();
            return;
        }
        let mut call = ToolCall::new(&id, block["name"].as_str().unwrap_or("Tool"));
        call.input = input;
        call.refresh_agent_input();
        let row = self.begin("tool", at);
        self.step_ids.insert(id, self.steps.len());
        self.steps.push(Step {
            row,
            call,
            turn: self.prompts,
        });
    }

    fn tool_result(&mut self, block: &Value) {
        let Some(&ix) = block["tool_use_id"]
            .as_str()
            .and_then(|id| self.step_ids.get(id))
        else {
            return;
        };
        let call = &mut self.steps[ix].call;
        call.output = result_text(&block["content"]);
        call.bound_output();
        call.state = if block["is_error"] == true {
            ToolState::Failed
        } else {
            ToolState::Completed
        };
    }

    fn compaction(&mut self, entry: &Value, at: Option<u64>) {
        let id = format!(
            "cloud-compaction-{}",
            entry["uuid"].as_str().unwrap_or_default()
        );
        let mut call = ToolCall::new(&id, "contextCompaction");
        call.state = ToolState::Completed;
        call.output = "The conversation context has been compacted.".into();
        let row = self.begin("tool", at);
        self.steps.push(Step {
            row,
            call,
            turn: self.prompts,
        });
        self.touch(at);
    }

    fn close_turn(&mut self, complete: bool) {
        let Some(turn) = self.turn.take() else {
            return;
        };
        let model = turn
            .model
            .as_deref()
            .map(|id| crate::catalog::cached_name(Kind::Claude, id).unwrap_or_else(|| id.into()))
            .unwrap_or_default();
        let duration = turn
            .started_at
            .zip(turn.last_at)
            .map(|(start, end)| end.saturating_sub(start))
            .filter(|_| complete);
        self.turns.insert(
            turn.key,
            TurnInfo {
                provider: Kind::Claude.id().into(),
                model,
                model_id: turn.model,
                duration_ms: duration.unwrap_or(0),
                duration_known: duration.is_some(),
                started_at: turn.started_at,
                completed_at: turn.last_at.filter(|_| complete),
                stopped: turn.stopped,
                ..TurnInfo::default()
            },
        );
    }

    fn finish(mut self, running: bool) -> History {
        self.close_turn(!running);
        let last = self.prompts;
        for step in &mut self.steps {
            // A step with no result in a turn that ended did not finish.
            if step.call.state == ToolState::Running && (!running || step.turn != last) {
                step.call.state = ToolState::Cancelled;
            }
            self.transcript.rows[step.row].text =
                serde_json::to_string(&step.call).unwrap_or_default();
        }
        History {
            rows: self.transcript.rows,
            turns: self.turns,
        }
    }
}

/// The words of a prompt as the person typed them, or `None` for an entry
/// that the CLI wrote, such as the output of a local command.
fn prompt_text(text: &str, images: usize) -> Option<String> {
    let text = strip_tag(text, "system-reminder");
    let text = text.trim();
    let written_by_cli = [
        "<local-command-stdout>",
        "<local-command-stderr>",
        "<local-command-caveat>",
        "<bash-stdout>",
        "<bash-stderr>",
    ];
    if written_by_cli.iter().any(|tag| text.starts_with(tag)) {
        return None;
    }
    let mut prompt = if let Some(name) = tag_text(text, "command-name") {
        let name = name.trim();
        let name = if name.starts_with('/') {
            name.to_owned()
        } else {
            format!("/{name}")
        };
        match tag_text(text, "command-args").map(str::trim) {
            Some(args) if !args.is_empty() => format!("{name} {args}"),
            _ => name,
        }
    } else if let Some(command) = tag_text(text, "bash-input") {
        format!("!{}", command.trim())
    } else {
        text.to_owned()
    };
    if images > 0 {
        if !prompt.is_empty() {
            prompt.push('\n');
        }
        if images == 1 {
            prompt.push_str("[1 image]");
        } else {
            prompt.push_str(&format!("[{images} images]"));
        }
    }
    (!prompt.trim().is_empty()).then_some(prompt)
}

/// The text between the first `<name>` and the `</name>` after it.
fn tag_text<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = text.find(&open)? + open.len();
    let end = start + text[start..].find(&close)?;
    Some(&text[start..end])
}

/// `text` without each `<name>…</name>` part. An open tag with no close tag
/// stays.
fn strip_tag(text: &str, name: &str) -> String {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(&open) {
        let Some(end) = rest[start..].find(&close) else {
            break;
        };
        out.push_str(&rest[..start]);
        rest = &rest[start + end + close.len()..];
    }
    out.push_str(rest);
    out
}

/// The text of a tool result: a string, or the text of its blocks.
fn result_text(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.to_owned();
    }
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| match block["type"].as_str() {
            Some("text") => block["text"].as_str().map(str::to_owned),
            Some("image") => Some("[image]".to_owned()),
            // A web search result: its title and its address.
            _ => block["url"].as_str().map(|url| {
                match block["title"].as_str().filter(|title| !title.is_empty()) {
                    Some(title) => format!("{title} {url}"),
                    None => url.to_owned(),
                }
            }),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn time_ms(text: &str) -> Option<u64> {
    super::parse_time(text).and_then(|ms| u64::try_from(ms).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool::tasks::Panel;
    use serde_json::json;

    fn user(uuid: &str, content: Value, at: &str) -> Value {
        json!({"type": "user", "uuid": uuid, "sessionId": "s", "timestamp": at,
            "message": {"role": "user", "content": content}})
    }

    fn assistant(uuid: &str, message: &str, content: Value, at: &str) -> Value {
        json!({"type": "assistant", "uuid": uuid, "sessionId": "s", "timestamp": at,
            "message": {"id": message, "role": "assistant", "model": "claude-test-model", "content": content}})
    }

    fn tool(row: &Row) -> ToolCall {
        assert_eq!(row.role, "tool");
        serde_json::from_str(&row.text).unwrap()
    }

    fn roles(history: &History) -> Vec<&str> {
        history.rows.iter().map(|row| row.role.as_str()).collect()
    }

    fn login_fix() -> Vec<Value> {
        vec![
            user("u1", json!("Fix the login page"), "2026-12-01T10:00:00Z"),
            assistant(
                "a1",
                "m1",
                json!([{"type": "thinking", "thinking": "The form posts to the old route."}]),
                "2026-12-01T10:00:02Z",
            ),
            assistant(
                "a2",
                "m1",
                json!([{"type": "tool_use", "id": "t1", "name": "Edit", "input": {"file_path": "src/login.ts"}}]),
                "2026-12-01T10:00:03Z",
            ),
            user(
                "u2",
                json!([{"type": "tool_result", "tool_use_id": "t1", "content": "The file is updated."}]),
                "2026-12-01T10:00:04Z",
            ),
            assistant(
                "a3",
                "m2",
                json!([{"type": "text", "text": "Done. "}]),
                "2026-12-01T10:00:05Z",
            ),
            assistant(
                "a4",
                "m2",
                json!([{"type": "text", "text": "The login page posts to the new route."}]),
                "2026-12-01T10:00:06Z",
            ),
        ]
    }

    #[test]
    fn a_turn_becomes_prompt_reasoning_step_and_answer_rows() {
        let history = history(&login_fix(), false);
        assert_eq!(roles(&history), ["user", "reasoning", "tool", "assistant"]);
        assert_eq!(history.rows[0].text, "Fix the login page");
        assert_eq!(history.rows[0].sent_at, Some(1_796_119_200_000));
        assert_eq!(history.rows[1].text, "The form posts to the old route.");
        let edit = tool(&history.rows[2]);
        assert_eq!(edit.name, "Edit");
        assert_eq!(edit.id, "t1");
        assert_eq!(edit.output, "The file is updated.");
        assert_eq!(edit.state, ToolState::Completed);
        assert!(edit.input.contains("src/login.ts"));
        // Two entries of one message make one answer row.
        assert_eq!(
            history.rows[3].text,
            "Done. The login page posts to the new route."
        );
        let receipt = &history.turns[&1];
        assert_eq!(receipt.provider, "claude");
        assert_eq!(receipt.model_id.as_deref(), Some("claude-test-model"));
        assert_eq!(receipt.duration_ms, 6_000);
        assert!(receipt.has_duration());
    }

    #[test]
    fn a_running_session_keeps_its_last_turn_and_step_open() {
        let mut entries = login_fix();
        entries.truncate(3);
        let open = history(&entries, true);
        assert_eq!(tool(&open.rows[2]).state, ToolState::Running);
        assert!(!open.turns[&1].has_duration());
        assert_eq!(open.turns[&1].completed_at, None);
        // When the session stops with no result, the step did not finish.
        let ended = history(&entries, false);
        assert_eq!(tool(&ended.rows[2]).state, ToolState::Cancelled);
        assert!(ended.turns[&1].has_duration());
    }

    #[test]
    fn a_failed_step_and_a_later_prompt_close_the_turn() {
        let entries = vec![
            user("u1", json!("Run the logout tests"), "2026-12-01T10:00:00Z"),
            assistant(
                "a1",
                "m1",
                json!([{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "npm test"}}]),
                "2026-12-01T10:00:01Z",
            ),
            user(
                "u2",
                json!([{"type": "tool_result", "tool_use_id": "t1", "is_error": true,
                    "content": [{"type": "text", "text": "2 tests failed"}]}]),
                "2026-12-01T10:00:09Z",
            ),
            user(
                "u3",
                json!([{"type": "text", "text": "[Request interrupted by user]"}]),
                "2026-12-01T10:00:10Z",
            ),
            user("u4", json!("Show the failed tests"), "2026-12-01T10:01:00Z"),
        ];
        let history = history(&entries, true);
        assert_eq!(roles(&history), ["user", "tool", "user"]);
        let bash = tool(&history.rows[1]);
        assert_eq!(bash.state, ToolState::Failed);
        assert_eq!(bash.output, "2 tests failed");
        assert!(history.turns[&1].stopped);
        assert_eq!(history.turns[&1].duration_ms, 10_000);
        assert!(history.turns[&3].completed_at.is_none());
    }

    #[test]
    fn entries_that_the_cli_wrote_make_no_prompt() {
        let entries = vec![
            json!({"type": "user", "uuid": "u0", "sessionId": "s", "isMeta": true,
                "message": {"content": "Caveat: the messages below came from local commands."}}),
            user(
                "u1",
                json!("<command-name>/review</command-name><command-message>review</command-message><command-args>the logout page</command-args>"),
                "2026-12-01T10:00:00Z",
            ),
            user(
                "u2",
                json!("<local-command-stdout>Review started</local-command-stdout>"),
                "2026-12-01T10:00:01Z",
            ),
            user(
                "u3",
                json!([{"type": "text", "text": "Why does the hull drift?<system-reminder>Use the tools.</system-reminder>"},
                    {"type": "image", "source": {}}]),
                "2026-12-01T10:00:02Z",
            ),
            json!({"type": "user", "uuid": "u4", "sessionId": "s", "isSidechain": true,
                "message": {"content": "A subagent prompt"}}),
            json!({"type": "user", "uuid": "u5", "sessionId": "s", "isCompactSummary": true,
                "message": {"content": "This session continues an earlier conversation."}}),
            json!({"type": "summary", "uuid": "x", "sessionId": "s", "summary": "Fix the hull"}),
        ];
        let history = history(&entries, false);
        assert_eq!(roles(&history), ["user", "user"]);
        assert_eq!(history.rows[0].text, "/review the logout page");
        assert_eq!(history.rows[1].text, "Why does the hull drift?\n[1 image]");
    }

    #[test]
    fn a_compaction_and_a_repeated_block_show_once() {
        let block = json!([{"type": "text", "text": "The shard moves to the next window."}]);
        let entries = vec![
            user("u1", json!("Move the shard"), "2026-12-01T10:00:00Z"),
            json!({"type": "system", "subtype": "compact_boundary", "uuid": "c1", "sessionId": "s",
                "timestamp": "2026-12-01T10:00:01Z"}),
            assistant("a1", "m1", block.clone(), "2026-12-01T10:00:02Z"),
            assistant("a2", "m1", block, "2026-12-01T10:00:02Z"),
        ];
        let history = history(&entries, false);
        assert_eq!(roles(&history), ["user", "tool", "assistant"]);
        assert!(tool(&history.rows[1]).is_compaction());
        assert_eq!(history.rows[2].text, "The shard moves to the next window.");
    }

    #[test]
    fn a_todo_step_gets_its_task_panel() {
        let entries = vec![
            user("u1", json!("Plan the crossing"), "2026-12-01T10:00:00Z"),
            assistant(
                "a1",
                "m1",
                json!([{"type": "tool_use", "id": "t1", "name": "TodoWrite",
                    "input": {"todos": [{"content": "Map the seam", "status": "in_progress", "activeForm": "Mapping the seam"}]}}]),
                "2026-12-01T10:00:01Z",
            ),
        ];
        let history = history(&entries, true);
        assert!(matches!(
            tool(&history.rows[1]).panel(),
            Some(Panel::Tasks(_))
        ));
    }

    #[test]
    fn tags_and_results_read_as_text() {
        assert_eq!(strip_tag("a<x>b</x>c<x>d", "x"), "ac<x>d");
        assert_eq!(tag_text("<n>/fix</n>", "n"), Some("/fix"));
        assert_eq!(tag_text("<n>/fix", "n"), None);
        assert_eq!(
            prompt_text("<bash-input>ls</bash-input>", 0).as_deref(),
            Some("!ls")
        );
        assert_eq!(prompt_text("  ", 0), None);
        assert_eq!(prompt_text("", 2).as_deref(), Some("[2 images]"));
        assert_eq!(
            result_text(
                &json!([{"type": "web_search_result", "title": "Seams", "url": "https://example.com"}])
            ),
            "Seams https://example.com"
        );
    }
}
