//! The file of timings that `--timing-log` names.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// A file with one line for each list and for each time a list reached the display:
/// microseconds since 1970, what happened, and its numbers, separated by tabs. Without a
/// file nothing is written.
#[derive(Default)]
pub struct TimingLog(Option<Mutex<File>>);

impl TimingLog {
    /// Into a new file at `path`.
    pub fn create(path: &Path) -> std::io::Result<Self> {
        Ok(TimingLog(Some(Mutex::new(File::create_new(path)?))))
    }

    /// The file that the command line asks for, or one that writes nothing; or why the
    /// file cannot be made.
    pub fn at(path: Option<&Path>) -> Result<Self, String> {
        let log = path.map(TimingLog::create).transpose();
        let log = log.map_err(|e| format!("the timing log cannot be made: {e}"))?;
        Ok(log.unwrap_or_default())
    }

    /// Writes one line; `text` is made only if there is a file.
    pub fn line(&self, text: impl FnOnce() -> String) {
        let Some(file) = &self.0 else { return };
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |since| since.as_micros());
        let mut file = file.lock().unwrap_or_else(PoisonError::into_inner);
        // Dropped: the error. A measurement that cannot be written is missing from the
        // file, which whoever reads it sees; the window goes on.
        drop(writeln!(file, "{now}\t{}", text()));
    }
}
