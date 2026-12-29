//! What clients can and cannot do to an engine, and engines to a client. Bounds and
//! deadlines are parameters here. Where a client is stuck, the engine's deadline is an
//! hour, so whatever the client holds up stays held up, and the outer limit of the test
//! fails it. The program itself is tested in `tests/serve.rs`.
#![allow(
    clippy::incompatible_msrv,
    reason = "pipes of the standard library are newer, and only the tests use them"
)]

use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Bounds, PROTOCOL, Place, Service, claim, hello, system};
use crate::ask::{NotAnswered, ask, engine_file, exchange, greet, reach, read_engine_file};
use crate::watch_and_serve;

type Fallible<T> = Result<T, Box<dyn Error>>;

/// The outer limit of a test.
const LIMIT: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(3600);

/// Runs a test on a thread of its own and fails it if it does not end: a client that is
/// held up has no other way out.
fn limited(body: impl FnOnce() -> Fallible<()> + Send + 'static) -> Result<(), String> {
    let (send, ended) = channel();
    thread::spawn(move || send.send(body().map_err(|e| e.to_string())));
    match ended.recv_timeout(LIMIT) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err("somebody is held up".into()),
        Err(RecvTimeoutError::Disconnected) => Err("it panicked, see above".into()),
    }
}

fn soon() -> Instant {
    Instant::now() + LIMIT
}

/// The number of a process is used again, so a folder of this name can be left from a run
/// that was stopped. Then the next number is taken.
fn new_folder() -> Fallible<PathBuf> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let folder = loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("kojast-serve-{}-{n}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        match fs::create_dir(&folder) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            made => break made.map(|()| folder)?,
        }
    };
    let folder = fs::canonicalize(folder)?;
    fs::create_dir(folder.join("root"))?;
    fs::create_dir(folder.join("run"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder.join("run"), fs::Permissions::from_mode(0o700))?;
    }
    Ok(folder)
}

/// With a deadline no test waits for.
fn patient() -> Bounds {
    Bounds {
        to_ask: HOUR,
        to_read: HOUR,
        ..Bounds::default()
    }
}

