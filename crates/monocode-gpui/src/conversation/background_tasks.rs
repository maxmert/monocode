//! LiveFoldTitle's "running in background": the commands and subagents that
//! run in the background sit on the composer's ledge, above the message
//! queue, until they finish. They stay there while the agent works on a new
//! message.
//!
//! A click on a task opens a live look inside it: the last lines of a
//! command's output, or a subagent's latest steps. A link under the look
//! opens the full step in the transcript.
use super::*;
use monocode_core::provider::BackgroundTask;
use monocode_core::tool::{
    ToolCall, ToolState,
    tasks::{AgentStep, Panel},
};
use std::path::PathBuf;

const ROW_HEIGHT: f32 = 38.;
/// More rows than this scroll inside the card.
const VISIBLE_ROWS: f32 = 4.;
/// The most room an open look takes.
const PEEK_HEIGHT: f32 = 190.;
const LIVE: u32 = 0x4ade80;
/// Tailwind red-400: a step that failed.
const FAILED: u32 = 0xf87171;
/// The lines of a command's output that an open look shows.
const PEEK_LINES: usize = 8;
/// The steps of a subagent that an open look shows.
const PEEK_STEPS: usize = 5;
/// How often an open look reads its task again.
const PEEK_EVERY: std::time::Duration = std::time::Duration::from_secs(1);
/// How much of the end of an output file an open look reads.
const TAIL_BYTES: u64 = 16 * 1024;

#[derive(Default)]
pub(super) struct BackgroundTasks {
    pub tasks: Vec<BackgroundTask>,
    pub collapsed: bool,
    pub motion: composer_shelf::Motion,
    /// The task whose look is open.
    pub open: Option<String>,
    /// The last lines of the open command's output.
    pub tail: Vec<String>,
    /// Reads the open task again every second, while its look is open.
    refresh: Option<gpui::Task<()>>,
}

impl Conversation {
    pub(super) fn set_background(&mut self, tasks: Vec<BackgroundTask>, cx: &mut Context<Self>) {
        let animate = !cx.reduce_motion();
        for task in &tasks {
            if !self.background.tasks.iter().any(|old| old.id == task.id) {
                self.background
                    .motion
                    .insert(&task.id, self.background.tasks.is_empty(), animate);
            }
        }
        self.background.tasks = tasks;
        // A task that ends closes its look.
        if let Some(open) = &self.background.open
            && !self.background.tasks.iter().any(|task| &task.id == open)
        {
            self.close_peek();
        }
        cx.notify();
    }

    pub(super) fn clear_background(&mut self) {
        self.background.tasks.clear();
        self.close_peek();
    }

    fn close_peek(&mut self) {
        self.background.open = None;
        self.background.tail.clear();
        self.background.refresh = None;
    }

    /// Opens the look inside task `id`, or closes it when it is open.
    fn toggle_peek(&mut self, id: &str, cx: &mut Context<Self>) {
        let open = self.background.open.as_deref() == Some(id);
        self.close_peek();
        if !open {
            self.background.open = Some(id.to_owned());
            // A subagent's steps come into the transcript as they happen; a
            // command's output is read from its file, off the main thread.
            self.background.refresh = Some(cx.spawn(async move |this, cx| {
                loop {
                    let Ok(file) = this.update(cx, |this, cx| this.open_output_file(cx)) else {
                        break;
                    };
                    let lines = match file {
                        Some(file) => {
                            cx.background_executor()
                                .spawn(async move { tail(&file, PEEK_LINES) })
                                .await
                        }
                        None => Vec::new(),
                    };
                    let shown = this.update(cx, |this, cx| {
                        this.background.tail = lines;
                        cx.notify();
                    });
                    if shown.is_err() {
                        break;
                    }
                    cx.background_executor().timer(PEEK_EVERY).await;
                }
            }));
        }
        cx.notify();
    }

    /// The tool call that started `task`, as the transcript has it now.
    fn task_call(&self, task: &BackgroundTask, cx: &gpui::App) -> Option<ToolCall> {
        let id = task.tool_use_id.as_deref()?;
        self.transcript.read(cx).tool_call(id)
    }

