//! The engine that the window may end, held so that it can be ended while the thread that
//! talks to it waits for an answer.

use std::path::Path;
use std::process::Child;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::started;
use crate::platform::process::Process;

/// How long an engine gets to end once it was ended from here.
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

    /// Ends the engine now, if there is one. Its channel ends with it, which whoever waits
    /// for an answer takes as its end. Whether there was one.
    pub fn stop(&self) -> bool {
        let mut state = self.state();
        state.is_told = true;
        if let Some(held) = &mut state.held {
            held.end();
        }
        state.held.is_some()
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

    /// Whether no engine runs here any more.
    pub fn has_ended(&self) -> bool {
        self.state().held.as_mut().is_none_or(Held::has_ended)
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

    /// Ends the engine before another is looked for, and waits for it, so that its place is
    /// free. The window has asked for its end already, but perhaps while that engine was on
    /// its way and nothing was held yet.
    pub fn let_go(&self) {
        self.stop();
        self.settle();
    }
}

/// Ends every engine in the `record` that Kojast started and that still runs, as Quit does
/// where no window runs any more. Says of each what became of it: `Err` of one that it could
/// not end.
pub fn end_left(record: &Path) -> Vec<Result<String, String>> {
    end_each(started::all_living(record), |process| {
        let stopper = Stopper::default();
        stopper.hold(Held::Earlier(process.clone()), true);
        stopper.let_go();
    })
}

/// Has `end` end each of these engines and looks at each after it: only one that runs no
/// more is said to have ended.
pub(super) fn end_each(
    living: Vec<(String, Process)>,
    end: impl Fn(&Process),
) -> Vec<Result<String, String>> {
    let each = living.into_iter().map(|(root, process)| {
        end(&process);
        let of = format!("the engine of {root}, process {}", process.id);
        match Process::of(process.id) {
            Ok(now) if now.as_ref() != Some(&process) => Ok(format!("ended {of}")),
            Ok(_) => Err(format!("could not end {of}: it still runs")),
            Err(e) => Err(format!("could not see what became of {of}: {e}")),
        }
    });
    each.collect()
}
