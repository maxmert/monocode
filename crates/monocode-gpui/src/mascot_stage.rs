//! The mascot stage: the project's mascot stands on the right end of the
//! composer's top edge and acts out what the running turn does, in 3D (see
//! [`crate::mascot3d`]). It stands in its place; it does not run.
//!
//! While a turn runs, the stage plays an act of the turn's state: a running
//! tool call reads, searches, edits, runs, browses, delegates or compacts;
//! an approval or a question waits; else it thinks. When the turn ends, it
//! plays one loop of "done" or "error" and pops out.
//!
//! The mascot is calm. An act plays for several seconds before the next
//! one, and a quick read between two thoughts does not interrupt it. Each
//! state deals its acts like a shuffled deck: all of them show, in a new
//! random order each round, before one shows again. One act flows into the
//! next (see [`mascot3d::blend`]).
//!
//! One stage pixel is half a window pixel: one device pixel on a Retina
//! screen, so the 3D art shows without a scale.
//!
//! The stage is its own view, mounted cached: the shared clock redraws only
//! the stage. It has no hitbox, so the transcript under it keeps its clicks.
use crate::mascot3d::{self, Scene, acts::State};
use gpui::{
    Bounds, Context, Hsla, Pixels, Render, Window, canvas, div, point, prelude::*, px, size,
};
use monocode_core::tool::ToolCall;
use std::collections::HashMap;

/// An act of one state plays whole loops for at least this long, in seconds.
const HOLD: f64 = 8.;
/// The least time an act plays before another state takes over, in seconds.
const DWELL: f64 = 3.;
/// The least time an act plays before the turn's ending, in seconds.
const END_WAIT: f64 = 1.;
/// How long the mascot takes to pop in or out, in seconds.
const POP: f64 = 0.3;
/// How long one act takes to flow into the next, in seconds.
const BLEND: f64 = 0.4;
/// How fast the acts play: 1.5 plays a 3 s act in 2 s.
const SPEED: f64 = 1.5;
/// Stage pixels to window pixels.
const CELL: f32 = 0.5;
/// The stage's space from the composer's right end, in window pixels.
const RIGHT: f32 = 12.;

/// What the stage should show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cue {
    /// A turn runs, doing this.
    Live(State),
    /// No turn runs; the last one failed or not.
    Ended { failed: bool },
}

/// The act on stage.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Play {
    state: State,
    act: usize,
    /// When it began, on the shared clock (seconds).
    since: f64,
    /// It pops in: the mascot was not on stage before it.
    entrance: bool,
    /// It is the turn's last act: it plays once, then pops out.
    ending: bool,
    /// The act before it, which it flows out of (its state, act and start).
    from: Option<(State, usize, f64)>,
}

/// The acts of one state still to deal this round, and the last one dealt.
#[derive(Default)]
struct Deck {
    left: Vec<usize>,
    last: Option<usize>,
}

