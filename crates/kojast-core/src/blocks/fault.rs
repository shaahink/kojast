//! Faults that a test switches on, to show that a model check sees a wrong index. The
//! places where they are made, and the counter below, are under `#[cfg(test)]` too: no program is built with one.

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
    /// A name that is kept as it is on the disk beside the text for searches has the wrong text.
    OddTextWrong,
    /// A listing removes a name that an event has touched since.
    TouchedIsRemoved,
    /// Joining two blocks loses the last entry of the first one.
    JoinLosesOne,
    /// Packing forgets how a name is written that the bits for capitals cannot restore.
    PackingDropsOddName,
    /// Only 32 bits of a size are kept.
    SizeCut,
    /// A snapshot shows a change made after it.
    SnapshotSeesChange,
    /// What the shares of a search found is put together in the wrong order.
    SharesReversed,
    /// A listing of a folder in several blocks looks only at the first of them.
    SecondBlockForgotten,
    /// What is below a folder ends one entry early.
    FolderEndsEarly,
    /// An ending is taken for one wherever in a name it stands.
    EndingAnywhere,
}

thread_local! {
    /// For this thread alone: tests run side by side. The search does all on the thread
    /// that asks (`search::Caller`).
    static ON: Cell<Option<Fault>> = const { Cell::new(None) };
    /// How often this thread has looked for the first word of a search in a block's names, or for
    /// what the view hides.
    static LOOKS: Cell<usize> = const { Cell::new(0) };
    /// How often this thread has gone over the depths of a block for the end of a folder.
    static WALKS: Cell<usize> = const { Cell::new(0) };
    /// How many names this thread has compared with the endings of a search.
    static COMPARED: Cell<usize> = const { Cell::new(0) };
    /// How many paths this thread has built for rows.
    static PATHS: Cell<usize> = const { Cell::new(0) };
}

pub fn is_on(fault: Fault) -> bool {
    ON.get() == Some(fault)
}

pub fn count_look() {
    LOOKS.set(LOOKS.get() + 1);
}

pub fn count_walk() {
    WALKS.set(WALKS.get() + 1);
}

pub fn count_compared() {
    COMPARED.set(COMPARED.get() + 1);
}

pub fn count_path() {
    PATHS.set(PATHS.get() + 1);
}

/// How many names `run` compared with endings, and how many paths it built.
pub fn compared_and_paths(run: impl FnOnce()) -> (usize, usize) {
    let before = (COMPARED.get(), PATHS.get());
    run();
    (COMPARED.get() - before.0, PATHS.get() - before.1)
}

/// How many walks over the depths of a block `run` took.
pub fn walks(run: impl FnOnce()) -> usize {
    let before = WALKS.get();
    run();
    WALKS.get() - before
}

/// How many looks `run` took.
pub fn looks(run: impl FnOnce()) -> usize {
    let before = LOOKS.get();
    run();
    LOOKS.get() - before
}

/// Runs `run` with the fault on.
pub fn with<T>(fault: Fault, run: impl FnOnce() -> T) -> T {
    ON.set(Some(fault));
    let result = run();
    ON.set(None);
    result
}
