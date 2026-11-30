//! The mascot stage: the project's mascot stands on the composer's top edge
//! and acts out what the running turn does, in 3D (see [`crate::mascot3d`]).
//! It starts at the right end.
//!
//! An act that travels (it jogs, it rides a train or a skateboard) really
//! moves the mascot along the edge: the stage picks a side with room, and
//! the mascot goes there at the act's pace. The act shows only the gait; no
//! ground runs by under it. An act that goes right plays in a mirror to go
//! left. When the
//! mascot gets there, or when another act takes over, it stops and stays at
//! that spot until the next trip. Without room, the act plays in place.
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
//! The stage is its own view, mounted cached and as wide as the composer:
//! the shared clock redraws only the stage, which moves the mascot's frame
//! inside itself. It has no hitbox, so the transcript under it keeps its
//! clicks.
use crate::mascot3d::{self, Scene, acts::State};
use gpui::{
    Bounds, Context, Hsla, Pixels, Render, Window, canvas, div, point, prelude::*, px, size,
};
use monocode_core::tool::ToolCall;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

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
/// The space between the mascot's frame and either end of the composer, in
/// window pixels. At home, the frame is this far from the right end.
const RIGHT: f32 = 12.;
/// The mascot's frame, in window pixels.
const FRAME_W: f32 = mascot3d::WIDTH as f32 * CELL;
const FRAME_H: f32 = mascot3d::HEIGHT as f32 * CELL;
/// The shortest trip, in window pixels. With less room on both sides, a
/// travel act plays in place.
const MIN_TRIP: f64 = 64.;
/// The longest trip, in seconds.
const MAX_TRIP: f64 = 10.;

/// What the stage should show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cue {
    /// A turn runs, doing this.
    Live(State),
    /// No turn runs; the last one failed or not.
    Ended { failed: bool },
    /// No turn runs, and a dictation just ended: its words stay or not.
    Heard { kept: bool },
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
    /// The act before it, which it flows out of (its state, act and start,
    /// and whether it played in a mirror).
    from: Option<(State, usize, f64, bool)>,
    /// The trip that a travel act makes along the composer.
    trip: Option<Trip>,
}

/// A trip along the composer's top edge. A spot is the mascot's distance
/// left of its home at the right end, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Trip {
    from: f64,
    to: f64,
    /// Window pixels a second.
    speed: f64,
}

impl Trip {
    /// How long it takes, in seconds.
    fn length(&self) -> f64 {
        (self.to - self.from).abs() / self.speed
    }

    /// Where the mascot is `age` seconds into it.
    fn at(&self, age: f64) -> f64 {
        let gone = (self.speed * age.max(0.)).min((self.to - self.from).abs());
        self.from + gone * (self.to - self.from).signum()
    }

