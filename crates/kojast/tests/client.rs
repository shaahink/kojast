//! The typed client, used as another program uses it: this file is a crate outside the
//! library and has nothing but what the library gives out. The engine is a real one, on a
//! thread. What a client does with an engine that misbehaves is tested in
//! `src/serve/tests.rs`, where a stand-in can be made.
//!
//! Each test has a folder of its own for the engines of "this user".
#![cfg(any(target_os = "linux", windows))]
#![allow(
    clippy::incompatible_msrv,
    reason = "pipes of the standard library are newer, and only the tests use them"
)]

mod denied;

use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use denied::Denied;
use kojast::{
    Bounds, Client, Code, Kind, PROTOCOL, Question, Service, Sort, State, Status, View, Why,
    watch_and_serve,
};
use serde_json::Value;

type Fallible<T> = Result<T, Box<dyn Error>>;

/// The outer limit of a test, and the deadline of a client that is to be answered.
const LIMIT: Duration = Duration::from_secs(60);

/// Runs a test on a thread of its own and fails it if it does not end.
fn limited(body: impl FnOnce() -> Fallible<()> + Send + 'static) -> Result<(), String> {
    let (send, ended) = channel();
    thread::spawn(move || send.send(body().map_err(|e| e.to_string())));
    match ended.recv_timeout(LIMIT * 3) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err("somebody is held up".into()),
        Err(RecvTimeoutError::Disconnected) => Err("it panicked, see above".into()),
    }
}

/// A home for one test: `run` for the engines, and room for roots. Removed when dropped.
struct Home(PathBuf);

impl Home {
    fn new() -> Fallible<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let folder = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("kojast-client-{}-{n}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            match fs::create_dir(&folder) {
                // Left from a stopped run whose process had the same number.
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                made => break made.map(|()| folder)?,
            }
        };
        let home = Home(fs::canonicalize(folder)?);
        fs::create_dir(home.0.join("run"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(home.0.join("run"), fs::Permissions::from_mode(0o700))?;
        }
        Ok(home)
    }

    /// Where the engines of this home are found.
    fn engines(&self) -> PathBuf {
        self.0.join("run").join("kojast")
    }

    /// A client of these engines that is certain to be answered.
    fn client(&self) -> Client {
        Client::new(self.engines(), LIMIT)
    }

    /// A new root with these files, each of one byte.
    fn root(&self, name: &str, files: &[String]) -> Fallible<PathBuf> {
        let root = self.0.join(name);
        fs::create_dir(&root)?;
        for file in files {
            fs::write(root.join(file), "x")?;
        }
        Ok(root)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {:?}: {e}", self.0);
        }
    }
}

/// An engine in this process that serves one root, and its own input and output.
struct Engine {
    root: PathBuf,
    commands: PipeWriter,
    answers: BufReader<PipeReader>,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Engine {
    /// Returns when all that is in `root` is in the index.
    fn serve(home: &Home, root: &Path, bounds: Bounds) -> Fallible<Self> {
        let (commands_end, commands) = std::io::pipe()?;
        let (answers, answers_end) = std::io::pipe()?;
        let service = Service {
            folder: home.engines(),
            bounds,
            or_else: String::new(),
        };
        let watched = root.to_path_buf();
        let thread = thread::spawn(move || {
            let commands = Box::new(BufReader::new(commands_end));
            let errors = std::io::sink();
            watch_and_serve(
                &watched,
                None,
                Some(commands),
                answers_end,
                &service,
                errors,
            )
            .map_err(|e| e.to_string())
        });
        let mut engine = Engine {
            root: root.to_path_buf(),
            commands,
            answers: BufReader::new(answers),
            thread: Some(thread),
        };
        let mut hello = String::new();
        engine.answers.read_line(&mut hello)?;
        if hello.is_empty() {
            let ended = engine.thread.take().ok_or("no thread")?.join();
            return Err(format!("it ended: {ended:?}").into());
        }
        engine.settle()?;
        Ok(engine)
    }

    /// Makes a sync marker and waits until the index is live and has it, and so has all that
    /// was there before. Asked on the engine's own input, which needs no client.
    fn settle(&mut self) -> Fallible<()> {
        let marker = ".kojast-sync-1";
        fs::write(self.root.join(marker), "")?;
        let begin = Instant::now();
        loop {
            self.commands.write_all(b"status\n")?;
            let mut answer = String::new();
            self.answers.read_line(&mut answer)?;
            let status: Value = serde_json::from_str(&answer)?;
            if status["marker"] == marker && status["state"] == "live" {
                return Ok(());
            }
            if begin.elapsed() > LIMIT {
                return Err(format!("it does not settle: {status}").into());
            }
        }
    }
}

impl Drop for Engine {
    /// It ends when its root goes away. If that cannot be removed it is not waited for.
    fn drop(&mut self) {
        match fs::remove_dir_all(&self.root) {
            Ok(()) => drop(self.thread.take().map(JoinHandle::join)),
            Err(e) => eprintln!("could not remove {:?}: {e}", self.root),
        }
    }
}

fn names(count: usize, of: &str) -> Vec<String> {
    (0..count).map(|n| format!("{of} {n}")).collect()
}

/// Names of some 240 bytes: two thousand of them are an answer of half a megabyte.
fn long_names(count: usize) -> Vec<String> {
    (0..count)
        .map(|n| format!("{n}{}", "n".repeat(230)))
        .collect()
}

fn now() -> Fallible<i64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
    Ok(i64::try_from(now.as_secs())?)
}

