//! Why a question got no answer.

use std::fmt;
use std::path::PathBuf;

use crate::protocol::{Code, State, Status, Told};

/// A question that got no answer.
#[derive(Debug)]
pub struct Unanswered {
    why: Why,
    passed_over: Vec<String>,
}

impl Unanswered {
    pub(super) fn new(why: Why, passed_over: Vec<String>) -> Self {
        Unanswered { why, passed_over }
    }

    /// Why there is none.
    pub fn why(&self) -> &Why {
        &self.why
    }

    /// Engines that could not be looked at, and why. If no root was named, the one that was
    /// meant may be among them.
    pub fn passed_over(&self) -> &[String] {
        &self.passed_over
    }
}

impl fmt::Display for Unanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.why.fmt(f)
    }
}

impl std::error::Error for Unanswered {}

/// Why a question got no answer. As text it does not say what to do about it, nor which roots
/// are served: who shows it knows how it can be asked again.
#[derive(Debug)]
#[non_exhaustive]
pub enum Why {
    /// No engine runs, or none for this root. This is not said while it is not known: if no
    /// root was named and the only engine still starts, it is waited for until the deadline,
    /// which is then [`Why::TimedOut`]; if the folder of the engines cannot be looked at, or no
    /// root was named and all that is there is of no use (an engine of another version, a file
    /// that cannot be opened), that is [`Why::Failed`] and says why.
    NoEngine {
        /// The root that was asked for, if one was.
        asked: Option<PathBuf>,
        /// The roots that are served. An engine that has not said its root yet is not among
        /// them: [`Unanswered::passed_over`] names its file.
        served: Vec<PathBuf>,
    },
    /// No root was named, and these are served.
    WhichRoot(Vec<PathBuf>),
    /// The engine gave an error in place of an answer.
    Refused(Refused),
    /// The time for the question ran out. The engine may have been sending its answer: what
    /// had come of it is dropped, since a part of an answer is none.
    TimedOut(String),
    /// An engine is there, or may be, and this went wrong.
    Failed(String),
}

impl std::error::Error for Why {}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Why::NoEngine { asked: None, .. } => write!(f, "no engine is running"),
            Why::NoEngine {
                asked: Some(asked), ..
            } => write!(f, "no engine is running for {asked:?}"),
            Why::WhichRoot(_) => write!(f, "several engines are running"),
            Why::Refused(refused) => write!(f, "the engine could not answer: {}", refused.words()),
            Why::TimedOut(why) | Why::Failed(why) => write!(f, "{why}"),
        }
    }
}

/// The error an engine gave in place of an answer, or a saved index about a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(Told);

impl Refused {
    pub(crate) fn new(told: Told) -> Self {
        Refused(told)
    }

    /// The engine's words, for people. They can change from one engine to the next.
    pub fn words(&self) -> &str {
        &self.0.words
    }

    /// What kind of error it is, for a program. `None` if the engine names none, or one that
    /// this program does not know.
    pub fn code(&self) -> Option<Code> {
        self.0.code
    }

    /// How the index related to the disk, if the error says it: [`Code::NotInIndex`] does.
    pub fn state(&self) -> Option<State> {
        self.0.stands.map(|(state, _)| state)
    }

    /// Whether the index had everything under its root, if the error says it. With
    /// [`Status::Partial`] a folder that it does not have can still be there.
    pub fn status(&self) -> Option<Status> {
        self.0.stands.map(|(_, status)| status)
    }

    /// The error as an engine writes it, one line of JSON without its end, for a program
    /// that passes it on: the words, and what the other methods have.
    pub fn line(&self) -> String {
        self.0.line()
    }
}