pub(crate) struct MascotStage {
    look: (&'static str, u32),
    cue: Cue,
    play: Option<Play>,
    decks: HashMap<State, Deck>,
    /// The state of the random numbers that shuffle the decks.
    seed: u64,
}

/// The state a tool call acts out.
pub(crate) fn state_of(call: &ToolCall) -> State {
    if call.is_compaction() {
        return State::Compacting;
    }
    let name = call.name.to_lowercase();
    if name.contains("web") || name == "fetch" {
        return State::Web;
    }
    let (action, _) = call.summary();
    match action.as_str() {
        "Agent" => State::Delegating,
        "Read" => State::Reading,
        "List" | "Find" | "Search" => State::Searching,
        "Edit" | "Write" => State::Editing,
        "Run" => State::Running,
        _ if matches!(name.as_str(), "task" | "agent" | "spawn_agent") => State::Delegating,
        _ => State::Thinking,
    }
}

/// How long an act of one state plays: whole loops of `lap` seconds, for
/// at least [`HOLD`].
fn hold(lap: f64) -> f64 {
    (HOLD / lap).ceil().max(1.) * lap
}

impl MascotStage {
    pub(crate) fn new(look: (&'static str, u32)) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64);
        Self {
            look,
            cue: Cue::Ended { failed: false },
            play: None,
            decks: HashMap::new(),
            seed: seed | 1,
        }
    }

    /// The bounds the stage takes on the composer box: the mascot's ground
    /// on the box's top edge, near its right end. The props reach around
    /// the mascot, so the stage is larger than the mascot.
    pub(crate) fn placement() -> gpui::StyleRefinement {
        let (w, h) = (mascot3d::WIDTH as f32, mascot3d::HEIGHT as f32);
        gpui::StyleRefinement::default()
            .absolute()
            .right(px(RIGHT))
            .top(px(-mascot3d::GROUND as f32 * CELL))
            .w(px(w * CELL))
            .h(px(h * CELL))
    }

    /// Takes the mascot and what the conversation does now.
    pub(crate) fn set(&mut self, look: (&'static str, u32), cue: Cue, cx: &mut Context<Self>) {
        if (self.look, self.cue) != (look, cue) {
            self.look = look;
            self.cue = cue;
            cx.notify();
        }
    }

    /// A random number (xorshift64*).
    fn random(&mut self) -> u64 {
        let mut x = self.seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seed = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// The next act of `state` from its deck. Each round is shuffled anew,
    /// and does not begin with the act that ended the round before.
    fn deal(&mut self, state: State) -> usize {
        let count = state.acts().len().max(1);
        let mut deck = self.decks.remove(&state).unwrap_or_default();
        if deck.left.is_empty() {
            let mut order: Vec<usize> = (0..count).collect();
            for i in (1..count).rev() {
                let j = (self.random() % (i as u64 + 1)) as usize;
                order.swap(i, j);
            }
            // The deck deals from its end.
            if count > 1 && order.last() == deck.last.as_ref() {
                order.swap(0, count - 1);
            }
            deck.left = order;
        }
        let act = deck.left.pop().unwrap_or(0);
        deck.last = Some(act);
        self.decks.insert(state, deck);
        act
    }

    /// The next act of `state` on stage. Unless the mascot pops in, the new
    /// act flows out of the one on stage.
    fn start(&mut self, state: State, now: f64, entrance: bool, ending: bool) {
        let act = self.deal(state);
        let from = self
            .play
            .filter(|_| !entrance)
            .map(|play| (play.state, play.act, play.since));
        self.play = Some(Play {
            state,
            act,
            since: now,
            entrance,
            ending,
            from,
        });
    }

    /// Moves the stage on to what the cue asks for, at time `now`.
    fn advance(&mut self, now: f64) {
        let Some(play) = self.play else {
            if let Cue::Live(state) = self.cue {
                self.start(state, now, true, false);
            }
            return;
        };
        // One loop of the act; its own clock runs faster than the window's.
        let lap = play.state.acts()[play.act].length / SPEED;
        let age = now - play.since;
        match self.cue {
            // A new turn begins while the last one's ending plays.
            Cue::Live(state) if play.ending => self.start(state, now, true, false),
            Cue::Live(state) if state != play.state => {
                if age >= DWELL {
                    self.start(state, now, false, false);
                }
            }
            // The same state: the next act of its deck, after a while.
            Cue::Live(state) => {
                if age >= hold(lap) {
                    self.start(state, now, false, false);
                }
            }
            Cue::Ended { failed } if !play.ending => {
                if age >= END_WAIT {
                    let state = if failed { State::Error } else { State::Done };
                    self.start(state, now, false, true);
                }
            }
            // The ending plays once, then the stage is empty.
            Cue::Ended { .. } => {
                if age >= lap {
                    self.play = None;
                }
            }
        }
    }

    /// The scene on stage at `now`.
    fn scene(&self, now: f64) -> Option<Scene> {
        let play = self.play?;
        let act = &play.state.acts()[play.act];
        let age = (now - play.since).max(0.);
        let figure = mascot3d::figure(self.look.0);
        // An act's moment at `now`; its clock runs faster than the window's.
        let at = |state: State, act: usize, since: f64| {
            let act = &state.acts()[act];
            (act.play)(
                ((now - since).max(0.) * SPEED).rem_euclid(act.length),
                &figure,
            )
        };
        let mut scene = at(play.state, play.act, play.since);
        if let Some((state, act, since)) = play.from
            && age < BLEND
        {
            let e = mascot3d::acts::ease(age / BLEND);
            scene = mascot3d::blend(&at(state, act, since), &scene, e);
        }
        let mut zoom = 1.;
        if play.entrance {
            zoom *= mascot3d::acts::pop(age / POP);
        }
        if play.ending {
            zoom *= 1. - mascot3d::acts::ease((age - (act.length / SPEED - POP)) / POP);
        }
        scene.zoom = zoom;
        Some(scene)
    }
}

impl Render for MascotStage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let still = cx.reduce_motion();
        let now = if still {
            // Without motion, the mascot shows the first moment of an act
            // of the current state, at once, and leaves when the turn ends.
            self.play = match (self.cue, self.play) {
                (Cue::Live(state), Some(play)) if play.state == state && !play.ending => Some(play),
                (Cue::Live(state), _) => Some(Play {
                    state,
                    act: 0,
                    since: 0.,
                    entrance: false,
                    ending: false,
                    from: None,
                }),
                (Cue::Ended { .. }, _) => None,
            };
            0.
        } else {
            let now = crate::pulse::elapsed(cx).as_secs_f64();
            self.advance(now);
            now
        };
        let Some(scene) = self.scene(now) else {
            return div().size_full();
        };
        if !still {
            crate::pulse::request(crate::pulse::Rate::Smooth, window, cx);
        }
        let (name, color) = self.look;
        let frame = mascot3d::render_scene(name, &scene, color);
        // For tests: what the stage plays, and which act.
        let (state, act) = self
            .play
            .map(|play| (play.state.name(), play.state.acts()[play.act].name))
            .unwrap_or_default();
        div()
            .size_full()
            .debug_selector(move || format!("mascot-stage-{state}"))
            .child(
                div()
                    .size_full()
                    .debug_selector(move || format!("mascot-act-{act}"))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds: Bounds<Pixels>, _, window, _| {
                                // Whole device pixels, so the art stays sharp.
                                let scale = window.scale_factor();
                                let snap = |v: Pixels| px((v.as_f32() * scale).round() / scale);
                                let bounds = Bounds::new(
                                    point(snap(bounds.origin.x), snap(bounds.origin.y)),
                                    bounds.size,
                                );
                                // One quad for each run of one colour in a row.
                                for (y, row) in frame.cells.chunks(mascot3d::WIDTH).enumerate() {
                                    let mut x = 0;
                                    while x < row.len() {
                                        let Some(colour) = row[x] else {
                                            x += 1;
                                            continue;
                                        };
                                        let start = x;
                                        while x < row.len() && row[x] == Some(colour) {
                                            x += 1;
                                        }
                                        paint(window, bounds, start, y, x - start, colour);
                                    }
                                }
                            },
                        )
                        .size_full(),
                    ),
            )
    }
}