/// The builder, the first line of the engine, every method of an answer, and the line itself.
#[test]
fn a_question_made_by_the_builder_is_answered_and_read_by_methods() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &names(5, "report"))?;
        fs::create_dir(root.join("node_modules"))?;
        fs::write(root.join("node_modules").join("report 9"), "12345")?;
        let _engine = Engine::serve(&home, &root, Bounds::default())?;
        let client = home.client().root(&root);

        let answered = client.search(&Question::new("REPORT"))?;
        let engine = answered.engine();
        assert_eq!(engine.watching(), root);
        assert_eq!(engine.resolved(), fs::canonicalize(&root)?);
        assert_eq!(engine.protocol(), PROTOCOL);
        assert_eq!(engine.version(), Some(env!("CARGO_PKG_VERSION")));
        assert_eq!(answered.passed_over(), [""; 0]);
        let reply = answered.read()?;
        assert_eq!((reply.total(), reply.hidden()), (6, 0));
        assert!(!reply.is_truncated());
        assert_eq!(reply.view(), View::All);
        assert_eq!(reply.trust().status, Status::Complete);
        assert_eq!(reply.trust().state, State::Live);
        assert_eq!(reply.trust().taken.root, root);
        let paths: Vec<&Path> = reply.rows().iter().map(|row| &*row.path).collect();
        assert_eq!(paths[5], Path::new("report 4"));
        assert_eq!(paths[0], Path::new("node_modules").join("report 9"));
        assert_eq!(reply.rows()[5].entry.kind, Kind::File);
        // The line is the engine's own, whole, for a program that passes it on.
        let line = answered.line();
        assert!(line.ends_with(b"\n"), "{:?}", String::from_utf8_lossy(line));
        let passed_on: Value = serde_json::from_slice(line)?;
        assert_eq!(passed_on["total"], 6);
        assert_eq!(passed_on["results"][5]["path"], "report 4");

        // Each choice of the builder reaches the engine.
        let question = Question::new("report")
            .limit(2)
            .view(View::Tidy)
            .sort(Sort::Size)
            .problems(0);
        let reply = client.search(&question)?.read()?;
        assert_eq!((reply.total(), reply.hidden()), (5, 1));
        assert!(reply.is_truncated());
        assert_eq!(reply.view(), View::Tidy);
        assert_eq!(reply.rows().len(), 2);
        // The same question for a saved index.
        let query = question.query();
        assert_eq!((query.text, query.limit), ("report", 2));
        assert_eq!((query.view, query.sort), (View::Tidy, Sort::Size));
        assert_eq!(query.problems, 0);
        // Without a root the only engine is asked.
        let alone = home.client().search(&Question::new("node"))?.read()?;
        assert_eq!(alone.total(), 1);
        Ok(())
    })
}

