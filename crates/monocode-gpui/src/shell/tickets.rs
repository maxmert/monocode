//! A session's Jira or Linear ticket, found in the background after the app
//! links a pull request or an issue. For example, the inbox starts work on
//! acme/app#42, and its body "Fixes ENG-7" links ENG-7 beside it. The first
//! prompt links its own ticket in `conversation/title.rs`.
use crate::runtime::{Database, locked};
use gpui::Context;
use monocode_core::{
    session_groups::WorkItem,
    tickets::{self, Found},
};
use std::path::PathBuf;

/// The app's data folder, where the inbox keeps the Jira and Linear
/// credentials. A test's store has none, so tests never ask a tracker. Call
/// it in a background task: it waits for the store.
pub(super) fn tracker_dir(store: &Database) -> Option<PathBuf> {
    locked(store)
        .ok()
        .and_then(|store| store.data_dir().map(PathBuf::from))
}

impl super::Shell {
    /// Finds the ticket in `text`, as the prompt of an inbox item with the
    /// title and the body of its pull request, and links it.
    pub(super) fn find_ticket_in_text(&mut self, id: i64, text: String, cx: &mut Context<Self>) {
        if self.linked_ticket(id, cx) {
            return;
        }
        let store = self.store.clone();
        let find = cx
            .background_executor()
            .spawn(async move { tickets::find_in(&text, tracker_dir(&store).as_deref()) });
        cx.spawn(async move |this, cx| {
            if let Some(found) = find.await {
                let _ = this.update(cx, |this, cx| this.link_found_ticket(id, found, cx));
            }
        })
        .detach();
    }

    /// Finds the ticket in the title and the body of the session's GitHub
    /// pull request or issue, and links it.
    pub(super) fn find_ticket_of_github_item(&mut self, id: i64, cx: &mut Context<Self>) {
        // Tests never shell out to `gh`.
        if cfg!(test) || self.linked_ticket(id, cx) {
            return;
        }
        let summary = self.session_metadata(id, cx).summary;
        let Some(code) = summary.work_item.as_ref().and_then(WorkItem::code).cloned() else {
            return;
        };
        let store = self.store.clone();
        let cwd = summary.cwd.clone();
        let find = cx.background_executor().spawn(async move {
            let data_dir = tracker_dir(&store);
            tickets::in_github_item_in(std::path::Path::new(&cwd), &code, data_dir.as_deref())
        });
        cx.spawn(async move |this, cx| {
            if let Some(found) = find.await {
                let _ = this.update(cx, |this, cx| this.link_found_ticket(id, found, cx));
            }
        })
        .detach();
    }

    fn linked_ticket(&self, id: i64, cx: &mut Context<Self>) -> bool {
        self.session_metadata(id, cx)
            .summary
            .work_item
            .as_ref()
            .and_then(WorkItem::ticket)
            .is_some()
    }

    /// Links `found` beside the session's pull request. A session that has
    /// a ticket keeps it.
    pub(super) fn link_found_ticket(&mut self, id: i64, found: Found, cx: &mut Context<Self>) {
        if let Some((key, answer)) = crate::github_items::key_of(&found.item).zip(found.answer) {
            crate::github_items::insert(key, answer);
        }
        let current = self.session_metadata(id, cx).summary.work_item.clone();
        let next = WorkItem::fill(current.as_ref(), None, Some(found.item));
        if next != current {
            self.set_work_item(id, next, cx);
        }
    }

    /// Saves the session's link, in the sidebar, in its open view and in
    /// the store.
    pub(super) fn set_work_item(
        &mut self,
        id: i64,
        item: Option<WorkItem>,
        cx: &mut Context<Self>,
    ) {
        if let Some(summary) = self.session_summaries.get_mut(&id) {
            summary.work_item = item.clone();
        }
        if let Some(session) = self.sessions.get(&id) {
            session.update(cx, |s, cx| {
                s.summary.work_item = item.clone();
                cx.notify();
            });
        }
        self.store_write("link the session", cx, move |s| {
            s.set_work_item(id, item.as_ref())
        });
        self.invalidate_chrome(cx);
    }
}
