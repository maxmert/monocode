//! Voice dictation into the composer, as the Claude CLI's `/voice` does it:
//! the words go into the prompt, and nothing else. Hold ⌥Space to talk, or
//! tap it to listen hands-free; a second tap sends the prompt when it holds
//! three words or more. Esc cancels and puts the prompt back.
//!
//! The CLI turns speech into text with Anthropic's service, but it refuses
//! that request from Monocode. So the words come from Apple's recognizer,
//! on the Mac: the audio never leaves it. The project name and the git
//! branch go to the recognizer as hints, as the CLI sends them.
//!
//! An [`Ear`] listens; [`Heard`] is what it hears. The engine is a global
//! [`Engine`], so tests listen with a scripted ear.
#[cfg(target_os = "macos")]
mod apple;
#[cfg(test)]
pub(crate) mod scripted;
pub(crate) mod ui;

use gpui::{App, Global, KeyBinding, actions};
use std::time::Duration;

/// A dictation ends after this much audio, as in the CLI.
pub(crate) const LIMIT: Duration = Duration::from_secs(10 * 60);
/// A dictation ends after this long with no new words, as in the CLI.
pub(crate) const QUIET: Duration = Duration::from_secs(60);
/// A key held longer than this talks; a shorter press is a tap.
pub(crate) const HOLD: Duration = Duration::from_millis(300);
/// After a stop, the recognizer has this long to send its last words.
pub(crate) const FINISH: Duration = Duration::from_millis(1500);
/// A word that stays the same for this long settles: it shows solid.
pub(crate) const SETTLE: Duration = Duration::from_millis(700);
/// The fewest words that a hands-free dictation sends, as in the CLI.
pub(crate) const SEND_WORDS: usize = 3;

/// What an ear hears.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Heard {
    /// The user allowed the microphone and the recognizer (in a prompt).
    Allowed,
    /// The words so far. A later message can change them, until `last`.
    Words { text: String, last: bool },
    /// The microphone's level, 0 (quiet) to 1 (loud).
    Level(f32),
    /// The dictation cannot go on.
    Failed(Problem),
}

/// Why a dictation cannot start or go on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Problem {
    /// The user said no to the microphone.
    Microphone,
    /// The user said no to speech recognition.
    Recognition,
    /// The Mac cannot recognize this language on the device.
    Language(String),
    /// The recognizer is not available now.
    Unavailable,
    /// The microphone gives no sound.
    NoAudio,
    /// Something else failed.
    Other(String),
}

impl Problem {
    /// What the composer says, in the CLI's words where they apply.
    pub(crate) fn message(&self) -> String {
        match self {
            Problem::Microphone => "Microphone access is denied".into(),
            Problem::Recognition => "Speech recognition access is denied".into(),
            Problem::Language(language) => format!(
                "This Mac can't recognize {language} speech. Add it in System Settings › Keyboard › Dictation"
            ),
            Problem::Unavailable => "Speech recognition isn't available right now".into(),
            Problem::NoAudio => "No audio detected from microphone".into(),
            Problem::Other(reason) => format!("Voice input failed: {reason}"),
        }
    }

    /// The problem has a fix in System Settings.
    pub(crate) fn settings_pane(&self) -> Option<&'static str> {
        match self {
            Problem::Microphone => {
                Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
            }
            Problem::Recognition => Some(
                "x-apple.systempreferences:com.apple.preference.security?Privacy_SpeechRecognition",
            ),
            Problem::Language(_) => {
                Some("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
            }
            _ => None,
        }
    }
}

/// What a dictation listens for.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Options {
    /// Words the recognizer should expect: the project, the branch.
    pub hints: Vec<String>,
}

/// A microphone that listens until it stops.
pub(crate) trait Ear {
    /// Stops listening; the last words come as `Heard::Words { last: true }`.
    fn stop(&mut self);
    /// Stops listening and drops the words.
    fn cancel(&mut self);
    /// Starts to listen after the user allowed it (`Heard::Allowed`).
    fn resume(&mut self);
}

/// An ear and what it hears.
pub(crate) struct Listening {
    pub ear: Box<dyn Ear>,
    pub heard: async_channel::Receiver<Heard>,
    /// The user answers a permission prompt first; `Heard::Allowed` follows.
    pub asking: bool,
}

actions!(voice, [ToggleVoice]);

/// ⌥Space starts and stops dictation. The modifier keeps it from typing a
/// space, as the CLI advises for a rebound key.
pub(crate) fn bind(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("alt-space", ToggleVoice, None)]);
}

/// Starts ears. The app uses the Mac's; tests set a scripted one.
#[derive(Clone, Copy)]
pub(crate) struct Engine {
    pub available: fn() -> bool,
    pub listen: fn(Options) -> Result<Listening, Problem>,
}

impl Global for Engine {}