#[test]
fn the_status_is_read_by_methods_and_names_as_many_problems_as_are_wanted() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &names(4, "file"))?;
        // Declared first and so dropped last: the rights are given back before the root goes.
        let _engine;
        let mut shut = Vec::new();
        for folder in ["a", "b", "c"] {
            fs::create_dir(root.join(folder))?;
            shut.push(Denied::listing(root.join(folder))?);
        }
        _engine = Engine::serve(&home, &root, Bounds::default())?;
        let client = home.client().root(&root);

        let answered = client.status(1)?;
        assert_eq!(answered.engine().watching(), root);
        let report = answered.read()?;
        // Four files, three folders and the marker.
        assert_eq!(report.entries(), 8);
        assert_eq!(report.marker(), Some(".kojast-sync-1"));
        assert_eq!(report.version(), Some(env!("CARGO_PKG_VERSION")));
        assert_eq!(report.protocol(), Some(PROTOCOL));
        assert!(report.events() >= 1, "the marker came by the feed");
        assert_eq!(report.lost(), 0);
        let trust = report.trust();
        assert_eq!((trust.status, trust.state), (Status::Partial, State::Live));
        assert_eq!(trust.refused_folders.count, 3);
        assert_eq!(trust.refused_folders.first.len(), 1);
        assert_eq!(trust.refused_folders.first[0].path, Path::new("a"));
        let line: Value = serde_json::from_slice(answered.line())?;
        assert_eq!(line["entries"], 8);

        let all = client.status(0)?.read()?;
        assert_eq!(all.trust().refused_folders.first.len(), 3);
        let two = client.status(2)?.read()?;
        assert_eq!(two.trust().refused_folders.first.len(), 2);
        Ok(())
    })
}

/// The bound of the engine is 2,000 bytes here. The words are for people; the code is what a
/// program goes by.
#[test]
fn an_error_of_the_engine_is_told_by_its_code() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &names(50, "many"))?;
        let bounds = Bounds {
            answer: 2000,
            ..Bounds::default()
        };
        let _engine = Engine::serve(&home, &root, bounds)?;
        let client = home.client().root(&root);
        let refused = client.search(&Question::new("many")).map(drop);
        let unanswered = refused.err().ok_or("it was answered")?;
        let Why::Refused(refused) = unanswered.why() else {
            return Err(format!("{unanswered:?}").into());
        };
        assert_eq!(refused.code(), Some(Code::TooLarge));
        assert!(
            refused.words().contains("larger than 2000 bytes"),
            "{refused:?}"
        );
        let said = unanswered.to_string();
        assert!(
            said.starts_with("the engine could not answer: the answer would be larger"),
            "{said}"
        );
        // Asked for less, it is answered.
        let few = client.search(&Question::new("many").limit(3))?.read()?;
        assert_eq!((few.total(), few.rows().len()), (50, 3));
        Ok(())
    })
}

#[test]
fn no_engine_and_several_engines_are_told_apart_and_name_what_is_served() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let one = home.root("one", &names(1, "first"))?;
        let two = home.root("two", &names(1, "second"))?;
        let why_not = |client: Client| -> Fallible<String> {
            let refused = client.status(0).map(drop);
            let unanswered = refused.err().ok_or("it was answered")?;
            Ok(match unanswered.why() {
                Why::NoEngine { asked, served } => format!("none for {asked:?} of {served:?}"),
                Why::WhichRoot(roots) => format!("which of {roots:?}"),
                other => format!("{other:?}"),
            })
        };
        let none: [&Path; 0] = [];
        let expected = format!("none for {:?} of {none:?}", None::<&Path>);
        assert_eq!(why_not(home.client())?, expected);
        let expected = format!("none for {:?} of {none:?}", Some(&one));
        assert_eq!(why_not(home.client().root(&one))?, expected);

        let first = Engine::serve(&home, &one, Bounds::default())?;
        let expected = format!("none for {:?} of {:?}", Some(&two), [&one]);
        assert_eq!(why_not(home.client().root(&two))?, expected);
        assert_eq!(home.client().status(0)?.engine().watching(), one);

        let _second = Engine::serve(&home, &two, Bounds::default())?;
        let expected = format!("which of {:?}", [&one, &two]);
        assert_eq!(why_not(home.client())?, expected);
        for root in [&one, &two] {
            let answered = home.client().root(root).status(0)?;
            assert_eq!(answered.engine().watching(), *root);
        }
        drop(first);
        assert_eq!(home.client().status(0)?.engine().watching(), two);
        Ok(())
    })
}