    /// The file that the open command writes its output to.
    fn open_output_file(&self, cx: &gpui::App) -> Option<PathBuf> {
        let open = self.background.open.as_deref()?;
        let task = self.background.tasks.iter().find(|task| task.id == open)?;
        if task.agent {
            return None;
        }
        output_file(&self.task_call(task, cx)?.output)
    }

    pub(super) fn background_shelf(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let width = self.composer_anchor.get().map(|bounds| bounds.size.width);
        let tasks = &self.background.tasks;
        self.background.motion.retain(
            tasks.iter().map(|task| task.id.as_str()),
            !cx.reduce_motion() && width.is_some(),
        );
        if tasks.is_empty() {
            return div().into_any_element();
        }
        // Over a queued message the card tucks in behind it, a deck of two.
        let inset = if self.follow_ups.state.messages.is_empty() {
            px(8.)
        } else {
            px(20.)
        };
        let card_width = (width.unwrap_or_default() - inset * 2.).max(px(0.));
        let row_width = (card_width - px(22.)).max(px(0.));
        let count = tasks.len();
        let open = self.background.open.as_deref();
        // A lone task folds into the header: its title takes the subtitle's
        // place and its clock sits at the end, so the card stays one row. A
        // click on the header then opens the look inside it.
        let single = (count == 1).then(|| &tasks[0]);
        let single_open = single.is_some_and(|task| open == Some(task.id.as_str()));
        let collapsible = count > 1;
        let collapsed = collapsible && self.background.collapsed;
        let title = if count == 1 {
            "Running in background".to_owned()
        } else {
            format!("{count} tasks running in background")
        };
        let agent = Kind::from_id(&self.summary.provider).label();
        let header = div()
            .id("background-tasks-header")
            .debug_selector(|| "background-tasks-header".into())
            .role(Role::Button)
            .aria_label(title.clone())
            .when(collapsible, |d| d.aria_expanded(!collapsed))
            .when(single.is_some(), |d| d.aria_expanded(single_open))
            .h(px(30.))
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .when(collapsible, |d| {
                d.on_click(cx.listener(|this, _, _, cx| {
                    this.background.collapsed = !this.background.collapsed;
                    cx.notify();
                }))
            })
            .when_some(single, |d, task| {
                let id = task.id.clone();
                d.on_click(cx.listener(move |this, _, _, cx| this.toggle_peek(&id, cx)))
            })
            .child(
                div()
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::session_mark::spinner(
                        "background-tasks-spinner",
                        crate::pulse::Rate::Half,
                    )),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(content(0.8))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(title),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(content(0.35))
                    .child(if let Some(task) = single {
                        task.description.clone()
                    } else if collapsed {
                        tasks
                            .iter()
                            .map(|task| task.description.as_str())
                            .collect::<Vec<_>>()
                            .join(" · ")
                    } else {
                        format!("{agent} gets their results when they finish")
                    }),
            )
            .when_some(single, |d, task| {
                d.child(live_clock(task)).child(chevron(single_open))
            })
            .when(collapsible, |d| {
                d.child(
                    div()
                        .size(px(20.))
                        .flex_shrink_0()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(content(0.45))
                        .hover(|s| s.bg(content(0.08)).text_color(content(0.9)))
                        .child(icon(
                            if collapsed {
                                "chevron-up"
                            } else {
                                "chevron-down-2"
                            },
                            12.,
                        )),
                )
            });
        let rows = div()
            .id("background-tasks-rows")
            .max_h(px(
                ROW_HEIGHT * VISIBLE_ROWS + if open.is_some() { PEEK_HEIGHT } else { 0. }
            ))
            .overflow_y_scroll()
            .children(tasks.iter().map(|task| {
                let row = self.background_row(task, cx);
                self.background.motion.row(&task.id, row, row_width, window)
            }));
        let card = composer_shelf::card("background-tasks-card", self.classic_layout)
            .role(Role::Group)
            .aria_label("Background tasks")
            .child(header)
            .when(!collapsed && single.is_none(), |d| d.child(rows))
            .when_some(single.filter(|_| single_open), |d, task| {
                d.child(self.peek(task, 24., cx))
            });
        composer_shelf::shelf("background-tasks")
            .px(inset)
            .child(self.background.motion.card(card, card_width, window))
            .into_any_element()
    }

    fn background_row(
        &self,
        task: &BackgroundTask,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let open = self.background.open.as_deref() == Some(task.id.as_str());
        let id = task.id.clone();
        div()
            .id(SharedString::from(format!("background-{}", task.id)))
            .debug_selector({
                let id = task.id.clone();
                move || format!("background-task-{id}")
            })
            .role(Role::Group)
            .aria_label(format!("Background task: {}", task.description))
            .border_t_1()
            .border_color(content(0.05))
            .flex()
            .flex_col()
            .child(
                div()
                    .id(SharedString::from(format!("background-toggle-{}", task.id)))
                    .debug_selector({
                        let id = task.id.clone();
                        move || format!("background-toggle-{id}")
                    })
                    .role(Role::Button)
                    .aria_label(format!("Look inside: {}", task.description))
                    .aria_expanded(open)
                    .min_h(px(ROW_HEIGHT))
                    .mx(px(-4.))
                    .px(px(4.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .hover(|s| s.bg(content(0.03)))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_peek(&id, cx)))
                    .child(
                        div()
                            .size(px(24.))
                            .flex_shrink_0()
                            .rounded(px(7.))
                            .bg(content(0.07))
                            .text_color(content(0.6))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(if task.agent { "bot" } else { "terminal" }, 13.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_color(content(0.8))
                                    .child(task.description.clone()),
                            )
                            .when_some(task.command.clone(), |d, command| {
                                d.child(
                                    div()
                                        .truncate()
                                        .font_family(crate::fonts::mono())
                                        .text_size(px(11.))
                                        .text_color(content(0.4))
                                        .child(format!("$ {}", first_line(&command))),
                                )
                            }),
                    )
                    .child(live_clock(task))
                    .child(chevron(open)),
            )
            .when(open, |d| d.child(self.peek(task, 34., cx)))
    }

    /// A live look inside `task`, `indent` pixels in: a subagent's latest
    /// steps or a command's last lines of output, and a link to its step in
    /// the transcript.
    fn peek(&self, task: &BackgroundTask, indent: f32, cx: &mut Context<Self>) -> AnyElement {
        let call = self.task_call(task, cx);
        let lines = if task.agent {
            agent_steps(call.as_ref())
        } else if call
            .as_ref()
            .and_then(|call| output_file(&call.output))
            .is_none()
        {
            // Older versions of Claude Code do not name the output file.
            vec![quiet("The output is not available here.")]
        } else {
            output_lines(&self.background.tail)
        };
        let reveal = call.map(|call| call.id);
        div()
            .debug_selector({
                let id = task.id.clone();
                move || format!("background-peek-{id}")
            })
            .ml(px(indent))
            .mb(px(8.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(content(0.04))
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(lines)
            .when_some(reveal, |d, id| {
                d.child(
                    div()
                        .id("background-reveal")
                        .debug_selector(|| "background-reveal".into())
                        .role(Role::Button)
                        .aria_label("Show in transcript")
                        .mt(px(4.))
                        .text_size(px(11.))
                        .text_color(content(0.45))
                        .cursor_pointer()
                        .hover(|s| s.text_color(content(0.85)))
                        .child("Show in transcript")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.transcript
                                .update(cx, |transcript, cx| transcript.reveal_tool(&id, cx));
                        })),
                )
            })
            .into_any_element()
    }
}

