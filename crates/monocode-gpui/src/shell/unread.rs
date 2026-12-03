//! The sidebar's Review card: sessions that wait for the user, across every
//! project, above the Working card.
//!
//! A session waits when its turn ended while the user looked elsewhere,
//! when the user marked it unread, or when its reminder came due. Opening
//! it takes it out. The unread sessions are saved with the workspace, so
//! they wait across a restart; a due reminder is saved with the reminder.
//!
//! The code says "unread" because the app has a review pane already; the
//! card says "Review". A click on its head folds it to one chip for each
//! project, as the Working card does.
use super::*;

const REVIEW_CAP: usize = 4;
// Tailwind teal-400, as a row's "Done", and amber-500, as its reminder.
const TEAL: u32 = 0x2dd4bf;
const AMBER: u32 = 0xf59e0b;

/// A session in the Review card.
struct Waiting {
    id: i64,
    cwd: String,
    provider: String,
    title: String,
    /// When it came in (Unix milliseconds).
    since: u64,
    /// It came in because its reminder came due.
    reminded: bool,
}

impl Shell {
    /// Marks session `id` unread (it waits in Review) or read. Saves the
    /// change with the workspace. Gives whether anything changed.
    pub(super) fn set_unread(&mut self, id: i64, unread: bool, cx: &mut Context<Self>) -> bool {
        let changed = if unread {
            let new = !self.workspace.unread.contains_key(&id);
            self.workspace
                .unread
                .entry(id)
                .or_insert_with(monocode_core::time::now_ms);
            self.unseen_finished.insert(id) | new
        } else {
            self.workspace.unread.remove(&id).is_some() | self.unseen_finished.remove(&id)
        };
        if changed {
            self.save_state(cx);
        }
        changed
    }

    /// The session waits in Review: unread, or its reminder came due.
    pub(super) fn waits_for_review(&self, id: i64) -> bool {
        self.unseen_finished.contains(&id)
            || self
                .reminders
                .iter()
                .any(|r| r.session_id == id && r.fired_at.is_some())
    }

    /// The menu item that marks sessions read or unread, if one applies: a
    /// working session or one with no messages has nothing to read.
    pub(super) fn unread_menu_item(
        &self,
        ids: &[i64],
        title_case: bool,
        cx: &App,
    ) -> Option<MenuItem> {
        let readable: Vec<_> = ids
            .iter()
            .filter(|id| {
                let session = self.session_metadata(**id, cx);
                session.summary.has_messages && !session.summary.archived
            })
            .collect();
        if readable.is_empty() {
            return None;
        }
        let all_waiting = readable.iter().all(|id| self.waits_for_review(**id));
        let working = readable
            .iter()
            .all(|id| self.session_metadata(**id, cx).responding());
        let (id, label) = match (all_waiting, title_case) {
            (true, true) => ("read", "Mark as Read"),
            (true, false) => ("read", "Mark as read"),
            (false, true) => ("unread", "Mark as Unread"),
            (false, false) => ("unread", "Mark as unread"),
        };
        Some(MenuAction::new(id, label).disabled(working).into())
    }

    /// Puts the sessions in Review. The open session stays there until the
    /// user goes to another one and comes back.
    pub(super) fn mark_unread(&mut self, ids: &[i64], cx: &mut Context<Self>) {
        for &id in ids {
            let session = self.session_metadata(id, cx);
            if !session.summary.has_messages || session.summary.archived || session.responding() {
                continue;
            }
            if self
                .workspace
                .active
                .map(|a| self.workspace.session_for_pane(a))
                == Some(id)
            {
                self.unread_kept = Some(id);
            }
            self.set_unread(id, true, cx);
            self.refresh_session_mark(id, cx);
        }
        self.invalidate_chrome(cx);
        cx.notify();
    }

