//! The part of Kojast that decides and touches nothing: the index, the search in it, and
//! the rules about what is newer than what. It reads no file and no clock, starts no
//! thread and prints nothing; `kojast` does all that and gives it what it needs.
//!
//! It is made for `kojast` alone. What other programs use is exported there.
#![forbid(unsafe_code)]

mod below;
mod blocks;
mod entry;
pub mod exact_path;
pub mod fault;
mod index;
mod keys;
mod kinds;
pub mod live;
#[cfg(test)]
mod model;
mod problems;
mod question;
mod search;
mod view;
mod words;

pub use below::Roots;
pub use blocks::Blocks;
pub use entry::{Entry, Kind, Problem, Row};
#[cfg(any(test, feature = "shadow-mode"))]
pub use index::{Compared, Counts, Shadow};
pub use index::{Hits, Index, Misfit};
pub use problems::ProblemsByPath;
pub use question::{HowRead, NotBuilt, Unread};
pub use search::{Caller, Query, Sort, Stop, Stopped, Threads, Wanted};
pub use view::View;
pub use words::TooManyWords;
