//! Kojast: walk a folder tree into an index, keep it equal to the disk, save it,
//! load it, and search it by name.
//!
//! What the index must hold is defined in `docs/matches.md`. The index, the search in it and
//! the rules that keep it true are in `kojast-core`. The entries are in the compact index there,
//! `Blocks`; in shadow mode (`shadow.rs`, for the checks only) also in a map of paths, which
//! they are compared with.

mod answer;
mod channel;
mod client;
mod console;
#[cfg(feature = "counts")]
mod counts;
#[cfg(test)]
#[path = "../tests/denied/mod.rs"]
mod denied;
mod engine;
mod error;
mod feed;
mod lister;
mod misleading;
mod pool;
mod protocol;
mod questions;
mod serve;
#[cfg(feature = "shadow-mode")]
mod shadow;
mod snapshot;
mod store;
mod threads;
#[cfg(test)]
mod timing;
mod walk;
mod watch;

pub use answer::{Hints, OUTPUT_BUFFER, search, status, status_text};
pub use client::{Answered, Client, Only, Question, Refused, Unanswered, Why};
pub use error::Error;
pub use kojast_core::{
    Entry, Hits, HowRead, Index, Kind, Misfit, NotBuilt, Problem, Query, Row, Sort, TooManyWords,
    Unread, View,
};
pub use protocol::{
    Answer, Code, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Hello, PROTOCOL, Problems, Reason,
    Reply, Report, State, Status, Taken, Trust,
};
pub use serve::{Bounds, Service, service_folder};
pub use store::{SavedIndex, load, save};
pub use walk::{unix_seconds, walk};
pub use watch::{watch, watch_and_serve};

/// What a program that uses the library cannot write; read by `cargo test` alone.
#[cfg(doctest)]
#[doc = include_str!("../tests/closed.md")]
struct Closed;

/// What a question can say by its methods; read by `cargo test` alone.
#[cfg(doctest)]
#[doc = include_str!("../tests/question.md")]
struct Asked;