fn paint(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    x: usize,
    y: usize,
    run: usize,
    colour: Hsla,
) {
    window.paint_quad(gpui::fill(
        Bounds::new(
            bounds.origin + point(px(x as f32 * CELL), px(y as f32 * CELL)),
            size(px(run as f32 * CELL), px(CELL)),
        ),
        colour,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str, input: &str) -> ToolCall {
        let mut call = ToolCall::new("call-1", name);
        call.input = input.into();
        call
    }

    #[test]
    fn tool_calls_map_to_the_states_the_mascot_acts() {
        let cases = [
            (
                call("Read", r#"{"file_path":"src/login.ts"}"#),
                State::Reading,
            ),
            (call("Grep", r#"{"pattern":"TODO"}"#), State::Searching),
            (call("Glob", r#"{"pattern":"**/*.rs"}"#), State::Searching),
            (
                call("Edit", r#"{"file_path":"src/login.ts"}"#),
                State::Editing,
            ),
            (call("Write", r#"{"file_path":"notes.md"}"#), State::Editing),
            (call("Bash", r#"{"command":"npm test"}"#), State::Running),
            (
                call("WebFetch", r#"{"url":"https://example.com"}"#),
                State::Web,
            ),
            (call("WebSearch", r#"{"query":"gpui"}"#), State::Web),
            (
                call("Task", r#"{"description":"review"}"#),
                State::Delegating,
            ),
        ];
        for (call, state) in cases {
            assert_eq!(state_of(&call), state, "{}", call.name);
        }
    }

    #[test]
    fn a_turn_pops_in_holds_each_state_a_moment_and_ends_once() {
        let mut stage = MascotStage::new(("ghost", 0xb168d4));
        stage.advance(0.);
        assert!(stage.play.is_none(), "nothing runs: the stage is empty");

        stage.cue = Cue::Live(State::Thinking);
        stage.advance(10.);
        let play = stage.play.expect("a turn starts");
        assert_eq!((play.state, play.entrance), (State::Thinking, true));
        assert!(stage.scene(10.).expect("on stage").zoom < 0.01);

        // A quick read waits for the thought to have its moment.
        stage.cue = Cue::Live(State::Reading);
        stage.advance(10. + DWELL - 0.1);
        assert_eq!(stage.play.map(|p| p.state), Some(State::Thinking));
        stage.advance(10. + DWELL + 0.1);
        assert_eq!(stage.play.map(|p| p.state), Some(State::Reading));

        // The turn ends: one loop of "done", then an empty stage.
        stage.cue = Cue::Ended { failed: false };
        let end = 10. + DWELL + 0.1 + END_WAIT;
        stage.advance(end);
        let play = stage.play.expect("the ending plays");
        assert_eq!((play.state, play.ending), (State::Done, true));
        // The loop plays faster than its written length.
        let lap = State::Done.acts()[play.act].length / SPEED;
        stage.advance(end + lap - 0.01);
        assert!(stage.play.is_some(), "the ending still plays");
        stage.advance(end + lap + 0.01);
        assert!(stage.play.is_none());
    }

    #[test]
    fn an_act_plays_for_a_while_before_the_next_act_of_its_state() {
        let mut stage = MascotStage::new(("cat", 0xef8c39));
        stage.cue = Cue::Live(State::Thinking);
        stage.advance(0.);
        let first = stage.play.expect("a turn starts");
        let lap = State::Thinking.acts()[first.act].length / SPEED;
        let held = hold(lap);
        assert!(held >= HOLD, "an act plays at least {HOLD} s");
        assert!(
            (held / lap - (held / lap).round()).abs() < 1e-9,
            "an act plays whole loops"
        );
        stage.advance(held - 0.01);
        assert_eq!(stage.play, Some(first));
        stage.advance(held + 0.01);
        let next = stage.play.expect("the turn still runs");
        assert_eq!(next.state, State::Thinking);
        assert_ne!(next.act, first.act);
    }

    #[test]
    fn a_state_deals_all_its_acts_in_a_random_order_before_one_repeats() {
        let mut stage = MascotStage::new(("frog", 0x22c55e));
        let count = State::Reading.acts().len();
        let dealt: Vec<usize> = (0..count * 3).map(|_| stage.deal(State::Reading)).collect();
        let rounds: Vec<&[usize]> = dealt.chunks(count).collect();
        for round in &rounds {
            let mut sorted = round.to_vec();
            sorted.sort();
            assert_eq!(sorted, (0..count).collect::<Vec<_>>(), "every act once");
        }
        assert!(
            dealt.windows(2).all(|pair| pair[0] != pair[1]),
            "no act twice in a row: {dealt:?}"
        );
        assert!(
            rounds[0] != rounds[1] && rounds[1] != rounds[2],
            "each round is shuffled anew: {dealt:?}"
        );
    }

    #[test]
    fn a_new_act_flows_out_of_the_last_one() {
        let frame = |scene: Option<Scene>| {
            mascot3d::render_scene("robot", &scene.expect("on stage"), 0x459cf7).cells
        };
        let mut stage = MascotStage::new(("robot", 0x459cf7));
        stage.cue = Cue::Live(State::Thinking);
        stage.advance(0.);
        // The AI reads a file: after a moment, the mascot reads.
        stage.cue = Cue::Live(State::Reading);
        let now = DWELL + 1.;
        let before = frame(stage.scene(now));
        stage.advance(now);
        let play = stage.play.expect("the mascot reads");
        assert_eq!(play.state, State::Reading);
        assert!(
            frame(stage.scene(now)) == before,
            "the new act starts where the last one was"
        );
        // Once the blend is over, the new act shows by itself.
        let act = &State::Reading.acts()[play.act];
        let figure = mascot3d::figure("robot");
        let later = now + BLEND + 0.1;
        let alone = (act.play)((later - now) * SPEED, &figure);
        assert!(frame(stage.scene(later)) == frame(Some(alone)));
    }

    #[test]
    fn an_act_plays_one_and_a_half_times_as_fast() {
        let mut stage = MascotStage::new(("cat", 0xef8c39));
        stage.cue = Cue::Live(State::Thinking);
        stage.advance(0.);
        let play = stage.play.expect("a turn starts");
        stage.play = Some(Play {
            entrance: false,
            ..play
        });
        let act = &State::Thinking.acts()[play.act];
        let figure = mascot3d::figure("cat");
        let shown = mascot3d::render_scene("cat", &stage.scene(1.).unwrap(), 0xef8c39);
        let written = mascot3d::render_scene("cat", &(act.play)(1.5, &figure), 0xef8c39);
        assert!(
            shown.cells == written.cells,
            "one second shows 1.5 s of the act"
        );
    }

    #[test]
    fn a_failed_turn_ends_with_an_error_act() {
        let mut stage = MascotStage::new(("robot", 0x459cf7));
        stage.cue = Cue::Live(State::Running);
        stage.advance(0.);
        stage.cue = Cue::Ended { failed: true };
        stage.advance(5.);
        assert_eq!(stage.play.map(|p| p.state), Some(State::Error));
    }
}