impl Default for Engine {
    fn default() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self {
                available: || true,
                listen: apple::listen,
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self {
                available: || false,
                listen: |_| Err(Problem::Unavailable),
            }
        }
    }
}

/// The engine in use.
pub(crate) fn engine(cx: &App) -> Engine {
    cx.try_global::<Engine>().copied().unwrap_or_default()
}

/// The words in `text`. Text in a script without spaces (Chinese,
/// Japanese, Thai) counts each letter as a word, as the CLI does.
pub(crate) fn words(text: &str) -> usize {
    text.split_whitespace()
        .map(|word| {
            let dense = word.chars().filter(|c| dense(*c)).count();
            if dense > 0 { dense } else { 1 }
        })
        .sum()
}

fn dense(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30ff // Hiragana, Katakana
        | 0x3400..=0x4dbf | 0x4e00..=0x9fff // CJK
        | 0x0e00..=0x0e7f // Thai
    )
}

/// The bytes at the start of `now` that no longer change: the whole words
/// that `now` shares with `before`, the recognizer's guess before it.
pub(crate) fn settled(before: &str, now: &str) -> usize {
    let mut cut = 0;
    let mut a = before.chars();
    for (i, c) in now.char_indices() {
        match a.next() {
            Some(b) if b == c => {
                if c.is_whitespace() {
                    cut = i;
                }
            }
            // `before` ends here: its last word is whole when `now` goes on
            // with a space.
            None if c.is_whitespace() => return i,
            _ => return cut,
        }
    }
    // All of `now` is in `before`: it is whole when `before` ends here or
    // goes on with a space, else settled up to its last full word.
    match a.next() {
        None => now.len(),
        Some(c) if c.is_whitespace() => now.len(),
        _ => cut,
    }
}

/// The hints for a project at `cwd` on `branch`: its folder name, the
/// branch's words, and the coding words that the CLI tunes for.
pub(crate) fn hints(cwd: &str, branch: Option<&str>) -> Vec<String> {
    let mut hints: Vec<String> = Vec::new();
    let mut add = |word: &str| {
        let word = word.trim();
        if word.len() > 1 && !hints.iter().any(|h| h.eq_ignore_ascii_case(word)) {
            hints.push(word.to_owned());
        }
    };
    if let Some(name) = std::path::Path::new(cwd)
        .file_name()
        .and_then(|n| n.to_str())
    {
        add(name);
    }
    if let Some(branch) = branch {
        add(branch);
        for word in branch.split(['/', '-', '_', '.']) {
            add(word);
        }
    }
    for word in [
        "regex",
        "OAuth",
        "JSON",
        "localhost",
        "API",
        "README",
        "GitHub",
        "CLI",
        "npm",
        "cargo",
        "TypeScript",
        "Rust",
        "async",
        "commit",
        "rebase",
        "Claude",
        "Monocode",
    ] {
        add(word);
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_count_as_the_cli_counts_them() {
        assert_eq!(words(""), 0);
        assert_eq!(words("fix the login"), 3);
        assert_eq!(words("  two   words "), 2);
        assert_eq!(words("修正して"), 4);
        assert_eq!(words("run テスト now"), 5);
    }

    #[test]
    fn a_word_is_settled_once_the_recognizer_stops_changing_it() {
        assert_eq!(settled("", "fix the"), 0);
        // A space follows "fix" in both: it stays.
        assert_eq!(settled("fix the", "fix them"), 3);
        assert_eq!(
            settled("fix the login", "fix the login page"),
            "fix the login".len()
        );
        assert_eq!(settled("fix the login", "fix the logic"), "fix the".len());
        // The same words twice: all settled.
        assert_eq!(
            settled("open the file", "open the file"),
            "open the file".len()
        );
        // A shorter guess that ends a word of the longer one.
        assert_eq!(settled("open the file", "open the"), "open the".len());
        assert_eq!(settled("open the file", "open th"), "open".len());
        assert_eq!(
            settled("ünïcode wörds here", "ünïcode wörds"),
            "ünïcode wörds".len()
        );
    }

    #[test]
    fn hints_name_the_project_and_the_branch() {
        let hints = hints("/Users/dev/acme-shop", Some("feature/checkout-flow"));
        assert_eq!(
            &hints[..5],
            [
                "acme-shop",
                "feature/checkout-flow",
                "feature",
                "checkout",
                "flow"
            ]
        );
        assert!(hints.contains(&"OAuth".to_owned()));
        let hints = super::hints("/", None);
        assert_eq!(hints[0], "regex");
    }

    #[test]
    fn a_problem_says_what_to_do() {
        assert_eq!(Problem::Microphone.message(), "Microphone access is denied");
        assert!(Problem::Microphone.settings_pane().is_some());
        assert!(Problem::NoAudio.settings_pane().is_none());
        assert!(
            Problem::Language("Klingon".into())
                .message()
                .contains("Klingon")
        );
    }
}