/// The answer is half a megabyte and is sent in pieces. However short the time, what a client
/// gives out is the whole answer or the error that says the time ran out: never a part of it.
/// Which of the two a short time gives is the machine's business, so neither is asked for.
#[test]
fn whatever_the_deadline_an_answer_is_whole_or_there_is_none() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &long_names(2000))?;
        let _engine = Engine::serve(&home, &root, Bounds::default())?;
        let every_row = Question::new("n").limit(0);
        let (mut whole, mut late) = (0, 0);
        for round in 0..3 {
            for millis in [0, 1, 2, 5, 10, 20, 50, 100, 200] {
                let client = Client::new(home.engines(), Duration::from_millis(millis));
                match client.root(&root).search(&every_row) {
                    Ok(answered) => {
                        // A time that has passed before the question is no time at all.
                        assert!(millis > 0, "answered in no time");
                        assert!(answered.line().ends_with(b"\n"), "{millis} ms, cut");
                        let reply = answered.read()?;
                        assert_eq!((reply.total(), reply.rows().len()), (2001, 2001));
                        whole += 1;
                    }
                    Err(unanswered) => {
                        let is_late = matches!(unanswered.why(), Why::TimedOut(_));
                        assert!(is_late, "{millis} ms in round {round}: {unanswered:?}");
                        late += 1;
                    }
                }
            }
        }
        println!("whole {whole}, late {late}");
        // Those that gave up have left nothing behind that holds a place: the engine has
        // eight, and a patient client is answered in full.
        for _ in 0..9 {
            let reply = home.client().root(&root).search(&every_row)?.read()?;
            assert_eq!(reply.rows().len(), 2001);
        }
        Ok(())
    })
}

/// The engine has eight places. One client is shared by nine threads, and every question of
/// every thread is answered: who finds no place waits for one.
#[test]
fn nine_clients_at_once_are_all_answered() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &long_names(300))?;
        let _engine = Engine::serve(&home, &root, Bounds::default())?;
        let client = home.client().root(&root);
        let every_row = Question::new("n").limit(0);
        let answers = thread::scope(|scope| {
            let asking: Vec<_> = (0..9)
                .map(|_| {
                    scope.spawn(|| -> Result<usize, String> {
                        let mut rows = 0;
                        for _ in 0..10 {
                            let answered = client.search(&every_row);
                            let reply = answered.and_then(|answered| answered.read());
                            rows += reply.map_err(|e| e.to_string())?.rows().len();
                            let report = client.status(0).and_then(|answered| answered.read());
                            rows += report.map_err(|e| e.to_string())?.entries();
                        }
                        Ok(rows)
                    })
                })
                .collect();
            let joined = asking.into_iter().map(|thread| thread.join());
            joined.collect::<Vec<_>>()
        });
        for rows in answers {
            let rows = rows.map_err(|_| "a client panicked")??;
            assert_eq!(rows, 10 * (301 + 301));
        }
        Ok(())
    })
}

/// DK-E6. The engine runs in this process.
#[test]
fn the_status_names_the_engines_process_and_the_times_of_its_scan() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &names(3, "file"))?;
        let before = now()?;
        let _engine = Engine::serve(&home, &root, Bounds::default())?;
        let report = home.client().status(0)?.read()?;
        assert_eq!(report.process(), Some(std::process::id()));
        let began = report.scan_began().ok_or("it does not say when")?;
        assert!((before..=now()?).contains(&began), "{began}");
        let took = report.scan_ms().ok_or("it does not say how long")?;
        assert!(took < 60_000, "{took} ms for three files");
        Ok(())
    })
}

/// DK-E2a. A client marks names by the words the engine names, and is told by a code that a
/// sign is not built.
#[test]
fn a_client_reads_how_the_text_was_read_and_that_a_sign_is_not_built() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &["Readme.md".to_string(), "other".into()])?;
        let _engine = Engine::serve(&home, &root, Bounds::default())?;
        let client = home.client().root(&root);
        let reply = client.search(&Question::new("E  ReadMe"))?.read()?;
        assert_eq!(reply.total(), 1);
        let read = reply.read().ok_or("it does not say how it read the text")?;
        let mut words = read.words().to_vec();
        words.sort();
        assert_eq!(words, ["e", "readme"]);
        assert!(read.endings().is_empty() && read.name_ends().is_none() && read.kind().is_none());

        // DK-E3. A client marks what was asked for by these, and never by the words.
        for (text, endings, name_ends, kind) in [
            (
                "file: ext:.MD;txt",
                &["md", "txt"][..],
                None,
                Some(kojast::Kind::File),
            ),
            ("*.Md", &[], Some(".md"), None),
        ] {
            let reply = client.search(&Question::new(text))?.read()?;
            assert_eq!(reply.total(), 1, "{text}");
            let read = reply.read().ok_or("it does not say how it read the text")?;
            assert_eq!(
                (read.endings(), read.name_ends()),
                (
                    &endings.iter().map(ToString::to_string).collect::<Vec<_>>()[..],
                    name_ends
                )
            );
            assert_eq!((read.kind(), read.words()), (kind, &[][..]), "{text}");
        }

        for text in ["a|b", "ext:m*"] {
            let refused = client.search(&Question::new(text)).map(drop);
            let unanswered = refused.err().ok_or("it was answered")?;
            let Why::Refused(refused) = unanswered.why() else {
                return Err(format!("{text}: {unanswered:?}").into());
            };
            assert_eq!(
                refused.code(),
                Some(Code::Unsupported),
                "{text}: {refused:?}"
            );
            assert_eq!((refused.state(), refused.status()), (None, None), "{text}");
        }
        Ok(())
    })
}

