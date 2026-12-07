//! Background session names never join or rewrite the user's provider history.
use super::*;
use monocode_core::{
    session_groups::WorkItem,
    session_title::{TextModel, display_title},
};

impl Conversation {
    /// The background model picked in Settings, else this session's harness.
    /// Only the session's own provider reuses the session's account.
    pub(super) fn background_text_model(&self, cx: &gpui::App) -> TextModel {
        let kind = Kind::from_id(&self.summary.provider);
        let account = self.settings.account.clone();
        let chosen = cx
            .try_global::<crate::settings::Preferences>()
            .and_then(|p| p.background_text_model());
        match chosen {
            Some((chosen, model)) => TextModel {
                account: if chosen == kind {
                    account
                } else {
                    crate::accounts::get(cx)
                        .map(|center| center.read(cx).selected(chosen, &self.summary.cwd))
                        .unwrap_or_default()
                },
                kind: chosen,
                model,
            },
            None => TextModel::automatic(kind, account),
        }
    }
    /// Tauri's sessionDisplayTitle: the harness prefix belongs to persistence,
    /// while every conversation headline shows only the user's title.
    pub(crate) fn display_title(&self) -> String {
        display_title(&self.summary.title, &self.summary.provider).replace('\n', " ")
    }
    pub(crate) fn rename(&mut self, title: String, cx: &mut Context<Self>) {
        self.cancel_title_generation();
        self.summary.title = title;
        cx.emit(SessionChanged);
        cx.notify();
    }
    pub(super) fn cancel_title_generation(&mut self) {
        if let Some(cancel) = self.title_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }
    pub(super) fn generate_title(&mut self, message: &str, cx: &mut Context<Self>) {
        if self.summary.has_messages
            || self.settings.mono.is_some()
            || self.summary.title
                != format!(
                    "New {} session",
                    Kind::from_id(&self.summary.provider).label()
                )
        {
            return;
        }
        self.cancel_title_generation();
        let placeholder = self.summary.title.clone();
        let seed = message
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(42)
            .collect::<String>();
        if seed.is_empty() {
            return;
        }
        self.summary.title = seed.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.title_cancel = Some(cancel.clone());
        let text = self.background_text_model(cx);
        let cwd = self
            .settings
            .worktree_cwd
            .clone()
            .unwrap_or_else(|| self.summary.cwd.clone());
        let message = message.to_owned();
        let prompt = message.clone();
        let ticket_cwd = cwd.clone();
        let id = self.summary.id;
        let store = self.store.clone();
        let expected = seed.clone();
        let flag = cancel.clone();
        let work = cx.background_executor().spawn(async move {
            // Persist the fallback before generation so a fast response cannot
            // race its initial write, and never overwrite a saved manual name.
            let titled = locked(&store)
                .and_then(|s| s.replace_title(id, &placeholder, &expected))
                .unwrap_or(false);
            // GPUI unit tests use synthetic conversations. Live-provider checks
            // are opt-in; the core runner is tested with isolated CLI fixtures.
            let generated = if !titled || cfg!(test) {
                None
            } else {
                monocode_core::session_title::generate_for(text, Path::new(&cwd), &message, flag)
            };
            // Tauri's resolveLinkedWorkItem: a pasted issue or PR links the
            // session even when a manual name kept the title. Tests never shell
            // out to `gh`, so they only see pasted URLs.
            let linked = if cfg!(test) {
                monocode_core::session_groups::parse_github_work_item(&message)
            } else {
                monocode_core::session_groups::resolve_work_item(
                    &message,
                    Path::new(&cwd),
                    generated.as_ref().and_then(|g| g.work_item.as_ref()),
                )
            };
            (generated, linked)
        });
        // The prompt's own Jira or Linear ticket, as ENG-7 or its link. The
        // search runs beside the title, so a tracker never slows the title.
        // Tests have no data folder, so they see links on known hosts only.
        let tracker_store = self.store.clone();
        let ticket_work = cx.background_executor().spawn(async move {
            let data_dir = locked(&tracker_store)
                .ok()
                .and_then(|s| s.data_dir().map(Path::to_path_buf));
            let found = monocode_core::tickets::find_in(&prompt, data_dir.as_deref());
            (found, data_dir)
        });
        cx.spawn(async move |this, cx| {
            let (generated, linked) = work.await;
            let Ok(code) = this.update(cx, |this, cx| {
                if !cancel.load(Ordering::Relaxed)
                    && let Some(generated) = generated
                {
                    this.apply_generated_title(&seed, generated.title, cx);
                }
                this.link_found(linked, None, cx);
                // A session with a ticket needs no search in its pull request.
                let link = this.summary.work_item.as_ref();
                link.filter(|link| link.ticket().is_none())
                    .and_then(WorkItem::code)
                    .cloned()
            }) else {
                return;
            };
            let (mut found, data_dir) = ticket_work.await;
            // Else the ticket of the pull request: its title or its body
            // names it. Tests never shell out to `gh`.
            if found.is_none()
                && !cfg!(test)
                && let Some(code) = code
            {
                found = cx
                    .background_executor()
                    .spawn(async move {
                        monocode_core::tickets::in_github_item_in(
                            Path::new(&ticket_cwd),
                            &code,
                            data_dir.as_deref(),
                        )
                    })
                    .await;
            }
            if let Some(found) = found {
                if let Some((key, answer)) =
                    crate::github_items::key_of(&found.item).zip(found.answer)
                {
                    crate::github_items::insert(key, answer);
                }
                let _ = this.update(cx, |this, cx| this.link_found(None, Some(found.item), cx));
            }
        })
        .detach();
    }
    /// Fills the empty parts of the session's link: its pull request or
    /// issue, and its ticket. A part that a manual or inbox link gave
    /// always wins.
    fn link_found(
        &mut self,
        code: Option<WorkItem>,
        ticket: Option<WorkItem>,
        cx: &mut Context<Self>,
    ) {
        let next = WorkItem::fill(self.summary.work_item.as_ref(), code, ticket);
        if next == self.summary.work_item {
            return;
        }
        self.summary.work_item = next.clone();
        if let Ok(mut found) = self.found_link.lock() {
            *found = next;
        }
        let store = self.store.clone();
        let found = self.found_link.clone();
        let id = self.summary.id;
        cx.background_executor()
            .spawn(async move {
                let Ok(next) = found.lock().map(|found| found.clone()) else {
                    return;
                };
                let _ = locked(&store).and_then(|s| s.set_work_item(id, next.as_ref()));
            })
            .detach();
        cx.emit(SessionChanged);
        cx.notify();
    }
    pub(super) fn apply_generated_title(
        &mut self,
        seed: &str,
        title: String,
        cx: &mut Context<Self>,
    ) {
        if self.summary.title != seed {
            return;
        }
        self.summary.title = title.clone();
        let store = self.store.clone();
        let id = self.summary.id;
        let seed = seed.to_owned();
        cx.background_executor()
            .spawn(async move {
                let _ = locked(&store).and_then(|s| s.replace_title(id, &seed, &title));
            })
            .detach();
        cx.emit(SessionChanged);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presentation_removes_only_the_sessions_own_canonical_provider_prefix() {
        assert_eq!(display_title("codex · Fix sidebar", "codex"), "Fix sidebar");
        assert_eq!(
            display_title("claude · Fix sidebar", "claude"),
            "Fix sidebar"
        );
        assert_eq!(
            display_title("claude · Notes about Claude", "codex"),
            "claude · Notes about Claude"
        );
        assert_eq!(
            display_title("My codex · notes", "codex"),
            "My codex · notes"
        );
        assert_eq!(
            display_title("New feature proposal", "codex"),
            "New feature proposal"
        );
        for title in ["codex", "Codex", "New Codex session"] {
            assert_eq!(display_title(title, "codex"), "New session");
        }
    }
    #[gpui::test]
    fn late_generated_titles_preserve_manual_names_and_conversation_history(
        cx: &mut gpui::TestAppContext,
    ) {
        let store = Arc::new(std::sync::Mutex::new(
            monocode_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let summary = locked(&store).unwrap().create("codex", "/tmp").unwrap();
        let id = summary.id;
        let view = cx.new(|cx| Conversation::new(summary, store.clone(), cx));
        view.update(cx, |v, cx| {
            v.summary.title = "The first prompt".into();
            v.apply_generated_title("The first prompt", "Improve session filtering".into(), cx);
        });
        cx.run_until_parked();
        view.update(cx, |v, cx| {
            assert_eq!(v.summary.title, "Improve session filtering");
            let cancelled = Arc::new(AtomicBool::new(false));
            v.title_cancel = Some(cancelled.clone());
            v.rename("My session name".into(), cx);
            assert!(cancelled.load(Ordering::Relaxed));
            v.apply_generated_title(
                "Improve session filtering",
                "Late generated title".into(),
                cx,
            );
            assert_eq!(v.summary.title, "My session name");
        });
        assert!(locked(&store).unwrap().load(id).unwrap().rows.is_empty());
    }
    #[gpui::test]
    fn first_prompts_link_a_pasted_pull_request_without_replacing_a_link(
        cx: &mut gpui::TestAppContext,
    ) {
        let store = Arc::new(std::sync::Mutex::new(
            monocode_core::store::Store::open(Path::new(":memory:")).unwrap(),
        ));
        let prompt = "hey lets review this pr\n\nhttps://github.com/acme/app/pull/1142 its for the native one";
        let fresh = |cx: &mut gpui::TestAppContext| {
            let mut summary = locked(&store).unwrap().create("codex", "/tmp").unwrap();
            summary.title = "New Codex session".into();
            locked(&store)
                .unwrap()
                .title(summary.id, &summary.title)
                .unwrap();
            cx.new(|cx| Conversation::new(summary, store.clone(), cx))
        };

        let view = fresh(cx);
        view.update(cx, |v, cx| v.generate_title(prompt, cx));
        cx.run_until_parked();
        let id = view.read_with(cx, |v, _| v.summary.id);
        let linked = view
            .read_with(cx, |v, _| v.summary.work_item.clone())
            .unwrap();
        assert_eq!((linked.kind.as_str(), linked.number), ("pr", 1142));
        assert_eq!(linked.url, "https://github.com/acme/app/pull/1142");
        let saved = locked(&store).unwrap().sessions().unwrap();
        let saved = saved.into_iter().find(|s| s.id == id).unwrap();
        assert_eq!(saved.work_item, Some(linked));

        // A Jira link beside the pull request links its ticket too.
        let view = fresh(cx);
        view.update(cx, |v, cx| {
            v.generate_title(
                "review https://github.com/acme/app/pull/1142 for \
                 https://acme.atlassian.net/browse/ENG-7",
                cx,
            )
        });
        cx.run_until_parked();
        let linked = view
            .read_with(cx, |v, _| v.summary.work_item.clone())
            .unwrap();
        assert_eq!(linked.code().map(|pr| pr.number), Some(1142));
        let ticket = linked.ticket().unwrap();
        assert_eq!(
            (
                ticket.kind.as_str(),
                ticket.ticket_key(),
                ticket.url.as_str()
            ),
            (
                "jira",
                "ENG-7".into(),
                "https://acme.atlassian.net/browse/ENG-7"
            )
        );
        let id = view.read_with(cx, |v, _| v.summary.id);
        let saved = locked(&store).unwrap().sessions().unwrap();
        let saved = saved.into_iter().find(|s| s.id == id).unwrap();
        assert_eq!(saved.work_item, Some(linked), "the store keeps the ticket");

        // A Linear link alone links the ticket alone.
        let view = fresh(cx);
        view.update(cx, |v, cx| {
            v.generate_title("work on https://linear.app/acme/issue/OPS-3/rotate", cx)
        });
        cx.run_until_parked();
        let linked = view
            .read_with(cx, |v, _| v.summary.work_item.clone())
            .unwrap();
        assert_eq!(linked.code(), None);
        assert_eq!(
            linked.ticket().map(|t| t.ticket_key()),
            Some("OPS-3".into())
        );

        let view = fresh(cx);
        let manual = monocode_core::session_groups::parse_github_work_item(
            "https://github.com/a/b/issues/7",
        );
        view.update(cx, |v, cx| {
            v.summary.work_item = manual.clone();
            v.generate_title(prompt, cx);
        });
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |v, _| v.summary.work_item.clone()),
            manual
        );
    }
}
