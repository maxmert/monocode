//! Voice dictation in the composer, with a scripted ear: hold ⌥Space to
//! talk, tap it to listen hands-free, a second tap sends, Esc cancels.
use super::*;
use crate::voice::{Heard, Problem, scripted};
use gpui::{TestAppContext, VisualTestContext, WindowHandle};
use monocode_core::store::Store;
use std::sync::Mutex;
use std::time::Duration;

fn conversation(cx: &mut TestAppContext) -> WindowHandle<Conversation> {
    let store = Store::open(Path::new(":memory:")).unwrap();
    // Fail after saving a sent turn, without ever launching a real provider.
    let mut summary = store.create("codex", "/missing/acme-shop").unwrap();
    summary.provider = "fixture".into();
    cx.update(|cx| {
        input::bind(cx);
        crate::voice::bind(cx);
        cx.set_global(scripted::engine());
        let bounds = gpui::Bounds::new(gpui::point(px(0.), px(0.)), gpui::size(px(900.), px(700.)));
        let options = gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |_, cx| {
            cx.new(|cx| {
                let mut view = Conversation::new(summary, Arc::new(Mutex::new(store)), cx);
                view.loaded = true;
                view.summary.has_messages = true;
                view
            })
        })
        .unwrap()
    })
}

/// The window, its composer focused.
fn focused(cx: &mut TestAppContext) -> (WindowHandle<Conversation>, VisualTestContext) {
    let window = conversation(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    window
        .update(&mut visual, |view, window, cx| {
            // Focus changes count only in the window in front.
            window.activate_window();
            window.focus(&view.input.focus_handle(cx), cx)
        })
        .unwrap();
    visual.run_until_parked();
    (window, visual)
}

fn draft(window: WindowHandle<Conversation>, cx: &mut VisualTestContext) -> String {
    window
        .update(cx, |view, _, cx| view.input.read(cx).content.to_string())
        .unwrap()
}

fn listening(window: WindowHandle<Conversation>, cx: &mut VisualTestContext) -> bool {
    window
        .update(cx, |view, _, _| view.voice.is_some())
        .unwrap()
}

fn release(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.dispatch_event(
            gpui::PlatformInput::KeyUp(gpui::KeyUpEvent {
                keystroke: gpui::Keystroke::parse("alt-space").unwrap(),
            }),
            cx,
        );
    });
    cx.run_until_parked();
}

fn wait(cx: &mut VisualTestContext, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    cx.run_until_parked();
}

#[gpui::test]
fn hold_option_space_to_talk_and_the_words_stay_for_enter(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    window
        .update(cx, |view, _, cx| {
            view.input
                .update(cx, |input, cx| input.set_text("Please".into(), cx))
        })
        .unwrap();
    cx.simulate_keystrokes("alt-space");
    assert!(
        listening(window, cx),
        "the key down starts to listen at once"
    );
    let ear = scripted::last();
    assert!(
        ear.options.hints.contains(&"acme-shop".to_owned()),
        "the project's name helps the recognizer: {:?}",
        ear.options.hints
    );
    assert!(
        cx.debug_bounds("voice-strip").is_some(),
        "the strip takes the pills' place"
    );
    assert!(cx.debug_bounds("voice-glow").is_some());

    // The words show live at the cursor, a space after the draft.
    ear.hear(Heard::Level(0.6));
    ear.words("fix the", false);
    cx.run_until_parked();
    assert_eq!(draft(window, cx), "Please fix the");
    ear.words("fix the login page", false);
    cx.run_until_parked();
    assert_eq!(draft(window, cx), "Please fix the login page");

    // Held long enough, the release finishes; the last words come.
    wait(cx, 600);
    release(cx);
    assert_eq!(ear.asked(), ["stop"]);
    assert!(listening(window, cx), "it waits for the last words");
    ear.words("fix the login page.", true);
    cx.run_until_parked();
    assert!(!listening(window, cx));
    assert_eq!(
        draft(window, cx),
        "Please fix the login page.",
        "not sent: Enter sends"
    );
    assert!(cx.debug_bounds("voice-strip").is_none());
}

