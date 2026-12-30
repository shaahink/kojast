//! Faults that a test switches on, to show that the model check sees a wrong index. The
//! places where they are made are under `#[cfg(test)]` too: no program is built with one.

use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// An entry put in is one less deep than it is.
    WrongDepth,
    /// A match may begin in one name and end in the next.
    MatchAcrossNames,
    /// A full block is split one entry too late.
    SplitElsewhere,
    /// One upper-case letter of a name is lost.
    CapitalLost,
    /// A listing removes a name that an event has touched since.
    TouchedIsRemoved,
}

thread_local! {
    /// For this thread alone: tests run side by side. The search does all on the thread
    /// that asks (`search::Caller`).
    static ON: Cell<Option<Fault>> = const { Cell::new(None) };
}

pub fn is_on(fault: Fault) -> bool {
    ON.get() == Some(fault)
}

/// Runs `run` with the fault on.
pub fn with<T>(fault: Fault, run: impl FnOnce() -> T) -> T {
    ON.set(Some(fault));
    let result = run();
    ON.set(None);
    result
}
