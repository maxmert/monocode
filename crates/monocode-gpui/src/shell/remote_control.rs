//! Claude Remote Control notices reach the conversation that they concern.
use super::*;
use crate::conversation::RemoteMark;
use monocode_core::provider::remote_control::{self as rc, Notice};

/// The green of a connected mark: emerald-400, as the composer's Remote chip.
pub(super) fn connected_color() -> gpui::Hsla {
    gpui::Hsla::from(rgb(0x00d492))
}

/// The phone that marks a conversation with Remote Control in the sidebar
/// and the tabs: green while the Claude app is connected, grey while it waits.
pub(super) fn remote_control_badge(
    scope: &'static str,
    id: i64,
    mark: RemoteMark,
    side: f32,
) -> AnyElement {
    let (label, color) = match mark {
        RemoteMark::Connected => ("Remote Control, connected", connected_color()),
        RemoteMark::Waiting => ("Remote Control, waiting for the Claude app", content(0.45)),
    };
    div()
        .id((scope, id as usize))
        .debug_selector(move || format!("{scope}-{id}"))
        .role(Role::Image)
        .aria_label(label)
        .flex_shrink_0()
        .flex()
        .items_center()
        .child(icon("smart-phone", side).text_color(color))
        .into_any_element()
}

impl Shell {
    /// The watcher of held Remote Control processes runs on a worker thread.
    /// Its notices (a link change, a turn from the Claude app) are applied
    /// to the conversation views on the app thread.
    pub(super) fn observe_remote_control(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = async_channel::unbounded();
        rc::set_notifier(move |notice| {
            let _ = tx.try_send(notice);
        });
        cx.spawn(async move |this, cx| {
            while let Ok(notice) = rx.recv().await {
                let session = match &notice {
                    Notice::Link { session, .. } | Notice::TurnStarted { session } => *session,
                };
                let applied = this.update(cx, |shell, cx| {
                    if let Some(view) = shell.sessions.get(&session).cloned() {
                        view.update(cx, |view, cx| view.remote_control_notice(notice, cx));
                    }
                });
                if applied.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};
    use monocode_core::provider::remote_control::Link;

    fn selector(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    #[gpui::test]
    fn remote_control_shows_a_phone_in_the_sidebar_and_the_tab(cx: &mut TestAppContext) {
        let (window, _, id) = crate::shell::tests::window(cx);
        // The sidebar lists conversations with messages.
        window
            .update(cx, |shell, _, cx| {
                shell.sessions[&id].update(cx, |session, _| {
                    session.summary.cwd = shell.workspace.project.clone();
                    session.summary.has_messages = true;
                });
                shell.invalidate_chrome(cx);
            })
            .unwrap();
        cx.run_until_parked();
        cx.refresh().unwrap();
        let sidebar = selector(format!("session-remote-{id}"));
        let tab = selector(format!("title-tab-remote-{id}"));
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds(selector(format!("sidebar-session-{id}")))
                .is_some()
        );
        assert!(visual.debug_bounds(sidebar).is_none());
        assert!(visual.debug_bounds(tab).is_none());
        window
            .update(visual, |shell, _, cx| {
                shell.sessions[&id].update(cx, |view, cx| {
                    view.set_remote_control_link(
                        Some(Link {
                            session_url: "https://claude.ai/code/session_1".into(),
                            bridge_session_id: "cse_1".into(),
                            state: "connected".into(),
                        }),
                        cx,
                    )
                });
            })
            .unwrap();
        visual.run_until_parked();
        assert!(visual.debug_bounds(sidebar).is_some(), "sidebar row");
        assert!(visual.debug_bounds(tab).is_some(), "tab");
        window
            .update(visual, |shell, _, cx| {
                shell.sessions[&id].update(cx, |view, cx| view.set_remote_control_link(None, cx));
            })
            .unwrap();
        visual.run_until_parked();
        assert!(visual.debug_bounds(sidebar).is_none());
        assert!(visual.debug_bounds(tab).is_none());
    }
}
