//! An engine that serves: one that somebody started with `kojast watch --serve`, asked
//! through the library, which makes a connection for each question and checks first that
//! the engine belongs to this user. The window leaves it running.

use std::path::PathBuf;
use std::time::Duration;

use kojast::NotAnswered;

use super::Lost;
use crate::format;

/// An engine that somebody else started and that serves its root.
pub struct Served {
    /// Where the engines of this user are found.
    pub(super) folder: PathBuf,
    pub(super) root: PathBuf,
}

impl Served {
    /// Asks one line through the library, which waits `patience` at the most.
    pub(super) fn ask(&self, line: &str, patience: Duration) -> Result<Vec<u8>, Lost> {
        let asked = kojast::ask(&self.folder, Some(&self.root), line, patience);
        asked.answer.map_err(|why| match why {
            NotAnswered::NoEngine { .. } => Lost::Ended(format!(
                "The engine that served {} is gone; it was not started by this window.",
                format::quoted(&self.root)
            )),
            why => Lost::NotNow(why.to_string()),
        })
    }
}