#[gpui::test]
fn a_tap_listens_hands_free_and_the_second_tap_sends(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    cx.simulate_keystrokes("alt-space");
    release(cx);
    assert!(listening(window, cx), "a tap listens on, hands-free");
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("add a dark mode toggle", false);
    cx.run_until_parked();

    cx.simulate_keystrokes("alt-space");
    assert_eq!(ear.asked(), ["stop"]);
    ear.words("add a dark mode toggle", true);
    cx.run_until_parked();
    release(cx);
    assert!(!listening(window, cx));
    assert_eq!(draft(window, cx), "", "three words or more: sent");
    let sent = window
        .update(cx, |view, _, cx| {
            view.transcript
                .read(cx)
                .source_rows()
                .iter()
                .any(|row| row.role == "user" && row.text.contains("add a dark mode toggle"))
        })
        .unwrap();
    assert!(sent, "the dictation went out as the prompt");
}

#[gpui::test]
fn a_short_hands_free_dictation_stays_in_the_prompt(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    cx.simulate_keystrokes("alt-space");
    release(cx);
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("yes please", false);
    cx.run_until_parked();
    cx.simulate_keystrokes("alt-space");
    ear.words("yes please", true);
    cx.run_until_parked();
    assert!(!listening(window, cx));
    assert_eq!(draft(window, cx), "yes please", "two words are not sent");
}

#[gpui::test]
fn escape_cancels_and_puts_the_prompt_back(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    window
        .update(cx, |view, _, cx| {
            view.input
                .update(cx, |input, cx| input.set_text("Keep this".into(), cx))
        })
        .unwrap();
    cx.simulate_keystrokes("alt-space");
    release(cx);
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("and drop the database", false);
    cx.run_until_parked();
    assert_eq!(draft(window, cx), "Keep this and drop the database");
    cx.simulate_keystrokes("escape");
    assert!(!listening(window, cx));
    assert_eq!(ear.asked(), ["cancel"]);
    assert_eq!(draft(window, cx), "Keep this");
}

#[gpui::test]
fn typing_ends_a_dictation_and_keeps_its_words(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    cx.simulate_keystrokes("alt-space");
    release(cx);
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("rename the", false);
    cx.run_until_parked();
    cx.simulate_input(" helper");
    assert!(!listening(window, cx));
    assert_eq!(ear.asked(), ["cancel"]);
    assert_eq!(draft(window, cx), "rename the helper");
}

#[gpui::test]
fn the_mic_button_listens_and_a_second_click_keeps_the_words(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    let mic = cx
        .debug_bounds("composer-voice")
        .expect("the mic sits beside Send");
    cx.simulate_click(mic.center(), gpui::Modifiers::none());
    assert!(listening(window, cx));
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("write the release notes", false);
    cx.run_until_parked();
    let mic = cx.debug_bounds("composer-voice").unwrap();
    cx.simulate_click(mic.center(), gpui::Modifiers::none());
    assert_eq!(ear.asked(), ["stop"]);
    // The recognizer sends no last words: after a moment, the words stay.
    wait(cx, 1600);
    assert!(!listening(window, cx));
    assert_eq!(
        draft(window, cx),
        "write the release notes",
        "a click does not send"
    );
}

#[gpui::test]
fn the_first_dictation_waits_for_the_permission_prompts(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    scripted::ask_first();
    cx.simulate_keystrokes("alt-space");
    release(cx);
    assert!(listening(window, cx));
    let ear = scripted::last();
    let hint = window
        .update(cx, |view, _, _| {
            view.voice_meter().unwrap().hint.borrow().to_string()
        })
        .unwrap();
    assert!(hint.contains("Allow"), "{hint}");
    ear.hear(Heard::Allowed);
    cx.run_until_parked();
    assert_eq!(ear.asked(), ["resume"]);
}

#[gpui::test]
fn a_refused_microphone_says_where_to_allow_it(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    scripted::refuse(Problem::Microphone);
    cx.simulate_keystrokes("alt-space");
    assert!(!listening(window, cx));
    assert!(cx.debug_bounds("voice-notice").is_some());
    let notice = window
        .update(cx, |view, _, _| view.voice_notice.clone())
        .unwrap();
    assert_eq!(notice.as_deref(), Some("Microphone access is denied"));
}

#[gpui::test]
fn a_silent_microphone_stops_the_dictation(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    cx.simulate_keystrokes("alt-space");
    release(cx);
    wait(cx, 3100);
    assert!(!listening(window, cx));
    let notice = window
        .update(cx, |view, _, _| view.voice_notice.clone())
        .unwrap();
    assert_eq!(notice.as_deref(), Some("No audio detected from microphone"));
}

