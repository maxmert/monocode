//! A detail row of a session hover card (Branch, Pull request, Jira or
//! Linear, Worktree, Directory). A click copies the full value, as the pull request's URL.
//! The row shows a copy icon on hover; after a copy its label turns into a
//! green "Copied" with a check for a moment, so the card keeps its size and
//! the value stays readable.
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
    detail(field, label, value.into_any_element(), None, full, copy)
}

/// A session's attached pull request or issue, and its Jira or Linear
/// ticket: one row for each. A row shows the number, then the title on a
/// line of its own, so that the title has the full width of the card. For
/// example, "#42" with "Fix the sidebar" below it, then "ENG-7" with "Rotate
/// the keys" below it. A click copies the URL, as for the branch; the
/// sidebar row's badges open them. An item with no URL shows nothing.
pub(crate) fn work_item_rows(
    item: &monocode_core::session_groups::WorkItem,
    copy: &Copy,
) -> Vec<AnyElement> {
    let code = item.code().and_then(|code| {
        let label = if code.kind == "pr" {
            "Pull request"
        } else {
            "Issue"
        };
        linked_row("work-item", label, code, copy)
    });
    let ticket = item.ticket().and_then(|ticket| {
        let label = if ticket.kind == "jira" {
            "Jira"
        } else {
            "Linear"
        };
        linked_row("ticket", label, ticket, copy)
    });
    code.into_iter().chain(ticket).collect()
}

fn linked_row(
    field: &'static str,
    label: &'static str,
    item: &monocode_core::session_groups::WorkItem,
    copy: &Copy,
) -> Option<AnyElement> {
    if item.url.trim().is_empty() {
        return None;
    }
    let (number, name) = work_item_text(item, crate::github_items::title(item));
    let value = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_color(content(0.8))
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(number);
    let below = name.map(|name| {
        div()
            .debug_selector(move || format!("hover-detail-{field}-title"))
            .w_full()
            .min_w_0()
            .text_color(content(0.65))
            .line_clamp(3)
            .text_ellipsis()
            .child(name)
            .into_any_element()
    });
    Some(detail(
        field,
        label,
        value.into_any_element(),
        below,
        item.url.clone(),
        copy,
    ))
}

/// The number of a work item and the text after it: its title when the app
/// knows it, else its repository. For example, ("#42", "Fix the sidebar")
/// or ("#42", "acme/app") while `gh` has not given the title.
fn work_item_text(
    item: &monocode_core::session_groups::WorkItem,
    title: Option<String>,
) -> (String, Option<String>) {
    let repo = item.repo.trim();
    match item.kind.as_str() {
        "jira" | "linear" if !repo.is_empty() => (item.ticket_key(), title),
        _ => (
            format!("#{}", item.number),
            title.or_else(|| (!repo.is_empty()).then(|| repo.to_owned())),
        ),
    }
}

/// `below` is a line under the label and the value, at the full width of
/// the row, as a pull request's title.
fn detail(
    field: &'static str,
    label: &'static str,
    value: AnyElement,
    below: Option<AnyElement>,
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
        .flex_col()
        .hover(|s| s.bg(content(0.06)))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            cx.write_to_clipboard(ClipboardItem::new_string(full.clone()));
            notify(field, cx);
        })
        .child(
            div()
                .flex()
                .items_start()
                .gap_2()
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
                ),
        )
        .children(below)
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

#[cfg(test)]
mod tests {
    use super::work_item_text;
    use monocode_core::session_groups::WorkItem;

    fn item(kind: &str, repo: &str) -> WorkItem {
        WorkItem {
            kind: kind.into(),
            repo: repo.into(),
            number: 42,
            url: "https://example.com/42".into(),
            ticket: None,
        }
    }

    #[test]
    fn a_work_item_shows_its_number_then_its_title() {
        let title = Some("Fix the sidebar".to_owned());
        assert_eq!(
            work_item_text(&item("pr", "acme/app"), title.clone()),
            ("#42".into(), title.clone())
        );
        assert_eq!(
            work_item_text(&item("pr", "acme/app"), None),
            ("#42".into(), Some("acme/app".into())),
            "the repository, until gh gives the title"
        );
        assert_eq!(
            work_item_text(&item("issue", ""), None),
            ("#42".into(), None)
        );
        assert_eq!(
            work_item_text(&item("jira", "ENG"), title.clone()),
            ("ENG-42".into(), title)
        );
        assert_eq!(
            work_item_text(&item("linear", "ENG"), None),
            ("ENG-42".into(), None),
            "the key names the project already"
        );
    }
}
