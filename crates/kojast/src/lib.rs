//! Kojast: walk a folder tree into an index, keep it equal to the disk, save it,
//! load it, and search it by name.
//!
//! What the index must hold is defined in `docs/matches.md`. The engine answers from
//! a map of paths. The compact index (`blocks`) and the pool are in the crate and
//! checked against that map, and the engine does not use them yet.

mod answer;
mod ask;
mod blocks;
mod channel;
mod console;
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
mod pool;
mod protocol;
mod serve;
mod store;
mod threads;
mod view;
mod walk;
mod watch;

pub use answer::{Hints, OUTPUT_BUFFER, Query, search};
pub use ask::{Asked, NotAnswered, ask};
pub use error::Error;
pub use index::{Entry, Index, Kind, Problem, Row, unix_seconds};
pub use protocol::{
    Answer, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Found, Problems, Reason, Reply, Sort,
    State, Status, Taken, Trust, error_in,
};
pub use serve::{Bounds, Service, service_folder};
pub use view::View;
pub use walk::walk;
pub use watch::{watch, watch_and_serve};