    /// Takes the sessions out of Review, and clears a reminder that came due.
    pub(super) fn mark_read(&mut self, ids: &[i64], cx: &mut Context<Self>) {
        for &id in ids {
            if self.unread_kept == Some(id) {
                self.unread_kept = None;
            }
            self.set_unread(id, false, cx);
            self.dismiss_due_reminder(id, cx);
            self.refresh_session_mark(id, cx);
        }
        self.invalidate_chrome(cx);
        cx.notify();
    }

    /// The sessions that wait, newest first.
    fn waiting(&self, cx: &App) -> Vec<Waiting> {
        let due = self
            .reminders
            .iter()
            .filter(|r| r.fired_at.is_some())
            .map(|r| (r.session_id, r.due_at, true));
        let unread = self
            .workspace
            .unread
            .iter()
            .map(|(&id, &since)| (id, since, false));
        let mut seen = HashSet::new();
        let mut waiting: Vec<_> = due
            .chain(unread)
            .filter(|&(id, _, _)| seen.insert(id))
            .filter_map(|(id, since, reminded)| {
                self.session_summaries.get(&id)?;
                let session = self.session_metadata(id, cx);
                // A working session is in the Working card.
                if session.summary.archived || session.responding() {
                    return None;
                }
                Some(Waiting {
                    id,
                    cwd: session.summary.cwd.clone(),
                    provider: session.summary.provider.clone(),
                    title: session.display_title(),
                    since,
                    reminded,
                })
            })
            .collect();
        waiting.sort_by_key(|w| (std::cmp::Reverse(w.since), w.id));
        waiting
    }

