//! Asking a running engine by a line of text and getting its line back: the form of 0.1.0,
//! kept for programs that were written against it. New code asks through `client.rs`, which
//! this is a thin layer over.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::client::{Why, reach};

/// Why there is no answer. As text it does not say what to do about it, nor which roots are
/// served: who shows it knows how it can be asked again.
#[derive(Debug)]
pub enum NotAnswered {
    /// None runs, or none for this root.
    NoEngine {
        /// The root that was asked for, if one was.
        asked: Option<PathBuf>,
        /// The roots that are served.
        served: Vec<PathBuf>,
    },
    /// No root was named, and these are served.
    WhichRoot(Vec<PathBuf>),
    /// An engine is there, or may be, and this went wrong.
    Failed(String),
}

impl std::fmt::Display for NotAnswered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotAnswered::NoEngine { asked: None, .. } => write!(f, "no engine is running"),
            NotAnswered::NoEngine {
                asked: Some(asked), ..
            } => write!(f, "no engine is running for {asked:?}"),
            NotAnswered::WhichRoot(_) => write!(f, "several engines are running"),
            NotAnswered::Failed(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for NotAnswered {}

impl From<Why> for NotAnswered {
    /// This form has no case of its own for a deadline or for an error line: the first is
    /// told in words, and the second is an answer here, which [`crate::error_in`] finds.
    fn from(why: Why) -> Self {
        match why {
            Why::NoEngine { asked, served } => NotAnswered::NoEngine { asked, served },
            Why::WhichRoot(roots) => NotAnswered::WhichRoot(roots),
            other => NotAnswered::Failed(other.to_string()),
        }
    }
}

/// What came of a question.
#[derive(Debug)]
pub struct Asked {
    /// The line that the engine answered, with its end.
    pub answer: Result<Vec<u8>, NotAnswered>,
    /// Engines that could not be looked at, and why. If no root was named, the one that
    /// was meant may be among them.
    pub passed_over: Vec<String>,
}

/// Sends the line `request` to the engine of `root`, or to the only one if no root is
/// named, and returns the line it answers, with its end.
///
/// The engines are looked for in `folder`. The root can be written in any way that leads
/// to the same folder. Gives up after `give_up`, and then nothing is left behind: all of it
/// is done on the thread that asks (`client/reach.rs`). As with
/// [`Client::new`](crate::Client::new), that ends every wait for an engine, and not what the
/// disk is asked: about `folder`, and about a root that is not written as it is on the disk
/// (on Windows that is the `\\?\` form, not `C:\...`).
pub fn ask(folder: &Path, root: Option<&Path>, request: &str, give_up: Duration) -> Asked {
    let until = Instant::now() + give_up;
    let mut passed_over = Vec::new();
    let answer = reach::ask(folder, root, request, until, &mut passed_over)
        .map(|(_, line)| line)
        .map_err(NotAnswered::from);
    Asked {
        answer,
        passed_over,
    }
}
