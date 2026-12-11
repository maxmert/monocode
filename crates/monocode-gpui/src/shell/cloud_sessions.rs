//! The claude.ai cloud sessions of a project's GitHub repository, in the
//! project's Sessions list. The shell lists them with the project's Claude
//! account. A tab reads and sends with the same account (see
//! `conversation::cloud`). The store keeps no row of them.
//!
//! Example: the project `~/code/web` has the remote `github.com/acme/web`.
//! The shell lists the cloud sessions of the project's Claude account, keeps
//! those of `acme/web`, and shows them with a cloud mark in the project's
//! Sessions list. A Remote Control session on another computer gets a globe.
use super::*;
use crate::conversation::CloudLink;
use monocode_core::accounts::Profile;
use monocode_core::provider::cloud_sessions::{
    self as cloud, LocalBridges, Reader, ReaderKey, Status, Unavailable,
};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The background list interval of a project. It is longer than the reader's
/// idle limit, so the reader process stops between two lists when no cloud
/// tab reads.
const LIST_EVERY: Duration = Duration::from_secs(5 * 60);
/// The next try after a list that failed for a reason that a retry can fix.
const RETRY_EVERY: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(super) struct State {
    readers: HashMap<ReaderKey, Arc<Reader>>,
    projects: HashMap<String, Project>,
    pub(super) rows: HashMap<i64, Row>,
    /// The ids of monocode's own Remote Control sessions in this run. The
    /// list has them too, and the Sessions list shows each chat once.
    own: HashSet<String>,
    /// The scan of the local transcripts for the Remote Control sessions that
    /// this computer shared. A list job holds it while it scans.
    local: Arc<Mutex<LocalBridges>>,
    /// The ids that the last scan found. The Sessions list leaves them out,
    /// because each one is a chat on this computer.
    local_ids: HashSet<String>,
}

/// One list of a project, and what the scan of the local transcripts found.
pub(super) struct Listed {
    list: cloud::List,
    /// The Remote Control sessions that this computer shared. `None` when the
    /// list had no Remote Control row, so no scan ran.
    local: Option<HashSet<String>>,
}

#[derive(Default)]
struct Project {
    listing: bool,
    listed_at: Option<Instant>,
    /// The account of the last list. Another account lists again at once.
    account: Option<String>,
    error: Option<Unavailable>,
}

pub(super) struct Row {
    pub(super) session: cloud::Session,
    reader: Arc<Reader>,
    project: String,
}

impl Row {
    fn link(&self) -> CloudLink {
        CloudLink {
            session: self.session.clone(),
            reader: self.reader.clone(),
        }
    }
}

/// The mark of a cloud session in the sidebar and the tabs: a cloud, or a
/// globe for a Remote Control session on another computer. It is green while
/// the session's machine is connected, as the phone of a chat with Remote
/// Control is green while the Claude app is connected.
pub(super) fn cloud_badge(
    scope: &'static str,
    id: i64,
    remote_control: bool,
    connected: bool,
    side: f32,
) -> AnyElement {
    let (glyph, label) = match (remote_control, connected) {
        (true, true) => (
            "globe",
            "Remote Control session on another computer, connected",
        ),
        (true, false) => ("globe", "Remote Control session on another computer"),
        (false, true) => ("cloud", "Cloud session on claude.ai, connected"),
        (false, false) => ("cloud", "Cloud session on claude.ai"),
    };
    let color = if connected {
        super::remote_control::connected_color()
    } else {
        content(0.45)
    };
    div()
        .id((scope, id as usize))
        .debug_selector(move || format!("{scope}-{id}"))
        .role(Role::Image)
        .aria_label(label)
        .flex_shrink_0()
        .flex()
        .items_center()
        .child(icon(glyph, side).text_color(color))
        .into_any_element()
}

impl Shell {
    pub(super) fn is_cloud_row(&self, id: i64) -> bool {
        self.cloud.rows.contains_key(&id)
    }

