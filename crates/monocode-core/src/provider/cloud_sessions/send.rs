//! Sends a message to a cloud session with `claude -p --cloud <id>`.
//!
//! This is the documented way to add a message to a cloud session: "The CLI
//! queues the message into the session and exits without waiting for a
//! reply." With `--output-format json` it prints `{ok, session_id, url}`, or
//! `{ok: false, session_id, error}` when the send fails. A configuration
//! error goes to stderr without JSON.
//!
//! Example: the person types "Also fix the logout page" in the tab of the
//! cloud session `session_01ABC`. Monocode runs
//! `claude -p --output-format json --cloud session_01ABC`, writes the text on
//! stdin, and the cloud session runs that turn on its own machine.

use super::reader::retire_child;
use super::{is_session_id, ReaderKey};
use crate::process;
use crate::provider::Kind;
use serde_json::Value;
use std::io::{Read, Write};
use std::process::Stdio;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// The CLI waits for the service to take the message, not for the reply.
const SEND_TIMEOUT: Duration = Duration::from_secs(120);
const OUTPUT_LIMIT: u64 = 1024 * 1024;

/// The answer of a send that the service took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// The session's claude.ai page, when the CLI gave one.
    pub url: Option<String>,
}

/// Queues `text` into the cloud session `session_id` with the CLI and the
/// account of `key`. The text goes on stdin, so it is never on a command
/// line. Blocks: call it from a worker.
pub fn send_message(key: &ReaderKey, session_id: &str, text: &str) -> Result<Sent, String> {
    if !is_session_id(session_id) {
        return Err("This is not a cloud session id.".into());
    }
    let text = text.trim();
    if text.is_empty() {
        return Err("Type a message first.".into());
    }
    let mut claude = key.command()?;
    claude
        .args(["-p", "--output-format", "json", "--cloud", session_id])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    process::isolate(&mut claude);
    let mut child = claude
        .spawn()
        .map_err(|error| format!("Could not start Claude Code: {error}"))?;
    let held = (
        process::register(child.id()),
        crate::accounts::track(child.id(), Kind::Claude, &key.account),
    );
    let mut stdin = child.stdin.take().ok_or("Claude Code has no input pipe.")?;
    let stdout = child
        .stdout
        .take()
        .ok_or("Claude Code has no output pipe.")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("Claude Code has no error pipe.")?;
    let output = drain(stdout);
    let errors = drain(stderr);
    let written = stdin.write_all(text.as_bytes());
    drop(stdin);
    if let Err(error) = written {
        retire_child(child, held);
        return Err(format!(
            "Could not give the message to Claude Code: {error}"
        ));
    }
    let deadline = Instant::now() + SEND_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                retire_child(child, held);
                return Err(
                    "Claude Code did not finish the send in time. Look at the session on claude.ai before you send again.".into(),
                );
            }
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(error) => {
                retire_child(child, held);
                return Err(format!("Claude Code stopped unexpectedly: {error}"));
            }
        }
    };
    drop(held);
    let output = output
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_default();
    let errors = errors
        .recv_timeout(Duration::from_secs(5))
        .unwrap_or_default();
    parse_answer(status.success(), &output, &errors)
}

fn drain(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut text = String::new();
        let _ = (&mut pipe).take(OUTPUT_LIMIT).read_to_string(&mut text);
        // Read the rest so that the child never blocks on a full pipe.
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        let _ = tx.send(text);
    });
    rx
}

/// Reads the CLI's JSON answer. A JSON line wins over the exit status,
/// because the CLI prints `{ok: false, …}` and then exits with an error.
fn parse_answer(success: bool, stdout: &str, stderr: &str) -> Result<Sent, String> {
    let answer = stdout
        .lines()
        .rev()
        .find_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .filter(Value::is_object);
    if let Some(answer) = answer {
        if answer["ok"] == true {
            return Ok(Sent {
                url: answer["url"].as_str().map(str::to_owned),
            });
        }
        if let Some(error) = answer["error"].as_str().filter(|s| !s.trim().is_empty()) {
            return Err(clean(error));
        }
    }
    let last = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty());
    match (success, last) {
        (_, Some(line)) => Err(clean(line)),
        (true, None) => Err("Claude Code gave no answer to the send.".into()),
        (false, None) => Err("Claude Code could not send the message.".into()),
    }
}

fn clean(text: &str) -> String {
    let text = text.trim();
    text.strip_prefix("Error: ").unwrap_or(text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ok_answer_gives_the_url() {
        let sent = parse_answer(
            true,
            r#"{"ok":true,"session_id":"session_1","url":"https://claude.ai/code/session_1?from=cli&m=0"}"#,
            "",
        )
        .unwrap();
        assert_eq!(
            sent.url.as_deref(),
            Some("https://claude.ai/code/session_1?from=cli&m=0")
        );
    }

    #[test]
    fn a_failed_answer_gives_the_cli_error() {
        let error = parse_answer(
            false,
            r#"{"ok":false,"session_id":"session_1","error":"cloud session session_1 is archived and cannot accept new messages"}"#,
            "",
        )
        .unwrap_err();
        assert!(error.contains("archived"));
    }

    #[test]
    fn a_configuration_error_comes_from_stderr() {
        let error = parse_answer(
            false,
            "",
            "Error: Cloud sessions are disabled by your organization's policy. Contact your organization admin to enable them.\n",
        )
        .unwrap_err();
        assert!(error.starts_with("Cloud sessions are disabled"));
    }

    fn key(binary: impl Into<std::path::PathBuf>) -> ReaderKey {
        ReaderKey {
            binary: binary.into(),
            account: crate::accounts::Profile::default(),
        }
    }

    #[test]
    fn a_bad_id_or_empty_text_is_refused_before_a_spawn() {
        let claude = key("/nonexistent/claude");
        assert!(send_message(&claude, "--help", "hi").is_err());
        assert_eq!(
            send_message(&claude, "session_1", "  ").unwrap_err(),
            "Type a message first."
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_text_goes_on_stdin_and_the_id_after_cloud() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("claude");
        let log = dir.path().join("log");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$@\" > '{log}'\ncat >> '{log}'\necho '{{\"ok\":true,\"session_id\":\"cse_1\"}}'\n",
                log = log.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let sent = send_message(&key(&script), "cse_1", "  fix the logout page ").unwrap();
        assert_eq!(sent.url, None);
        let logged = std::fs::read_to_string(&log).unwrap();
        assert_eq!(
            logged,
            "-p --output-format json --cloud cse_1\nfix the logout page"
        );
    }
}