/// An engine in this process, and its own input and output.
struct Engine {
    folder: PathBuf,
    commands: PipeWriter,
    answers: BufReader<PipeReader>,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Engine {
    /// Its root holds `file` and these. Returns when all of them are in the index.
    fn start(bounds: Bounds, names: &[String]) -> Fallible<Self> {
        let folder = new_folder()?;
        for name in names {
            fs::write(folder.join("root").join(name), "x")?;
        }
        fs::write(folder.join("root/file"), "x")?;
        let (commands_end, commands) = std::io::pipe()?;
        let (answers, answers_end) = std::io::pipe()?;
        let service = Service {
            folder: folder.join("run/kojast"),
            bounds,
        };
        let root = folder.join("root");
        let thread = thread::spawn(move || {
            let commands = Box::new(BufReader::new(commands_end));
            watch_and_serve(&root, None, Some(commands), answers_end, &service)
                .map_err(|e| e.to_string())
        });
        let mut engine = Engine {
            folder,
            commands,
            answers: BufReader::new(answers),
            thread: Some(thread),
        };
        let mut line = String::new();
        engine.answers.read_line(&mut line)?;
        if line.is_empty() {
            let ended = engine.thread.take().ok_or("no thread")?.join();
            return Err(format!("it ended: {ended:?}").into());
        }
        engine.settle(1)?;
        Ok(engine)
    }

    fn root(&self) -> PathBuf {
        self.folder.join("root")
    }

    fn service_folder(&self) -> PathBuf {
        self.folder.join("run/kojast")
    }

    /// Asks on its own input.
    fn tell(&mut self, line: &[u8]) -> Fallible<Value> {
        self.commands.write_all(line)?;
        self.commands.write_all(b"\n")?;
        let mut answer = String::new();
        self.answers.read_line(&mut answer)?;
        Ok(serde_json::from_str(&answer)?)
    }

    /// Makes a sync marker and waits until the index is live and has it, and so has all
    /// that was there before.
    fn settle(&mut self, number: usize) -> Fallible<()> {
        let marker = format!(".kojast-sync-{number}");
        fs::write(self.root().join(&marker), "")?;
        loop {
            let status = self.tell(b"status")?;
            if status["marker"] == marker && status["state"] == "live" {
                return Ok(());
            }
        }
    }

    /// A client that has read the first line and sent nothing.
    fn connect(&self) -> Fallible<BufReader<system::Client>> {
        let user = system::this_user()?;
        Ok(reach(&self.service_folder(), None, &user, soon())?)
    }

    fn ask_within(&self, request: &str, give_up: Duration) -> Result<Vec<u8>, NotAnswered> {
        ask(&self.service_folder(), Some(&self.root()), request, give_up)
    }

    fn ask(&self, request: &str) -> Fallible<Value> {
        Ok(serde_json::from_slice(&self.ask_within(request, LIMIT)?)?)
    }

    fn total(&self, search: &str) -> Fallible<Value> {
        Ok(self.ask(&json!({ "search": search }).to_string())?["total"].clone())
    }

    /// Asks again until it is answered: with deadlines this short, this client can miss
    /// one as well.
    fn is_answered_at_last(&self) -> Fallible<()> {
        let start = Instant::now();
        while let Err(e) = self.total("file") {
            if start.elapsed() > LIMIT {
                return Err(e);
            }
        }
        Ok(())
    }
}

impl Drop for Engine {
    /// It ends when its root goes away.
    fn drop(&mut self) {
        let removed = fs::remove_dir_all(self.root()).map_err(|e| e.to_string());
        let ended = self.thread.take().map(JoinHandle::join);
        let removed = removed.and(fs::remove_dir_all(&self.folder).map_err(|e| e.to_string()));
        if let Err(e) = removed {
            eprintln!("could not remove {:?}: {e} ({ended:?})", self.folder);
        }
    }
}

fn line_from(client: &mut BufReader<system::Client>) -> Fallible<Value> {
    let mut line = String::new();
    client.read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}

/// The answer is more than a megabyte, and what the systems keep of it is far less: the
/// engine can only finish writing it when it is read. One byte of it has been read, so it
/// is being written.
#[test]
fn a_client_that_does_not_read_holds_up_nobody() -> Result<(), String> {
    limited(|| {
        let names: Vec<_> = (0..4000)
            .map(|n| format!("{n}{}", "n".repeat(230)))
            .collect();
        let mut engine = Engine::start(patient(), &names)?;
        let mut stuck = engine.connect()?;
        stuck
            .get_mut()
            .write_all(b"{\"search\":\"n\",\"limit\":0}\n")?;
        stuck.get_mut().read_exact(&mut [0])?;

        // Neither the index nor another client is held up.
        fs::write(engine.root().join("later"), "x")?;
        engine.settle(2)?;
        assert_eq!(engine.total("later")?, 1);
        // Nor is the answer spoiled for the one that takes its time.
        let mut rest = Vec::from(b"{");
        stuck.read_until(b'\n', &mut rest)?;
        let answer: Value = serde_json::from_slice(&rest)?;
        assert_eq!(answer["results"].as_array().map(Vec::len), Some(4000 + 1));
        Ok(())
    })
}

#[test]
fn a_silent_client_and_half_a_line_hold_up_nobody() -> Result<(), String> {
    limited(|| {
        let mut engine = Engine::start(patient(), &[])?;
        let _silent = engine.connect()?;
        let mut half = engine.connect()?;
        half.get_mut().write_all(b"{\"search\":\"fi")?;
        fs::write(engine.root().join("later"), "x")?;
        engine.settle(2)?;
        assert_eq!(engine.total("later")?, 1);
        half.get_mut().write_all(b"le\"}\n")?;
        assert_eq!(line_from(&mut half)?["total"], 1);
        Ok(())
    })
}

/// There is one place, and it can only become free by the deadline.
#[test]
fn a_client_past_its_deadline_gives_up_its_place() -> Result<(), String> {
    limited(|| {
        let bounds = Bounds {
            places: 1,
            to_ask: Duration::from_millis(100),
            ..patient()
        };
        let engine = Engine::start(bounds, &[])?;
        let mut silent = engine.connect()?;
        engine.is_answered_at_last()?;
        // It was told nothing more.
        assert!(!matches!(silent.read(&mut [0]), Ok(1..)));

        let names: Vec<_> = (0..4000)
            .map(|n| format!("{n}{}", "n".repeat(230)))
            .collect();
        let bounds = Bounds {
            places: 1,
            to_read: Duration::from_millis(100),
            ..patient()
        };
        let engine = Engine::start(bounds, &names)?;
        let mut stuck = engine.connect()?;
        stuck
            .get_mut()
            .write_all(b"{\"search\":\"n\",\"limit\":0}\n")?;
        engine.is_answered_at_last()?;
        Ok(())
    })
}

/// Both places are taken for an hour, so the third client cannot be answered.
#[test]
fn a_client_too_many_waits_and_gives_up_by_itself() -> Result<(), String> {
    limited(|| {
        let bounds = Bounds {
            places: 2,
            ..patient()
        };
        let engine = Engine::start(bounds, &[])?;
        let first = engine.connect()?;
        let _second = engine.connect()?;
        let refused = engine.ask_within("status", Duration::from_millis(300));
        let Err(NotAnswered::Failed(why)) = refused else {
            return Err(format!("{refused:?}").into());
        };
        assert!(why.contains("no answer"), "{why}");
        drop(first);
        assert_eq!(engine.ask("status")?["state"], "live");
        Ok(())
    })
}

/// There is one place, for an hour, so each of these has to give it back by leaving.
#[test]
fn a_client_that_leaves_gives_back_its_place() -> Result<(), String> {
    limited(|| {
        let bounds = Bounds {
            places: 1,
            ..patient()
        };
        let engine = Engine::start(bounds, &[])?;
        for _ in 0..5 {
            for sent in [&b""[..], b"{\"sea", b"status\n", b"status\nstatus\n"] {
                engine.connect()?.get_mut().write_all(sent)?;
            }
        }
        assert_eq!(engine.total("file")?, 1);
        Ok(())
    })
}

#[test]
fn a_line_too_long_or_not_text_is_an_error_and_the_engine_goes_on() -> Result<(), String> {
    limited(|| {
        let bounds = Bounds {
            line: 1000,
            ..patient()
        };
        let mut engine = Engine::start(bounds, &[])?;
        let error = |answer: &Value| answer["error"].as_str().unwrap_or("none").to_string();

        let mut client = engine.connect()?;
        let longest = "x".repeat(1000);
        writeln!(client.get_mut(), "{longest}")?;
        let said = error(&line_from(&mut client)?);
        assert!(said.contains("unknown command"), "{said}");

        // No end of the line is needed to see that it is too long.
        let mut client = engine.connect()?;
        write!(client.get_mut(), "{longest}x")?;
        let said = error(&line_from(&mut client)?);
        assert!(said.contains("longer than 1000 bytes"), "{said}");
        // Who sends all of it before reading is told as well, and not cut off.
        let mut client = engine.connect()?;
        client.get_mut().write_all(&vec![b'x'; 5 << 20])?;
        let said = error(&line_from(&mut client)?);
        assert!(said.contains("longer than 1000 bytes"), "{said}");

        let mut client = engine.connect()?;
        client.get_mut().write_all(b"search \xff\n")?;
        let said = error(&line_from(&mut client)?);
        assert!(said.contains("not valid UTF-8"), "{said}");
        let said = error(&engine.tell(b"search \xff")?);
        assert!(said.contains("not valid UTF-8"), "{said}");

        assert_eq!(engine.tell(b"search file")?["total"], 1);
        assert_eq!(engine.total("file")?, 1);
        Ok(())
    })
}

#[test]
fn an_answer_too_large_is_an_error_and_not_cut() -> Result<(), String> {
    limited(|| {
        let names: Vec<_> = (0..50).map(|n| format!("many {n}")).collect();
        let bounds = Bounds {
            answer: 2000,
            ..patient()
        };
        let mut engine = Engine::start(bounds, &names)?;
        let answer = engine.ask(r#"{"search":"many"}"#)?;
        let error = answer["error"].as_str().ok_or(format!("{answer}"))?;
        assert!(error.contains("larger than 2000 bytes"), "{error}");
        let few = engine.ask(r#"{"search":"many","limit":3}"#)?;
        assert_eq!(
            (&few["total"], &few["truncated"]),
            (&json!(50), &json!(true))
        );
        // The bound is for the channel. The parent process gets what it asks for.
        assert_eq!(engine.tell(b"search many")?["total"], 50);
        Ok(())
    })
}

/// An engine that does only what a test tells it to.
struct StandIn {
    folder: PathBuf,
    place: Place,
}

impl StandIn {
    fn new(user: &system::User) -> Fallible<Self> {
        let folder = new_folder()?;
        let place = claim(
            &folder.join("run/kojast"),
            Path::new("as typed"),
            &folder.join("root"),
            1,
            user,
        )?;
        Ok(StandIn { folder, place })
    }

    /// Says `lines` to the client that comes, one after each line it sends, and gives
    /// all that the client has sent when it is gone. Or it goes first, after the last.
    fn talk(mut self, lines: Vec<Vec<u8>>, then_close: bool) -> JoinHandle<Result<String, String>> {
        thread::spawn(move || {
            let mut talk = || -> std::io::Result<String> {
                let mut stream = self.place.listeners[0].accept()?;
                let mut said = Vec::new();
                for (n, line) in lines.iter().enumerate() {
                    let mut left = &line[..];
                    while !left.is_empty() {
                        left = &left[stream.write(left, soon())?..];
                    }
                    if then_close && n + 1 == lines.len() {
                        // Closed, as when a process dies, and not disconnected, which
                        // would take back what was said.
                        #[cfg(windows)]
                        std::mem::forget(stream);
                        break;
                    }
                    let mut room = [0; 100];
                    loop {
                        let length = stream.read(&mut room, soon())?;
                        said.extend(&room[..length]);
                        if length == 0 || said.ends_with(b"\n") {
                            break;
                        }
                    }
                }
                Ok(String::from_utf8_lossy(&said).into_owned())
            };
            let said = talk().map_err(|e| e.to_string());
            drop(self.place);
            fs::remove_dir_all(&self.folder).map_err(|e| e.to_string())?;
            said
        })
    }

    /// What a client gets that takes `expected` for its own user.
    fn asked_by(&self, expected: system::User) -> JoinHandle<Result<Vec<u8>, NotAnswered>> {
        let (folder, root) = (self.folder.join("run/kojast"), self.folder.join("root"));
        thread::spawn(move || exchange(&folder, Some(&root), "status", &expected, soon()))
    }

    fn hello(&self, protocol: u32) -> Fallible<Vec<u8>> {
        let root = self.folder.join("root");
        Ok(hello(Path::new("as typed"), &root, protocol)?)
    }
}

fn joined<T>(thread: JoinHandle<T>) -> Fallible<T> {
    thread.join().map_err(|_| "it panicked".into())
}

#[cfg(windows)]
fn somebody_else() -> Fallible<system::User> {
    Ok("S-1-5-19".into())
}

#[cfg(target_os = "linux")]
fn somebody_else() -> Fallible<system::User> {
    Ok(system::User::from_raw(system::this_user()?.as_raw() + 1))
}

/// First the control: the same stand-in is asked, and answers, if it is ours.
#[test]
fn a_client_sends_nothing_to_an_engine_of_another_user() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let ours = StandIn::new(&me)?;
        let client = ours.asked_by(me);
        let lines = vec![ours.hello(PROTOCOL)?, b"{}\n".to_vec()];
        assert_eq!(joined(ours.talk(lines, false))??, "status\n");
        assert_eq!(joined(client)??, b"{}\n");

        // The folder is not that user's either, which on Linux is noticed first. So the
        // look at the other end is tried by itself.
        let theirs = StandIn::new(&system::this_user()?)?;
        let root = theirs.folder.join("root");
        let file = engine_file(&theirs.folder.join("run/kojast"), &root);
        let engine = read_engine_file(&file).ok_or("no file")?;
        let expected = somebody_else()?;
        let lines = vec![theirs.hello(PROTOCOL)?];
        let client = system::open(&file, engine.pipe.as_deref())?;
        // A second handle keeps the connection until the first line has come, so that the
        // stand-in has taken this client and would have seen what it sent. All of that line
        // is read: on Linux leaving something unread is an error at the other end.
        let mut kept = BufReader::new(client.try_clone()?);
        let said = theirs.talk(lines, false);
        let refused = greet(client, &engine, &expected).map(drop);
        assert_eq!(line_from(&mut kept)?["protocol"], PROTOCOL);
        drop(kept);
        assert_eq!(joined(said)??, "");
        let Err(NotAnswered::Failed(why)) = refused else {
            return Err(format!("{refused:?}").into());
        };
        assert!(why.contains("user"), "{why}");
        Ok(())
    })
}