#[gpui::test]
fn the_mascot_listens_and_then_nods(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    // The still stage shows each state at once, with no clock.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.simulate_keystrokes("alt-space");
    release(cx);
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("mascot-stage-listening").is_some(),
        "the mascot comes to listen, with no turn running"
    );
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("hello there friend", false);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let heard = window.update(cx, |view, _, _| view.voice_heard).unwrap();
    assert_eq!(heard, Some(false), "a cancel: the mascot shrugs");
}

#[gpui::test]
fn escape_cancels_the_dictation_and_not_the_running_turn(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    // The shell takes Esc as DismissMenu before any key listener.
    cx.update(|_, cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "escape",
            crate::shell::DismissMenu,
            None,
        )])
    });
    window
        .update(cx, |view, _, cx| {
            view.busy = true;
            cx.notify();
        })
        .unwrap();
    cx.simulate_keystrokes("alt-space");
    release(cx);
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("and also update the docs", false);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    assert!(!listening(window, cx));
    assert_eq!(ear.asked(), ["cancel"]);
    assert_eq!(draft(window, cx), "");
    assert!(
        window.update(cx, |view, _, _| view.busy).unwrap(),
        "the turn runs on"
    );
}

#[gpui::test]
fn a_click_away_ends_the_dictation_and_keeps_its_words(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    cx.simulate_keystrokes("alt-space");
    release(cx);
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("check the build", false);
    cx.run_until_parked();
    cx.update(|window, cx| window.blur(cx));
    // Focus listeners hear of the change when the window draws again.
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(ear.asked(), ["stop"]);
    wait(cx, 1600);
    assert!(!listening(window, cx));
    assert_eq!(draft(window, cx), "check the build");
}

#[gpui::test]
fn a_quiet_room_is_not_a_silent_microphone(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    cx.simulate_keystrokes("alt-space");
    release(cx);
    // The user thinks before speaking: only the room's noise.
    scripted::last().hear(Heard::Level(0.001));
    wait(cx, 3100);
    assert!(listening(window, cx));
    let notice = window
        .update(cx, |view, _, _| view.voice_notice.clone())
        .unwrap();
    assert_eq!(notice, None);
}

#[gpui::test]
fn the_words_before_a_pause_stay_when_the_recognizer_starts_again(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    cx.simulate_keystrokes("alt-space");
    release(cx);
    let ear = scripted::last();
    ear.hear(Heard::Level(0.5));
    ear.words("open the settings page", false);
    cx.run_until_parked();
    wait(cx, 1200);
    // After the pause, the recognizer sends only the new passage.
    ear.words("then add a toggle", false);
    cx.run_until_parked();
    assert_eq!(
        draft(window, cx),
        "open the settings page then add a toggle"
    );
    // A quick correction of the passage is not a new one.
    ear.words("then add two toggles", false);
    cx.run_until_parked();
    assert_eq!(
        draft(window, cx),
        "open the settings page then add two toggles"
    );
}

#[gpui::test]
fn a_tap_and_a_tap_with_nothing_said_ends_quietly(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    window
        .update(cx, |view, _, cx| {
            view.input
                .update(cx, |input, cx| input.set_text("Draft".into(), cx))
        })
        .unwrap();
    cx.simulate_keystrokes("alt-space");
    release(cx);
    let ear = scripted::last();
    ear.hear(Heard::Level(0.3));
    cx.simulate_keystrokes("alt-space");
    ear.hear(Heard::Failed(Problem::Other("no speech detected".into())));
    cx.run_until_parked();
    assert!(!listening(window, cx));
    assert_eq!(draft(window, cx), "Draft");
    let notice = window
        .update(cx, |view, _, _| view.voice_notice.clone())
        .unwrap();
    assert_eq!(notice, None);
}

#[gpui::test]
fn with_dictation_off_option_space_does_not_listen(cx: &mut TestAppContext) {
    let (window, mut visual) = focused(cx);
    let cx = &mut visual;
    cx.update(|_, cx| {
        cx.set_global(crate::settings::Preferences {
            voice_dictation: false,
            ..Default::default()
        })
    });
    cx.simulate_keystrokes("alt-space");
    assert!(!listening(window, cx));
    assert!(cx.debug_bounds("composer-voice").is_none(), "no mic");
}
