//! A session's Jira or Linear ticket. The app finds it in the first prompt,
//! or in the title or the body of the session's pull request. For example,
//! the prompt "review https://github.com/acme/app/pull/42" links the pull
//! request, and the body "Fixes ENG-7" of that pull request links ENG-7.
//!
//! Other people write the text of a pull request. So the link of a ticket
//! comes from the tracker's answer. Without an answer, only a URL on a known
//! host gives a link: `*.atlassian.net` or `linear.app`, rebuilt in its
//! canonical form. A key alone, as "ENG-7", needs the answer of a connected
//! tracker.
use crate::{
    inbox::Item,
    session_groups::{parse_github_work_item, WorkItem},
};
use std::path::Path;

/// A ticket tracker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tracker {
    Jira,
    Linear,
}

impl Tracker {
    /// The inbox provider id, as "jira".
    pub fn id(self) -> &'static str {
        match self {
            Tracker::Jira => "jira",
            Tracker::Linear => "linear",
        }
    }
}

/// A ticket that a text names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mention {
    /// A link to a ticket, as https://acme.atlassian.net/browse/ENG-42.
    Link {
        tracker: Tracker,
        key: String,
        url: url::Url,
    },
    /// A key alone, as "ENG-42". Jira and Linear keys have the same form.
    Key(String),
}

impl Mention {
    fn key(&self) -> &str {
        match self {
            Mention::Link { key, .. } | Mention::Key(key) => key,
        }
    }
}

/// How the finder asks a tracker about a key: the issue, or `None` when the
/// tracker is not connected or does not know the key.
pub type Lookup<'a> = &'a dyn Fn(Tracker, &str) -> Option<Item>;

/// A ticket that the app found. `answer` is the tracker's issue, with its
/// title, when a tracker gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub item: WorkItem,
    pub answer: Option<Item>,
}

/// The finder asks about this many keys of one text at most. A key costs one
/// request to each connected tracker.
const MAX_KEYS: usize = 3;

/// Prefixes that look like a key but name a standard, as "UTF-8" or
/// "SHA-256". The finder does not ask a tracker about them.
const NOT_KEYS: [&str; 20] = [
    "AES", "CET", "COVID", "CVE", "CWE", "ECMA", "ES", "EST", "GMT", "GPT", "HTTP", "IPV", "ISO",
    "MD", "PEP", "PST", "RFC", "SHA", "TLS", "UTF",
];

/// The tickets that `text` names, in the order of the text. A ticket that
/// the text names two times counts one time. A key with its own link in the
/// text gives the link, at the place of the key: "[ENG-42](https://linear.app/
/// acme/issue/ENG-42)" needs no tracker.
pub fn mentions(text: &str) -> Vec<Mention> {
    let mut found: Vec<(usize, Mention)> = links(text);
    let linked: Vec<std::ops::Range<usize>> = url_spans(text).collect();
    for (at, key) in keys(text) {
        if linked.iter().any(|span| span.contains(&at)) {
            continue;
        }
        match found
            .iter_mut()
            .find(|(_, mention)| matches!(mention, Mention::Link { .. }) && mention.key() == key)
        {
            Some(link) => link.0 = link.0.min(at),
            None => found.push((at, Mention::Key(key))),
        }
    }
    found.sort_by_key(|(at, _)| *at);
    let mut seen = std::collections::HashSet::new();
    found
        .into_iter()
        .map(|(_, mention)| mention)
        .filter(|mention| seen.insert(mention.key().to_owned()))
        .collect()
}

/// The first ticket of `text` that the finder can link.
pub fn find(text: &str, lookup: Lookup) -> Option<Found> {
    let mut asked = 0;
    for mention in mentions(text) {
        match mention {
            Mention::Link { tracker, key, url } => {
                let answer = lookup(tracker, &key).filter(|item| same_site(tracker, &url, item));
                if let Some(found) = answer.and_then(from_answer) {
                    return Some(found);
                }
                if let Some(item) = canonical(tracker, &key, &url) {
                    return Some(Found { item, answer: None });
                }
            }
            Mention::Key(key) => {
                if asked == MAX_KEYS {
                    continue;
                }
                asked += 1;
                let answer = [Tracker::Jira, Tracker::Linear]
                    .into_iter()
                    .find_map(|tracker| lookup(tracker, &key).and_then(from_answer));
                if answer.is_some() {
                    return answer;
                }
            }
        }
    }
    None
}

