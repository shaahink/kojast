//! Kojast: walk a folder tree into an index, keep it equal to the disk, save it,
//! load it, and search it by name.
//!
//! What the index must hold is defined in `docs/matches.md`. The engine answers from
//! a map of paths. The index, the search in it and the rules that keep it true are in
//! `kojast-core`, and so is the compact index (`blocks`). That and the pool are checked,
//! and the engine does not use them yet.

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
mod store;
mod threads;
#[cfg(test)]
mod timing;
mod walk;
mod watch;

pub use answer::{Hints, OUTPUT_BUFFER, request, search, status, status_text};
pub use ask::{Asked, NotAnswered, ask};
pub use error::Error;
pub use kojast_core::{Entry, Found, Index, Kind, Problem, Query, Row, Sort, View};
pub use protocol::{
    Answer, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Problems, Reason, Reply, State, Status,
    Taken, Trust, error_in,
};
pub use serve::{Bounds, Service, service_folder};
pub use store::{load, save};
pub use walk::{unix_seconds, walk};
pub use watch::{watch, watch_and_serve};
