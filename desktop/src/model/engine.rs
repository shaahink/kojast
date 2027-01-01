//! What the engine said of itself: whether there is one, which, its status, and what the
//! window works out between two answers to `status`.

use std::time::{Duration, Instant};

use crate::engine::{Seen, link};
use crate::health::Losses;

/// Where the window is with its engine.
#[derive(Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// No folder was named yet.
    #[default]
    Asking,
    /// An engine is being found or started.
    Connecting,
    /// An engine answers.
    Running,
    /// There is none, and this is why.
    Ended(String),
}

impl Phase {
    /// An engine answers or is on its way: there is a list, or there will be.
    pub fn has_engine(&self) -> bool {
        matches!(self, Phase::Connecting | Phase::Running)
    }
}

/// What the window works out between two answers to `status`.
#[derive(Default)]
pub struct Health {
    /// The entries and the moment of the status before, for the rate of the scan.
    pub before: Option<(u64, Instant)>,
    /// Entries a second, while the first scan runs.
    pub rate: Option<u64>,
    /// The losses of events, and how long the engine took to recover.
    pub losses: Losses,
    /// How much of one processor the engine used between the last two.
    pub engine_share: Option<(Duration, Duration)>,
    /// The same of the window.
    pub window_share: Option<(Duration, Duration)>,
}

/// What the engine said of itself.
#[derive(Default)]
pub struct Engine {
    /// Whether there is one.
    pub phase: Phase,
    /// Which engine answers.
    pub which: Option<link::Engine>,
    /// Its last answer to `status`.
    pub seen: Option<Box<Seen>>,
    /// What was worked out from its answers.
    pub health: Health,
    /// It ended while rows of it were shown.
    pub lost_rows: bool,
    /// Every path of its problems was asked for.
    pub names_all_problems: bool,
}
