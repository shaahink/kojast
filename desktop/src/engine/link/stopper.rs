//! The engine that the window may end, held so that it can be ended while the thread that
//! talks to it waits for an answer.

use std::process::Child;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::platform::process::Process;

/// How long an engine gets to end once its input has ended, or once it was ended from here.
pub const TO_END: Duration = Duration::from_secs(2);

/// An engine of Kojast's own.
pub enum Held {
    /// This window started it.
    Child(Child),
    /// An earlier window did.
    Earlier(Process),
}

impl Held {
    fn end(&mut self) {
        // Dropped: the error that it has ended already, which is what is wanted.
        match self {
            Held::Child(child) => drop(child.kill()),
            Held::Earlier(process) => drop(process.end()),
        }
    }

    fn has_ended(&mut self) -> bool {
        match self {
            Held::Child(child) => !matches!(child.try_wait(), Ok(None)),
            Held::Earlier(process) => !process.lives(),
        }
    }
}

#[derive(Default)]
struct State {
    held: Option<Held>,
    /// The one that is held was ended from here.
    is_told: bool,
    /// It goes on without the window.
    stays: bool,
    /// Kojast quits: no engine is to run any more.
    is_over: bool,
}

/// The engine that the window may end, if there is one.
#[derive(Clone, Default)]
pub struct Stopper(Arc<Mutex<State>>);

impl Stopper {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds an engine from now on, which goes on without the window or not. If Kojast has
    /// quit meanwhile it is ended at once.
    pub fn hold(&self, mut held: Held, stays: bool) {
        let mut state = self.state();
        state.stays = stays;
        state.is_told = state.is_over;
        if state.is_over {
            held.end();
        }
        state.held = Some(held);
    }

    /// Ends the engine now, if there is one. Its output ends with it, which whoever waits
    /// for an answer takes as its end.
    pub fn stop(&self) {
        let mut state = self.state();
        state.is_told = true;
        if let Some(held) = &mut state.held {
            held.end();
        }
    }

    /// Ends the engine, and every one that is started after this.
    pub fn stop_for_good(&self) {
        self.state().is_over = true;
        self.stop();
    }

    /// Whether the engine goes on though the window ends.
    pub fn stays(&self) -> bool {
        let state = self.state();
        state.stays && !state.is_told
    }

    /// Whether the engine was ended from here.
    pub fn is_told(&self) -> bool {
        self.state().is_told
    }

    /// Waits for the engine to end, and ends it if it has not after [`TO_END`].
    pub fn settle(&self) {
        let until = Instant::now() + TO_END;
        let mut state = self.state();
        let Some(mut held) = state.held.take() else {
            return;
        };
        while !held.has_ended() {
            if Instant::now() >= until {
                held.end();
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if let Held::Child(child) = &mut held {
            // Dropped: how it ended. It is waited for so that nothing of it is left behind.
            drop(child.wait());
        }
    }

    /// Lets go of the engine: one that was ended from here is waited for, so that its place
    /// is free, and any other goes on.
    pub fn let_go(&self) {
        if self.is_told() {
            self.settle();
        }
        self.state().held = None;
    }
}
