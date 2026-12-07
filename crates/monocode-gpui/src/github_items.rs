//! githubTasks.ts's workItemByKey: one cache of GitHub issues and pull
//! requests for the app. A prompt's link card and a session's hover card
//! read the same items, so the app asks `gh` for an item one time. The cache
//! keeps a session's Jira or Linear ticket too, as ENG-42, so its hover card
//! shows the ticket's title.
use monocode_core::{
    inbox::Item,
    session_groups::{WorkItem, parse_github_work_item},
};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

/// The repository in lower case, "pr" or "issue", and the number. A
/// ticket's key is its project or team key in lower case, "jira" or
/// "linear", and the number.
pub(crate) type Key = (String, &'static str, u64);

static ITEMS: LazyLock<Mutex<HashMap<Key, Item>>> = LazyLock::new(Default::default);

pub(crate) fn peek(key: &Key) -> Option<Item> {
    ITEMS.lock().ok()?.get(key).cloned()
}

pub(crate) fn insert(key: Key, item: Item) {
    if let Ok(mut items) = ITEMS.lock() {
        items.insert(key, item);
    }
}

/// The key of a session's attached item: a github.com URL, or a Jira or
/// Linear ticket. A GitLab merge request has no key.
pub(crate) fn key_of(item: &WorkItem) -> Option<Key> {
    if item.is_ticket() {
        let kind = if item.kind == "jira" {
            "jira"
        } else {
            "linear"
        };
        let project = item.repo.trim().to_lowercase();
        return (!project.is_empty() && item.number > 0).then_some((project, kind, item.number));
    }
    let link = parse_github_work_item(&item.url)?;
    let kind = if link.kind == "pr" { "pr" } else { "issue" };
    Some((link.repo.to_lowercase(), kind, link.number))
}

/// The title of a session's attached item, when the cache has it.
pub(crate) fn title(item: &WorkItem) -> Option<String> {
    let title = peek(&key_of(item)?)?.title;
    let title = title.trim();
    (!title.is_empty()).then(|| title.to_owned())
}