/// Between two clients a pipe is busy until the engine waits again, so only the very
/// first can come and go before that.
#[cfg(windows)]
#[test]
fn a_client_that_left_before_the_engine_waited_costs_no_place() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let (mut listeners, pipe) = system::listen(Path::new(""), &me, 1)?;
        drop(system::open(Path::new(""), pipe.as_deref())?);
        let next = thread::spawn(move || -> std::io::Result<usize> {
            let mut stream = listeners[0].accept()?;
            let written = stream.write(b"hello", soon())?;
            // Until the client has left, else what it did not read is lost.
            stream.read(&mut [0], soon())?;
            Ok(written)
        });
        let mut client = loop {
            match system::open(Path::new(""), pipe.as_deref()) {
                Err(e) if e.kind() == std::io::ErrorKind::ResourceBusy => {}
                other => break other?,
            }
        };
        client.read_exact(&mut [0; 5])?;
        drop(client);
        assert_eq!(joined(next)??, 5);
        Ok(())
    })
}

/// A client of another user cannot come this far; the engine looks all the same.
#[cfg(target_os = "linux")]
#[test]
fn an_engine_says_nothing_to_a_client_of_another_user() -> Result<(), String> {
    limited(|| {
        let folder = new_folder()?;
        let file = folder.join("run/file");
        let (mut listeners, _) = system::listen(&file, &somebody_else()?, 1)?;
        thread::spawn(move || listeners[0].accept().map(drop));
        let mut client = system::open(&file, None)?;
        assert_eq!(client.read(&mut [0; 8])?, 0);
        fs::remove_dir_all(folder)?;
        Ok(())
    })
}

