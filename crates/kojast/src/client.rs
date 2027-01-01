//! The typed client: how a program asks a running engine without writing or reading a line
//! itself. `kojast search` and `kojast status` ask through it.
//!
//! A [`Client`] is kept for as long as a program likes. It holds no connection: an engine
//! answers one question for each connection, so each question makes its own (`reach.rs`), on
//! the thread that asks and with one deadline for all of it.

use std::fmt;
use std::marker::PhantomData;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use kojast_core::{Query, Sort, View};
use serde::de::DeserializeOwned;

use crate::channel::system;
use crate::protocol::{
    Code, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Hello, Reply, Report, Request,
    SearchRequest, StatusRequest, refusal_in,
};

#[path = "client/reach.rs"]
pub(crate) mod reach;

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
        self.ask(&Request::Search(question.0.clone()))
    }

    /// Asks how the index stands. Each list of problems names `problems` paths at the most, 0
    /// for all.
    pub fn status(&self, problems: usize) -> Result<Answered<Report>, Unanswered> {
        self.ask(&Request::Status(StatusRequest::with(problems)))
    }

    /// One connection: the engine's first line, the request, and the line that answers it. An
    /// error line of the engine is no answer.
    fn ask<T>(&self, request: &Request) -> Result<Answered<T>, Unanswered> {
        let until = Instant::now() + self.give_up;
        let mut passed_over = Vec::new();
        let asked = system::this_user()
            .map_err(|e| Why::Failed(format!("who is asking? {e}")))
            .and_then(|user| {
                let (folder, root) = (&self.folder, self.root.as_deref());
                let line = request.line();
                reach::exchange(folder, root, &line, &user, until, &mut passed_over)
            })
            .and_then(|(engine, line)| refused(&line).map(|()| (engine, line)));
        match asked {
            Ok((engine, line)) => Ok(Answered {
                engine,
                line,
                passed_over,
                holds: PhantomData,
            }),
            Err(why) => Err(Unanswered { why, passed_over }),
        }
    }
}

/// An error line of the engine is no answer, whatever else it holds.
fn refused(line: &[u8]) -> Result<(), Why> {
    match refusal_in(line) {
        Ok(None) => Ok(()),
        Ok(Some((words, code))) => Err(Why::Refused(Refused { words, code })),
        Err(e) => Err(not_understood(&e)),
    }
}

fn not_understood(why: &serde_json::Error) -> Why {
    Why::Failed(format!("the engine's answer is not understood: {why}"))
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

impl<T: DeserializeOwned> Answered<T> {
    fn read_as(&self) -> Result<T, Unanswered> {
        serde_json::from_slice(&self.line).map_err(|e| Unanswered {
            why: not_understood(&e),
            passed_over: self.passed_over.clone(),
        })
    }
}

impl Answered<Reply> {
    /// The answer, read. It is read when this is called, so a program that only passes the
    /// line on pays nothing for it.
    pub fn read(&self) -> Result<Reply, Unanswered> {
        self.read_as()
    }
}

impl Answered<Report> {
    /// The answer, read; see [`Answered::<Reply>::read`].
    pub fn read(&self) -> Result<Report, Unanswered> {
        self.read_as()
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

impl std::error::Error for Why {}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// The key alone makes it an error, whatever its value is.
    #[test]
    fn an_error_that_does_not_say_why_is_still_an_error() {
        for line in [r#"{"error":null}"#, r#"{"since":1,"error":7}"#] {
            let refused = refused(line.as_bytes()).map_err(|why| why.to_string());
            let expected = "the engine could not answer: it does not say why";
            assert_eq!(refused, Err(expected.into()), "{line}");
        }
        assert!(matches!(refused(b"{}\n"), Ok(())));
        assert!(matches!(refused(b"{\"total\":"), Err(Why::Failed(_))));
    }
}