/// The ticket of a GitHub pull request or issue: the first ticket of its
/// title, else of its body. The text comes from `gh`.
pub fn in_github_item(cwd: &Path, code: &WorkItem, lookup: Lookup) -> Option<Found> {
    let link = parse_github_work_item(&code.url)?;
    let (title, body) =
        crate::inbox::github_work_item_text(cwd, &link.repo, &link.kind, link.number as i64)
            .ok()?;
    find(&title, lookup).or_else(|| find(&body, lookup))
}

/// The trackers that the inbox connects, from the app's data folder.
pub fn connected(data_dir: &Path) -> impl Fn(Tracker, &str) -> Option<Item> + '_ {
    move |tracker, key| {
        crate::inbox::tracker_item(data_dir, tracker.id(), key)
            .ok()
            .flatten()
    }
}

/// [`find`] with the trackers of the app's data folder. With no folder, as
/// in a test, only a link on a known host gives a ticket.
pub fn find_in(text: &str, data_dir: Option<&Path>) -> Option<Found> {
    match data_dir {
        Some(dir) => find(text, &connected(dir)),
        None => find(text, &|_, _| None),
    }
}

/// [`in_github_item`] with the trackers of the app's data folder.
pub fn in_github_item_in(cwd: &Path, code: &WorkItem, data_dir: Option<&Path>) -> Option<Found> {
    match data_dir {
        Some(dir) => in_github_item(cwd, code, &connected(dir)),
        None => in_github_item(cwd, code, &|_, _| None),
    }
}

/// The tracker's issue for a linked ticket, for its title. `None` when the
/// tracker is not connected, or when the connected site is not the site of
/// the ticket. For example, a link to other.atlassian.net gets no title from
/// acme.atlassian.net.
pub fn lookup(data_dir: &Path, ticket: &WorkItem) -> Option<Item> {
    let tracker = match ticket.kind.as_str() {
        "jira" => Tracker::Jira,
        "linear" => Tracker::Linear,
        _ => return None,
    };
    let link = url::Url::parse(&ticket.url).ok()?;
    connected(data_dir)(tracker, &ticket.ticket_key())
        .filter(|answer| same_site(tracker, &link, answer))
}

/// A tracker's issue as a session's ticket.
fn from_answer(answer: Item) -> Option<Found> {
    let item = answer.work_item();
    let valid = item.is_ticket()
        && item.number > 0
        && !item.repo.trim().is_empty()
        && url::Url::parse(&item.url).is_ok_and(|url| url.scheme() == "https");
    valid.then_some(Found {
        item,
        answer: Some(answer),
    })
}

/// The tracker's answer is on the site of the link: the same Jira host, or
/// the same Linear workspace. A link to another site keeps its own URL.
fn same_site(tracker: Tracker, link: &url::Url, answer: &Item) -> bool {
    let Ok(answer) = url::Url::parse(&answer.url) else {
        return false;
    };
    let host = |url: &url::Url| url.host_str().map(str::to_ascii_lowercase);
    let first = |url: &url::Url| {
        url.path_segments()
            .and_then(|mut segments| segments.next())
            .map(str::to_ascii_lowercase)
    };
    host(link) == host(&answer) && (tracker == Tracker::Jira || first(link) == first(&answer))
}

/// A link on a known host, rebuilt: https://acme.atlassian.net/browse/ENG-42
/// or https://linear.app/acme/issue/ENG-42. A link on another host gives
/// nothing without a tracker's answer.
fn canonical(tracker: Tracker, key: &str, link: &url::Url) -> Option<WorkItem> {
    let host = link.host_str()?.to_ascii_lowercase();
    let url = match tracker {
        Tracker::Jira => {
            let account = host.strip_suffix(".atlassian.net")?;
            if !valid_host_label(account) {
                return None;
            }
            format!("https://{host}/browse/{key}")
        }
        Tracker::Linear => {
            if host != "linear.app" {
                return None;
            }
            let workspace = link.path_segments()?.next()?;
            if !valid_host_label(workspace) {
                return None;
            }
            format!("https://linear.app/{workspace}/issue/{key}")
        }
    };
    let (repo, number) = split_key(key)?;
    Some(WorkItem {
        kind: tracker.id().into(),
        repo: repo.into(),
        number,
        url,
        ticket: None,
    })
}

