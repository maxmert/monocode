//! Reads a cloud session's transcript and keeps it current.
//!
//! The first read pages through the whole transcript. A later read starts
//! again at the cursor of the last page, so it reads that page and the
//! entries after it, not the whole transcript.
//!
//! Example: the transcript of the session that fixes the login page has
//! 1,400 entries. The first read gets two pages: 1,000 entries, then 400.
//! Ten seconds later the next read asks again for the second page, and it
//! gets the 400 entries and 12 new ones.

use super::{
    Reader, TranscriptPage, Unavailable, TRANSCRIPT_LIMIT, TRANSCRIPT_MAX_ENTRIES,
    TRANSCRIPT_RETRY_LIMIT,
};
use serde_json::Value;

/// The most pages that one read asks for, as in the IDE extension.
const MAX_PAGES: usize = 500;

/// The entries of one cloud session that monocode read so far.
#[derive(Clone, Debug)]
pub struct Follow {
    session_id: String,
    entries: Vec<Value>,
    /// The index in `entries` where the last page starts.
    tail: usize,
    /// The cursor that reads the last page. `None` for the first page.
    tail_cursor: Option<String>,
    /// The entries of the pages before the last page that did not have the
    /// `.jsonl` shape.
    left_out_before_tail: usize,
    /// The same count for the last page.
    tail_left_out: usize,
}

impl Follow {
    pub fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_owned(),
            entries: Vec::new(),
            tail: 0,
            tail_cursor: None,
            left_out_before_tail: 0,
            tail_left_out: 0,
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// The entries so far, oldest first.
    pub fn entries(&self) -> &[Value] {
        &self.entries
    }

    /// The stored entries that monocode left out, because they did not have
    /// the shape of a `.jsonl` line.
    pub fn left_out(&self) -> usize {
        self.left_out_before_tail + self.tail_left_out
    }

    /// The entries that the service gave: the kept ones and the left-out ones.
    pub fn stored(&self) -> usize {
        self.entries.len() + self.left_out()
    }

    /// Reads the new entries. True when the transcript changed. Blocks: call
    /// it from a worker.
    pub fn read(&mut self, reader: &Reader, by_person: bool) -> Result<bool, Unavailable> {
        let (tail, cursor, before) = (
            self.tail,
            self.tail_cursor.clone(),
            self.left_out_before_tail,
        );
        match self.read_from(reader, by_person, tail, cursor, before) {
            // The service can refuse an old cursor. Then read it all again.
            Err(error) if tail > 0 && error.can_retry && !error.is_temporary() => {
                self.read_from(reader, by_person, 0, None, 0)
            }
            result => result,
        }
    }

    /// Reads from the page at `cursor` to the end. `start` is the index of
    /// that page's first entry, and `left_out` counts the entries before it
    /// that monocode left out.
    fn read_from(
        &mut self,
        reader: &Reader,
        by_person: bool,
        start: usize,
        mut cursor: Option<String>,
        mut left_out: usize,
    ) -> Result<bool, Unavailable> {
        let mut fresh = Vec::new();
        for _ in 0..MAX_PAGES {
            let page = self.page(reader, cursor.as_deref(), by_person)?;
            let page_start = fresh.len();
            fresh.extend(page.entries);
            if start + fresh.len() + left_out + page.left_out > TRANSCRIPT_MAX_ENTRIES {
                return Err(too_long());
            }
            match page.next_cursor {
                Some(next) => {
                    cursor = Some(next);
                    left_out += page.left_out;
                }
                None => {
                    let changed = self.entries.get(start..) != Some(fresh.as_slice())
                        || left_out + page.left_out != self.left_out();
                    self.entries.truncate(start);
                    self.entries.extend(fresh);
                    self.tail = start + page_start;
                    self.tail_cursor = cursor;
                    self.left_out_before_tail = left_out;
                    self.tail_left_out = page.left_out;
                    return Ok(changed);
                }
            }
        }
        Err(too_long())
    }

