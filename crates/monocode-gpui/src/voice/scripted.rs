//! A scripted engine for tests: each dictation's ear waits in a list on the
//! test's thread, so the test says what it hears and sees what the
//! composer asked of it.
use super::{Ear, Engine, Heard, Listening, Options, Problem};
use std::cell::RefCell;
use std::rc::Rc;

/// One scripted dictation.
#[derive(Clone)]
pub(crate) struct Script {
    pub tx: async_channel::Sender<Heard>,
    pub options: Options,
    /// What the composer asked: "stop", "cancel", "resume".
    pub asked: Rc<RefCell<Vec<&'static str>>>,
}

impl Script {
    pub(crate) fn hear(&self, heard: Heard) {
        self.tx.try_send(heard).expect("the composer listens");
    }
    pub(crate) fn words(&self, text: &str, last: bool) {
        self.hear(Heard::Words {
            text: text.into(),
            last,
        });
    }
    pub(crate) fn asked(&self) -> Vec<&'static str> {
        self.asked.borrow().clone()
    }
}

thread_local! {
    static SCRIPTS: RefCell<Vec<Script>> = const { RefCell::new(Vec::new()) };
    static REFUSAL: RefCell<Option<Problem>> = const { RefCell::new(None) };
    static ASKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct ScriptedEar {
    asked: Rc<RefCell<Vec<&'static str>>>,
}

impl Ear for ScriptedEar {
    fn stop(&mut self) {
        self.asked.borrow_mut().push("stop");
    }
    fn cancel(&mut self) {
        self.asked.borrow_mut().push("cancel");
    }
    fn resume(&mut self) {
        self.asked.borrow_mut().push("resume");
    }
}

fn listen(options: Options) -> Result<Listening, Problem> {
    if let Some(problem) = REFUSAL.with(|r| r.borrow_mut().take()) {
        return Err(problem);
    }
    let (tx, heard) = async_channel::unbounded();
    let asked = Rc::new(RefCell::new(Vec::new()));
    SCRIPTS.with(|s| {
        s.borrow_mut().push(Script {
            tx,
            options,
            asked: asked.clone(),
        })
    });
    Ok(Listening {
        ear: Box::new(ScriptedEar { asked }),
        heard,
        asking: ASKING.with(|a| a.replace(false)),
    })
}

/// The scripted engine.
pub(crate) fn engine() -> Engine {
    SCRIPTS.with(|s| s.borrow_mut().clear());
    Engine {
        available: || true,
        listen,
    }
}

/// The latest dictation.
pub(crate) fn last() -> Script {
    SCRIPTS.with(|s| s.borrow().last().cloned().expect("a dictation started"))
}

/// The next dictation waits for the user to answer a permission prompt.
pub(crate) fn ask_first() {
    ASKING.with(|a| a.set(true));
}

/// The next dictation fails to start with `problem`.
pub(crate) fn refuse(problem: Problem) {
    REFUSAL.with(|r| *r.borrow_mut() = Some(problem));
}