fn valid_host_label(label: &str) -> bool {
    !label.is_empty()
        && label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// "ENG-42" as ("ENG", 42).
fn split_key(key: &str) -> Option<(&str, u64)> {
    let (repo, number) = key.rsplit_once('-')?;
    let number = number.parse::<u64>().ok().filter(|&n| n > 0)?;
    Some((repo, number))
}

/// A Jira or Linear key: a project or team key, a dash and a number, as
/// "ENG-42" or "OPS_2-7".
fn valid_key(key: &str) -> bool {
    let Some((project, number)) = key.rsplit_once('-') else {
        return false;
    };
    let mut chars = project.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && project.len() <= 16
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && !number.starts_with('0')
        && number.len() <= 9
        && number.parse::<u64>().is_ok_and(|n| n > 0)
}

/// The byte ranges of the URLs of `text`.
fn url_spans(text: &str) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"(?i)https?://[^\s<>()\[\]"'`]+"#).unwrap()
    });
    RE.find_iter(text).map(|m| {
        let trimmed = m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?']);
        m.start()..m.start() + trimmed.len()
    })
}

/// The ticket links of `text`, with their positions: a Jira `/browse/KEY`
/// path or `selectedIssue=KEY` query, or a Linear `/<workspace>/issue/KEY`.
fn links(text: &str) -> Vec<(usize, Mention)> {
    url_spans(text)
        .filter_map(|span| {
            let url = url::Url::parse(&text[span.clone()]).ok()?;
            let (tracker, key) = ticket_of_url(&url)?;
            Some((span.start, Mention::Link { tracker, key, url }))
        })
        .collect()
}

fn ticket_of_url(url: &url::Url) -> Option<(Tracker, String)> {
    let host = url.host_str()?.to_ascii_lowercase();
    let segments: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    let key = |raw: &str| {
        let key = raw.to_ascii_uppercase();
        valid_key(&key).then_some(key)
    };
    if host == "linear.app" {
        return match segments.as_slice() {
            [_, "issue", id, ..] => Some((Tracker::Linear, key(id)?)),
            _ => None,
        };
    }
    let browsed = segments.iter().position(|s| *s == "browse");
    if let Some(id) = browsed.and_then(|at| segments.get(at + 1)) {
        return Some((Tracker::Jira, key(id)?));
    }
    let jira = host.ends_with(".atlassian.net") || segments.first() == Some(&"jira");
    jira.then(|| {
        url.query_pairs()
            .find(|(name, _)| name == "selectedIssue")
            .and_then(|(_, id)| key(&id))
            .map(|key| (Tracker::Jira, key))
    })
    .flatten()
}

