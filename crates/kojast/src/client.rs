//! The typed client: how a program asks a running engine without writing or reading a line
//! itself. `kojast search` and `kojast status` ask through it.
//!
//! A [`Client`] is kept for as long as a program likes. It holds no connection: an engine
//! answers one question for each connection, so each question makes its own (`reach.rs`), on
//! the thread that asks and with one deadline for all that it waits for from an engine. What
//! that deadline does not end is said on [`Client::new`].

use std::marker::PhantomData;
use std::path::PathBuf;
use std::time::Duration;

use kojast_core::{Query, Sort, View};
use serde::de::DeserializeOwned;

use crate::protocol::{
    DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Hello, Reply, Report, Request, SearchRequest,
    StatusRequest, refusal_in,
};

pub(crate) mod reach;
mod unanswered;

pub use unanswered::{Refused, Unanswered, Why};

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
    /// last byte of its answer. It may be of any length, also `Duration::MAX`; one
    /// over 49 days is taken as 49 days.
    ///
    /// **That ends every wait for an engine, and not a question to the disk: about the root**
    /// ([`Client::root`]) **or about `folder`.** Only a root written as it is on the disk,
    /// which is what [`Hello::resolved`] of its engine gives (on Windows the `\\?\` form, not
    /// `C:\...`), is found without such a question. Any other root is resolved first, also
    /// one written as the engine's user wrote it; and `folder` is looked at and listed for
    /// every question. All of that is done on the thread that asks, and for a share that
    /// does not answer the system takes its own time, some 20 seconds on Windows, whatever
    /// `give_up` is. Only a thread could give up earlier, and a client starts none.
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
        let until = reach::deadline(self.give_up);
        let mut passed_over = Vec::new();
        let (folder, root) = (&self.folder, self.root.as_deref());
        let asked = reach::ask(folder, root, &request.line(), until, &mut passed_over)
            .and_then(|(engine, line)| refused(&line).map(|()| (engine, line)));
        match asked {
            Ok((engine, line)) => Ok(Answered {
                engine,
                line,
                passed_over,
                holds: PhantomData,
            }),
            Err(why) => Err(Unanswered::new(why, passed_over)),
        }
    }
}

