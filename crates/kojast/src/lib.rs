//! Kojast's walking skeleton: walk a folder tree into a naive index, save it,
//! load it, and search it by name.
//!
//! Built to be correct, not fast. What the index must hold is defined in
//! `docs/matches.md`. Live updates and the compact index are left out on purpose.

mod answer;
mod error;
mod exact_path;
mod index;
mod store;
mod walk;

pub use answer::{Answer, Sort, Status, search};
pub use error::Error;
pub use index::{Entry, Index, Kind, Problem, Row, unix_seconds};
pub use walk::walk;
