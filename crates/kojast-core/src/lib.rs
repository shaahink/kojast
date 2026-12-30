//! The part of Kojast that decides and touches nothing: the index, the search in it, and
//! the rules about what is newer than what. It reads no file and no clock, starts no
//! thread and prints nothing; `kojast` does all that and gives it what it needs.
//!
//! It is made for `kojast` alone. What other programs use is exported there.
#![forbid(unsafe_code)]

pub mod blocks;
pub mod exact_path;
pub mod fault;
mod index;
pub mod live;
mod search;
mod view;
mod words;

pub use index::{Entry, Index, Kind, Problem, Row};
pub use search::{Found, Matches, Query, Sort, search};
pub use view::View;
pub use words::TooManyWords;