    /// It goes left: the act goes right, so it plays in a mirror.
    fn leftward(&self) -> bool {
        self.to > self.from
    }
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
    /// Where the mascot stands between trips: window pixels left of home.
    spot: f64,
    /// The composer's width, from the last paint (0 until then).
    width: Rc<Cell<f32>>,
    /// The dictation's voice, while one listens: the waves grow with it.
    meter: Option<Rc<crate::voice::ui::Meter>>,
    /// When the voice was last loud, for the head tilt in a silence.
    loud_at: Cell<f64>,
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
            spot: 0.,
            width: Rc::new(Cell::new(0.)),
            meter: None,
            loud_at: Cell::new(0.),
        }
    }

    /// Takes the voice of the dictation that listens, or none.
    pub(crate) fn set_meter(&mut self, meter: Option<Rc<crate::voice::ui::Meter>>) {
        self.meter = meter;
    }

    /// The bounds the stage takes on the composer box: the mascot's ground
    /// on the box's top edge, from one end of the box to the other, so the
    /// mascot can travel along it. The props reach around the mascot, so
    /// the stage is taller than the mascot.
    pub(crate) fn placement() -> gpui::StyleRefinement {
        gpui::StyleRefinement::default()
            .absolute()
            .left(px(0.))
            .right(px(0.))
            .top(px(-mascot3d::GROUND as f32 * CELL))
            .h(px(FRAME_H))
    }

    /// The farthest spot from home: the frame `RIGHT` from the left end.
    fn track(&self) -> f64 {
        (self.width.get() - 2. * RIGHT - FRAME_W).max(0.) as f64
    }

    /// Where the mascot is at `now`: on its trip, or at its spot.
    fn spot_at(&self, now: f64) -> f64 {
        self.play
            .and_then(|play| Some(play.trip?.at(now - play.since)))
            .unwrap_or(self.spot)
    }

    /// Where the mascot's frame stands at `now`, in window pixels left of
    /// home: on the track, on whole stage pixels.
    fn position(&self, now: f64) -> f32 {
        let spot = self.spot_at(now).clamp(0., self.track()) as f32;
        (spot / CELL).round() * CELL
    }

    /// The trip that act `act` of `state` makes from the mascot's spot, if
    /// it travels and there is room. It goes to a side with room (either
    /// one at random when both have it), at least half the way to its end.
    fn plan(&mut self, state: State, act: usize) -> Option<Trip> {
        let figure = mascot3d::figure(self.look.0);
        let pace = (state.acts()[act].play)(0., &figure).pace;
        if pace <= 0. {
            return None;
        }
        let speed = pace * SPEED * CELL as f64;
        let track = self.track();
        let ways: Vec<(f64, f64)> = [(1., track - self.spot), (-1., self.spot)]
            .into_iter()
            .filter(|&(_, room)| room >= MIN_TRIP)
            .collect();
        let (way, room) = match ways.as_slice() {
            [] => return None,
            [one] => *one,
            both => both[(self.random() % 2) as usize],
        };
        let far = room.min(speed * MAX_TRIP);
        let share = 0.5 + 0.5 * (self.random() % 1000) as f64 / 999.;
        let distance = (far * share).clamp(MIN_TRIP.min(far), far);
        Some(Trip {
            from: self.spot,
            to: self.spot + way * distance,
            speed,
        })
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

    /// The next act of `state` on stage.
    fn start(&mut self, state: State, now: f64, entrance: bool, ending: bool) {
        let act = self.deal(state);
        self.begin(state, act, now, entrance, ending);
    }

    /// Act `act` of `state` on stage. Unless the mascot pops in, the new
    /// act flows out of the one on stage. A trip on the way stops where the
    /// mascot is, and a travel act plans the next one.
    fn begin(&mut self, state: State, act: usize, now: f64, entrance: bool, ending: bool) {
        self.spot = self.spot_at(now).clamp(0., self.track());
        let from = self.play.filter(|_| !entrance).map(|play| {
            let mirrored = play.trip.is_some_and(|trip| trip.leftward());
            (play.state, play.act, play.since, mirrored)
        });
        let trip = if ending { None } else { self.plan(state, act) };
        self.play = Some(Play {
            state,
            act,
            since: now,
            entrance,
            ending,
            from,
            trip,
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
        // A travel act ends when the mascot gets there: it does not run on
        // the spot.
        let arrived = play.trip.is_some_and(|trip| age >= trip.length());
        match self.cue {
            // A new turn begins while the last one's ending plays. After a
            // dictation's nod the mascot is still there, so it flows on.
            Cue::Live(state) if play.ending => {
                self.start(state, now, play.state != State::Heard, false)
            }
            Cue::Live(state) if state != play.state => {
                // It listens at once, and stops listening at once.
                let voice = state == State::Listening || play.state == State::Listening;
                if age >= DWELL || arrived || voice {
                    self.start(state, now, false, false);
                }
            }
            // The same state: the next act of its deck, after a while.
            Cue::Live(state) => {
                if arrived || (play.trip.is_none() && age >= hold(lap)) {
                    self.start(state, now, false, false);
                }
            }
            Cue::Ended { failed } if !play.ending => {
                if age >= END_WAIT || arrived {
                    let state = if failed { State::Error } else { State::Done };
                    self.start(state, now, false, true);
                }
            }
            // A dictation ends: a nod or a shrug, at once.
            Cue::Heard { kept } if !play.ending => {
                self.begin(State::Heard, if kept { 0 } else { 1 }, now, false, true);
            }
            // The ending plays once, then the stage is empty.
            Cue::Ended { .. } | Cue::Heard { .. } => {
                if age >= lap {
                    self.play = None;
                }
            }
        }
    }

    /// A listening scene with the voice: the waves grow with it, the mascot
    /// bobs to it, and in a silence it tilts its head.
    fn hear(&self, scene: &mut Scene, level: f32, now: f64, since: f64) {
        let level = level as f64;
        for item in &mut scene.items {
            if mascot3d::acts::is_wave(item.prop) {
                item.size *= 0.35 + 0.9 * level;
            }
        }
        scene.pose.y -= 1.5 * level;
        if level > 0.12 {
            self.loud_at.set(now);
        }
        let quiet = now - self.loud_at.get().max(since);
        scene.pose.roll += 0.16 * mascot3d::acts::ease((quiet - 1.5) / 1.);
    }

    /// The scene on stage at `now`.
    fn scene(&self, now: f64) -> Option<Scene> {
        let play = self.play?;
        let act = &play.state.acts()[play.act];
        let age = (now - play.since).max(0.);
        let figure = mascot3d::figure(self.look.0);
        // An act's moment at `now`; its clock runs faster than the window's.
        let at = |state: State, act: usize, since: f64, mirrored: bool| {
            let act = &state.acts()[act];
            let scene = (act.play)(
                ((now - since).max(0.) * SPEED).rem_euclid(act.length),
                &figure,
            );
            if mirrored { scene.mirrored() } else { scene }
        };
        let mirrored = play.trip.is_some_and(|trip| trip.leftward());
        let mut scene = at(play.state, play.act, play.since, mirrored);
        if let Some((state, act, since, mirrored)) = play.from
            && age < BLEND
        {
            let e = mascot3d::acts::ease(age / BLEND);
            scene = mascot3d::blend(&at(state, act, since, mirrored), &scene, e);
        }
        if play.state == State::Listening
            && let Some(meter) = &self.meter
        {
            self.hear(&mut scene, meter.level.get(), now, play.since);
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
                    trip: None,
                }),
                (Cue::Ended { .. } | Cue::Heard { .. }, _) => None,
            };
            0.
        } else {
            let now = crate::pulse::elapsed(cx).as_secs_f64();
            self.advance(now);
            now
        };
        let Some(scene) = self.scene(now) else {
            return div().size_full().into_any_element();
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
        let width = self.width.clone();
        div()
            .size_full()
            .relative()
            // Learns the composer's width, for the trips.
            .child(
                canvas(
                    move |bounds, _, _| width.set(bounds.size.width.as_f32()),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right(px(RIGHT + self.position(now)))
                    .w(px(FRAME_W))
                    .h(px(FRAME_H))
                    .debug_selector(move || format!("mascot-stage-{state}"))
                    .child(
                        div()
                            .size_full()
                            .debug_selector(move || format!("mascot-act-{act}"))
                            .child(draw(frame)),
                    ),
            )
            .into_any_element()
    }
}

/// A canvas that paints `frame`, one stage pixel a `CELL`.
fn draw(frame: mascot3d::Frame) -> impl IntoElement {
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
    .size_full()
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
impl MascotStage {
    /// Puts act `name` of `state` on stage now, as if the deck dealt it.
    pub(crate) fn play_act(&mut self, state: State, name: &str, cx: &mut gpui::App) {
        let act = state
            .acts()
            .iter()
            .position(|act| act.name == name)
            .expect("the act exists");
        let now = crate::pulse::elapsed(cx).as_secs_f64();
        self.begin(state, act, now, false, false);
    }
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

    /// The index of the running act `name`.
    fn running(name: &str) -> usize {
        State::Running
            .acts()
            .iter()
            .position(|act| act.name == name)
            .expect("the act exists")
    }

    /// A stage on a composer `width` window pixels wide, the mascot `spot`
    /// pixels left of home, while the turn runs commands.
    fn composer(width: f32, spot: f64) -> MascotStage {
        let mut stage = MascotStage::new(("dino", 0x22c55e));
        stage.width.set(width);
        stage.spot = spot;
        stage.cue = Cue::Live(State::Running);
        stage
    }

    #[test]
    fn a_jog_runs_the_mascot_along_the_composer_and_it_stays_where_it_gets() {
        let mut stage = composer(800., 0.);
        stage.begin(State::Running, running("jogging"), 0., false, false);
        let trip = stage.play.and_then(|p| p.trip).expect("the jog travels");
        // From home at the right end, the only room is to the left.
        assert!(trip.leftward());
        assert!(trip.to - trip.from >= MIN_TRIP && trip.to <= stage.track());
        // It runs at the jog's pace: 64 stage pixels a second of the act,
        // at 1.5 times its speed, half a window pixel each.
        assert_eq!(trip.speed, 48.);
        assert_eq!(stage.spot_at(1.), 48.);
        // The jog runs right, so it plays in a mirror to run left.
        let scene = stage.scene(1.).expect("on stage");
        assert!(scene.pose.yaw < 0., "it faces left: {}", scene.pose.yaw);
        // It gets there, stops, and the next act plays at that spot.
        let there = trip.length();
        stage.advance(there - 0.01);
        assert_eq!(stage.play.map(|p| p.act), Some(running("jogging")));
        stage.advance(there + 0.01);
        assert_ne!(stage.play.map(|p| p.act), Some(running("jogging")));
        assert_eq!(stage.spot, trip.to);
        let next = stage.play.expect("the turn still runs");
        if next.trip.is_none() {
            assert_eq!(stage.spot_at(there + 5.), trip.to, "it stays");
        }
    }

    #[test]
    fn a_trip_cut_short_stops_where_the_mascot_is() {
        let mut stage = composer(800., 0.);
        stage.begin(State::Running, running("steam train"), 0., false, false);
        let trip = stage.play.and_then(|p| p.trip).expect("the train travels");
        assert!(trip.length() > DWELL);
        // The AI searches: after a moment, the train stops and the mascot
        // searches where it is. (No searching act travels.)
        stage.cue = Cue::Live(State::Searching);
        stage.advance(DWELL);
        assert_eq!(stage.play.map(|p| p.state), Some(State::Searching));
        assert_eq!(stage.spot, trip.at(DWELL));
        assert_eq!(stage.spot_at(DWELL + 5.), trip.at(DWELL));
        // The turn ends there, and the next one starts there.
        stage.cue = Cue::Ended { failed: false };
        stage.advance(DWELL + 10.);
        stage.advance(DWELL + 20.);
        assert!(stage.play.is_none());
        stage.cue = Cue::Live(State::Thinking);
        stage.advance(DWELL + 30.);
        assert_eq!(stage.position(DWELL + 30.), trip.at(DWELL) as f32);
    }

    #[test]
    fn a_trip_goes_to_a_side_with_room() {
        // At the left end, the jog goes right, with no mirror.
        let mut stage = composer(400., 300.);
        let track = stage.track();
        stage.spot = track;
        stage.begin(State::Running, running("jogging"), 0., false, false);
        let trip = stage.play.and_then(|p| p.trip).expect("the jog travels");
        assert!(!trip.leftward() && trip.to >= 0.);
        assert!(stage.scene(1.).expect("on stage").pose.yaw > 0.);
        // In the middle, either way, each time at least half the way to
        // the end.
        let mut ways = (false, false);
        for k in 0..40 {
            let mut stage = composer(800., 0.);
            stage.seed = 2 * k + 1;
            stage.spot = stage.track() / 2.;
            stage.begin(State::Running, running("jogging"), 0., false, false);
            let trip = stage.play.and_then(|p| p.trip).expect("the jog travels");
            let room = if trip.leftward() {
                stage.track() - trip.from
            } else {
                trip.from
            };
            assert!((trip.to - trip.from).abs() >= room / 2. - 1e-9);
            if trip.leftward() {
                ways.0 = true;
            } else {
                ways.1 = true;
            }
        }
        assert_eq!(ways, (true, true));
        // A narrow composer has no room: the jog plays in place, facing
        // right.
        let mut stage = composer(120., 0.);
        assert!(stage.track() < MIN_TRIP);
        stage.begin(State::Running, running("jogging"), 0., false, false);
        assert_eq!(stage.play.and_then(|p| p.trip), None);
        assert!(stage.scene(1.).expect("on stage").pose.yaw > 0.);
    }

    #[test]
    fn the_movement_acts_travel_along_the_composer() {
        let figure = mascot3d::figure("cat");
        let moving: Vec<(State, usize)> = State::ALL
            .into_iter()
            .flat_map(|state| (0..state.acts().len()).map(move |act| (state, act)))
            .filter(|&(state, act)| (state.acts()[act].play)(0., &figure).pace > 0.)
            .collect();
        let names: Vec<&str> = moving
            .iter()
            .map(|&(state, act)| state.acts()[act].name)
            .collect();
        assert_eq!(
            names,
            [
                "walk and read",
                "jogging",
                "steam train",
                "skateboard",
                "courier"
            ]
        );
        for (state, act) in moving {
            let mut stage = composer(800., 0.);
            stage.cue = Cue::Live(state);
            stage.begin(state, act, 0., false, false);
            let trip = stage.play.and_then(|p| p.trip);
            assert!(
                trip.is_some_and(|trip| trip.leftward()),
                "{} goes left from home",
                state.acts()[act].name
            );
        }
    }

    #[test]
    fn the_mascot_listens_at_once_and_nods_once_after() {
        let mut stage = MascotStage::new(("cat", 0xef8c39));
        stage.cue = Cue::Live(State::Thinking);
        stage.advance(0.);
        // A dictation starts mid-thought: no dwell before it listens.
        stage.cue = Cue::Live(State::Listening);
        stage.advance(0.2);
        let play = stage.play.expect("on stage");
        assert_eq!((play.state, play.entrance), (State::Listening, false));
        // It ends with its words kept: one nod, then the stage is empty.
        stage.cue = Cue::Heard { kept: true };
        stage.advance(1.);
        let play = stage.play.expect("it nods");
        assert_eq!((play.state, play.act, play.ending), (State::Heard, 0, true));
        let lap = State::Heard.acts()[0].length / SPEED;
        stage.advance(1. + lap + 0.01);
        assert!(stage.play.is_none());
        // A cancel shrugs.
        stage.cue = Cue::Live(State::Listening);
        stage.advance(5.);
        stage.cue = Cue::Heard { kept: false };
        stage.advance(5.5);
        assert_eq!(stage.play.map(|p| p.act), Some(1));
    }

    #[test]
    fn a_turn_after_the_nod_flows_on_without_a_pop() {
        let mut stage = MascotStage::new(("cat", 0xef8c39));
        stage.cue = Cue::Live(State::Listening);
        stage.advance(0.);
        stage.cue = Cue::Heard { kept: true };
        stage.advance(1.);
        // The user sends: a turn starts while the mascot nods.
        stage.cue = Cue::Live(State::Thinking);
        stage.advance(1.1);
        let play = stage.play.expect("on stage");
        assert_eq!((play.state, play.entrance), (State::Thinking, false));
    }

    #[test]
    fn the_sound_waves_grow_with_the_voice() {
        let size = |level: f32| {
            let mut stage = MascotStage::new(("ghost", 0x7c5cff));
            stage.cue = Cue::Live(State::Listening);
            stage.advance(0.);
            let headphones = State::Listening
                .acts()
                .iter()
                .position(|act| act.name == "headphones")
                .unwrap();
            let play = stage.play.unwrap();
            stage.play = Some(Play {
                act: headphones,
                entrance: false,
                ..play
            });
            let meter = std::rc::Rc::new(crate::voice::ui::Meter::default());
            meter.level.set(level);
            stage.set_meter(Some(meter));
            let scene = stage.scene(0.5).expect("on stage");
            scene
                .items
                .iter()
                .filter(|item| mascot3d::acts::is_wave(item.prop))
                .map(|item| item.size)
                .sum::<f64>()
        };
        assert!(size(1.) > size(0.) * 2., "loud waves are larger");
        assert!(size(0.) > 0., "quiet waves still show");
    }

    #[test]
    fn an_act_that_stays_does_not_travel() {
        let mut stage = composer(800., 100.);
        stage.begin(State::Running, running("terminal"), 0., false, false);
        assert_eq!(stage.play.and_then(|p| p.trip), None);
        assert_eq!(stage.spot_at(5.), 100.);
    }

    #[test]
    fn the_mascot_stays_on_a_composer_that_gets_narrower() {
        let stage = composer(800., 600.);
        assert_eq!(stage.position(0.), 600.);
        stage.width.set(400.);
        assert_eq!(stage.position(0.), stage.track() as f32);
        assert!(stage.position(0.) + FRAME_W + 2. * RIGHT <= 400.);
    }
}
