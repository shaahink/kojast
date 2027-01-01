//! An engine that serves, asked through the library's typed client. That makes a connection
//! for each question, checks first that the engine belongs to this user, starts no thread,
//! and gives a question up at its deadline.

use std::path::{Path, PathBuf};
use std::time::Duration;

use kojast::{Answered, Client, Question, Unanswered, Why};

use super::{Asks, Lost, Own};
use crate::format;
use crate::process::{Probe, Usage};

/// The engine of one root.
pub struct Served {
    client: Client,
    /// The root as it was asked for, to name it.
    root: PathBuf,
    /// Its process, if it is Kojast's own: of any other its number is not known.
    pub(super) probe: Option<Probe>,
    /// It is a child of this window.
    pub(super) own: Option<Own>,
}

impl Served {
    /// The engine that is found in `folder` for `root`; each question waits `patience` at the
    /// most.
    pub fn new(folder: &Path, root: &Path, patience: Duration) -> Self {
        Served {
            client: Client::new(folder, patience).root(root),
            root: root.to_path_buf(),
            probe: None,
            own: None,
        }
    }

    /// What a question without an answer says of the engine. One of this window's own has
    /// ended if its process has, whatever became of the question.
    fn lost(&self, unanswered: &Unanswered) -> Lost {
        match (unanswered.why(), &self.own) {
            (why, Some(own)) if own.has_ended() => Lost::Ended(own.ended(&why.to_string())),
            (why @ Why::NoEngine { .. }, Some(own)) => Lost::Ended(own.ended(&why.to_string())),
            (Why::NoEngine { .. }, None) => Lost::Ended(format!(
                "The engine that served {} is gone; it was not started by this window.",
                format::quoted(&self.root)
            )),
            (why, _) => Lost::NotNow(why.to_string()),
        }
    }

    /// The line that the engine answered, or that of its error.
    fn line<T>(&self, answered: Result<Answered<T>, Unanswered>) -> Result<Vec<u8>, Lost> {
        answered
            .map(|answered| answered.line().to_vec())
            .or_else(|unanswered| match unanswered.why() {
                Why::Refused(refused) => Ok(refused.line().into_bytes()),
                _ => Err(self.lost(&unanswered)),
            })
    }
}

impl Asks for Served {
    fn search(&mut self, question: &Question) -> Result<Vec<u8>, Lost> {
        self.line(self.client.search(question))
    }

    fn status(&mut self, problems: usize) -> Result<Vec<u8>, Lost> {
        self.line(self.client.status(problems))
    }

    fn usage(&self) -> Option<Usage> {
        // Dropped: why the system does not say. Then it is shown as unknown.
        self.probe.as_ref()?.usage().ok()
    }
}
