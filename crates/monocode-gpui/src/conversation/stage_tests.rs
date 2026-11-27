//! The composer's mascot: it comes while a turn runs, stands on the right
//! end of the composer's top edge, acts out the turn's work, and leaves
//! when the turn ends.
use super::*;
use gpui::{TestAppContext, VisualTestContext, WindowHandle};
use monocode_core::{store::Store, tool::ToolCall, transcript::Row};
use std::sync::Mutex;

fn conversation(cx: &mut TestAppContext) -> WindowHandle<Conversation> {
    let store = Store::open(Path::new(":memory:")).unwrap();
    let summary = store.create("claude", "/missing/mascot-stage").unwrap();
    cx.update(|cx| {
        input::bind(cx);
        // The still stage shows each state at once, with no clock.
        cx.set_reduce_motion(true);
        let bounds = gpui::Bounds::new(gpui::point(px(0.), px(0.)), gpui::size(px(900.), px(700.)));
        let options = gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |_, cx| {
            cx.new(|cx| {
                let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                view.loaded = true;
                // A session with messages shows its transcript.
                view.summary.has_messages = true;
                view
            })
        })
        .unwrap()
    })
}

fn row(role: &str, text: &str) -> Row {
    Row {
        role: role.into(),
        text: text.into(),
        first: true,
        sent_at: None,
    }
}

#[gpui::test]
fn the_mascot_acts_a_running_turn_on_the_composer_and_leaves_after_it(cx: &mut TestAppContext) {
    let window = conversation(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(
        visual.debug_bounds("mascot-stage-thinking").is_none(),
        "no turn runs: no mascot"
    );

    // A turn starts: the mascot thinks on the composer.
    window
        .update(visual, |view, _, cx| {
            view.busy = true;
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    let stage = visual
        .debug_bounds("mascot-stage-thinking")
        .expect("a running turn brings the mascot");
    let composer = visual
        .debug_bounds("composer-box")
        .expect("the composer shows");
    assert!(
        stage.bottom() > composer.top() && stage.top() < composer.top(),
        "the mascot stands on the composer's top edge: {stage:?} over {composer:?}"
    );
    assert!(
        stage.right() < composer.right() && stage.left() > composer.center().x,
        "the mascot stands at the composer's right end: {stage:?} over {composer:?}"
    );

    // A file read in the transcript: after a moment, the mascot reads.
    let mut read = ToolCall::new("read-1", "Read");
    read.input = r#"{"file_path":"src/login.ts"}"#.into();
    let transcript = window
        .update(visual, |view, _, _| view.transcript.clone())
        .unwrap();
    transcript.update(visual, |view, cx| {
        view.streaming(true, cx);
        view.patch(
            0,
            vec![
                row("user", "Read the login code"),
                row("tool", &serde_json::to_string(&read).unwrap()),
            ],
            cx,
        );
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("mascot-stage-reading").is_some());

    // The turn ends: the still mascot leaves.
    transcript.update(visual, |view, cx| view.streaming(false, cx));
    window
        .update(visual, |view, _, cx| {
            view.busy = false;
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("mascot-stage-reading").is_none());
    assert!(visual.debug_bounds("mascot-stage-done").is_none());
}

#[gpui::test]
fn a_jog_runs_the_mascot_along_the_composer_and_it_stays_there(cx: &mut TestAppContext) {
    let window = conversation(cx);
    let visual = &mut VisualTestContext::from_window(window.into(), cx);
    // The clock runs: the mascot moves.
    visual.update(|_, cx| cx.set_reduce_motion(false));
    window
        .update(visual, |view, _, cx| {
            view.busy = true;
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    let stage = window
        .update(visual, |view, _, _| view.stage.clone())
        .unwrap()
        .expect("a running turn brings the mascot");
    let home = visual
        .debug_bounds("mascot-stage-thinking")
        .expect("the mascot thinks at home");

    // The AI runs a command, and the deck deals the jog.
    stage.update(visual, |stage, cx| {
        stage.play_act(crate::mascot3d::acts::State::Running, "jogging", cx);
        cx.notify();
    });
    visual.run_until_parked();
    visual
        .executor()
        .advance_clock(std::time::Duration::from_secs(1));
    visual.run_until_parked();
    let running = visual
        .debug_bounds("mascot-stage-running")
        .expect("the mascot jogs");
    let composer = visual.debug_bounds("composer-box").unwrap();
    let gone = home.left() - running.left();
    assert!(
        gone > px(30.) && gone < px(60.),
        "in a second the mascot runs about 48 pixels to the left: {home:?} to {running:?}"
    );
    assert_eq!(running.size, home.size);
    assert_eq!(running.top(), home.top(), "it runs along the top edge");

    // The jog stops after a moment, as the turn still thinks, and the
    // mascot thinks where it stopped.
    visual
        .executor()
        .advance_clock(std::time::Duration::from_secs(3));
    visual.run_until_parked();
    let stopped = visual
        .debug_bounds("mascot-stage-thinking")
        .expect("the mascot thinks again");
    assert!(stopped.left() < running.left() && stopped.left() > composer.left());
    visual
        .executor()
        .advance_clock(std::time::Duration::from_secs(5));
    visual.run_until_parked();
    let later = visual
        .debug_bounds("mascot-stage-thinking")
        .expect("the mascot still thinks");
    assert_eq!(later.origin, stopped.origin, "it stays at that spot");
}