    /// Runs every few seconds: it stops idle readers and lists the active
    /// project when its list is due.
    pub(super) fn tick_cloud_sessions(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        for reader in self.cloud.readers.values() {
            reader.retire_if_idle();
        }
        if !self.workspace.preferences.claude_cloud_sessions {
            if !self.cloud.rows.is_empty() || !self.cloud.projects.is_empty() {
                self.cloud.projects.clear();
                self.remove_cloud_rows(|_, _| true, cx);
                self.refresh_sidebar_structure(cx);
                self.invalidate_chrome(cx);
            }
            return;
        }
        self.drop_own_cloud_rows(cx);
        let project = self.workspace.project.clone();
        if project.is_empty() || project.starts_with("remote://") {
            return;
        }
        let Some(account) =
            crate::accounts::get(cx).map(|center| center.read(cx).selected(Kind::Claude, &project))
        else {
            return;
        };
        let state = self.cloud.projects.entry(project.clone()).or_default();
        if state.listing {
            return;
        }
        let due = state.account.as_deref() != Some(account.id.as_str())
            || match (&state.error, state.listed_at) {
                (_, None) => true,
                (Some(error), Some(_)) if !error.can_retry => false,
                (Some(_), Some(at)) => at.elapsed() >= RETRY_EVERY,
                (None, Some(at)) => at.elapsed() >= LIST_EVERY,
            };
        if due {
            self.list_cloud_sessions(project, account, cx);
        }
    }

    /// Lists the cloud sessions of the project's GitHub repository. A project
    /// with no GitHub remote gets no reader and no Claude process.
    fn list_cloud_sessions(&mut self, project: String, account: Profile, cx: &mut Context<Self>) {
        self.cloud
            .projects
            .entry(project.clone())
            .or_default()
            .listing = true;
        let account_id = account.id.clone();
        let path = project.clone();
        // The scan reads the transcripts of every Claude account here, and of
        // a Claude Code terminal.
        let homes = crate::accounts::get(cx)
            .map(|center| center.read(cx).homes(Kind::Claude))
            .unwrap_or_default();
        let local = self.cloud.local.clone();
        let find = cx.background_executor().spawn(async move {
            let Some(slug) = monocode_core::scm::github_remote_slug(std::path::Path::new(&path))
            else {
                return Ok(None);
            };
            let key = ReaderKey::for_account(account).ok_or_else(|| Unavailable {
                reason: "cannot_start".into(),
                message: "Claude Code is not installed, so cloud sessions are not available."
                    .into(),
                can_retry: false,
            })?;
            Ok(Some((slug, key)))
        });
        cx.spawn(async move |this, cx| {
            let found: Result<Option<(String, ReaderKey)>, Unavailable> = find.await;
            let _ = this.update(cx, |this, cx| {
                let (slug, key) = match found {
                    Ok(Some(found)) => found,
                    Ok(None) => {
                        this.apply_cloud_list(project, account_id, None, Ok(None), cx);
                        return;
                    }
                    Err(error) => {
                        this.apply_cloud_list(project, account_id, None, Err(error), cx);
                        return;
                    }
                };
                let reader = this
                    .cloud
                    .readers
                    .entry(key.clone())
                    .or_insert_with(|| Arc::new(Reader::new(key)))
                    .clone();
                let work = cx.background_executor().spawn({
                    let reader = reader.clone();
                    async move {
                        // One page, as the IDE extension reads. A session that
                        // is not on it stays in the list until a full page
                        // shows that it is gone.
                        let mut list = reader.list(None, false)?;
                        list.sessions
                            .retain(|session| session.uses_repository(&slug));
                        // A Remote Control row can be a chat on this computer.
                        // The scan says which, before the rows show, so no
                        // row shows and then goes.
                        let local = list
                            .sessions
                            .iter()
                            .any(cloud::Session::is_remote_control)
                            .then(|| {
                                local
                                    .lock()
                                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                                    .scan(&homes)
                            });
                        Ok(Some(Listed { list, local }))
                    }
                });
                cx.spawn(async move |this, cx| {
                    let listed = work.await;
                    let _ = this.update(cx, |this, cx| {
                        this.apply_cloud_list(project, account_id, Some(reader), listed, cx)
                    });
                })
                .detach();
            });
        })
        .detach();
    }

