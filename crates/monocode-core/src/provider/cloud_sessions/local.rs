//! The Remote Control sessions that Claude Code on this computer shared.
//!
//! Claude Code writes a `bridge-session` line into the transcript of a
//! session when it shares that session with Remote Control:
//! `{"type":"bridge-session","bridgeSessionId":"cse_01ABC","sessionId":"…"}`.
//! Each start of Remote Control gives a new id. The cloud list has each of
//! these sessions as a Remote Control row, and the chat on this computer has
//! its own row. Monocode reads these lines, so that the project's Sessions
//! list shows each chat once. This also finds the sessions of a Claude Code
//! terminal on this computer, and the sessions of earlier monocode runs.
//!
//! Example: the monocode chat "Fix the login page" turns on Remote Control
//! two times. Its transcript gets the ids `cse_01ABC` and `cse_01DEF`. The
//! cloud list of the project has the rows `session_01ABC` and
//! `session_01DEF`. The scan finds both ids, so the Sessions list leaves out
//! both rows.

use super::is_session_id;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

/// Each `bridge-session` line holds this text. A line without it needs no
/// parse.
static NEEDLE: LazyLock<regex::bytes::Regex> = LazyLock::new(|| {
    regex::bytes::Regex::new(&regex::escape("\"bridge-session\"")).expect("a literal pattern")
});

/// The most ids that monocode keeps for one transcript.
const MAX_IDS_PER_FILE: usize = 1000;

/// What the last scan of one transcript found.
#[derive(Default)]
struct Scanned {
    len: u64,
    modified: Option<SystemTime>,
    /// The byte after the last full line that the scan read.
    end: u64,
    ids: Vec<String>,
}

/// The ids of the Remote Control sessions that Claude Code on this computer
/// shared. A later scan reads only the lines that a transcript got after
/// the last scan.
#[derive(Default)]
pub struct LocalBridges {
    files: HashMap<PathBuf, Scanned>,
}

impl LocalBridges {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the transcripts `projects/<folder>/<session>.jsonl` in each
    /// Claude Code folder of `homes`, and gives every id that they name.
    /// Blocks: call it from a worker.
    pub fn scan(&mut self, homes: &[PathBuf]) -> HashSet<String> {
        let mut present = HashSet::new();
        for home in homes {
            let Ok(folders) = std::fs::read_dir(home.join("projects")) else {
                continue;
            };
            for folder in folders.flatten() {
                // The scan follows no link.
                if !folder.file_type().is_ok_and(|kind| kind.is_dir()) {
                    continue;
                }
                let Ok(files) = std::fs::read_dir(folder.path()) else {
                    continue;
                };
                for file in files.flatten() {
                    let path = file.path();
                    if path
                        .extension()
                        .is_none_or(|extension| extension != "jsonl")
                    {
                        continue;
                    }
                    let Ok(meta) = file.metadata() else {
                        continue;
                    };
                    if !meta.is_file() {
                        continue;
                    }
                    self.update(&path, meta.len(), meta.modified().ok());
                    present.insert(path);
                }
            }
        }
        self.files.retain(|path, _| present.contains(path));
        self.files
            .values()
            .flat_map(|file| file.ids.iter().cloned())
            .collect()
    }

    fn update(&mut self, path: &Path, len: u64, modified: Option<SystemTime>) {
        let scanned = self.files.entry(path.to_owned()).or_default();
        if scanned.len == len && scanned.modified == modified && modified.is_some() {
            return;
        }
        // A transcript grows at its end. A shorter file is a different file,
        // so the scan reads all of it.
        let from = if len >= scanned.end {
            scanned.end
        } else {
            scanned.ids.clear();
            0
        };
        if let Ok(end) = read_ids(path, from, &mut scanned.ids) {
            scanned.end = end;
            scanned.len = len;
            scanned.modified = modified;
        }
    }
}

