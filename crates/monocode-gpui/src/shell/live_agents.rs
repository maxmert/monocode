//! LiveAgentsPreview.tsx: the sidebar's card of working sessions, across
//! every project. A finished session waits in the Review card above it (see
//! [`super::unread`]).
//!
//! A click on a card's head folds the card. A folded card shows one chip for
//! each project: the project's mark and its count. For example, "monocode 2"
//! tells that two sessions work in monocode.
use super::*;
use gpui::{ElementId, Hsla};

const LIVE_AGENT_CAP: usize = 4;
// Tailwind amber-400.
const AMBER: u32 = 0xfbbf24;

struct LiveAgent {
    id: i64,
    cwd: String,
    provider: String,
    title: String,
    activity: String,
    started_at: Option<u64>,
    needs_approval: bool,
}

/// A project in a folded activity card: how many of the card's sessions it
/// has, and the first of them, which a click on its chip opens.
pub(super) struct ProjectCount {
    cwd: String,
    count: usize,
    first: i64,
    /// One of its sessions needs approval.
    alert: bool,
}

/// liveAgents.ts's formatLiveElapsed.
fn live_elapsed(ms: u64) -> String {
    let seconds = ((ms + 500) / 1000).max(1);
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let (minutes, rest) = (seconds / 60, seconds % 60);
    if minutes < 60 {
        return if rest > 0 {
            format!("{minutes}m {rest}s")
        } else {
            format!("{minutes}m")
        };
    }
    let (hours, rest) = (minutes / 60, minutes % 60);
    if rest > 0 {
        format!("{hours}h {rest}m")
    } else {
        format!("{hours}h")
    }
}

/// Milliseconds until `live_elapsed` shows something else for a run this old:
/// labels count seconds for the first hour and minutes after that.
fn next_label_change(ms: u64) -> u64 {
    // live_elapsed rounds to the nearest second.
    let shown = ms + 500;
    let step = if shown >= 3_600_000 { 60_000 } else { 1_000 };
    step - shown % step
}

impl Shell {
    fn live_agents(&self, cx: &App) -> Vec<LiveAgent> {
        let mut agents: Vec<_> = self
            .order
            .iter()
            .filter_map(|id| {
                let view = self.sessions.get(id)?.read(cx);
                if view.summary.archived || !view.responding() {
                    return None;
                }
                let (tool, started_at, _) = view.transcript.read(cx).live_turn(&view.summary.cwd);
                let needs_approval = view.needs_approval();
                Some(LiveAgent {
                    id: *id,
                    cwd: view.summary.cwd.clone(),
                    provider: view.summary.provider.clone(),
                    title: view.display_title(),
                    activity: if needs_approval {
                        "Need approval".into()
                    } else {
                        tool.unwrap_or_else(|| "Working".into())
                    },
                    started_at,
                    needs_approval,
                })
            })
            .collect();
        // compareLiveAgents: approvals first, then oldest first.
        agents.sort_by_key(|a| (!a.needs_approval, a.started_at.unwrap_or(u64::MAX)));
        agents
    }