/// An error line of the engine is no answer, whatever else it holds.
fn refused(line: &[u8]) -> Result<(), Why> {
    match refusal_in(line) {
        Ok(None) => Ok(()),
        Ok(Some(told)) => Err(Why::Refused(Refused::new(told))),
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

    /// Only files whose name ends in one of these, as `ext:` in the text asks for. This and the
    /// text narrow each other, and so does each further call. An ending that a text cannot say,
    /// such as one with a space in it, is refused when the question is asked, and so is none.
    #[must_use]
    pub fn endings(self, endings: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let endings: Vec<_> = endings.into_iter().collect();
        let list: Vec<&str> = endings.iter().map(AsRef::as_ref).collect();
        let is_split = list.iter().any(|ending| ending.contains([' ', ';']));
        let list = list.join(";");
        // In the text these part one ending from another or from a word. With a quotation mark
        // behind `ext:` the whole is refused.
        self.after(&if is_split {
            format!("ext:\"{list}\"")
        } else {
            format!("ext:{list}")
        })
    }

    /// Only what this says, as its word in the text asks for. It narrows the rest.
    #[must_use]
    pub fn only(self, only: Only) -> Self {
        self.after(only.word())
    }

    /// Puts a term before the text: behind it, a quotation mark left open would swallow it.
    fn after(mut self, term: &str) -> Self {
        self.0.search = format!("{term} {}", self.0.search);
        self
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

/// What a [`Question`] can be kept to. Of the last six each stands for a table of endings, which
/// the answer names in [`HowRead::endings`](crate::HowRead::endings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Only {
    /// Files: no folder, link or other entry.
    Files,
    /// Folders alone.
    Folders,
    /// Music and other sound.
    Audio,
    /// Archives.
    Zip,
    /// Documents.
    Doc,
    /// Programs.
    Exe,
    /// Pictures.
    Image,
    /// Films.
    Video,
}

impl Only {
    /// The term that a person would type.
    fn word(self) -> &'static str {
        match self {
            Only::Files => "file:",
            Only::Folders => "folder:",
            Only::Audio => "audio:",
            Only::Zip => "zip:",
            Only::Doc => "doc:",
            Only::Exe => "exe:",
            Only::Image => "image:",
            Only::Video => "video:",
        }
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
        let read = serde_json::from_slice(&self.line);
        read.map_err(|e| Unanswered::new(not_understood(&e), self.passed_over.clone()))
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

#[cfg(test)]
mod tests {
    use std::path::Path;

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

    /// Every file below `folder`, and below the folders in it.
    fn files_below(folder: &Path, all: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for item in std::fs::read_dir(folder)? {
            let path = item?.path();
            if path.is_dir() {
                files_below(&path, all)?;
            } else {
                all.push(path);
            }
        }
        Ok(())
    }

    /// The lines of `text` that are code and name a thread in any way but the two that start
    /// none: the module itself, and a sleep of the thread that runs. A module of this crate
    /// that starts threads is named by the same letters, under whatever name it is used.
    fn naming_a_thread(text: &str) -> Vec<&str> {
        let is_code = |line: &&str| !line.trim_start().starts_with("//");
        let names_one = |line: &&str| {
            let rest = line.replace("use std::thread;", "");
            let rest = rest.replace("thread::sleep(", "");
            rest.contains("thread") || rest.contains("spawn")
        };
        text.lines().filter(is_code).filter(names_one).collect()
    }

    /// A question that gives up leaves no thread behind, because nothing that a question goes
    /// through starts one: this file, all that is under `client/`,
    /// the system's part of the channel for every system, and the one function of `walk.rs`
    /// that resolves a root. They are read here, the folders by listing them, so a new file
    /// is read too.
    #[test]
    fn nothing_of_the_client_starts_a_thread() -> Result<(), Box<dyn std::error::Error>> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        for file in ["client.rs", "channel.rs"] {
            files.push(src.join(file));
        }
        files_below(&src.join("client"), &mut files)?;
        files_below(&src.join("serve"), &mut files)?;
        // The tests of both sides, which start threads for their engines.
        files.retain(|file| !file.ends_with("serve/tests.rs"));
        for name in [
            "reach.rs",
            "unanswered.rs",
            "windows.rs",
            "windows_calls.rs",
            "linux.rs",
        ] {
            assert!(files.iter().any(|file| file.ends_with(name)), "{name}");
        }
        for file in files {
            let text = std::fs::read_to_string(&file)?.replace("\r\n", "\n");
            // Not the tests at the end of a file: these here name what they look for.
            let product = text
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or_default();
            assert_eq!(naming_a_thread(product), [""; 0], "{file:?}");
        }
        let walk = std::fs::read_to_string(src.join("walk.rs"))?.replace("\r\n", "\n");
        let from = walk
            .find("pub fn folder_on_disk(")
            .ok_or("no such function")?;
        let length = walk[from..].find("\n}\n").ok_or("it has no end")?;
        let resolving = &walk[from..from + length];
        assert!(resolving.contains("fs::canonicalize(root)"), "{resolving}");
        assert_eq!(naming_a_thread(resolving), [""; 0], "walk.rs");
        // The check itself sees what it is for.
        let started = "    crate::threads::start(work);\n    t::start(work);\n    // a thread";
        assert_eq!(naming_a_thread(started).len(), 1, "{started}");
        let aliased = "use crate::threads as t;\nstd::thread::scope(|s| s.run());\nx.spawn(y);";
        assert_eq!(naming_a_thread(aliased).len(), 3, "{aliased}");
        Ok(())
    }
}