/// Reads the full lines of `path` from the byte `from`, and adds the id of
/// each `bridge-session` line to `ids`. Gives the byte after the last full
/// line. Claude Code can still write the last line: it has no newline yet,
/// and the next scan reads it.
fn read_ids(path: &Path, from: u64, ids: &mut Vec<String>) -> std::io::Result<u64> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(from))?;
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let mut line = Vec::new();
    let mut end = from;
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        if read == 0 || line.last() != Some(&b'\n') {
            return Ok(end);
        }
        end += read as u64;
        if !NEEDLE.is_match(&line) {
            continue;
        }
        if let Some(id) = bridge_id(&line) {
            if ids.len() < MAX_IDS_PER_FILE && !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
}

/// The id of a `bridge-session` line. A prompt or a tool result can quote
/// that text too, so only a line whose own `type` is `bridge-session` counts.
fn bridge_id(line: &[u8]) -> Option<String> {
    let entry: Value = serde_json::from_slice(line).ok()?;
    if entry["type"] != "bridge-session" {
        return None;
    }
    entry["bridgeSessionId"]
        .as_str()
        .filter(|id| is_session_id(id))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn bridge(id: &str) -> String {
        format!(
            "{{\"type\":\"bridge-session\",\"bridgeSessionId\":\"{id}\",\"sessionId\":\"s1\",\"lastSequenceNum\":4}}\n"
        )
    }

    fn append(path: &Path, text: &str) {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }

    fn sorted(ids: HashSet<String>) -> Vec<String> {
        let mut ids: Vec<String> = ids.into_iter().collect();
        ids.sort();
        ids
    }

    #[test]
    fn a_scan_finds_the_bridge_lines_of_every_home() {
        let monocode = tempfile::tempdir().unwrap();
        let terminal = tempfile::tempdir().unwrap();
        let web = monocode.path().join("projects/-code-web");
        let docs = terminal.path().join("projects/-code-docs");
        std::fs::create_dir_all(&web).unwrap();
        std::fs::create_dir_all(&docs).unwrap();
        // The chat turned on Remote Control two times, and off once.
        append(
            &web.join("s1.jsonl"),
            &format!(
                "{}{}{}{}",
                "{\"type\":\"user\",\"message\":{\"content\":\"Fix the login page\"}}\n",
                bridge("cse_01ABC"),
                bridge(""),
                bridge("cse_01DEF"),
            ),
        );
        // A tool call that writes a bridge line is not a bridge line.
        append(
            &web.join("s2.jsonl"),
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"input\":{\"type\":\"bridge-session\",\"bridgeSessionId\":\"cse_01XYZ\"}}]}}\n",
        );
        append(&docs.join("s3.jsonl"), &bridge("cse_02ABC"));
        // Not a transcript, and an id that a request must not get.
        append(&docs.join("notes.txt"), &bridge("cse_03ABC"));
        append(&docs.join("s4.jsonl"), &bridge("cse_bad id"));
        let mut local = LocalBridges::new();
        let ids = local.scan(&[monocode.path().to_owned(), terminal.path().to_owned()]);
        assert_eq!(sorted(ids), ["cse_01ABC", "cse_01DEF", "cse_02ABC"]);
    }

    #[test]
    fn a_later_scan_reads_only_new_full_lines() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("projects/-code-web");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("s1.jsonl");
        append(&path, &bridge("cse_01ABC"));
        let homes = [home.path().to_owned()];
        let mut local = LocalBridges::new();
        assert_eq!(sorted(local.scan(&homes)), ["cse_01ABC"]);
        // Claude Code still writes the next line: it has no newline yet.
        let next = bridge("cse_01DEF");
        append(&path, next.trim_end());
        assert_eq!(sorted(local.scan(&homes)), ["cse_01ABC"]);
        append(&path, "\n");
        assert_eq!(sorted(local.scan(&homes)), ["cse_01ABC", "cse_01DEF"]);
        // A shorter file is a different transcript.
        std::fs::write(&path, bridge("cse_01GHI")).unwrap();
        assert_eq!(sorted(local.scan(&homes)), ["cse_01GHI"]);
        // A removed transcript names no session.
        std::fs::remove_file(&path).unwrap();
        assert!(local.scan(&homes).is_empty());
    }
}
