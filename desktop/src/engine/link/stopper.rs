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
    /// Made up by a test, which says whether it has ended. Nothing ends it from here.
    #[cfg(test)]
    Made(Box<dyn FnMut() -> bool + Send>),
}

impl Held {
    fn end(&mut self) {
        // Dropped: the error that it has ended already, which is what is wanted.
        match self {
            Held::Child(child) => drop(child.kill()),
            Held::Earlier(process) => drop(process.end()),
            #[cfg(test)]
            Held::Made(_) => {}
        }
    }

    fn has_ended(&mut self) -> bool {
        match self {
            Held::Child(child) => !matches!(child.try_wait(), Ok(None)),
            Held::Earlier(process) => !process.lives(),
            #[cfg(test)]
            Held::Made(has_ended) => has_ended(),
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
    /// What the window asked for last is not wanted any more.
    is_called_off: bool,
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

    /// From now on an engine is looked for, until [`Stopper::stop`]. Said before the engine
    /// before is let go of: a stop during the wait for its end is for this look.
    pub fn begin(&self) {
        let mut state = self.state();
        state.is_called_off = state.is_over;
    }

    /// Whether the window has let go since of the engine that is looked for.
    pub fn is_called_off(&self) -> bool {
        self.state().is_called_off
    }

    /// The window lets go of its engine: of one that is there, and of one that is looked for.
    /// Whether there was one.
    pub fn stop(&self) -> bool {
        self.state().is_called_off = true;
        self.end()
    }

    /// Ends the engine now, if there is one. Its channel ends with it, which whoever waits
    /// for an answer takes as its end. Whether there was one.
    pub(super) fn end(&self) -> bool {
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

    /// Ends these, each of which an earlier window started.
    pub(super) fn end_each(&self, all: impl Iterator<Item = Process>) {
        for process in all {
            self.hold(Held::Earlier(process), true);
            self.let_go();
        }
    }

    /// Waits for the engine to end, and ends it if it has not after [`TO_END`]. The lock is
    /// not held meanwhile: the thread that draws takes it in [`Stopper::stop`], and would wait
    /// for the engine's end too.
    pub fn settle(&self) {
        let until = Instant::now() + TO_END;
        // A statement of its own: the lock goes at its end.
        let held = self.state().held.take();
        let Some(mut held) = held else {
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
        self.end();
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