/// DK-E2b. The folder is named back, or the error says that the index does not have it, and how
/// the index stood: in methods, and in the line for a program that passes it on.
#[test]
fn a_client_is_told_of_a_folder_and_that_the_index_does_not_have_one() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &["Readme.md".to_string()])?;
        let _engine = Engine::serve(&home, &root, Bounds::default())?;
        let client = home.client().root(&root);
        let text = |folder: &Path| format!("\"{}\" e", folder.display());
        let reply = client.search(&Question::new(text(&root)))?.read()?;
        let read = reply.read().ok_or("it does not say how it read the text")?;
        assert_eq!(read.below().map(Path::new), Some(&*root));

        let until = Instant::now() + Duration::from_secs(60);
        loop {
            let refused = client.search(&Question::new(text(&root.join("none"))));
            let unanswered = refused.map(drop).err().ok_or("it was answered")?;
            let Why::Refused(refused) = unanswered.why() else {
                return Err(format!("{unanswered:?}").into());
            };
            assert_eq!(refused.code(), Some(Code::NotInIndex), "{refused:?}");
            let line: serde_json::Value = serde_json::from_str(&refused.line())?;
            assert_eq!(line["code"], "not_in_index");
            if refused.state() == Some(State::Live) {
                assert_eq!(refused.status(), Some(Status::Complete));
                assert_eq!(line["state"], "live");
                assert_eq!(line["status"], "complete");
                return Ok(());
            }
            assert!(Instant::now() < until, "{refused:?}");
        }
    })
}

/// W39-3. What a program writes that wants no deadline. Where no engine is, it is told so.
#[test]
fn a_client_may_have_the_longest_deadline_there_is() {
    let refused = Client::new("no such folder", Duration::MAX).status(0);
    let why = refused.map(drop).map_err(|e| format!("{:?}", e.why()));
    assert!(
        why.as_ref().is_err_and(|why| why.contains("NoEngine")),
        "{why:?}"
    );
}

/// W39-3. The far deadline goes on into the system's own waits, and those take it.
#[test]
fn an_engine_answers_a_client_with_the_longest_deadline() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &names(3, "file"))?;
        let _engine = Engine::serve(&home, &root, Bounds::default())?;
        for client in [
            Client::new(home.engines(), Duration::MAX),
            Client::new(home.engines(), Duration::MAX).root(&root),
        ] {
            assert_eq!(client.search(&Question::new("file"))?.read()?.total(), 3);
        }
        Ok(())
    })
}

/// W39-3. This machine has no such share, which Windows says at once and calls "not found",
/// as it does for a machine that does not answer. That no engine runs is not known then.
#[cfg(windows)]
#[test]
fn a_folder_of_engines_that_cannot_be_reached_is_not_one_without_engines() -> Result<(), String> {
    limited(|| {
        let home = Home::new()?;
        let root = home.root("root", &[])?;
        let client = Client::new(r"\\localhost\kojast-no-such-share\engines", LIMIT);
        for client in [client.clone(), client.root(&root)] {
            let refused = client.status(0).map(drop);
            let unanswered = refused.err().ok_or("it was answered")?;
            let Why::Failed(why) = unanswered.why() else {
                return Err(format!("{unanswered:?}").into());
            };
            assert!(why.contains("cannot reach"), "{why}");
        }
        Ok(())
    })
}