    /// One page. A smaller page is the second try when the first got no answer.
    fn page(
        &self,
        reader: &Reader,
        cursor: Option<&str>,
        by_person: bool,
    ) -> Result<TranscriptPage, Unavailable> {
        match reader.transcript(&self.session_id, TRANSCRIPT_LIMIT, cursor, by_person) {
            Err(error) if error.reason == "no_answer" => {
                reader.transcript(&self.session_id, TRANSCRIPT_RETRY_LIMIT, cursor, by_person)
            }
            result => result,
        }
    }
}

fn too_long() -> Unavailable {
    Unavailable::new(
        "too_long",
        "This session is too long to show here. Open it on claude.ai.",
        false,
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::super::reader::tests::fake_cli;
    use super::*;

    /// A transcript with three entries at first and pages of two entries.
    /// The cursor is the index of the next entry. Each read to the end adds
    /// one entry, as a session that runs.
    const GROWING: &str = r#"
    if s == "initialize":
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": {}}})
    elif s == "get_cloud_session_transcript":
        import os
        state = os.path.join(os.path.dirname(sys.argv[0]), "count")
        count = int(open(state).read()) if os.path.exists(state) else 3
        start = int(r.get("cursor", "0"))
        end = min(start + 2, count)
        entries = [{"type": "user", "uuid": "e%d" % i, "sessionId": "s",
                    "message": {"content": "entry %d" % i}} for i in range(start, end)]
        response = {"status": "ok", "entries": entries}
        if end < count:
            response["next_cursor"] = str(end)
        else:
            open(state, "w").write(str(count + 1))
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": response}})
"#;

    /// Five entries in pages of two. The odd entries have no `sessionId`.
    const HALF_SHAPED: &str = r#"
    if s == "initialize":
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": {}}})
    elif s == "get_cloud_session_transcript":
        start = int(r.get("cursor", "0"))
        end = min(start + 2, 5)
        entries = []
        for i in range(start, end):
            entry = {"type": "user", "uuid": "e%d" % i, "message": {"content": "entry %d" % i}}
            if i % 2 == 0:
                entry["sessionId"] = "s"
            entries.append(entry)
        response = {"status": "ok", "entries": entries}
        if end < 5:
            response["next_cursor"] = str(end)
        out({"type": "control_response", "response": {"subtype": "success", "request_id": rid, "response": response}})
"#;

    #[test]
    fn a_read_counts_the_entries_that_it_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let reader = Reader::new(fake_cli(dir.path(), HALF_SHAPED));
        let mut follow = Follow::new("cse_1");
        assert!(follow.read(&reader, true).unwrap());
        assert_eq!(uuids(&follow), ["e0", "e2", "e4"]);
        assert_eq!((follow.left_out(), follow.stored()), (2, 5));
        // The next read starts at the last page, which has e4 only. The
        // count of the pages before it stays.
        assert!(!follow.read(&reader, false).unwrap());
        assert_eq!((follow.left_out(), follow.stored()), (2, 5));
    }

    fn uuids(follow: &Follow) -> Vec<String> {
        follow
            .entries()
            .iter()
            .map(|entry| entry["uuid"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn a_later_read_starts_at_the_last_page() {
        let dir = tempfile::tempdir().unwrap();
        let reader = Reader::new(fake_cli(dir.path(), GROWING));
        let mut follow = Follow::new("cse_1");
        assert!(follow.read(&reader, true).unwrap());
        assert_eq!(uuids(&follow), ["e0", "e1", "e2"]);
        assert!(follow.read(&reader, false).unwrap());
        assert_eq!(uuids(&follow), ["e0", "e1", "e2", "e3"]);
        let cursors: Vec<String> = std::fs::read_to_string(dir.path().join("requests.jsonl"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|request| request["subtype"] == "get_cloud_session_transcript")
            .map(|request| request["cursor"].as_str().unwrap_or("-").to_owned())
            .collect();
        // The second read starts at the cursor of the last page, "2".
        assert_eq!(cursors, ["-", "2", "2"]);
    }
}