    /// The Review card, while a session waits.
    pub(super) fn review_preview(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let waiting = if self.workspace.sidebar_activity_visible {
            self.waiting(cx)
        } else {
            Vec::new()
        };
        if waiting.is_empty() {
            self.review_expanded = false;
            return None;
        }
        let count = waiting.len();
        let collapsed = self.workspace.review_collapsed;
        let head = self.activity_head(
            "review",
            "Review",
            rgb(TEAL).into(),
            false,
            count,
            false,
            collapsed,
            |this| this.workspace.review_collapsed = !this.workspace.review_collapsed,
            cx,
        );
        let card = div()
            .id("review-card")
            .debug_selector(|| "sidebar-review-card".into())
            .role(Role::Group)
            .aria_label(format!(
                "Review, {count} {}",
                if count == 1 { "session" } else { "sessions" }
            ))
            .flex_shrink_0()
            .px_2()
            .pb_2();
        if collapsed {
            let counts = self.project_counts(waiting.iter().map(|w| (w.id, w.cwd.clone(), false)));
            let chips = self.project_chips("review", "to review", counts, cx);
            return Some(
                card.child(
                    div()
                        .overflow_hidden()
                        .rounded_lg()
                        .bg(content(0.05))
                        .child(head)
                        .child(chips),
                )
                .into_any(),
            );
        }
        let extra = count.saturating_sub(REVIEW_CAP);
        let expanded = self.review_expanded;
        let now = monocode_core::time::now_ms();
        let cards: Vec<_> = waiting
            .into_iter()
            .take(if expanded { count } else { REVIEW_CAP })
            .map(|item| self.review_card(item, now, cx))
            .collect();
        Some(
            card.child(
                div()
                    .overflow_hidden()
                    .rounded_lg()
                    .bg(content(0.05))
                    .child(head)
                    .child(
                        div()
                            .id("review-list")
                            .flex()
                            .flex_col()
                            .gap_px()
                            .px_1()
                            .when(extra == 0, |d| d.pb_1())
                            .when(expanded, |d| d.max_h(px(360.)).overflow_y_scroll())
                            .children(cards),
                    )
                    .when(extra > 0, |d| {
                        d.child(
                            div()
                                .id("review-more")
                                .group("review-more")
                                .role(Role::Button)
                                .aria_expanded(expanded)
                                .cursor_pointer()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_1()
                                .px_2()
                                .py_1p5()
                                .text_size(px(11.))
                                .text_color(content(0.5))
                                .hover(|s| s.bg(content(0.08)).text_color(content(1.)))
                                .child(
                                    icon(
                                        if expanded {
                                            "chevron-up"
                                        } else {
                                            "chevron-down"
                                        },
                                        12.,
                                    )
                                    .text_color(content(0.5))
                                    .group_hover("review-more", |s| s.text_color(content(1.))),
                                )
                                .child(if expanded {
                                    "Show less".to_owned()
                                } else {
                                    format!("{extra} more")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.review_expanded = !this.review_expanded;
                                    this.notify_sidebar(cx);
                                })),
                        )
                    }),
            )
            .into_any(),
        )
    }

    fn review_card(&mut self, item: Waiting, now: u64, cx: &mut Context<Self>) -> AnyElement {
        let id = item.id;
        let project = self.project_label(&item.cwd);
        let selected = self.selected_sessions.contains(&id)
            || (self.workspace.active == Some(id) && !self.mono_active(cx));
        let (status, color, mark) = if item.reminded {
            (
                format!("Reminder · {}", local_reminder_label(item.since)),
                rgb(AMBER),
                "clock",
            )
        } else {
            ("Done".to_owned(), rgb(TEAL), "check")
        };
        let when = monocode_core::time::relative(item.since, now);
        let label = [item.title.as_str(), &project, &status, &when]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        div()
            .id(("review-session", id as usize))
            .debug_selector(move || format!("review-session-{id}"))
            .role(Role::Button)
            .aria_label(label)
            .cursor_pointer()
            .w_full()
            .flex()
            .flex_col()
            .rounded_md()
            .px_2()
            .py_1p5()
            .when(selected, |d| d.bg(content(0.1)))
            .when(!selected, |d| d.hover(|s| s.bg(content(0.08))))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.project_mark(&item.cwd, 8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(content(1.))
                            .child(item.title),
                    ),
            )
            .child(
                div()
                    .mt_1()
                    .pl_4()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(color)
                    .child(icon(mark, 12.).text_color(color))
                    .child(div().min_w_0().truncate().child(status)),
            )
            .child(
                div()
                    .mt_1()
                    .pl_4()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(content(0.45))
                    .child(provider_icon(&item.provider, 12.))
                    .child(div().flex_1().min_w_0().truncate().child(project))
                    .child(div().flex_shrink_0().child(when)),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_from_card(id, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    // The menu acts on this session alone, as a row's does.
                    this.context_selection = !this.selected_sessions.contains(&id);
                    if this.context_selection {
                        this.selected_sessions.clear();
                        this.selected_sessions.insert(id);
                    }
                    let anchor = Anchor::Point(event.position);
                    this.open_menu(MenuTarget::Session(id), anchor, window, cx);
                }),
            )
            .into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};

    /// Session `id` runs a turn that ends while another session is open.
    fn finish_in_background(window: WindowHandle<Shell>, id: i64, cx: &mut TestAppContext) {
        for busy in [true, false] {
            window
                .update(cx, |shell, _, cx| {
                    shell.sessions[&id].update(cx, |session, cx| {
                        session.busy = busy;
                        session.summary.has_messages = true;
                        cx.emit(SessionChanged);
                    });
                })
                .unwrap();
            cx.run_until_parked();
        }
    }

    /// A debug selector made at run time.
    fn selector(name: String) -> &'static str {
        Box::leak(name.into_boxed_str())
    }

    fn waits(window: WindowHandle<Shell>, id: i64, cx: &mut TestAppContext) -> bool {
        window
            .update(cx, |shell, _, _| shell.waits_for_review(id))
            .unwrap()
    }

    #[gpui::test]
    fn a_turn_that_ends_in_the_background_waits_in_review_above_working(cx: &mut TestAppContext) {
        let (window, a, b) = super::super::tests::window(cx);
        finish_in_background(window, a, cx);
        assert!(waits(window, a, cx), "a reply came while b was open");
        // Two other sessions work, so the Working card shows too.
        window
            .update(cx, |shell, _, cx| {
                let summary = locked(&shell.store)
                    .unwrap()
                    .create("claude", "/work/monocode")
                    .unwrap();
                let c = summary.id;
                shell.add_loaded(summary, cx);
                for id in [b, c] {
                    shell.sessions[&id].update(cx, |session, cx| {
                        session.busy = true;
                        cx.emit(SessionChanged);
                    });
                }
            })
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        let review = visual
            .debug_bounds("sidebar-review-card")
            .expect("the Review card shows one session");
        let working = visual
            .debug_bounds("sidebar-activity-card")
            .expect("the Working card shows the two working sessions");
        assert!(
            review.bottom() <= working.top(),
            "Review sits above Working"
        );
        assert!(
            visual
                .debug_bounds(selector(format!("review-session-{a}")))
                .is_some()
        );
        assert!(
            visual
                .debug_bounds(selector(format!("live-agent-{a}")))
                .is_none(),
            "a finished session is no longer in the Working card"
        );
        // A click opens it, and it leaves Review.
        let row = visual
            .debug_bounds(selector(format!("review-session-{a}")))
            .unwrap();
        visual.simulate_click(row.center(), Default::default());
        visual.run_until_parked();
        assert!(visual.debug_bounds("sidebar-review-card").is_none());
        assert!(!waits(window, a, visual));
    }

    #[gpui::test]
    fn mark_unread_keeps_the_open_session_in_review_until_the_user_comes_back(
        cx: &mut TestAppContext,
    ) {
        let (window, a, b) = super::super::tests::window(cx);
        window
            .update(cx, |shell, window, cx| {
                shell.open(a, window, cx);
                shell.run_menu(MenuTarget::Tab(a), "unread", None, window, cx);
                assert!(shell.waits_for_review(a), "marked unread");
                shell.persist(cx);
                assert!(shell.waits_for_review(a), "still open, still unread");
                shell.open(b, window, cx);
                assert!(shell.waits_for_review(a), "it waits while the user is away");
                shell.open(a, window, cx);
                assert!(!shell.waits_for_review(a), "coming back reads it");
            })
            .unwrap();
        // From the sidebar row: unread, then read again.
        window
            .update(cx, |shell, window, cx| {
                shell.open(b, window, cx);
                shell.run_menu(MenuTarget::Session(a), "unread", None, window, cx);
                assert!(shell.waits_for_review(a));
                shell.run_menu(MenuTarget::Session(a), "read", None, window, cx);
                assert!(!shell.waits_for_review(a));
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_working_or_empty_session_cannot_be_marked_unread(cx: &mut TestAppContext) {
        let (window, a, b) = super::super::tests::window(cx);
        window
            .update(cx, |shell, window, cx| {
                // b has no messages.
                shell.run_menu(MenuTarget::Tab(b), "unread", None, window, cx);
                assert!(!shell.waits_for_review(b));
                shell.sessions[&a].update(cx, |session, _| session.busy = true);
                shell.run_menu(MenuTarget::Tab(a), "unread", None, window, cx);
                assert!(
                    !shell.waits_for_review(a),
                    "a working session is in Working"
                );
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_reminder_takes_the_session_out_of_review_until_it_comes_due(cx: &mut TestAppContext) {
        let (window, a, _) = super::super::tests::window(cx);
        finish_in_background(window, a, cx);
        let now = monocode_core::time::now_ms();
        window
            .update(cx, |shell, window, cx| {
                shell.run_menu(MenuTarget::Tab(a), "reminder:15m", None, window, cx);
                assert!(!shell.waits_for_review(a), "it leaves Review until then");
                let reminder = shell.reminders.iter().find(|r| r.session_id == a).unwrap();
                let minutes = (reminder.due_at - now) as f64 / 60_000.;
                assert!((14.5..15.5).contains(&minutes), "due in {minutes} minutes");
                // The time comes, and the reminder fires.
                for reminder in &mut shell.reminders {
                    reminder.due_at = now - 1;
                    reminder.fired_at = Some(now);
                }
                assert!(shell.waits_for_review(a), "a due reminder brings it back");
            })
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        window
            .update(visual, |shell, _, cx| shell.invalidate_chrome(cx))
            .unwrap();
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds(selector(format!("review-session-{a}")))
                .is_some()
        );
        window
            .update(visual, |shell, window, cx| {
                shell.open(a, window, cx);
                assert!(!shell.waits_for_review(a), "opening it clears the reminder");
                assert!(!shell.reminders.iter().any(|r| r.session_id == a));
            })
            .unwrap();
    }

    #[gpui::test]
    fn the_tab_menu_marks_unread_and_reminds(cx: &mut TestAppContext) {
        let (window, a, _) = super::super::tests::window(cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        window
            .update(visual, |shell, window, cx| {
                shell.open_menu(
                    MenuTarget::Tab(a),
                    Anchor::Point(gpui::point(px(200.), px(20.))),
                    window,
                    cx,
                );
            })
            .unwrap();
        visual.run_until_parked();
        assert!(visual.debug_bounds("menu-action-unread").is_some());
        assert!(visual.debug_bounds("menu-action-reminder").is_some());
        assert!(
            visual.debug_bounds("menu-action-reminder:cancel").is_none(),
            "no reminder to cancel yet"
        );
    }

    #[gpui::test]
    fn review_waits_across_a_restart_with_no_session_loaded(cx: &mut TestAppContext) {
        let (window, a, b) = super::super::tests::window(cx);
        finish_in_background(window, a, cx);
        let saved = window
            .update(cx, |shell, _, _| shell.latest_state.lock().unwrap().clone())
            .unwrap();
        let sessions = [
            (a, "/work/another-project".to_owned()),
            (b, "/work/monocode".to_owned()),
        ];
        let restored = Workspace::restore(Some(&saved), &sessions, "/work/monocode");
        assert!(restored.unread.contains_key(&a), "saved with the workspace");
        let gone = Workspace::restore(Some(&saved), &[(b, "/work/monocode".to_owned())], "/");
        assert!(gone.unread.is_empty(), "a deleted session does not wait");
        // After a restart a background session has no view; the card reads
        // its summary.
        window
            .update(cx, |shell, _, cx| {
                shell.sessions.remove(&a);
                shell.invalidate_chrome(cx);
            })
            .unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds(selector(format!("review-session-{a}")))
                .is_some()
        );
    }

    #[gpui::test]
    fn a_folded_review_card_stays_folded_when_a_session_comes_back(cx: &mut TestAppContext) {
        let (window, a, b) = super::super::tests::window(cx);
        finish_in_background(window, a, cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        let head = visual.debug_bounds("review-head").unwrap();
        visual.simulate_click(head.center(), Default::default());
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds(selector(format!("review-session-{a}")))
                .is_none(),
            "a folded card shows no rows"
        );
        let chip = visual
            .debug_bounds("review-project:/work/another-project")
            .expect("a chip for another-project");
        // A click on the chip opens session a, and it leaves Review.
        visual.simulate_click(chip.center(), Default::default());
        visual.run_until_parked();
        assert!(visual.debug_bounds("sidebar-review-card").is_none());
        // Session a waits again: the card comes back folded.
        window
            .update(visual, |shell, window, cx| {
                shell.open(b, window, cx);
                shell.run_menu(MenuTarget::Session(a), "unread", None, window, cx);
                assert!(shell.workspace.review_collapsed);
            })
            .unwrap();
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds("review-project:/work/another-project")
                .is_some()
        );
    }
}
