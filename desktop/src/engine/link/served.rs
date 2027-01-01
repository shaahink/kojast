//! An engine that serves, asked through the library's typed client. That makes a connection
//! for each question, checks first that the engine belongs to this user, starts no thread,
//! and gives a question up at its deadline.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use kojast::{Client, Question, Reply, Report, Unanswered, Why};

use super::{Answer, Asks, Lost, Own};
use crate::engine::Refusal;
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
            (Why::Refused(refused), _) => Lost::Refused(Refusal {
                why: refused.words().into(),
                code: refused.code(),
            }),
            (why, Some(own)) if own.has_ended() => Lost::Ended(own.ended(&why.to_string())),
            (why @ Why::NoEngine { .. }, Some(own)) => Lost::Ended(own.ended(&why.to_string())),
            (Why::NoEngine { .. }, None) => Lost::Ended(format!(
                "The engine that served {} is gone; it was not started by this window.",
                format::quoted(&self.root)
            )),
            (why, _) => Lost::NotNow(why.to_string()),
        }
    }
}

impl Asks for Served {
    fn search(&mut self, question: &Question) -> Result<Answer<Reply>, Lost> {
        let answered = self
            .client
            .search(question)
            .map_err(|why| self.lost(&why))?;
        let came = Instant::now();
        let holds = answered.read().map_err(|why| self.lost(&why))?;
        let bytes = answered.line().len();
        Ok(Answer { holds, bytes, came })
    }

    fn status(&mut self, problems: usize) -> Result<Answer<Report>, Lost> {
        let answered = self.client.status(problems);
        let answered = answered.map_err(|why| self.lost(&why))?;
        let came = Instant::now();
        // An engine whose status cannot be read is of no use to the window.
        let holds = answered
            .read()
            .map_err(|why| Lost::Ended(format!("The engine's status cannot be used: {why}.")))?;
        let bytes = answered.line().len();
        Ok(Answer { holds, bytes, came })
    }

    fn usage(&self) -> Option<Usage> {
        // Dropped: why the system does not say. Then it is shown as unknown.
        self.probe.as_ref()?.usage().ok()
    }
}