    pub(super) fn live_agents_preview(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let agents = if self.workspace.preferences.working_agents
            && self.workspace.sidebar_activity_visible
        {
            self.live_agents(cx)
        } else {
            Vec::new()
        };
        // One working session is enough: it can work in a project that is not open.
        let shown = !agents.is_empty();
        let collapsed = self.workspace.working_collapsed;
        // A folded card shows no rows, so it needs no spinners and no clock.
        let rows = shown && !collapsed;
        self.live_marks
            .retain(|id, _| rows && agents.iter().any(|a| a.id == *id));
        let ticking = rows && agents.iter().any(|a| a.started_at.is_some());
        let now = monocode_core::time::now_ms();
        self.live_next_change = agents
            .iter()
            .filter_map(|a| a.started_at)
            .map(|at| next_label_change(now.saturating_sub(at)))
            .min()
            .unwrap_or(1000);
        if !ticking {
            self.live_tick = None;
        } else if self.live_tick.is_none() {
            self.live_tick = Some(cx.spawn(async move |this, cx| {
                loop {
                    let Ok(wait) = this.update(cx, |this, _| this.live_next_change) else {
                        break;
                    };
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(wait.max(50)))
                        .await;
                    // The card only matters while someone is looking at the app.
                    let result = this.update(cx, |this, cx| {
                        if crate::pulse::app_active(cx) {
                            this.notify_sidebar(cx);
                        }
                    });
                    if result.is_err() {
                        break;
                    }
                }
            }));
        }
        if !shown {
            self.live_agents_expanded = false;
            return None;
        }
        let count = agents.len();
        let alert = agents.iter().any(|a| a.needs_approval);
        let head = self.activity_head(
            "live-agents",
            "Working",
            accent_color(),
            true,
            count,
            collapsed && alert,
            collapsed,
            |this| this.workspace.working_collapsed = !this.workspace.working_collapsed,
            cx,
        );
        let card = div()
            .id("live-agents")
            .debug_selector(|| "sidebar-activity-card".into())
            .role(Role::Group)
            .aria_label(format!("{count} working agents"))
            .flex_shrink_0()
            .px_2()
            .when(self.workspace.boxy_layout(), |d| d.pb_2());
        if collapsed {
            let counts = self.project_counts(
                agents
                    .iter()
                    .map(|a| (a.id, a.cwd.clone(), a.needs_approval)),
            );
            let chips = self.project_chips("live-agents", "working", counts, cx);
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
        let extra = count.saturating_sub(LIVE_AGENT_CAP);
        let expanded = self.live_agents_expanded;
        let cards: Vec<_> = agents
            .into_iter()
            .take(if expanded { count } else { LIVE_AGENT_CAP })
            .map(|agent| self.live_agent_card(agent, now, cx))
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
                            .id("live-agents-list")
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
                                .id("live-agents-more")
                                .group("live-agents-more")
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
                                    .group_hover("live-agents-more", |s| s.text_color(content(1.))),
                                )
                                .child(if expanded {
                                    "Show less".to_owned()
                                } else {
                                    format!("{extra} more")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.live_agents_expanded = !this.live_agents_expanded;
                                    this.notify_sidebar(cx);
                                })),
                        )
                    }),
            )
            .into_any(),
        )
    }

    /// The head of an activity card (Working, Review): a dot, the name and
    /// the count. A click on it folds the card or opens it again, and the
    /// workspace keeps the choice. `alert` shows that a session in a folded
    /// card needs approval.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn activity_head(
        &self,
        card: &'static str,
        name: &'static str,
        dot: Hsla,
        glow: bool,
        count: usize,
        alert: bool,
        collapsed: bool,
        toggle: fn(&mut Self),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let group = format!("{card}-head");
        div()
            .id(ElementId::Name(group.clone().into()))
            .debug_selector(move || format!("{card}-head"))
            .group(group.clone())
            .role(Role::Button)
            .aria_label(if collapsed {
                format!("Show the {} sessions", name.to_lowercase())
            } else {
                format!("Fold the {} card", name.to_lowercase())
            })
            .aria_expanded(!collapsed)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .px(px(14.))
            .py_1p5()
            .hover(|s| s.bg(content(0.04)))
            .child(
                div()
                    .size(px(6.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(dot)
                    .when(glow, |d| {
                        d.shadow(vec![
                            BoxShadow::new(px(0.), px(0.), dot).blur_radius(px(8.)),
                        ])
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(content(0.5))
                    .child(name),
            )
            .when(alert, |d| {
                d.child(icon("alert-circle", 12.).text_color(rgb(AMBER)))
            })
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(content(0.4))
                    .child(count.to_string()),
            )
            .child(
                icon(
                    if collapsed {
                        "chevron-right"
                    } else {
                        "chevron-down"
                    },
                    12.,
                )
                .text_color(content(0.4))
                // An open card shows its chevron on hover; a folded one always.
                .when(!collapsed, |d| {
                    d.opacity(0.).group_hover(group, |s| s.opacity(1.))
                }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                toggle(this);
                this.save_state(cx);
                this.notify_sidebar(cx);
            }))
            .into_any()
    }

    /// A folded card's sessions by project, in the order of the projects in
    /// the workspace, so that a chip does not move when a count changes.
    /// `sessions` are (id, project, needs approval), in the card's order.
    pub(super) fn project_counts(
        &self,
        sessions: impl IntoIterator<Item = (i64, String, bool)>,
    ) -> Vec<ProjectCount> {
        let mut counts: Vec<ProjectCount> = Vec::new();
        for (id, cwd, alert) in sessions {
            match counts.iter_mut().find(|p| p.cwd == cwd) {
                Some(project) => {
                    project.count += 1;
                    project.alert |= alert;
                }
                None => counts.push(ProjectCount {
                    cwd,
                    count: 1,
                    first: id,
                    alert,
                }),
            }
        }
        let projects = &self.workspace.projects;
        counts.sort_by_key(|p| {
            projects
                .iter()
                .position(|path| *path == p.cwd)
                .unwrap_or(usize::MAX)
        });
        counts
    }

    /// A folded card's body: one chip for each project, with the project's
    /// mark and its count. A click on a chip opens the project's first
    /// session in the card. `noun` names the count, as "2 working".
    pub(super) fn project_chips(
        &self,
        card: &'static str,
        noun: &'static str,
        counts: Vec<ProjectCount>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .px(px(10.))
            .pb_2()
            .children(counts.into_iter().map(|project| {
                let first = project.first;
                let label = self.project_label(&project.cwd);
                let tip = format!("{label}: {} {noun}", project.count);
                let selector = format!("{card}-project:{}", project.cwd);
                div()
                    .id(ElementId::Name(selector.clone().into()))
                    .debug_selector(move || selector.clone())
                    .role(Role::Button)
                    .aria_label(tip.clone())
                    .cursor_pointer()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_1p5()
                    .rounded_md()
                    .bg(content(0.05))
                    .hover(|s| s.bg(content(0.1)))
                    .child(self.project_mark(&project.cwd, 10.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(if project.alert {
                                rgb(AMBER).into()
                            } else {
                                content(0.6)
                            })
                            .child(project.count.to_string()),
                    )
                    .tooltip(move |_, cx| {
                        cx.new(|_| super::project_rail::ProjectTooltip(tip.clone()))
                            .into()
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_from_card(first, window, cx);
                    }))
            }))
            .into_any()
    }

    /// Opens a session from an activity card, as a click on its sidebar row.
    pub(super) fn open_from_card(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_sessions.clear();
        self.selection_anchor = Some(id);
        self.open(id, window, cx);
        self.invalidate_chrome(cx);
        cx.notify();
    }

    fn live_agent_card(
        &mut self,
        agent: LiveAgent,
        now: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = agent.id;
        let project = self.project_label(&agent.cwd);
        let elapsed = agent
            .started_at
            .map(|at| live_elapsed(now.saturating_sub(at)));
        let selected = self.selected_sessions.contains(&id)
            || (self.workspace.active == Some(id) && !self.mono_active(cx));
        let status: AnyElement = if agent.needs_approval {
            icon("alert-circle", 12.)
                .text_color(rgb(AMBER))
                .into_any_element()
        } else {
            let provider = agent.provider.clone();
            let mark = self
                .live_marks
                .entry(id)
                .or_insert_with(|| {
                    cx.new(|cx| {
                        let mut mark = SessionMark::tab(provider.clone());
                        mark.set(&provider, MarkState::Working, cx);
                        mark
                    })
                })
                .clone();
            div()
                .size(px(12.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(mark)
                .into_any_element()
        };
        let label = [
            Some(agent.title.clone()),
            Some(project.clone()),
            Some(agent.activity.clone()),
            elapsed.clone(),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
        div()
            .id(("live-agent", id as usize))
            .debug_selector(move || format!("live-agent-{id}"))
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
                    .child(self.project_mark(&agent.cwd, 8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(content(1.))
                            .child(agent.title),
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
                    .text_color(if agent.needs_approval {
                        rgb(AMBER).into()
                    } else {
                        content(0.5)
                    })
                    .child(status)
                    .child(div().min_w_0().truncate().child(agent.activity)),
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
                    .child(provider_icon(&agent.provider, 12.))
                    .child(div().flex_1().min_w_0().truncate().child(project))
                    .children(elapsed.map(|elapsed| div().flex_shrink_0().child(elapsed))),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_from_card(id, window, cx);
            }))
            .into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};

    /// A debug selector made at run time.
    fn selector(name: String) -> &'static str {
        Box::leak(name.into_boxed_str())
    }

    fn set_busy(window: WindowHandle<Shell>, ids: &[i64], cx: &mut TestAppContext) {
        window
            .update(cx, |shell, _, cx| {
                for id in ids {
                    shell.sessions[id].update(cx, |session, cx| {
                        session.busy = true;
                        cx.emit(SessionChanged);
                    });
                }
                shell.invalidate_chrome(cx);
            })
            .unwrap();
    }

    #[gpui::test]
    fn one_session_that_works_in_another_project_shows_the_working_card(cx: &mut TestAppContext) {
        let (window, a, _) = super::super::tests::window(cx);
        window
            .update(cx, |shell, _, _| {
                assert_eq!(shell.workspace.project, "/work/monocode");
            })
            .unwrap();
        // Session a works in another-project, and monocode is open.
        set_busy(window, &[a], cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        assert!(
            visual.debug_bounds("sidebar-activity-card").is_some(),
            "one working session shows the card"
        );
        assert!(
            visual
                .debug_bounds(selector(format!("live-agent-{a}")))
                .is_some()
        );
    }

    #[gpui::test]
    fn a_folded_working_card_counts_its_sessions_by_project(cx: &mut TestAppContext) {
        let (window, a, b) = super::super::tests::window(cx);
        let c = window
            .update(cx, |shell, window, cx| {
                let summary = locked(&shell.store)
                    .unwrap()
                    .create("claude", "/work/monocode")
                    .unwrap();
                let c = summary.id;
                shell.add_loaded(summary, cx);
                shell.open(b, window, cx);
                c
            })
            .unwrap();
        set_busy(window, &[a, b, c], cx);
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        let head = visual.debug_bounds("live-agents-head").unwrap();
        visual.simulate_click(head.center(), Default::default());
        visual.run_until_parked();

        for id in [a, b, c] {
            assert!(
                visual
                    .debug_bounds(selector(format!("live-agent-{id}")))
                    .is_none(),
                "a folded card shows no rows"
            );
        }
        let other = visual
            .debug_bounds("live-agents-project:/work/another-project")
            .expect("a chip for another-project, with 1");
        let monocode = visual
            .debug_bounds("live-agents-project:/work/monocode")
            .expect("a chip for monocode, with 2");
        assert!(
            other.right() <= monocode.left(),
            "the chips follow the order of the projects"
        );
        window
            .update(visual, |shell, _, _| {
                assert!(shell.workspace.working_collapsed);
                assert!(shell.live_tick.is_none(), "no elapsed time to repaint");
                assert!(shell.live_marks.is_empty(), "no spinners to draw");
                let counts = shell.project_counts([
                    (a, "/work/another-project".into(), false),
                    (b, "/work/monocode".into(), false),
                    (c, "/work/monocode".into(), true),
                ]);
                let counts: Vec<_> = counts
                    .iter()
                    .map(|p| (p.cwd.as_str(), p.count, p.first, p.alert))
                    .collect();
                assert_eq!(
                    counts,
                    [
                        ("/work/another-project", 1, a, false),
                        ("/work/monocode", 2, b, true)
                    ]
                );
                let saved = shell.latest_state.lock().unwrap().clone();
                let restored = Workspace::restore(Some(&saved), &[], "/work/monocode");
                assert!(restored.working_collapsed, "the fold survives a restart");
            })
            .unwrap();

        // A click on a chip opens the project's session.
        visual.simulate_click(other.center(), Default::default());
        visual.run_until_parked();
        window
            .update(visual, |shell, _, _| {
                let active = shell
                    .workspace
                    .active
                    .map(|pane| shell.workspace.session_for_pane(pane));
                assert_eq!(active, Some(a));
            })
            .unwrap();

        // A second click on the head opens the card again.
        let head = visual.debug_bounds("live-agents-head").unwrap();
        visual.simulate_click(head.center(), Default::default());
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds(selector(format!("live-agent-{a}")))
                .is_some()
        );
        assert!(
            visual
                .debug_bounds("live-agents-project:/work/monocode")
                .is_none()
        );
    }
}
