//! The part of Kojast that decides and touches nothing: the index, the search in it, and
//! the rules about what is newer than what. It reads no file and no clock, starts no
//! thread and prints nothing; `kojast` does all that and gives it what it needs.
//!
//! It is made for `kojast` alone. What other programs use is exported there.
#![forbid(unsafe_code)]

pub mod exact_path;
pub mod fault;
mod index;
pub mod live;
pub mod search;
pub mod view;

pub use index::{Entry, Index, Kind, Problem, Row};
pub use view::View;
