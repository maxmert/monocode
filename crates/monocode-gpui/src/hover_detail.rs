//! A detail row of a session hover card (Branch, Pull request, Worktree,
//! Directory). A click copies the full value. The row shows a copy icon on
//! hover; after a copy its label turns into a green "Copied" with a check
//! for a moment, so the card keeps its size and the value stays readable.
use crate::theme::*;
use gpui::{AnyElement, App, ClipboardItem, ElementId, Role, div, prelude::*, px, rgb};
use std::rc::Rc;

/// Emerald-400, as the card's "Done".
const COPIED: u32 = 0x34d399;

/// Called after a value is on the clipboard, with its field.
pub(crate) type Copied = Rc<dyn Fn(&'static str, &mut App)>;

/// How a hover card copies its details, and which one it copied last.
#[derive(Clone)]
pub(crate) struct Copy {
    /// The field that shows its confirmation now.
    pub copied: Option<&'static str>,
    pub copied_field: Copied,
}

/// `shown` is the value as the card prints it (`~/…` for a path); `full`
/// is what a click copies.
pub(crate) fn row(
    field: &'static str,
    label: &'static str,
    shown: String,
    full: String,
    copy: &Copy,
) -> AnyElement {
    let value = div()
        .flex_1()
        .min_w_0()
        .text_color(content(0.8))
        .child(shown);
    detail(field, label, value.into_any_element(), full, copy)
}

/// A detail whose value is a web link, as a session's pull request. A click
/// on the value opens `url`; a click on the rest of the row copies it.
pub(crate) fn link_row(
    field: &'static str,
    label: &'static str,
    shown: String,
    url: String,
    copy: &Copy,
) -> AnyElement {
    let open = url.clone();
    let value = div().flex_1().min_w_0().flex().child(
        div()
            .id(ElementId::Name(format!("hover-detail-{field}-link").into()))
            .debug_selector(move || format!("hover-detail-{field}-link"))
            .role(Role::Link)
            .aria_label(format!("Open {}: {url}", label.to_lowercase()))
            .min_w_0()
            .truncate()
            .text_color(accent_color())
            .cursor_pointer()
            .hover(|s| s.underline())
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                cx.open_url(&open);
            })
            .child(shown),
    );
    detail(field, label, value.into_any_element(), url, copy)
}

/// A session's attached pull request or issue: `acme/app#42` from GitHub,
/// GitLab or Azure DevOps, `ENG-42` from Jira or Linear. An item with no
/// URL shows nothing.
pub(crate) fn work_item_row(
    item: &monocode_core::session_groups::WorkItem,
    copy: &Copy,
) -> Option<AnyElement> {
    if item.url.trim().is_empty() {
        return None;
    }
    let shown = match (item.kind.as_str(), item.repo.as_str()) {
        (_, "") => format!("#{}", item.number),
        ("jira" | "linear", key) => format!("{key}-{}", item.number),
        (_, repo) => format!("{repo}#{}", item.number),
    };
    Some(link_row(
        "work-item",
        if item.kind == "pr" {
            "Pull request"
        } else {
            "Issue"
        },
        shown,
        item.url.clone(),
        copy,
    ))
}

fn detail(
    field: &'static str,
    label: &'static str,
    value: AnyElement,
    full: String,
    copy: &Copy,
) -> AnyElement {
    let copied = copy.copied == Some(field);
    let group = ElementId::Name(format!("hover-detail-{field}").into());
    let group_name = format!("hover-detail-{field}");
    let notify = copy.copied_field.clone();
    let aria = format!("Copy {}: {full}", label.to_lowercase());
    div()
        .id(group)
        .debug_selector(move || format!("hover-detail-{field}"))
        .group(group_name.clone())
        .role(Role::Button)
        .aria_label(aria)
        .mx(px(-6.))
        .px(px(6.))
        .py(px(2.))
        .rounded(px(5.))
        .cursor_pointer()
        .flex()
        .items_start()
        .gap_2()
        .hover(|s| s.bg(content(0.06)))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            cx.write_to_clipboard(ClipboardItem::new_string(full.clone()));
            notify(field, cx);
        })
        .child(
            div()
                .w(px(72.))
                .flex_shrink_0()
                .text_color(if copied {
                    rgb(COPIED).into()
                } else {
                    content(0.45)
                })
                .child(if copied { "Copied" } else { label }),
        )
        .child(value)
        .child(
            div()
                .flex_shrink_0()
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .child(if copied {
                    icon("check", 12.)
                        .text_color(rgb(COPIED))
                        .into_any_element()
                } else {
                    icon("response-copy", 12.)
                        .text_color(content(0.5))
                        .opacity(0.)
                        .group_hover(group_name, |s| s.opacity(1.))
                        .into_any_element()
                }),
        )
        .into_any_element()
}

/// A path as a hover card prints it: under the home folder as `~/…`.
pub(crate) fn short_path(path: &str) -> String {
    std::env::var_os("HOME")
        .and_then(|home| {
            std::path::Path::new(path)
                .strip_prefix(home)
                .ok()
                .map(|rest| {
                    if rest.as_os_str().is_empty() {
                        "~".to_owned()
                    } else {
                        format!("~/{}", rest.display())
                    }
                })
        })
        .unwrap_or_else(|| path.to_owned())
}