/// The keys alone in `text`, with their positions. A key inside a word, a
/// path or a longer code does not count: "feature/ENG-42", "CVE-2024-1234"
/// and "ABC-1.2" give nothing.
fn keys(text: &str) -> Vec<(usize, String)> {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\b([A-Z][A-Z0-9_]{1,9})-([1-9][0-9]{0,6})\b").unwrap()
    });
    RE.captures_iter(text)
        .filter_map(|captures| {
            let whole = captures.get(0)?;
            let before = text[..whole.start()].chars().next_back();
            let mut after = text[whole.end()..].chars();
            let (next, then) = (after.next(), after.next());
            let joined = before.is_some_and(|c| {
                c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '.' | '#' | '@' | '=')
            }) || next.is_some_and(|c| c.is_alphanumeric() || c == '_')
                || (matches!(next, Some('-' | '.')) && then.is_some_and(|c| c.is_ascii_digit()));
            let project = &captures[1];
            (!joined && !NOT_KEYS.contains(&project))
                .then(|| (whole.start(), whole.as_str().to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tracker that knows ENG-42 in Linear and OPS-7 in Jira.
    fn tracker(
        asked: &std::cell::RefCell<Vec<String>>,
    ) -> impl Fn(Tracker, &str) -> Option<Item> + '_ {
        move |tracker, key| {
            asked.borrow_mut().push(format!("{}:{key}", tracker.id()));
            match (tracker, key) {
                (Tracker::Linear, "ENG-42") => Some(Item {
                    provider: "linear".into(),
                    kind: "linear".into(),
                    identifier: "ENG-42".into(),
                    number: 42,
                    repo: "ENG".into(),
                    title: "Fix the sidebar".into(),
                    url: "https://linear.app/acme/issue/ENG-42/fix-the-sidebar".into(),
                    ..Default::default()
                }),
                (Tracker::Jira, "OPS-7") => Some(Item {
                    provider: "jira".into(),
                    kind: "jira".into(),
                    identifier: "OPS-7".into(),
                    number: 7,
                    repo: "OPS".into(),
                    title: "Rotate the keys".into(),
                    url: "https://acme.atlassian.net/browse/OPS-7".into(),
                    ..Default::default()
                }),
                _ => None,
            }
        }
    }

    fn none(_: Tracker, _: &str) -> Option<Item> {
        None
    }

    #[test]
    fn mentions_name_links_and_keys_in_the_order_of_the_text() {
        let text = "Fixes ENG-42, see https://acme.atlassian.net/browse/OPS-7. \
            Also https://linear.app/acme/issue/eng-9/slug and ENG-42 again";
        let keys: Vec<_> = mentions(text)
            .iter()
            .map(|m| match m {
                Mention::Link { tracker, key, .. } => format!("{}:{key}", tracker.id()),
                Mention::Key(key) => format!("key:{key}"),
            })
            .collect();
        assert_eq!(keys, ["key:ENG-42", "jira:OPS-7", "linear:ENG-9"]);
        assert_eq!(
            mentions("https://acme.atlassian.net/jira/software/projects/OPS/boards/1?selectedIssue=OPS-3")
                .len(),
            1
        );
    }

    #[test]
    fn standards_versions_and_paths_are_not_keys() {
        for text in [
            "UTF-8",
            "SHA-256",
            "ISO-8601",
            "CVE-2024-1234",
            "GPT-4",
            "ABC-1.2",
            "feature/ENG-42",
            "eng-42",
            "ENG-0",
            "#ENG-42",
            "https://github.com/acme/app/tree/ENG-42",
        ] {
            assert_eq!(mentions(text), vec![], "{text}");
        }
        assert_eq!(
            mentions("(ENG-42): done").first().map(Mention::key),
            Some("ENG-42")
        );
    }

    #[test]
    fn a_key_alone_needs_a_tracker_that_knows_it() {
        let asked = Default::default();
        let lookup = tracker(&asked);
        let found = find("Review the PR for ENG-42", &lookup).unwrap();
        assert_eq!(
            (found.item.kind.as_str(), found.item.ticket_key()),
            ("linear", "ENG-42".into())
        );
        assert_eq!(found.answer.unwrap().title, "Fix the sidebar");
        assert_eq!(
            found.item.url, "https://linear.app/acme/issue/ENG-42/fix-the-sidebar",
            "the tracker gives the link"
        );
        assert_eq!(*asked.borrow(), ["jira:ENG-42", "linear:ENG-42"]);

        assert_eq!(find("Review ENG-42", &none), None, "no tracker, no link");
        asked.borrow_mut().clear();
        assert_eq!(find("AB-1 AB-2 AB-3 AB-4 ENG-42", &lookup), None);
        assert_eq!(asked.borrow().len(), 6, "three keys, two trackers each");
    }

    #[test]
    fn a_link_on_a_known_host_needs_no_tracker() {
        let found = find(
            "Work on https://acme.atlassian.net/browse/ops-12?focusedCommentId=1.",
            &none,
        )
        .unwrap();
        assert_eq!(
            found.item,
            WorkItem {
                kind: "jira".into(),
                repo: "OPS".into(),
                number: 12,
                url: "https://acme.atlassian.net/browse/OPS-12".into(),
                ticket: None,
            }
        );
        assert_eq!(found.answer, None);
        let found = find("https://linear.app/acme/issue/ENG-9/fix-it", &none).unwrap();
        assert_eq!(found.item.url, "https://linear.app/acme/issue/ENG-9");
        assert_eq!(found.item.ticket_key(), "ENG-9");
    }

    #[test]
    fn a_key_before_its_own_link_keeps_the_link() {
        for text in [
            "Fixes [ENG-42](https://linear.app/acme/issue/ENG-42/fix-the-sidebar)",
            "ENG-42: https://acme.atlassian.net/browse/ENG-42",
        ] {
            let found = find(text, &none).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(found.item.ticket_key(), "ENG-42", "{text}");
        }
    }

    #[test]
    fn a_link_on_another_host_needs_the_trackers_answer() {
        let asked = Default::default();
        let lookup = tracker(&asked);
        assert_eq!(
            find("https://evil.example/browse/ENG-1", &none),
            None,
            "the badge never opens a host from a pull request's text"
        );
        let found = find("https://acme.atlassian.net/browse/OPS-7", &lookup).unwrap();
        assert_eq!(found.answer.unwrap().title, "Rotate the keys");
        let found = find("https://other.atlassian.net/browse/OPS-7", &lookup).unwrap();
        assert_eq!(
            (found.item.url.as_str(), found.answer),
            ("https://other.atlassian.net/browse/OPS-7", None),
            "the connected site has another OPS-7"
        );
    }
}
