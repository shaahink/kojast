//! The typed client: how a program asks a running engine without writing or reading a line
//! itself. `kojast search` and `kojast status` ask through it.
//!
//! A [`Client`] is kept for as long as a program likes. It holds no connection: an engine
//! answers one question for each connection, so each question makes its own.

use std::fmt;
use std::marker::PhantomData;
use std::path::PathBuf;
use std::time::Duration;

use kojast_core::{Query, Sort, View};

use crate::protocol::{
    Code, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Hello, Reply, Report, SearchRequest,
};

/// Asks the engines that are found in one folder.
#[derive(Clone, Debug)]
pub struct Client {
    folder: PathBuf,
    root: Option<PathBuf>,
    give_up: Duration,
}

impl Client {
    /// For the engines found in `folder`: [`service_folder`](crate::service_folder) has those
    /// of this user. Each question gives up after `give_up`, counted from its beginning to the
    /// last byte of its answer.
    pub fn new(folder: impl Into<PathBuf>, give_up: Duration) -> Self {
        Client {
            folder: folder.into(),
            root: None,
            give_up,
        }
    }

    /// Asks the engine of this root, written in any way that leads to the same folder.
    /// Without it the only engine that runs is asked.
    #[must_use]
    pub fn root(mut self, root: impl Into<PathBuf>) -> Self {
        self.root = Some(root.into());
        self
    }

    /// Searches.
    pub fn search(&self, question: &Question) -> Result<Answered<Reply>, Unanswered> {
        Err(self.not_built(&format!("{question:?}")))
    }

    /// Asks how the index stands. Each list of problems names `problems` paths at the most, 0
    /// for all.
    pub fn status(&self, problems: usize) -> Result<Answered<Report>, Unanswered> {
        Err(self.not_built(&format!("the status, {problems} problems")))
    }

    fn not_built(&self, asked: &str) -> Unanswered {
        let Client {
            folder,
            root,
            give_up,
        } = self;
        let why = format!("not built: {asked} of {root:?} in {folder:?} within {give_up:?}");
        Unanswered {
            why: Why::Failed(why),
            passed_over: Vec::new(),
        }
    }
}

fn not_built() -> Unanswered {
    Unanswered {
        why: Why::Failed("not built".into()),
        passed_over: Vec::new(),
    }
}

/// What to search for, and how much of it to send. Made with [`Question::new`] and changed by
/// its methods, so that a program still compiles when a question can say more.
#[derive(Clone, Debug)]
pub struct Question(SearchRequest);

impl Question {
    /// For `text`, as a person types it. What a text can say: `docs/matches.md`. The first
    /// [`DEFAULT_LIMIT`] rows by path, in the view [`DEFAULT_VIEW`], with
    /// [`DEFAULT_PROBLEMS`] paths in each list of problems.
    pub fn new(text: impl Into<String>) -> Self {
        Question(SearchRequest {
            search: text.into(),
            limit: DEFAULT_LIMIT,
            view: DEFAULT_VIEW,
            sort: Sort::Path,
            problems: DEFAULT_PROBLEMS,
        })
    }

    /// The most rows to send, 0 for all.
    #[must_use]
    pub fn limit(mut self, limit: usize) -> Self {
        self.0.limit = limit;
        self
    }

    /// Which matches to show.
    #[must_use]
    pub fn view(mut self, view: View) -> Self {
        self.0.view = view;
        self
    }

    /// The order of the rows.
    #[must_use]
    pub fn sort(mut self, sort: Sort) -> Self {
        self.0.sort = sort;
        self
    }

    /// The most paths to name in each list of problems, 0 for all.
    #[must_use]
    pub fn problems(mut self, problems: usize) -> Self {
        self.0.problems = problems;
        self
    }

    /// The same for [`search`](crate::search), which searches a saved index.
    pub fn query(&self) -> Query<'_> {
        (&self.0).into()
    }
}

/// What an engine answered, as it sent it. `T` is what the line holds: a [`Reply`] or a
/// [`Report`].
#[derive(Debug)]
pub struct Answered<T> {
    engine: Hello,
    line: Vec<u8>,
    passed_over: Vec<String>,
    holds: PhantomData<fn() -> T>,
}

impl<T> Answered<T> {
    /// The first line of the engine that answered.
    pub fn engine(&self) -> &Hello {
        &self.engine
    }

    /// The answer as the engine sent it: one line of JSON with its end, for a program that
    /// passes it on. It is whole, and no error.
    pub fn line(&self) -> &[u8] {
        &self.line
    }

    /// Engines that could not be looked at, and why. If no root was named, the one that was
    /// meant may be among them.
    pub fn passed_over(&self) -> &[String] {
        &self.passed_over
    }
}

impl Answered<Reply> {
    /// The answer, read. It is read when this is called, so a program that only passes the
    /// line on pays nothing for it.
    pub fn read(&self) -> Result<Reply, Unanswered> {
        Err(not_built())
    }
}

impl Answered<Report> {
    /// The answer, read; see [`Answered::<Reply>::read`].
    pub fn read(&self) -> Result<Report, Unanswered> {
        Err(not_built())
    }
}

/// A question that got no answer.
#[derive(Debug)]
pub struct Unanswered {
    why: Why,
    passed_over: Vec<String>,
}

impl Unanswered {
    /// Why there is none.
    pub fn why(&self) -> &Why {
        &self.why
    }

    /// As [`Answered::passed_over`].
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
    /// No engine runs, or none for this root.
    NoEngine {
        /// The root that was asked for, if one was.
        asked: Option<PathBuf>,
        /// The roots that are served.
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

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Why::NoEngine { asked: None, .. } => write!(f, "no engine is running"),
            Why::NoEngine {
                asked: Some(asked), ..
            } => write!(f, "no engine is running for {asked:?}"),
            Why::WhichRoot(_) => write!(f, "several engines are running"),
            Why::Refused(refused) => write!(f, "the engine could not answer: {}", refused.words),
            Why::TimedOut(why) | Why::Failed(why) => write!(f, "{why}"),
        }
    }
}

/// The error an engine gave in place of an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    words: String,
    code: Option<Code>,
}

impl Refused {
    /// The engine's words, for people. They can change from one engine to the next.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// What kind of error it is, for a program. `None` if the engine names none, or one that
    /// this program does not know.
    pub fn code(&self) -> Option<Code> {
        self.code
    }
}