    fn apply_cloud_list(
        &mut self,
        project: String,
        account: String,
        reader: Option<Arc<Reader>>,
        listed: Result<Option<Listed>, Unavailable>,
        cx: &mut Context<Self>,
    ) {
        let state = self.cloud.projects.entry(project.clone()).or_default();
        state.listing = false;
        state.listed_at = Some(Instant::now());
        state.account = Some(account.clone());
        // After an account switch, the rows of the last account go at once,
        // also when this list fails or is cut short. An open tab keeps its
        // row and its account.
        self.remove_cloud_rows(
            |_, row| row.project == project && row.reader.key().account.id != account,
            cx,
        );
        let error = match (listed, reader) {
            (Ok(Some(Listed { list, local })), Some(reader)) => {
                if let Some(local) = local {
                    self.cloud.local_ids = local;
                }
                let own = self.own_remote_control_ids(cx);
                let mut seen = HashSet::new();
                for session in list.sessions {
                    if own.iter().any(|id| cloud::same_session(id, &session.id))
                        // An ended Remote Control session takes no messages.
                        || (session.is_remote_control() && session.status == Status::Archived)
                    {
                        continue;
                    }
                    let id = monocode_core::store::cloud_session_handle(&project, &session.id);
                    seen.insert(id);
                    self.upsert_cloud_row(id, &project, session, reader.clone(), cx);
                }
                if !list.truncated {
                    self.remove_cloud_rows(
                        |id, row| row.project == project && !seen.contains(&id),
                        cx,
                    );
                }
                None
            }
            // No GitHub remote: the project has no cloud sessions.
            (Ok(_), _) => {
                self.remove_cloud_rows(|_, row| row.project == project, cx);
                None
            }
            (Err(error), _) => {
                eprintln!(
                    "monocode: could not list the cloud sessions of a project: {}",
                    error.reason
                );
                Some(error)
            }
        };
        if let Some(state) = self.cloud.projects.get_mut(&project) {
            state.error = error;
        }
        if self.workspace.project == project {
            self.refresh_sidebar_structure(cx);
            self.invalidate_chrome(cx);
        }
        cx.notify();
    }

    fn upsert_cloud_row(
        &mut self,
        id: i64,
        project: &str,
        session: cloud::Session,
        reader: Arc<Reader>,
        cx: &mut Context<Self>,
    ) {
        let summary = Session {
            id,
            title: if !session.title.is_empty() {
                session.title.clone()
            } else if session.is_remote_control() {
                "Remote Control session".into()
            } else {
                "Cloud session".into()
            },
            provider: Kind::Claude.id().into(),
            cwd: project.to_owned(),
            provider_id: None,
            has_messages: true,
            updated_at: session
                .updated_at_ms
                .and_then(|ms| u64::try_from(ms).ok())
                .unwrap_or(0),
            archived: session.status == Status::Archived,
            pinned: false,
            work_item: None,
        };
        // A tab that read a newer status keeps it.
        let status = self
            .sessions
            .get(&id)
            .and_then(|view| view.read(cx).cloud_status())
            .filter(|_| !session.status_known)
            .unwrap_or(session.status);
        self.remote_marks.insert(
            id,
            (status == Status::Running, status == Status::NeedsInput),
        );
        if !self.order.contains(&id) {
            self.order.push(id);
        }
        if let Some(view) = self.sessions.get(&id) {
            let session = session.clone();
            view.update(cx, |view, cx| view.cloud_listed(session, cx));
        }
        self.session_summaries.insert(id, summary);
        self.cloud.rows.insert(
            id,
            Row {
                session,
                reader,
                project: project.to_owned(),
            },
        );
    }

