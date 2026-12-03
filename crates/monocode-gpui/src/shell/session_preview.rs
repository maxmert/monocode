//! Hover cards for unopened sessions do not construct conversation entities.
use crate::{pickers::cached_model_name, theme::*};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};
use monocode_core::{
    provider::Kind,
    store::{Session, SessionPreviewData},
};

pub(super) fn render(
    summary: &Session,
    data: Option<&SessionPreviewData>,
    done: bool,
    branch: Option<String>,
    copy: &crate::hover_detail::Copy,
) -> AnyElement {
    let model = data
        .and_then(|data| data.model.as_deref())
        .and_then(|model| monocode_core::store::native_model(model, &summary.provider));
    let name = cached_model_name(Kind::from_id(&summary.provider), model.as_deref());
    let worktree = data.and_then(|data| data.worktree_cwd.as_deref());
    let cwd = worktree.unwrap_or(&summary.cwd);
    div()
        .px_3()
        .py_2p5()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_size(px(11.))
                        .text_color(content(0.55))
                        .child(provider_icon(&summary.provider, 14.))
                        .child(div().min_w_0().truncate().child(name)),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(if done {
                            gpui::rgb(0x34d399).into()
                        } else {
                            content(0.45)
                        })
                        .child(if done {
                            "Done".to_owned()
                        } else {
                            monocode_core::time::relative(
                                summary.updated_at,
                                monocode_core::time::now_ms(),
                            )
                        }),
                ),
        )
        .child(
            div()
                .mt_1p5()
                .text_size(px(13.))
                .line_height(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(content(1.))
                .child(
                    monocode_core::session_title::display_title(&summary.title, &summary.provider)
                        .replace('\n', " "),
                ),
        )
        .child(
            div()
                .mt_2()
                .pt_2()
                .border_t_1()
                .border_color(content(0.08))
                .text_size(px(11.))
                .line_height(px(16.))
                .flex()
                .flex_col()
                .gap_0p5()
                .when_some(branch, |d, branch| {
                    d.child(crate::hover_detail::row(
                        "branch",
                        "Branch",
                        branch.clone(),
                        branch,
                        copy,
                    ))
                })
                .children(
                    summary
                        .work_item
                        .as_ref()
                        .and_then(|item| crate::hover_detail::work_item_row(item, copy)),
                )
                .child(crate::hover_detail::row(
                    "path",
                    if worktree.is_some() {
                        "Worktree"
                    } else {
                        "Directory"
                    },
                    crate::hover_detail::short_path(cwd),
                    cwd.to_owned(),
                    copy,
                )),
        )
        .into_any_element()
}

/// How long a hover card shows "Copied" after a click.
const COPIED_FOR: std::time::Duration = std::time::Duration::from_millis(1_600);

impl super::Shell {
    /// The branch saved for a conversation whose view is not open.
    pub(super) fn saved_branch(&self, id: i64) -> Option<String> {
        self.session_details
            .get(&id)
            .and_then(|details| details.branch.clone())
            .filter(|branch| !branch.trim().is_empty())
    }

    /// A hover card's copy action: the confirmation belongs to the card's
    /// session and fades after a moment.
    pub(super) fn preview_copy(
        &self,
        id: i64,
        cx: &gpui::Context<Self>,
    ) -> crate::hover_detail::Copy {
        let shell = cx.weak_entity();
        crate::hover_detail::Copy {
            copied: self
                .preview_copied
                .filter(|(session, _)| *session == id)
                .map(|(_, field)| field),
            copied_field: std::rc::Rc::new(move |field, cx| {
                let _ = shell.update(cx, |shell, cx| shell.preview_copied(id, field, cx));
            }),
        }
    }

    /// Asks `gh` for the title of the session's attached pull request or
    /// issue, for its hover card. The app asks one time for each item.
    pub(super) fn load_work_item_title(&mut self, id: i64, cx: &mut gpui::Context<Self>) {
        let summary = self.session_metadata(id, cx).summary;
        let Some(key) = summary
            .work_item
            .as_ref()
            .and_then(crate::github_items::key_of)
        else {
            return;
        };
        let cwd = summary.cwd.clone();
        if crate::github_items::peek(&key).is_some() || !self.work_item_loads.insert(key.clone()) {
            return;
        }
        let (repo, kind, number) = (key.0.clone(), key.1, key.2 as i64);
        let fetch = cx.background_executor().spawn(async move {
            monocode_core::inbox::github_work_item(std::path::Path::new(&cwd), &repo, kind, number)
        });
        cx.spawn(async move |this, cx| {
            let Ok(item) = fetch.await else {
                return;
            };
            crate::github_items::insert(key, item);
            let _ = this.update(cx, |this, cx| {
                if this
                    .session_preview
                    .as_ref()
                    .is_some_and(|preview| preview.id == id)
                {
                    this.sidebar_frame.update(cx, |_, cx| cx.notify());
                }
            });
        })
        .detach();
    }

