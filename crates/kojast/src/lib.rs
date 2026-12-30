//! Kojast: walk a folder tree into an index, keep it equal to the disk, save it,
//! load it, and search it by name.
//!
//! What the index must hold is defined in `docs/matches.md`. The index, the search in it and
//! the rules that keep it true are in `kojast-core`. The entries are in the compact index there,
//! `Blocks`; in shadow mode (`shadow.rs`, for the checks only) also in a map of paths, which
//! they are compared with.

mod answer;
mod ask;
mod channel;
mod console;
#[cfg(test)]
#[path = "../tests/denied/mod.rs"]
mod denied;
mod engine;
mod error;
mod feed;
mod inbox;
mod lister;
mod misleading;
mod pool;
mod protocol;
mod serve;
#[cfg(feature = "shadow-mode")]
mod shadow;
#[expect(dead_code, reason = "the engine does not answer from it yet")]
mod snapshot;
mod store;
mod threads;
#[cfg(test)]
mod timing;
mod walk;
mod watch;

pub use answer::{Hints, OUTPUT_BUFFER, request, search, status, status_text};
pub use ask::{Asked, NotAnswered, ask};
pub use error::Error;
pub use kojast_core::{
    Entry, Hits, Index, Kind, Misfit, Problem, Query, Row, Sort, TooManyWords, View,
};
pub use protocol::{
    Answer, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Problems, Reason, Reply, State, Status,
    Taken, Trust, error_in,
};
pub use serve::{Bounds, Service, service_folder};
pub use store::{SavedIndex, load, save};
pub use walk::{unix_seconds, walk};
pub use watch::{watch, watch_and_serve};