/// The last steps of the subagent that `call` runs.
fn agent_steps(call: Option<&ToolCall>) -> Vec<AnyElement> {
    let run = call.and_then(|call| match call.panel() {
        Some(Panel::Agent(run)) => Some(run),
        _ => None,
    });
    let Some(run) = run.filter(|run| !run.steps.is_empty()) else {
        return vec![quiet("No steps yet.")];
    };
    let start = run.steps.len().saturating_sub(PEEK_STEPS);
    run.steps[start..]
        .iter()
        .enumerate()
        .map(|(index, step)| step_line(index, step))
        .collect()
}

/// One step of a subagent: its state, then what it does.
fn step_line(index: usize, step: &AgentStep) -> AnyElement {
    let live: gpui::Hsla = gpui::rgb(LIVE).into();
    let (mark, text, ink) = match step.kind.as_str() {
        "reasoning" => (dot(content(0.3)), "Thinking".to_owned(), content(0.45)),
        "message" => (
            dot(content(0.3)),
            first_line(&step.text).to_owned(),
            content(0.6),
        ),
        _ => (
            match step.state {
                Some(ToolState::Completed) => icon("check", 11.)
                    .text_color(content(0.45))
                    .into_any_element(),
                Some(ToolState::Failed | ToolState::Cancelled) => icon("x", 11.)
                    .text_color(gpui::rgb(FAILED))
                    .into_any_element(),
                _ => dot(live),
            },
            step.text.clone(),
            content(0.75),
        ),
    };
    div()
        .debug_selector(move || format!("background-step-{index}"))
        .min_h(px(18.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .size(px(12.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(mark),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(ink)
                .child(text),
        )
        .into_any_element()
}

/// The last lines of a command's output, as a terminal shows them.
fn output_lines(tail: &[String]) -> Vec<AnyElement> {
    if tail.is_empty() {
        return vec![quiet("No output yet.")];
    }
    tail.iter()
        .map(|line| {
            div()
                .min_h(px(16.))
                .truncate()
                .font_family(crate::fonts::mono())
                .text_size(px(11.))
                .line_height(px(16.))
                .text_color(content(0.65))
                .child(line.clone())
                .into_any_element()
        })
        .collect()
}

fn quiet(text: &'static str) -> AnyElement {
    div()
        .text_size(px(11.))
        .text_color(content(0.4))
        .child(text)
        .into_any_element()
}

fn dot(color: gpui::Hsla) -> AnyElement {
    div()
        .size(px(5.))
        .rounded_full()
        .bg(color)
        .into_any_element()
}

/// The row's open or closed mark.
fn chevron(open: bool) -> impl IntoElement {
    div()
        .size(px(20.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .text_color(content(0.45))
        .child(icon(
            if open {
                "chevron-down-2"
            } else {
                "chevron-right"
            },
            12.,
        ))
}

/// The file that a backgrounded command writes its output to, as Claude
/// Code's tool result names it: "… Output is being written to: /tmp/…".
fn output_file(output: &str) -> Option<PathBuf> {
    const MARK: &str = "being written to:";
    let at = output.find(MARK)? + MARK.len();
    let path = output[at..].split_whitespace().next()?;
    let path = PathBuf::from(path.trim_end_matches([',', ';']));
    path.is_absolute().then_some(path)
}

/// The last `count` lines of the file at `path`, as a terminal shows them:
/// a carriage return redraws its line, and escape codes are gone.
fn tail(path: &std::path::Path, count: usize) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let length = file.metadata().map_or(0, |meta| meta.len());
    let from = length.saturating_sub(TAIL_BYTES);
    let mut bytes = Vec::new();
    if file.seek(SeekFrom::Start(from)).is_err()
        || file.take(TAIL_BYTES).read_to_end(&mut bytes).is_err()
    {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            plain(
                line.rsplit('\r')
                    .find(|part| !part.is_empty())
                    .unwrap_or(""),
            )
        })
        .collect();
    // A read from inside the file starts inside a line.
    if from > 0 && !lines.is_empty() {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let start = lines.len().saturating_sub(count);
    lines.split_off(start)
}

/// `line` without terminal escape codes (colours, cursor moves, titles).
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                // A control sequence ends with one byte from @ to ~.
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                // An operating system command ends with BEL or ESC \.
                Some(']') => {
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\t' => out.push_str("    "),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim_end().to_owned()
}

/// Elapsed time beside a breathing green dot.
fn live_clock(task: &BackgroundTask) -> impl IntoElement {
    let started_at = task.started_at;
    crate::pulse::looping(
        SharedString::from(format!("background-clock-{}", task.id)),
        std::time::Duration::from_millis(2_000),
        crate::pulse::Rate::Low,
        move |phase| {
            let ms = monocode_core::time::now_ms().saturating_sub(started_at);
            // A slow breath: the dot swells and its halo fades out.
            let breath = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
            let live: gpui::Hsla = gpui::rgb(LIVE).into();
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(content(0.45))
                        .child(elapsed(ms)),
                )
                .child(
                    div()
                        .size(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(live.opacity(0.25 * (1. - breath)))
                        .child(
                            div()
                                .size(px(6.))
                                .rounded_full()
                                .bg(live.opacity(0.65 + 0.35 * breath)),
                        ),
                )
        },
    )
}

fn first_line(command: &str) -> &str {
    command
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(command)
        .trim()
}

/// A ticking clock, so seconds stay padded once minutes appear.
fn elapsed(ms: u64) -> String {
    let seconds = ms / 1000;
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let (minutes, rest) = (seconds / 60, seconds % 60);
    if minutes < 60 {
        return format!("{minutes}m {rest:02}s");
    }
    format!("{}h {:02}m", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext};
    use monocode_core::store::Store;
    use std::sync::Mutex;

    fn task(id: &str, agent: bool) -> BackgroundTask {
        BackgroundTask {
            id: id.into(),
            description: format!("Task {id}"),
            agent,
            command: (!agent).then(|| "npm run dev".into()),
            tool_use_id: Some(format!("{id}-call")),
            started_at: monocode_core::time::now_ms(),
        }
    }

    fn row(role: &str, text: &str) -> monocode_core::transcript::Row {
        monocode_core::transcript::Row {
            role: role.into(),
            text: text.into(),
            first: true,
            sent_at: None,
        }
    }

    #[gpui::test]
    fn a_click_opens_a_live_look_inside_a_task(cx: &mut TestAppContext) {
        // The dev server's output, as Claude Code writes it to its file.
        let dir = std::env::temp_dir().join(format!("monocode-peek-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("dev.output");
        std::fs::write(
            &file,
            "\u{1b}[32mVITE\u{1b}[0m ready\nbuilding 10%\rbuilding 100%\nLocal: http://localhost:5173/\n",
        )
        .unwrap();
        let mut dev = ToolCall::new("dev-call", "Bash");
        dev.input = r#"{"command":"npm run dev","run_in_background":true}"#.into();
        dev.output = format!(
            "Command running in background with ID: dev. Output is being written to: {}",
            file.display()
        );
        let step = |id: &str, text: &str, state| AgentStep {
            id: id.into(),
            kind: "tool".into(),
            text: text.into(),
            state: Some(state),
            ..AgentStep::default()
        };
        let mut review = ToolCall::new("review-call", "Agent");
        review.panel = Some(Panel::Agent(monocode_core::tool::tasks::AgentRun {
            steps: vec![
                step("1", "Read src/login.ts", ToolState::Completed),
                step("2", "Search TODO", ToolState::Running),
            ],
            ..Default::default()
        }));

        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("claude", "/tmp").unwrap();
        let window = cx.update(|cx| {
            cx.set_reduce_motion(true);
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                    view.loaded = true;
                    view.summary.has_messages = true;
                    view.busy = true;
                    view.transcript.update(cx, |transcript, cx| {
                        transcript.patch(
                            0,
                            vec![
                                row("user", "Start the server and review the login"),
                                row("tool", &serde_json::to_string(&dev).unwrap()),
                                row("tool", &serde_json::to_string(&review).unwrap()),
                            ],
                            cx,
                        )
                    });
                    view.set_background(vec![task("dev", false), task("review", true)], cx);
                    view
                })
            })
            .unwrap()
        });
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("background-peek-dev").is_none());

        // The dev server opens to its last lines of output.
        let toggle = visual.debug_bounds("background-toggle-dev").unwrap();
        visual.simulate_click(toggle.center(), Default::default());
        visual.run_until_parked();
        window
            .update(visual, |view, _, _| {
                assert_eq!(view.background.open.as_deref(), Some("dev"));
                assert_eq!(
                    view.background.tail,
                    [
                        "VITE ready",
                        "building 100%",
                        "Local: http://localhost:5173/"
                    ]
                );
            })
            .unwrap();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("background-peek-dev").is_some());
        assert!(visual.debug_bounds("background-reveal").is_some());

        // The review opens to its subagent's steps; the server's look closes.
        let toggle = visual.debug_bounds("background-toggle-review").unwrap();
        visual.simulate_click(toggle.center(), Default::default());
        visual.run_until_parked();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("background-peek-dev").is_none());
        assert!(visual.debug_bounds("background-peek-review").is_some());
        assert!(visual.debug_bounds("background-step-1").is_some());

        // A second click closes it, and a task that ends closes its look.
        let toggle = visual.debug_bounds("background-toggle-review").unwrap();
        visual.simulate_click(toggle.center(), Default::default());
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("background-peek-review").is_none());
        let toggle = visual.debug_bounds("background-toggle-dev").unwrap();
        visual.simulate_click(toggle.center(), Default::default());
        window
            .update(visual, |view, _, cx| {
                view.set_background(vec![task("review", true)], cx);
                assert_eq!(view.background.open, None);
            })
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_look_reads_the_output_file_that_the_tool_result_names() {
        assert_eq!(
            output_file(
                "Command running in background with ID: b1. Output is being written to: /tmp/x/b1.output"
            ),
            Some(PathBuf::from("/tmp/x/b1.output"))
        );
        assert_eq!(
            output_file("Command running in background with ID: b1."),
            None
        );
        assert_eq!(
            output_file("Output is being written to: relative.out"),
            None
        );
        assert_eq!(
            plain("\u{1b}[1;32mok\u{1b}[0m\t\u{1b}]0;title\u{7}done"),
            "ok    done"
        );
    }

    #[gpui::test]
    fn background_work_sits_on_the_ledge_steers_new_messages_and_clears_on_stop(
        cx: &mut TestAppContext,
    ) {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("claude", "/tmp").unwrap();
        let window = cx.update(|cx| {
            input::bind(cx);
            cx.set_reduce_motion(true);
            cx.set_global(crate::settings::Preferences {
                follow_up: "queue".into(),
                ..Default::default()
            });
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                    view.loaded = true;
                    view.summary.has_messages = true;
                    view.busy = true;
                    view.set_background(vec![task("dev", false), task("review", true)], cx);
                    view
                })
            })
            .unwrap()
        });
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("background-task-dev").is_some());
        assert!(visual.debug_bounds("background-task-review").is_some());

        let header = visual.debug_bounds("background-tasks-header").unwrap();
        visual.simulate_click(header.center(), Default::default());
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("background-task-dev").is_none());
        assert!(visual.debug_bounds("background-tasks-header").is_some());

        window
            .update(visual, |view, _, cx| {
                view.enqueue_follow_up("Is the server up?".into(), None, cx);
                assert!(
                    view.follow_ups.state.messages[0].steer,
                    "a message must not wait behind a server that never ends"
                );
                view.stop(cx);
                assert!(view.background.tasks.is_empty());
            })
            .unwrap();
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("background-tasks-header").is_none());
    }

    #[gpui::test]
    fn a_lone_task_folds_into_the_header(cx: &mut TestAppContext) {
        let store = Store::open(Path::new(":memory:")).unwrap();
        let summary = store.create("claude", "/tmp").unwrap();
        let window = cx.update(|cx| {
            cx.set_reduce_motion(true);
            cx.open_window(Default::default(), |_, cx| {
                cx.new(|cx| {
                    let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                    view.loaded = true;
                    view.summary.has_messages = true;
                    view.set_background(vec![task("dev", false)], cx);
                    view
                })
            })
            .unwrap()
        });
        let visual = &mut VisualTestContext::from_window(window.into(), cx);
        visual.refresh().unwrap();
        assert!(visual.debug_bounds("background-tasks-header").is_some());
        assert!(visual.debug_bounds("background-task-dev").is_none());
    }

    #[test]
    fn elapsed_reads_as_a_running_clock() {
        assert_eq!(elapsed(4_200), "4s");
        assert_eq!(elapsed(72_000), "1m 12s");
        assert_eq!(elapsed(3_660_000), "1h 01m");
        assert_eq!(first_line("\n  npm run dev\nsecond"), "npm run dev");
    }
}