    /// Removes the cloud rows that `remove` selects. A row in an open tab
    /// stays: the tab's own reads tell the person when the session is gone.
    fn remove_cloud_rows(&mut self, remove: impl Fn(i64, &Row) -> bool, _cx: &mut Context<Self>) {
        let ids: Vec<i64> = self
            .cloud
            .rows
            .iter()
            .filter(|(id, row)| remove(**id, row))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if self.workspace.tab_of(id).is_some() {
                continue;
            }
            self.cloud.rows.remove(&id);
            self.remote_marks.remove(&id);
            self.order.retain(|existing| *existing != id);
            self.session_summaries.remove(&id);
            self.sessions.remove(&id);
            self.session_marks.remove(&id);
            self.tab_marks.remove(&id);
            self.selected_sessions.remove(&id);
        }
    }

    /// The ids of the Remote Control sessions of this computer: the links of
    /// monocode's chats in this run, and the ids that the last scan found.
    fn own_remote_control_ids(&mut self, cx: &App) -> Vec<String> {
        for view in self.sessions.values() {
            if let Some(link) = view.read(cx).remote_control_link() {
                self.cloud.own.insert(link.bridge_session_id.clone());
                if let Some(id) = cloud::id_from_url(&link.session_url) {
                    self.cloud.own.insert(id.to_owned());
                }
            }
        }
        self.cloud
            .own
            .iter()
            .chain(&self.cloud.local_ids)
            .cloned()
            .collect()
    }

    /// A chat that turns on Remote Control after a list shows in the list as
    /// a Remote Control row. This removes that row.
    fn drop_own_cloud_rows(&mut self, cx: &mut Context<Self>) {
        if self.cloud.rows.is_empty() {
            return;
        }
        let own = self.own_remote_control_ids(cx);
        let before = self.cloud.rows.len();
        self.remove_cloud_rows(
            |_, row| {
                own.iter()
                    .any(|id| cloud::same_session(id, &row.session.id))
            },
            cx,
        );
        if self.cloud.rows.len() != before {
            self.refresh_sidebar_structure(cx);
            self.invalidate_chrome(cx);
        }
    }

    /// The link that a new tab of the cloud row `id` gets.
    pub(super) fn cloud_link(&self, id: i64) -> Option<CloudLink> {
        self.cloud.rows.get(&id).map(Row::link)
    }

    /// A tab read a newer status: the sidebar marks follow it, also the
    /// green of a connected session.
    pub(super) fn sync_cloud_mark(&mut self, id: i64, cx: &App) {
        let Some((status, connection)) = self
            .sessions
            .get(&id)
            .and_then(|view| view.read(cx).cloud_session())
            .map(|session| (session.status, session.connection))
        else {
            return;
        };
        if let Some(row) = self.cloud.rows.get_mut(&id) {
            row.session.status = status;
            row.session.connection = connection;
            self.remote_marks.insert(
                id,
                (status == Status::Running, status == Status::NeedsInput),
            );
        }
    }

    /// The menu of a cloud row. claude.ai keeps the title and the archive
    /// state, and the store keeps no row of the session for a pin. So the menu
    /// only opens or copies the session. A drag can still put the row in a
    /// folder, because folders are the sidebar's own groups.
    pub(super) fn cloud_menu_items(&self) -> Vec<MenuItem> {
        vec![
            MenuAction::new("cloud-open", "Open on claude.ai")
                .icon("external-link")
                .into(),
            MenuAction::new("cloud-copy-link", "Copy link").into(),
            MenuAction::new("cloud-copy-id", "Copy session ID").into(),
        ]
    }

    pub(super) fn run_cloud_menu(&mut self, id: i64, action: &str, cx: &mut Context<Self>) {
        let Some(row) = self.cloud.rows.get(&id) else {
            return;
        };
        match action {
            "cloud-open" => cx.open_url(&row.session.url()),
            "cloud-copy-link" => {
                cx.write_to_clipboard(ClipboardItem::new_string(row.session.url()))
            }
            "cloud-copy-id" => {
                cx.write_to_clipboard(ClipboardItem::new_string(row.session.id.clone()))
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use monocode_core::store::cloud_session_handle;

    /// The project of the shell fixture. Its remote is `acme/web` here.
    const PROJECT: &str = "/work/monocode";

    /// A reader starts its Claude process at its first read. These tests read
    /// nothing, so no process starts.
    fn reader() -> Arc<Reader> {
        Arc::new(Reader::new(ReaderKey {
            binary: "/missing/monocode-test/claude".into(),
            account: Profile::default(),
        }))
    }

    fn session(id: &str, title: &str, status: Status, environment: &str) -> cloud::Session {
        cloud::Session {
            id: id.into(),
            title: title.into(),
            status,
            status_known: true,
            environment_kind: Some(environment.into()),
            repository: Some(cloud::Repository {
                owner: "acme".into(),
                name: "web".into(),
            }),
            other_repositories: Vec::new(),
            branch: Some("fix-login".into()),
            updated_at_ms: i64::try_from(monocode_core::time::now_ms()).ok(),
            connection: cloud::Connection::Unknown,
        }
    }

    fn list(
        shell: &mut Shell,
        reader: &Arc<Reader>,
        sessions: Vec<cloud::Session>,
        truncated: bool,
        cx: &mut Context<Shell>,
    ) {
        list_with_scan(shell, reader, sessions, truncated, None, cx);
    }

    /// A list, and the ids that the scan of the local transcripts found.
    fn list_with_scan(
        shell: &mut Shell,
        reader: &Arc<Reader>,
        sessions: Vec<cloud::Session>,
        truncated: bool,
        local: Option<HashSet<String>>,
        cx: &mut Context<Shell>,
    ) {
        shell.apply_cloud_list(
            PROJECT.into(),
            "default".into(),
            Some(reader.clone()),
            Ok(Some(Listed {
                list: cloud::List {
                    sessions,
                    truncated,
                    next_cursor: None,
                },
                local,
            })),
            cx,
        );
    }

    fn action_ids(items: Vec<MenuItem>) -> Vec<String> {
        items
            .into_iter()
            .filter_map(|item| match item {
                MenuItem::Action(action) => Some(action.id.to_string()),
                _ => None,
            })
            .collect()
    }

    /// The list of the project shows the cloud session "Fix the login page"
    /// and a Remote Control session, but not an ended Remote Control
    /// session. claude.ai owns the rows: the menu only opens or copies a
    /// row, and rename, archive and delete change nothing.
    #[gpui::test]
    fn cloud_sessions_join_the_project_list_and_refuse_local_changes(cx: &mut TestAppContext) {
        let (window, _, _) = crate::shell::tests::window(cx);
        let web = cloud_session_handle(PROJECT, "session_01Web");
        let remote = cloud_session_handle(PROJECT, "session_02Remote");
        let ended = cloud_session_handle(PROJECT, "session_03Ended");
        window
            .update(cx, |shell, window, cx| {
                assert_eq!(shell.workspace.project, PROJECT);
                let sessions = vec![
                    session(
                        "session_01Web",
                        "Fix the login page",
                        Status::Running,
                        "anthropic_cloud",
                    ),
                    session("session_02Remote", "", Status::NeedsInput, "bridge"),
                    session("session_03Ended", "Old chat", Status::Archived, "bridge"),
                ];
                list(shell, &reader(), sessions, false, cx);
                let shown = shell.sidebar_session_ids(cx);
                assert!(shown.contains(&web) && shown.contains(&remote), "{shown:?}");
                assert!(!shown.contains(&ended) && !shell.is_cloud_row(ended));
                assert_eq!(shell.session_summaries[&web].title, "Fix the login page");
                assert_eq!(shell.session_summaries[&web].provider, "claude");
                assert_eq!(
                    shell.session_summaries[&remote].title,
                    "Remote Control session"
                );
                assert_eq!(shell.remote_marks[&web], (true, false));
                assert_eq!(shell.remote_marks[&remote], (false, true));
                assert_eq!(
                    action_ids(shell.session_menu_items(web, cx)),
                    ["cloud-open", "cloud-copy-link", "cloud-copy-id"]
                );
                for action in ["rename", "pin", "archive", "delete", "cloud-copy-id"] {
                    shell.run_session_menu(web, action, window, cx);
                }
                shell.toggle_archive(web, cx);
                shell.delete_session(web, window, cx);
            })
            .unwrap();
        cx.run_until_parked();
        let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
        assert_eq!(copied.as_deref(), Some("session_01Web"));
        window
            .update(cx, |shell, _, cx| {
                assert!(shell.is_cloud_row(web));
                assert!(shell.sidebar_session_ids(cx).contains(&web));
                let summary = &shell.session_summaries[&web];
                assert_eq!(summary.title, "Fix the login page");
                assert!(!summary.archived && !summary.pinned);
                // The store keeps no row of a cloud session.
                let store = locked(&shell.store).unwrap();
                assert!(store.is_foreign_session(web).unwrap());
                assert!(store.sessions().unwrap().iter().all(|s| s.id != web));
            })
            .unwrap();
        cx.refresh().unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        let badge =
            |id: i64| -> &'static str { Box::leak(format!("session-cloud-{id}").into_boxed_str()) };
        assert!(visual.debug_bounds(badge(web)).is_some());
        assert!(visual.debug_bounds(badge(remote)).is_some());
    }

    /// A list that the service cut short keeps a row that it does not show,
    /// because the row can be on a later page. A full list removes the row.
    /// A project with no GitHub remote has no cloud rows.
    #[gpui::test]
    fn a_full_list_removes_a_gone_session_and_a_cut_list_keeps_it(cx: &mut TestAppContext) {
        let (window, _, _) = crate::shell::tests::window(cx);
        let web = cloud_session_handle(PROJECT, "session_01Web");
        let docs = cloud_session_handle(PROJECT, "session_04Docs");
        window
            .update(cx, |shell, _, cx| {
                let reader = reader();
                let login = || {
                    session(
                        "session_01Web",
                        "Fix the login page",
                        Status::Idle,
                        "anthropic_cloud",
                    )
                };
                let both = vec![
                    login(),
                    session(
                        "session_04Docs",
                        "Write the docs",
                        Status::Idle,
                        "anthropic_cloud",
                    ),
                ];
                list(shell, &reader, both, false, cx);
                assert!(shell.is_cloud_row(web) && shell.is_cloud_row(docs));
                list(shell, &reader, vec![login()], true, cx);
                assert!(shell.is_cloud_row(docs));
                list(shell, &reader, vec![login()], false, cx);
                assert!(!shell.is_cloud_row(docs));
                assert!(!shell.session_summaries.contains_key(&docs));
                assert!(!shell.order.contains(&docs));
                assert!(shell.is_cloud_row(web));
                shell.apply_cloud_list(PROJECT.into(), "default".into(), None, Ok(None), cx);
                assert!(!shell.is_cloud_row(web));
                assert!(!shell.sidebar_session_ids(cx).contains(&web));
            })
            .unwrap();
    }

    /// The person opens "Fix the login page" from the sidebar. The tab is a
    /// cloud tab with a cloud mark. The test has no Claude program, so the
    /// tab's read fails in the tab. The shell shows no error, because open,
    /// read and close write nothing to the store. A full list without the
    /// session keeps the row while its tab is open, and removes it after the
    /// tab closes.
    #[gpui::test]
    fn a_cloud_row_opens_in_a_cloud_tab_without_a_store_error(cx: &mut TestAppContext) {
        let (window, _, _) = crate::shell::tests::window(cx);
        let web = cloud_session_handle(PROJECT, "session_01Web");
        let reader = reader();
        window
            .update(cx, |shell, window, cx| {
                let login = session(
                    "session_01Web",
                    "Fix the login page",
                    Status::Idle,
                    "anthropic_cloud",
                );
                list(shell, &reader, vec![login], false, cx);
                shell.open(web, window, cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |shell, _, cx| {
                assert!(shell.workspace.tab_of(web).is_some());
                let view = shell.sessions[&web].read(cx);
                assert!(view.is_cloud());
                // A shown tab reads again on its clock. A hidden one does not.
                assert!(view.transcript.read(cx).is_visible());
                assert_eq!(view.summary.title, "Fix the login page");
                assert!(shell.error.is_none(), "{:?}", shell.error);
            })
            .unwrap();
        cx.refresh().unwrap();
        let visual = &mut gpui::VisualTestContext::from_window(window.into(), cx);
        let badge: &'static str = Box::leak(format!("title-tab-cloud-{web}").into_boxed_str());
        assert!(visual.debug_bounds(badge).is_some());
        window
            .update(cx, |shell, window, cx| {
                list(shell, &reader, Vec::new(), false, cx);
                assert!(shell.is_cloud_row(web), "an open tab keeps its row");
                shell.close(web, window, cx);
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |shell, _, cx| {
                assert!(shell.workspace.tab_of(web).is_none());
                list(shell, &reader, Vec::new(), false, cx);
                assert!(!shell.is_cloud_row(web));
                assert!(shell.error.is_none(), "{:?}", shell.error);
            })
            .unwrap();
    }

    /// The project's Claude account changes from "default" to "work". The
    /// rows of "default" go at once, also when the list of "work" fails.
    #[gpui::test]
    fn an_account_switch_removes_the_rows_of_the_last_account(cx: &mut TestAppContext) {
        let (window, _, _) = crate::shell::tests::window(cx);
        let web = cloud_session_handle(PROJECT, "session_01Web");
        window
            .update(cx, |shell, _, cx| {
                let login = session(
                    "session_01Web",
                    "Fix the login page",
                    Status::Idle,
                    "anthropic_cloud",
                );
                list(shell, &reader(), vec![login], false, cx);
                assert!(shell.is_cloud_row(web));
                let failed = Unavailable {
                    reason: "unauthenticated".into(),
                    message: "Sign in to Claude Code with a claude.ai account.".into(),
                    can_retry: false,
                };
                shell.apply_cloud_list(PROJECT.into(), "work".into(), None, Err(failed), cx);
                assert!(!shell.is_cloud_row(web));
                assert!(!shell.sidebar_session_ids(cx).contains(&web));
            })
            .unwrap();
    }

    /// The chat "Fix the login page" on this computer turned on Remote
    /// Control, so its transcript names `cse_05Mine`. The list has that
    /// session as `session_05Mine`, and the Sessions list leaves it out. A
    /// later list without a scan leaves it out too. The Remote Control
    /// session of the laptop "studio" shows, green while it is connected.
    #[gpui::test]
    fn a_remote_control_session_of_this_computer_shows_once(cx: &mut TestAppContext) {
        let (window, _, _) = crate::shell::tests::window(cx);
        let mine = cloud_session_handle(PROJECT, "session_05Mine");
        let studio = cloud_session_handle(PROJECT, "session_06Studio");
        let reader = reader();
        window
            .update(cx, |shell, window, cx| {
                let rows = || {
                    let mut studio =
                        session("session_06Studio", "Write the docs", Status::Idle, "bridge");
                    studio.connection = cloud::Connection::Connected;
                    vec![
                        session(
                            "session_05Mine",
                            "Fix the login page",
                            Status::Idle,
                            "bridge",
                        ),
                        studio,
                    ]
                };
                let local = HashSet::from(["cse_05Mine".to_string()]);
                list_with_scan(shell, &reader, rows(), false, Some(local), cx);
                assert!(!shell.is_cloud_row(mine));
                assert!(shell.is_cloud_row(studio));
                list(shell, &reader, rows(), false, cx);
                assert!(!shell.is_cloud_row(mine), "the last scan still counts");
                assert!(shell.cloud.rows[&studio].session.is_connected());
                // The open tab reads that the laptop went to sleep. The
                // sidebar mark follows the tab.
                shell.open(studio, window, cx);
                let mut asleep =
                    session("session_06Studio", "Write the docs", Status::Idle, "bridge");
                asleep.connection = cloud::Connection::Disconnected;
                shell.sessions[&studio].update(cx, |view, cx| view.cloud_listed(asleep, cx));
                shell.sync_cloud_mark(studio, cx);
                assert!(!shell.cloud.rows[&studio].session.is_connected());
            })
            .unwrap();
        cx.run_until_parked();
    }
}
