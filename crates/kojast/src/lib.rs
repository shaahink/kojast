//! Kojast's walking skeleton: walk a folder tree into a naive index, save it,
//! load it, and search it by name.
//!
//! Built to be correct, not fast. What the index must hold is defined in
//! `docs/matches.md`. The compact index is left out on purpose.

mod answer;
mod ask;
mod channel;
mod engine;
mod error;
mod exact_path;
mod fault;
mod feed;
mod inbox;
mod index;
mod lister;
mod live;
mod misleading;
mod serve;
mod store;
mod threads;
mod view;
mod walk;

pub use answer::{
    Answer, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Found, OUTPUT_BUFFER, Problems, Query,
    Reason, Reply, Sort, State, Status, search,
};
pub use ask::{Asked, NotAnswered, ask};
pub use engine::{watch, watch_and_serve};
pub use error::Error;
pub use index::{Entry, Index, Kind, Problem, Row, unix_seconds};
pub use serve::{Bounds, Service, service_folder};
pub use view::View;
pub use walk::walk;
