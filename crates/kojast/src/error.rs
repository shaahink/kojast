//! The one error type of the library: an operation that gave no usable result.
//! Problems with single folders or entries are not errors; they are recorded in
//! the index (see `Problem`).

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use kojast_core::{Misfit, Stopped, Unread};

/// Why an operation as a whole failed.
#[derive(Debug)]
pub enum Error {
    /// The system refused an operation on `path`.
    Io {
        /// What was being done, as in "cannot {doing} {path}".
        doing: &'static str,
        /// The file or folder concerned.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
    },
    /// The saved index at `path` could not be written or understood.
    Format {
        /// The index file.
        path: PathBuf,
        /// What is wrong with it.
        why: String,
    },
    /// A time is too far from 1970 to be counted in 64-bit seconds.
    Time,
    /// This program cannot do that on this system.
    Unsupported(&'static str),
    /// This root cannot be served to other programs, and this is why.
    Service(String),
    /// The text of the query is not searched for.
    Query(Unread),
    /// A saved index does not have the folder that the text names: which, in words.
    NotInIndex(String),
    /// The search of an index in a file was not finished.
    Search(Stopped),
    /// Something was listed that the index has no place for, so it can no longer be right.
    Misfit(Misfit),
    /// A thread could not be started or did not finish.
    Worker(String),
    /// In shadow mode: the map and the blocks are not the same.
    #[cfg(feature = "shadow-mode")]
    Differs(String),
}

impl Error {
    pub(crate) fn io(doing: &'static str, path: &Path, source: io::Error) -> Self {
        Error::Io {
            doing,
            path: path.to_path_buf(),
            source,
        }
    }
}

impl From<Misfit> for Error {
    fn from(misfit: Misfit) -> Self {
        Error::Misfit(misfit)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io {
                doing,
                path,
                source,
            } => write!(f, "cannot {doing} {path:?}: {source}"),
            Error::Format { path, why } => write!(f, "index file {path:?}: {why}"),
            Error::Time => write!(f, "a time is out of range"),
            Error::Unsupported(what) => write!(f, "{what}"),
            Error::Service(why) => write!(f, "{why}"),
            Error::Query(why) => write!(f, "{why}"),
            Error::NotInIndex(why) => {
                write!(f, "{why}; a saved index knows only the root it was given")
            }
            Error::Search(why) => write!(f, "{why}"),
            Error::Misfit(why) => write!(f, "the index cannot hold what was listed: {why}"),
            Error::Worker(why) => write!(f, "a thread failed: {why}"),
            #[cfg(feature = "shadow-mode")]
            Error::Differs(why) => write!(f, "SHADOW MODE HAS FOUND A DIFFERENCE: {why}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Format { .. }
            | Error::Time
            | Error::Unsupported(_)
            | Error::Service(_)
            | Error::Query(_)
            | Error::NotInIndex(_)
            | Error::Search(_)
            | Error::Misfit(_)
            | Error::Worker(_) => None,
            #[cfg(feature = "shadow-mode")]
            Error::Differs(_) => None,
        }
    }
}