    fn preview_copied(&mut self, id: i64, field: &'static str, cx: &mut gpui::Context<Self>) {
        self.preview_copied = Some((id, field));
        self.preview_copied_reset = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _ = this.update(cx, |this, cx| {
                if this.preview_copied == Some((id, field)) {
                    this.preview_copied = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext, px};

    #[gpui::test]
    fn a_click_on_a_hover_card_detail_copies_the_full_value(cx: &mut TestAppContext) {
        let (window, _, id) = crate::shell::tests::window(cx);
        window
            .update(cx, |shell, _, cx| {
                shell.sessions[&id].update(cx, |session, _| {
                    session.summary.cwd = shell.workspace.project.clone();
                    session.summary.has_messages = true;
                });
                shell.invalidate_chrome(cx);
            })
            .unwrap();
        cx.refresh().unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        let row = visual
            .debug_bounds(Box::leak(format!("sidebar-session-{id}").into_boxed_str()))
            .unwrap();
        visual.simulate_mouse_move(
            row.origin + gpui::point(px(20.), px(16.)),
            None,
            Modifiers::default(),
        );
        visual
            .executor()
            .advance_clock(std::time::Duration::from_millis(130));
        visual.run_until_parked();
        let detail = visual
            .debug_bounds("hover-detail-path")
            .expect("the card shows its folder");
        visual.simulate_mouse_move(detail.center(), None, Modifiers::default());
        visual.simulate_click(detail.center(), Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            visual
                .read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("/work/monocode"),
            "the full path, not ~/…"
        );
        window
            .update(visual, |shell, _, _| {
                assert!(shell.session_preview.is_some(), "the card stays open");
                assert_eq!(shell.preview_copied, Some((id, "path")));
            })
            .unwrap();
        visual
            .executor()
            .advance_clock(std::time::Duration::from_millis(1_700));
        visual.run_until_parked();
        window
            .update(visual, |shell, _, _| {
                assert!(shell.preview_copied.is_none())
            })
            .unwrap();
    }

    #[gpui::test]
    fn an_open_sessions_card_copies_its_pull_request(cx: &mut TestAppContext) {
        pull_request_card(cx, true);
    }

    #[gpui::test]
    fn a_saved_sessions_card_copies_its_pull_request(cx: &mut TestAppContext) {
        pull_request_card(cx, false);
    }

    const TITLE: &str = "Native: a Review card for sessions that wait for you, \
        Mark as unread, and shorter reminders";

    /// The card of a session with an attached pull request. `open` false
    /// drops the session's view, so the card comes from its saved summary.
    fn pull_request_card(cx: &mut TestAppContext, open: bool) {
        let (window, _, id) = crate::shell::tests::window(cx);
        let url = "https://github.com/acme/app/pull/42";
        // Seed the app cache so the card never runs `gh`.
        crate::github_items::insert(
            ("acme/app".into(), "pr", 42),
            monocode_core::inbox::Item {
                title: TITLE.into(),
                ..Default::default()
            },
        );
        window
            .update(cx, |shell, _, cx| {
                shell.sessions[&id].update(cx, |session, _| {
                    session.summary.has_messages = true;
                    session.summary.work_item =
                        monocode_core::session_groups::parse_github_work_item(url);
                });
                if !open {
                    let view = shell.sessions.remove(&id).unwrap();
                    shell
                        .session_summaries
                        .insert(id, view.read(cx).summary.clone());
                }
                shell.invalidate_chrome(cx);
            })
            .unwrap();
        cx.refresh().unwrap();
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        let row = visual
            .debug_bounds(Box::leak(format!("sidebar-session-{id}").into_boxed_str()))
            .unwrap();
        visual.simulate_mouse_move(
            row.origin + gpui::point(px(20.), px(16.)),
            None,
            Modifiers::default(),
        );
        visual
            .executor()
            .advance_clock(std::time::Duration::from_millis(130));
        visual.run_until_parked();

        let detail = visual
            .debug_bounds("hover-detail-work-item")
            .expect("the card shows the attached pull request");
        assert!(
            visual.debug_bounds("hover-detail-work-item-link").is_none(),
            "the card shows the number and the title, not the link"
        );
        let title = visual
            .debug_bounds("hover-detail-work-item-title")
            .expect("the title, below the number");
        assert!(
            title.top() >= detail.top() + px(14.),
            "the title is on a line of its own"
        );
        assert!(
            title.size.width >= detail.size.width - px(14.),
            "the title has the full width of the row, not the value column"
        );
        assert!(
            title.size.height >= px(30.),
            "a long title wraps to more lines"
        );
        // A click on the number or the title copies the link.
        visual.simulate_mouse_move(detail.center(), None, Modifiers::default());
        visual.simulate_click(detail.center(), Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            visual
                .read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(url)
        );
        assert!(visual.opened_url().is_none(), "a click opens nothing");
        window
            .update(visual, |shell, _, _| {
                assert!(shell.session_preview.is_some(), "the card stays open");
                assert_eq!(shell.preview_copied, Some((id, "work-item")));
                assert!(
                    shell.work_item_loads.is_empty(),
                    "the cache has the title, so the card does not ask gh"
                );
            })
            .unwrap();
    }
}