#[test]
fn another_version_is_refused_before_anything_is_sent() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let other = StandIn::new(&me)?;
        let client = other.asked_by(me);
        let lines = vec![other.hello(PROTOCOL + 1)?];
        assert_eq!(joined(other.talk(lines, false))??, "");
        let refused = joined(client)?;
        let Err(NotAnswered::Failed(why)) = refused else {
            return Err(format!("{refused:?}").into());
        };
        let versions = [PROTOCOL, PROTOCOL + 1].map(|n| format!("version {n}"));
        assert!(
            versions.iter().all(|version| why.contains(version)),
            "{why}"
        );
        Ok(())
    })
}

#[test]
fn an_answer_that_is_cut_off_is_an_error() -> Result<(), String> {
    limited(|| {
        for half in [&b""[..], b"{\"total\":1"] {
            let me = system::this_user()?;
            let dying = StandIn::new(&me)?;
            let client = dying.asked_by(me);
            // The first line, then its answer as far as it gets. An empty one is an end
            // without a word.
            let lines = vec![dying.hello(PROTOCOL)?, half.to_vec()];
            joined(dying.talk(lines, true))??;
            let refused = joined(client)?;
            let Err(NotAnswered::Failed(why)) = refused else {
                return Err(format!("{refused:?}").into());
            };
            assert!(why.contains("ended"), "{why}");
        }
        Ok(())
    })
}

#[test]
fn a_root_has_one_file_and_other_roots_have_others() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let folder = new_folder()?;
        let run = folder.join("run/kojast");
        let first = claim(&run, Path::new("root"), &folder.join("root"), 1, &me)?;
        let second = claim(&run, Path::new("Root 2"), &folder.join("Root 2"), 1, &me)?;
        // Nobody answers there, so it takes a few seconds to be sure.
        let refused = claim(&run, Path::new("root"), &folder.join("root"), 1, &me).map(drop);
        let why = refused.map_err(|e| e.to_string());
        assert!(
            why.as_ref().is_err_and(|why| why.contains("root")),
            "{why:?}"
        );
        drop((first, second));
        fs::remove_dir_all(folder)?;
        Ok(())
    })
}
