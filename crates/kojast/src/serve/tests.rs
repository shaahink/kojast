//! What clients can and cannot do to an engine, and engines to a client. Bounds and
//! deadlines are parameters here. Where a client is stuck, the engine's deadline is an
//! hour, so whatever the client holds up stays held up, and the outer limit of the test
//! fails it. The program itself is tested in `tests/serve.rs`.
#![allow(
    clippy::incompatible_msrv,
    reason = "pipes of the standard library are newer, and only the tests use them"
)]

use std::cell::Cell;
use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use kojast_core::live::Live;
use serde_json::{Value, json};

use super::{Bounds, Complaints, Place, Service, attend, claim, drop_the_rest, system, write_all};
use crate::client::reach::{engine_file, exchange, greet, reach, read_engine_file};
use crate::engine::Root;
use crate::protocol::{PROTOCOL, hello};
use crate::questions::Questions;
use crate::snapshot::{Latest, Snapshot};
use crate::{Client, Code, Question, Why, watch_and_serve};

type Fallible<T> = Result<T, Box<dyn Error>>;

/// The outer limit of a test.
const LIMIT: Duration = Duration::from_secs(60);
/// As the program has it.
const OR_ELSE: &str = ", or for all of it from a saved index, which has no such bound: \
                       kojast index --root DIR, then kojast search QUERY --saved";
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

/// What came of a line that was sent as it stands, where a [`Client`] makes its own.
#[derive(Debug)]
struct Asked {
    answer: Result<Vec<u8>, Why>,
    passed_over: Vec<String>,
}

fn ask(folder: &Path, root: Option<&Path>, request: &str, give_up: Duration) -> Asked {
    let (until, mut passed_over) = (Instant::now() + give_up, Vec::new());
    let answered = crate::client::reach::ask(folder, root, request, until, &mut passed_over);
    Asked {
        answer: answered.map(|(_, line)| line),
        passed_over,
    }
}

/// The client's end as the standard library reads and writes: a test has its own limit, so
/// each wait gets that.
impl Read for system::Client {
    fn read(&mut self, room: &mut [u8]) -> std::io::Result<usize> {
        system::Client::read(self, room, soon())
    }
}

impl Write for system::Client {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        system::Client::write(self, bytes, soon())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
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
            or_else: OR_ELSE.into(),
        };
        let root = folder.join("root");
        let thread = thread::spawn(move || {
            let commands = Box::new(BufReader::new(commands_end));
            let errors = std::io::sink();
            watch_and_serve(&root, None, Some(commands), answers_end, &service, errors)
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
        let engine = reach(&self.service_folder(), None, &user, soon(), &mut Vec::new())?;
        Ok(BufReader::new(engine.lines.client))
    }

    /// A client that has only connected.
    fn open(&self) -> Fallible<system::Client> {
        let file = engine_file(&self.service_folder(), &self.root());
        let engine = read_engine_file(&file)?.ok_or("no file")?;
        Ok(system::open(&file, engine.pipe.as_deref())?)
    }

    fn ask_within(&self, request: &str, give_up: Duration) -> Result<Vec<u8>, Why> {
        ask(&self.service_folder(), Some(&self.root()), request, give_up).answer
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

/// Two readers by a clock of the test: one takes a byte and then nothing, one a byte a second.
/// An answer has 10 seconds of waiting, however many pieces it has, and no more. What we need
/// to make the next piece, an hour here, is not taken from an honest reader's time.
#[test]
fn a_client_has_so_long_for_all_pieces_together() {
    let clock = Cell::new(Instant::now());
    let pass = |time| clock.set(clock.get() + time);
    let second = Duration::from_secs(1);
    // Gives how many bytes were taken, of pieces of one length, and how long it waited.
    let send = |length: usize, take: &dyn Fn(usize, Instant) -> std::io::Result<usize>| {
        let (mut left, mut taken, mut waited) = (10 * second, 0, Duration::ZERO);
        let ended = (0..100).try_for_each(|_| {
            pass(3600 * second);
            let begin = clock.get();
            let sent = write_all(
                &vec![0; length],
                &mut left,
                || clock.get(),
                |_, until| {
                    let now = take(taken, until)?;
                    taken += now;
                    Ok(now)
                },
            );
            waited += clock.get() - begin;
            sent
        });
        (ended.map_err(|e| e.kind()), taken, waited)
    };
    let late = Err(std::io::ErrorKind::TimedOut);
    let one_and_no_more = |taken, until: Instant| {
        if taken == 1 {
            clock.set(until);
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        Ok(1)
    };
    assert_eq!(send(1000, &one_and_no_more), (late, 1, 10 * second));
    let one_a_second = |_, _| {
        pass(second);
        Ok(1)
    };
    assert_eq!(send(1000, &one_a_second), (late, 10, 10 * second));
    // Each piece by itself is in time.
    assert_eq!(send(3, &one_a_second), (late, 10, 10 * second));
    let all_at_once = |_, _| {
        pass(second / 20);
        Ok(1000)
    };
    assert_eq!(send(1000, &all_at_once), (Ok(()), 100_000, 5 * second));
}

/// There is one place, for an hour, and nothing but its leaving can free it. A part of the
/// answer is no answer.
#[test]
fn a_client_that_leaves_in_the_middle_of_an_answer_gives_back_its_place() -> Result<(), String> {
    limited(|| {
        let names: Vec<_> = (0..4000)
            .map(|n| format!("{n}{}", "n".repeat(230)))
            .collect();
        let bounds = Bounds {
            places: 1,
            ..patient()
        };
        let mut engine = Engine::start(bounds, &names)?;
        for _ in 0..5 {
            let mut client = engine.connect()?;
            writeln!(client.get_mut(), r#"{{"search":"n","limit":0}}"#)?;
            client.get_mut().read_exact(&mut [0; 1000])?;
        }
        let answer = engine.ask(r#"{"search":"n","limit":0}"#)?;
        assert_eq!(answer["results"].as_array().map(Vec::len), Some(4000 + 1));
        // It is the client's trouble alone.
        assert_eq!(engine.tell(b"search file")?["total"], 1);
        Ok(())
    })
}

/// The program that started the engine asks for everything and does not read it. Nothing ends
/// that, but it has neither the clients' only place nor the turn.
#[test]
fn an_own_output_that_nobody_reads_holds_up_no_client() -> Result<(), String> {
    limited(|| {
        let names: Vec<_> = (0..4000)
            .map(|n| format!("{n}{}", "n".repeat(230)))
            .collect();
        let bounds = Bounds {
            places: 1,
            ..patient()
        };
        let mut engine = Engine::start(bounds, &names)?;
        let every_row = r#"{"search":"n","limit":0}"#;
        writeln!(engine.commands, "{every_row}")?;
        engine.answers.get_mut().read_exact(&mut [0])?;
        for _ in 0..2 {
            let answer = engine.ask(every_row)?;
            assert_eq!(answer["results"].as_array().map(Vec::len), Some(4000 + 1));
        }
        let mut rest = Vec::from(b"{");
        engine.answers.read_until(b'\n', &mut rest)?;
        let answer: Value = serde_json::from_slice(&rest)?;
        assert_eq!(answer["total"], 4000 + 1);
        Ok(())
    })
}

/// The protocol is still 1. This client reads a line as that of 0.1.0 did: up to its end, and
/// an answer without one is an error. So it reads a large answer as this engine sends it, and
/// takes no part of one for an answer, wherever it is cut, also if only the end is missing.
#[test]
fn a_client_of_version_1_reads_a_large_answer_and_refuses_a_cut_one() -> Result<(), String> {
    limited(|| {
        let names: Vec<_> = (0..2000)
            .map(|n| format!("{n}{}", "n".repeat(230)))
            .collect();
        let engine = Engine::start(patient(), &names)?;
        let whole = engine.ask_within(r#"{"search":"n","limit":0}"#, LIMIT)?;
        assert!(whole.len() > 2 * (256 << 10), "{}", whole.len());
        assert_eq!(serde_json::from_slice::<Value>(&whole)?["total"], 2001);
        let me = system::this_user()?;
        let piece = 256 << 10;
        for length in [1, piece, 2 * piece, whole.len() - 1, whole.len()] {
            let stand_in = StandIn::new(&me)?;
            let client = stand_in.asked_by(system::this_user()?);
            let lines = vec![stand_in.hello(PROTOCOL)?, whole[..length].to_vec()];
            joined(stand_in.talk(lines, true))??;
            match joined(client)? {
                Ok(line) => assert!(length == whole.len() && line == whole),
                Err(why) => {
                    assert!(length < whole.len());
                    assert!(why.to_string().contains("too early"), "{why}");
                }
            }
        }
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

/// There is one place, and it can only become free by the deadline. The silent client is
/// connected first, and nothing it does has to happen within its deadline.
#[test]
fn a_client_past_its_deadline_gives_up_its_place() -> Result<(), String> {
    limited(|| {
        let bounds = Bounds {
            places: 1,
            to_ask: Duration::from_millis(100),
            ..patient()
        };
        let engine = Engine::start(bounds, &[])?;
        let mut silent = engine.open()?;
        engine.is_answered_at_last()?;
        // It was told nothing but the first line, if it was still there to be read.
        let mut told = Vec::new();
        let ended = silent.read_to_end(&mut told);
        let lines = told.iter().filter(|byte| **byte == b'\n').count();
        assert!(lines <= 1, "{told:?} {ended:?}");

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

/// There is one place. Its client asks, and goes on sending for as long as anybody takes
/// it, so there is always something to read.
#[test]
fn a_client_that_never_stops_sending_gives_up_its_place() -> Result<(), String> {
    limited(|| {
        let bounds = Bounds {
            places: 1,
            to_read: Duration::from_millis(100),
            ..patient()
        };
        let engine = Engine::start(bounds, &[])?;
        let mut endless = engine.connect()?;
        endless.get_mut().write_all(b"status\n")?;
        thread::spawn(move || while endless.get_mut().write_all(&[b'x'; 1 << 16]).is_ok() {});
        engine.is_answered_at_last()
    })
}

/// Reading does not look at the clock as long as there is something to read, and here
/// there always is.
#[test]
fn what_a_client_goes_on_sending_is_dropped_until_the_deadline_only() {
    let mut reads = 0;
    let always = |room: &mut [u8]| {
        reads += 1;
        match reads {
            1000 => Err(std::io::Error::other("it never looks at the clock")),
            _ => Ok(room.len()),
        }
    };
    let ended = drop_the_rest(always, Instant::now()).map_err(|e| e.kind());
    assert_eq!(ended, Err(std::io::ErrorKind::TimedOut));
    assert_eq!(reads, 1);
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
        let Err(Why::Failed(why) | Why::TimedOut(why)) = refused else {
            return Err(format!("{refused:?}").into());
        };
        assert!(why.contains("no answer"), "{why}");
        // On Windows it is told so when it connects. On Linux it is in the queue and waits
        // for a first line, which can have other causes: so there it is "perhaps".
        assert!(why.contains("too many clients"), "{why}");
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
        assert_eq!(said, "the line is longer than 1000 bytes");
        // Who sends all of it before reading is told as well, and not cut off.
        let mut client = engine.connect()?;
        client.get_mut().write_all(&vec![b'x'; 5 << 20])?;
        let said = error(&line_from(&mut client)?);
        assert_eq!(said, "the line is longer than 1000 bytes");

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

/// X72. Large answers are made one at a time. These clients are gone when their turn comes, or
/// while they have it, and it goes on to the next each time.
#[test]
fn clients_that_leave_while_they_wait_for_a_large_answer_hold_up_nobody() -> Result<(), String> {
    limited(|| {
        let names: Vec<_> = (0..2000)
            .map(|n| format!("{n}{}", "n".repeat(230)))
            .collect();
        let engine = Engine::start(patient(), &names)?;
        let every_row = r#"{"search":"n","limit":0,"sort":"size"}"#;
        for _ in 0..3 {
            let clients: Vec<_> = (0..8).map(|_| engine.connect()).collect::<Result<_, _>>()?;
            for mut client in clients {
                writeln!(client.get_mut(), "{every_row}")?;
            }
            let answer = engine.ask(every_row)?;
            assert_eq!(answer["results"].as_array().map(Vec::len), Some(2000 + 1));
        }
        Ok(())
    })
}

/// Eight clients wait for a turn that never comes, and hold every place. A ninth that asks for
/// little is answered when the first of them is refused, and says here how long that was.
#[test]
fn a_ninth_client_waits_until_one_of_eight_in_line_is_refused() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let folder = new_folder()?;
        let (run, root) = (folder.join("run/kojast"), folder.join("root"));
        let bounds = patient();
        let mut place = claim(&run, &root, &root, bounds.places, &me)?;
        let mut live = Live::new();
        for n in 0..20_000 {
            live.failed.insert(format!("{n}").into(), "no".into());
        }
        let latest = Latest::new(Snapshot::of(&live), || 0, || Ok(None));
        let (owner, _messages) = channel();
        let mut questions =
            Questions::new(&Root::of(&root), Arc::new(latest), 1, String::new(), owner)?;
        questions.patience = Duration::from_secs(2);
        let questions = Arc::new(questions);
        let hello = hello(&root, &root, PROTOCOL)?;
        let complaints = Complaints::to(std::io::sink())?;
        let listeners = std::mem::take(&mut place.listeners);
        attend(listeners, &hello, &questions, bounds, &complaints)?;
        let status = || ask(&run, Some(&root), "status", LIMIT).answer;
        let begin = Instant::now();
        status()?;
        let alone = begin.elapsed();

        let turn = questions.hold_the_turn().ok_or("somebody has it")?;
        let mut clients = Vec::new();
        for _ in 0..8 {
            let engine = reach(&run, None, &me, soon(), &mut Vec::new())?;
            let mut client = BufReader::new(engine.lines.client);
            writeln!(client.get_mut(), r#"{{"status":true,"problems":0}}"#)?;
            // It leaves when it has its answer, as a client does, and its place is free.
            clients.push(thread::spawn(move || {
                line_from(&mut client).map_err(|e| e.to_string())
            }));
        }
        while questions.in_line() < 1 + 8 {
            thread::yield_now();
        }
        let begin = Instant::now();
        status()?;
        println!("status alone {alone:?}, as the ninth {:?}", begin.elapsed());
        assert!(questions.in_line() < 1 + 8, "nobody had left the line");
        for client in clients {
            assert_eq!(joined(client)??["code"], "busy");
        }
        drop(turn);
        drop(place);
        fs::remove_dir_all(folder)?;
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
        // Asking for less is not the way to get all of it.
        for part in ["limit", "kojast index", "kojast search QUERY --saved"] {
            assert!(error.contains(part), "{part:?} is not in: {error}");
        }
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

    /// One whose file names two folders of its own that are not on the disk: `written` as
    /// the root its user wrote, and `on_disk` as what the system made of it.
    fn of(user: &system::User, written: &str, on_disk: &str) -> Fallible<Self> {
        let folder = new_folder()?;
        let (written, on_disk) = (folder.join(written), folder.join(on_disk));
        let place = claim(&folder.join("run/kojast"), &written, &on_disk, 1, user)?;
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

    /// Says the first of `lines` to the client that comes, and each other one when the client
    /// has sent a line. Then it tells `rests` that it says no more, and only waits until the
    /// client has gone, however it goes. It gives what the client sent before the last of the
    /// lines.
    fn held(mut self, lines: Vec<Vec<u8>>, rests: Sender<()>) -> HeldUp {
        thread::spawn(move || {
            let mut hold = || -> std::io::Result<String> {
                let mut stream = self.place.listeners[0].accept()?;
                let (mut said, mut room) = (Vec::new(), [0; 100]);
                for (n, line) in lines.iter().enumerate() {
                    while n > 0 && !said.ends_with(b"\n") {
                        let length = stream.read(&mut room, soon())?;
                        said.extend(&room[..length]);
                        if length == 0 {
                            break;
                        }
                    }
                    let mut left = &line[..];
                    while !left.is_empty() {
                        left = &left[stream.write(left, soon())?..];
                    }
                }
                rests.send(()).map_err(std::io::Error::other)?;
                while matches!(stream.read(&mut room, soon()), Ok(1..)) {}
                Ok(String::from_utf8_lossy(&said).into_owned())
            };
            let said = hold().map_err(|e| e.to_string());
            drop(self.place);
            fs::remove_dir_all(&self.folder).map_err(|e| e.to_string())?;
            said
        })
    }

    /// What a client gets that takes `expected` for its own user.
    fn asked_by(&self, expected: system::User) -> JoinHandle<Result<Vec<u8>, Why>> {
        let (folder, root) = (self.folder.join("run/kojast"), self.folder.join("root"));
        thread::spawn(move || {
            let (folder, root) = (&folder, Some(root.as_path()));
            let asked = exchange(folder, root, "status", &expected, soon(), &mut Vec::new());
            asked.map(|(_, line)| line)
        })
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
        let engine = read_engine_file(&file)?.ok_or("no file")?;
        let expected = somebody_else()?;
        let lines = vec![theirs.hello(PROTOCOL)?];
        let client = system::open(&file, engine.pipe.as_deref())?;
        // A second handle keeps the connection until the first line has come, so that the
        // stand-in has taken this client and would have seen what it sent. All of that line
        // is read: on Linux leaving something unread is an error at the other end.
        let mut kept = BufReader::new(client.try_clone()?);
        let said = theirs.talk(lines, false);
        let refused = greet(client, &engine, &expected, soon()).map(drop);
        assert_eq!(line_from(&mut kept)?["protocol"], PROTOCOL);
        drop(kept);
        assert_eq!(joined(said)??, "");
        let Err(Why::Failed(why)) = refused else {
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
        // Whoever is let in is told something.
        thread::spawn(move || listeners[0].accept()?.write(b"welcome", soon()));
        let mut client = system::open(&file, None)?;
        let mut told = String::new();
        client.read_to_string(&mut told)?;
        assert_eq!(told, "");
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
        let hello = String::from_utf8(other.hello(PROTOCOL + 1)?)?;
        let ours = env!("CARGO_PKG_VERSION");
        let lines = vec![hello.replace(ours, "9.8.7").into()];
        assert_eq!(joined(other.talk(lines, false))??, "");
        let refused = joined(client)?;
        let Err(Why::Failed(why)) = refused else {
            return Err(format!("{refused:?}").into());
        };
        // First the engine, then this program: whoever reads it has to know which is the old one.
        let sides = why.split_once("; this program ");
        let (engine, program) = sides.ok_or_else(|| why.clone())?;
        let is_of = |side: &str, protocol: u32, version: &str| {
            side.contains(&format!("version {protocol} "))
                && side.contains(&format!("kojast {version}"))
        };
        assert!(is_of(engine, PROTOCOL + 1, "9.8.7"), "{why}");
        assert!(is_of(program, PROTOCOL, ours), "{why}");
        Ok(())
    })
}

/// As those up to the first builds of 0.2.0-dev: neither its file nor its first line has one.
/// Those speak protocol 1 and are refused by that number; a missing version alone is no reason.
#[test]
fn an_engine_that_does_not_name_its_version_is_asked_all_the_same() -> Result<(), String> {
    use std::io::{Seek, SeekFrom};
    limited(|| {
        let me = system::this_user()?;
        let mut older = StandIn::new(&me)?;
        let path = engine_file(&older.folder.join("run/kojast"), &older.folder.join("root"));
        let without = |text: &[u8]| -> Fallible<Vec<u8>> {
            let mut said: Value = serde_json::from_slice(text)?;
            said.as_object_mut().ok_or("no object")?.remove("version");
            Ok(serde_json::to_vec(&said)?)
        };
        let text = without(&fs::read(&path)?)?;
        let file = &mut older.place._file;
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        file.write_all(&text)?;
        let mut line = without(&older.hello(PROTOCOL)?)?;
        line.push(b'\n');
        let client = older.asked_by(me);
        let said = older.talk(vec![line, b"{}\n".to_vec()], false);
        assert_eq!(joined(client)??, b"{}\n");
        assert_eq!(joined(said)??, "status\n");
        Ok(())
    })
}

/// A client of 0.1.0 reads the file as this.
#[test]
fn the_file_of_an_engine_names_its_version_and_an_older_client_reads_it() -> Result<(), String> {
    #[derive(serde::Deserialize)]
    struct Older {
        protocol: u32,
        #[serde(with = "kojast_core::exact_path")]
        watching: PathBuf,
        #[serde(with = "kojast_core::exact_path")]
        resolved: PathBuf,
        pipe: Option<String>,
    }
    limited(|| {
        let engine = Engine::start(patient(), &[])?;
        let text = fs::read(engine_file(&engine.service_folder(), &engine.root()))?;
        let older: Older = serde_json::from_slice(&text)?;
        assert_eq!(older.protocol, PROTOCOL);
        assert_eq!(
            (older.watching, older.resolved),
            (engine.root(), engine.root())
        );
        assert_eq!(older.pipe.is_some(), cfg!(windows));
        let file: Value = serde_json::from_slice(&text)?;
        assert_eq!(file["version"], env!("CARGO_PKG_VERSION"));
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
            let Err(Why::Failed(why)) = refused else {
                return Err(format!("{refused:?}").into());
            };
            assert!(why.contains("ended"), "{why}");
        }
        Ok(())
    })
}

impl StandIn {
    /// A client of the library for this stand-in, which gives up after so long.
    fn client(&self, give_up: Duration) -> Client {
        Client::new(self.folder.join("run/kojast"), give_up).root(self.folder.join("root"))
    }
}

/// What a stand-in that is held up gives when its client has gone.
type HeldUp = JoinHandle<Result<String, String>>;

/// How long a client waits once the stand-in says no more. Its time begins only then, when
/// all that the stand-in does has been done, so the speed of the machine does not change
/// what comes of it: on a machine that stands still for longer the time has run out too.
const SHORT: Duration = Duration::from_millis(50);

impl StandIn {
    /// Where its file is, and the root it says it serves.
    fn places(&self) -> (PathBuf, PathBuf) {
        (self.folder.join("run/kojast"), self.folder.join("root"))
    }
}

/// W39. The stand-in says its first line, takes the question, sends a part of an answer and
/// then nothing more, with the connection open: as an engine that is still making rows. The
/// client's time runs out. It is told so, gets nothing of what had come, and leaves: the
/// stand-in, which waits for nothing else, sees it go.
#[test]
fn a_deadline_that_passes_while_the_engine_still_writes_is_an_error_and_no_answer()
-> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let slow = StandIn::new(&me)?;
        let (run, root) = slow.places();
        let part = br#"{"status":"complete","state":"live","total":2,"results":[{"path":"a""#;
        let lines = vec![slow.hello(PROTOCOL)?, part.to_vec()];
        let (rests, at_rest) = channel();
        let said = slow.held(lines, rests);
        // As `exchange` does it, with the time of the last step begun when the part is sent.
        let mut engine = reach(&run, Some(&root), &me, soon(), &mut Vec::new())?;
        engine.lines.send("search a", soon())?;
        at_rest.recv_timeout(LIMIT)?;
        let late = engine.lines.next(Instant::now() + SHORT, "its answer");
        let Err(Why::TimedOut(why)) = late else {
            return Err(format!("a part was taken for an answer: {late:?}").into());
        };
        assert!(why.ends_with("its answer was not whole in time"), "{why}");
        drop(engine);
        assert_eq!(joined(said)??, "search a\n");
        Ok(())
    })
}

/// W39-fix. The look at the clock between two reads (`Lines::next`): when the time has
/// passed, nothing more is read, also if something is there to be read. Without that look
/// an engine that always has a little more, and never the end of the line, would hold its
/// client for as long as it likes: no single read is ever late. Here the part of an answer
/// lies ready, the time has passed before the client asks for the line, and afterwards
/// all of the part is still in the connection. No engine that drips is used: that its next
/// byte is always there before the client looks cannot be had without a clock.
#[test]
fn a_client_whose_time_has_passed_reads_no_more_though_more_is_there() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let ready = StandIn::new(&me)?;
        let (run, root) = ready.places();
        let part = br#"{"status":"complete","state":"live","total":2,"results":[{"path":"a""#;
        let lines = vec![ready.hello(PROTOCOL)?, part.to_vec()];
        let (rests, at_rest) = channel();
        let said = ready.held(lines, rests);
        let mut engine = reach(&run, Some(&root), &me, soon(), &mut Vec::new())?;
        engine.lines.send("search a", soon())?;
        at_rest.recv_timeout(LIMIT)?;
        let late = engine.lines.next(Instant::now(), "its answer");
        assert!(matches!(late, Err(Why::TimedOut(_))), "{late:?}");
        let mut unread = vec![0; 2 * part.len()];
        let length = engine.lines.client.read(&mut unread, soon())?;
        assert_eq!(
            unread[..length],
            part[..],
            "something was read after the time"
        );
        drop(engine);
        assert_eq!(joined(said)??, "search a\n");
        Ok(())
    })
}

/// W39-fix. The same look before each write (`Lines::send`): when the time has passed,
/// nothing is sent, also to an engine that would take it at once. The stand-in waits for
/// a line and gets none.
#[test]
fn a_client_whose_time_has_passed_sends_nothing() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let willing = StandIn::new(&me)?;
        let (run, root) = willing.places();
        let lines = vec![willing.hello(PROTOCOL)?];
        let said = willing.talk(lines, false);
        let mut engine = reach(&run, Some(&root), &me, soon(), &mut Vec::new())?;
        let sent = engine.lines.send("status", Instant::now());
        let late = sent.map_err(|e| e.kind());
        assert_eq!(late, Err(std::io::ErrorKind::TimedOut));
        drop(engine);
        assert_eq!(joined(said)??, "");
        Ok(())
    })
}

/// W39. An engine that never says its first line, one that says half of it, and one that
/// never answers. Each costs the client its time and no more, and is told as that.
#[test]
fn a_silent_engine_costs_a_client_its_deadline_and_no_more() -> Result<(), String> {
    limited(|| {
        for case in 0..3 {
            let me = system::this_user()?;
            let silent = StandIn::new(&me)?;
            let (run, root) = silent.places();
            let lines = match case {
                0 => Vec::new(),
                1 => vec![b"{\"watching\":".to_vec()],
                _ => vec![silent.hello(PROTOCOL)?],
            };
            let (rests, at_rest) = channel();
            let said = silent.held(lines, rests);
            let (late, waited_for) = if case < 2 {
                let file = engine_file(&run, &root);
                let engine = read_engine_file(&file)?.ok_or("no file")?;
                let client = system::open(&file, engine.pipe.as_deref())?;
                at_rest.recv_timeout(LIMIT)?;
                let greeted = greet(client, &engine, &me, Instant::now() + SHORT);
                let first_line = "its first line was not whole in time; perhaps it has too many";
                (greeted.map(drop), first_line)
            } else {
                let mut engine = reach(&run, Some(&root), &me, soon(), &mut Vec::new())?;
                engine.lines.send("status", soon())?;
                at_rest.recv_timeout(LIMIT)?;
                let answered = engine.lines.next(Instant::now() + SHORT, "its answer");
                (answered.map(drop), "its answer")
            };
            let Err(Why::TimedOut(why)) = late else {
                return Err(format!("case {case}: {late:?}").into());
            };
            assert!(why.contains(waited_for), "case {case}: {why}");
            // Who has a place and is not answered is not told of too many clients.
            assert_eq!(why.contains("too many"), case < 2, "case {case}: {why}");
            joined(said)??;
        }
        Ok(())
    })
}

/// W39-fix. The file of an engine names its root as it is on the disk. A client that names
/// the root in those words is led to that engine by the file alone, and the disk is asked
/// nothing about the root. Here no such folder is there, so a question to the disk would be
/// the error that it is missing. On a share that does not answer the same question is a wait
/// that no deadline ends, and this is how the engine of such a root is still found.
#[test]
fn a_root_that_an_engine_names_is_found_without_asking_the_disk_about_it() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let lost = StandIn::of(&me, "as written", "as on the disk")?;
        let written = lost.folder.join("as written");
        let on_disk = lost.folder.join("as on the disk");
        assert!(!written.exists() && !on_disk.exists());
        let client = Client::new(lost.folder.join("run/kojast"), LIMIT).root(&on_disk);
        let lines = vec![hello(&written, &on_disk, PROTOCOL)?, b"{}\n".to_vec()];
        let said = lost.talk(lines, false);
        let answered = client.status(0)?;
        assert_eq!(answered.engine().watching(), written);
        assert_eq!(answered.engine().resolved(), on_disk);
        assert_eq!(answered.line(), b"{}\n");
        assert_eq!(joined(said)??, "{\"problems\":0,\"status\":true}\n");
        Ok(())
    })
}

/// W39-fix. The file names the root a second time, as the engine's user wrote it, and those
/// words find no engine: they may go through a link, and where a link leads today only the
/// disk says. So a client that names the root as it was written for the engine has the disk
/// asked, which here is the error that no such folder is there. The engine is not asked; if
/// it were, this client would wait for a first line until the limit of the test.
#[test]
fn a_root_as_it_was_written_for_an_engine_is_asked_of_the_disk() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let lost = StandIn::of(&me, "as written", "as on the disk")?;
        let written = lost.folder.join("as written");
        let client = Client::new(lost.folder.join("run/kojast"), LIMIT).root(&written);
        let refused = client.status(0).map(drop);
        let unanswered = refused.err().ok_or("the engine was asked")?;
        let Why::Failed(why) = unanswered.why() else {
            return Err(format!("{unanswered:?}").into());
        };
        assert!(why.contains("as written"), "{why}");
        drop(lost.place);
        fs::remove_dir_all(&lost.folder)?;
        Ok(())
    })
}

/// W39-fix. The file that has the name for a root is another root's, as when two have the
/// same hash. The words of the first find nothing then, and the disk is asked about it:
/// here that is the error that no such folder is there, and not "no engine", which would
/// be said of a root that the disk was not asked about.
#[test]
fn a_root_whose_file_is_another_roots_is_asked_of_the_disk() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let folder = new_folder()?;
        let run = folder.join("run/kojast");
        let (root, other) = (folder.join("not there"), folder.join("other"));
        let place = claim(&run, Path::new("the other"), &other, 1, &me)?;
        let text = fs::read_to_string(engine_file(&run, &other))?;
        drop(place);
        let held = held_with(&engine_file(&run, &root), &text)?;
        let refused = Client::new(&run, LIMIT).root(&root).status(0).map(drop);
        let unanswered = refused.err().ok_or("answered")?;
        let Why::Failed(why) = unanswered.why() else {
            return Err(format!("{unanswered:?}").into());
        };
        assert!(why.contains("not there"), "{why}");
        drop(held);
        fs::remove_dir_all(folder)?;
        Ok(())
    })
}

/// W39-fix. A folder of engines that cannot be looked at is not a folder without engines:
/// the client says that it could not look, and why, and not "no engine is running". The
/// name here has a NUL in it, which neither system can be asked about. An error that the
/// system itself gives as "not found", as Windows does for a share whose machine does not
/// answer, has the two tests at the end of this file.
#[test]
fn a_folder_that_cannot_be_looked_at_is_not_one_without_engines() -> Result<(), String> {
    limited(|| {
        let folder = new_folder()?;
        let client = Client::new(folder.join("run/no\0name"), LIMIT);
        let unanswered = client.status(0).map(drop).err().ok_or("answered")?;
        let Why::Failed(why) = unanswered.why() else {
            return Err(format!("{unanswered:?}").into());
        };
        assert!(why.contains("cannot look at"), "{why}");
        fs::remove_dir_all(folder)?;
        Ok(())
    })
}

/// W39. The first rule at the client: an answer is whole only with the end of its line. The
/// same answer is cut in five places, also where only the end is missing, and the engine is
/// gone after it: each is an error, and the whole one is read.
#[test]
fn a_client_takes_no_cut_answer_for_a_whole_one() -> Result<(), String> {
    limited(|| {
        let names: Vec<_> = (0..2000)
            .map(|n| format!("{n}{}", "n".repeat(230)))
            .collect();
        let engine = Engine::start(patient(), &names)?;
        let every_row = Question::new("n").limit(0);
        let real = Client::new(engine.service_folder(), LIMIT).root(engine.root());
        let whole = real.search(&every_row)?.line().to_vec();
        assert!(whole.len() > 2 * (256 << 10), "{}", whole.len());
        let me = system::this_user()?;
        let piece = 256 << 10;
        for length in [1, piece, 2 * piece, whole.len() - 1, whole.len()] {
            let dying = StandIn::new(&me)?;
            let client = dying.client(LIMIT);
            let lines = vec![dying.hello(PROTOCOL)?, whole[..length].to_vec()];
            let said = dying.talk(lines, true);
            let answered = client.search(&every_row);
            match answered {
                Ok(answered) => {
                    assert_eq!(length, whole.len());
                    assert_eq!(answered.line(), whole);
                    assert_eq!(answered.read()?.rows().len(), 2001);
                }
                Err(unanswered) => {
                    assert!(length < whole.len(), "{unanswered:?}");
                    let Why::Failed(why) = unanswered.why() else {
                        return Err(format!("{unanswered:?}").into());
                    };
                    assert!(why.contains("too early"), "{why}");
                }
            }
            joined(said)??;
        }
        Ok(())
    })
}

/// W39. A code is for programs, and one that this program does not know is as none
/// (`docs/versions.md`): the error is still an error, with its words.
#[test]
fn an_error_is_read_with_its_code_and_one_not_known_is_none() -> Result<(), String> {
    limited(|| {
        for (line, code) in [
            (r#"{"error":"words","code":"busy"}"#, Some(Code::Busy)),
            (
                r#"{"code":"too_large","error":"words"}"#,
                Some(Code::TooLarge),
            ),
            (r#"{"error":"words","code":"of_later"}"#, None),
            (r#"{"error":"words","code":7}"#, None),
            (r#"{"error":"words"}"#, None),
            // An answer in all else: the field alone makes it an error.
            (r#"{"total":0,"results":[],"error":"words"}"#, None),
        ] {
            let me = system::this_user()?;
            let refusing = StandIn::new(&me)?;
            let client = refusing.client(LIMIT);
            let lines = vec![refusing.hello(PROTOCOL)?, format!("{line}\n").into_bytes()];
            let said = refusing.talk(lines, false);
            let refused = client.status(3).map(drop);
            let unanswered = refused.err().ok_or("it was answered")?;
            let Why::Refused(refused) = unanswered.why() else {
                return Err(format!("{line}: {unanswered:?}").into());
            };
            assert_eq!((refused.words(), refused.code()), ("words", code), "{line}");
            assert_eq!(joined(said)??, "{\"problems\":3,\"status\":true}\n");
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

/// Fails from the given write on.
struct Breaks(usize);

impl Write for Breaks {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let left = self.0.checked_sub(1);
        self.0 = left.ok_or(std::io::Error::other("the output broke"))?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Read for Breaks {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("the input broke"))
    }
}

/// The engine says so where it says errors, and clients are answered as before.
#[test]
fn an_input_or_output_that_breaks_is_said_and_the_engine_goes_on() -> Result<(), String> {
    type Input = Option<Box<dyn BufRead + Send>>;
    let cases: [(Input, usize, &str); 3] = [
        (
            Some(Box::new(BufReader::new(Breaks(0)))),
            9,
            "the input broke",
        ),
        (None, 0, "the output broke"),
        (
            Some(Box::new(&b"status\nstatus\n"[..])),
            1,
            "the output broke",
        ),
    ];
    for (input, writes, expected) in cases {
        limited(move || {
            let folder = new_folder()?;
            let root = folder.join("root");
            let service = Service {
                folder: folder.join("run/kojast"),
                bounds: patient(),
                or_else: String::new(),
            };
            let (errors, errors_end) = std::io::pipe()?;
            let watched = root.clone();
            let engine = thread::spawn(move || {
                let out = Breaks(writes);
                watch_and_serve(&watched, None, input, out, &service, errors_end)
                    .map_err(|e| e.to_string())
            });
            let mut said = String::new();
            BufReader::new(errors).read_line(&mut said)?;
            assert!(said.contains(expected), "{said:?}");
            let asked = ask(&folder.join("run/kojast"), Some(&root), "status", LIMIT);
            assert!(asked.answer.is_ok(), "{asked:?}");
            // It ends when its root goes away.
            fs::remove_dir_all(&root)?;
            assert!(joined(engine)?.is_err());
            fs::remove_dir_all(folder)?;
            Ok(())
        })?;
    }
    Ok(())
}

/// Neither place can ever get a client.
#[test]
fn why_no_client_can_be_answered_is_said() -> Result<(), String> {
    limited(|| {
        let first = Snapshot::of(&Live::new());
        let latest = Arc::new(Latest::new(first, || 0, || Ok(None)));
        let (owner, _messages) = channel();
        let questions = Questions::new(&Root::of(""), latest, 1, String::new(), owner)?;
        let (errors, errors_end) = std::io::pipe()?;
        let listeners = vec![system::Listener::broken()?, system::Listener::broken()?];
        let complaints = Complaints::to(errors_end)?;
        attend(listeners, b"", &Arc::new(questions), patient(), &complaints)?;
        let mut said = String::new();
        BufReader::new(errors).read_line(&mut said)?;
        assert!(said.contains("clients cannot be answered"), "{said:?}");
        assert!(said.contains("os error"), "{said:?}");
        Ok(())
    })
}

/// A place tries again ten times a second, and there are eight.
#[test]
fn the_same_complaint_is_written_once() -> Result<(), String> {
    limited(|| {
        let (mut errors, errors_end) = std::io::pipe()?;
        let complaints = Complaints::to(errors_end)?;
        let other_place = complaints.clone();
        for _ in 0..3 {
            complaints.say("one".into());
            other_place.say("two".into());
        }
        drop((complaints, other_place));
        let mut said = String::new();
        errors.read_to_string(&mut said)?;
        assert_eq!(said, "kojast: one\nkojast: two\n");
        Ok(())
    })
}

/// A file as an engine holds it, with this in it.
fn held_with(file: &Path, text: &str) -> Fallible<fs::File> {
    let mut held = system::hold(file)?.ok_or("somebody holds it")?;
    held.write_all(text.as_bytes())?;
    Ok(held)
}

/// The file is that of an engine for another root, which is what two roots with the same
/// hash come to. Whoever wants the one is told of the other.
#[test]
fn two_roots_with_one_file_are_not_taken_for_each_other() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let folder = new_folder()?;
        let run = folder.join("run/kojast");
        system::prepare(&run, &me)?;
        let root = folder.join("root");
        let other = folder.join("other");
        // What an engine writes, but under the name for `root`.
        let place = claim(&run, Path::new("the other"), &other, 1, &me)?;
        let text = fs::read_to_string(engine_file(&run, &other))?;
        drop(place);
        let held = held_with(&engine_file(&run, &root), &text)?;

        let start = Instant::now();
        let refused = claim(&run, Path::new("this one"), &root, 1, &me).map(drop);
        let why = refused.map_err(|e| e.to_string()).err().ok_or("claimed")?;
        for part in ["this one", "the other", "same short name"] {
            assert!(why.contains(part), "{why}");
        }
        assert!(
            start.elapsed() < super::TO_TAKE_OVER,
            "it was asked in vain"
        );

        let asked = ask(&run, Some(&root), "status", LIMIT);
        let Err(Why::NoEngine { served, .. }) = asked.answer else {
            return Err(format!("{asked:?}").into());
        };
        assert_eq!(served, [Path::new("the other")]);
        drop(held);
        fs::remove_dir_all(folder)?;
        Ok(())
    })
}

#[test]
fn an_engine_that_says_it_serves_another_root_is_sent_nothing() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let strange = StandIn::new(&me)?;
        let client = strange.asked_by(me);
        let other = hello(Path::new("other"), &strange.folder.join("other"), PROTOCOL)?;
        assert_eq!(joined(strange.talk(vec![other], false))??, "");
        let refused = joined(client)?;
        let Err(Why::Failed(why)) = refused else {
            return Err(format!("{refused:?}").into());
        };
        assert!(why.contains(r#"serves "other""#), "{why}");
        Ok(())
    })
}

/// A client without a root looks at every file. One that it cannot open, one that it does
/// not understand, one of a later version, and one that stays empty.
#[test]
fn a_bad_file_costs_only_its_own_engine() -> Result<(), String> {
    limited(|| {
        let engine = Engine::start(patient(), &[])?;
        let run = engine.service_folder();
        let assert_passed_over = |name: &str, part: &str| -> Fallible<()> {
            let Asked {
                answer,
                passed_over,
            } = ask(&run, None, "status", HOUR);
            assert!(answer.is_ok(), "{name}: {answer:?}");
            let [why] = &passed_over[..] else {
                return Err(format!("{name}: {passed_over:?}").into());
            };
            assert!(why.contains(name) && why.contains(part), "{why}");
            Ok(())
        };
        let later = r#"{"protocol":99,"root":{"another":"form"}}"#;
        let named = r#"{"protocol":99,"version":"9.8.7"}"#;
        // Another protocol may give it another form.
        let odd = r#"{"protocol":99,"version":{"first":9}}"#;
        let root = engine.folder.join("run");
        for (name, text, part) in [
            ("1.engine", "nonsense", "not understood"),
            ("2.engine", later, "version 99"),
            ("3.engine", "", "says nothing"),
            ("5.engine", named, "kojast 9.8.7"),
            (
                "6.engine",
                named,
                concat!("kojast ", env!("CARGO_PKG_VERSION")),
            ),
            ("7.engine", later, "does not name its version"),
            ("8.engine", odd, "does not name its version"),
        ] {
            let held = held_with(&run.join(name), text)?;
            assert_passed_over(name, part)?;
            drop(held);
        }
        // Asked for by its root, it is the answer that names it.
        let held = held_with(&engine_file(&run, &root), later)?;
        let asked = ask(&run, Some(&root), "status", HOUR);
        assert!(
            matches!(&asked.answer, Err(Why::Failed(why)) if why.contains("version 99")),
            "{asked:?}"
        );
        drop(held);

        shut(&run.join("4.engine"))?;
        assert_passed_over("4.engine", "os error")
    })
}

/// W39-3. The only engine holds its file and has not filled it yet, and no root is named. That
/// no engine runs is not true then: a program that believed it would start a second one.
/// First the control, with the root named.
#[test]
fn a_deadline_beside_an_engine_that_still_starts_is_told_as_a_deadline() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let folder = new_folder()?;
        let (run, root) = (folder.join("run/kojast"), folder.join("root"));
        system::prepare(&run, &me)?;
        let file = engine_file(&run, &root);
        let held = system::hold(&file)?.ok_or("not held")?;
        // The second is longer than the 2 seconds after which a client that only looks which
        // engines there are passes such a file over.
        for give_up in [SHORT, Duration::from_secs(3)] {
            let client = Client::new(&run, give_up);
            for client in [client.clone().root(&root), client] {
                let refused = client.status(0).map(drop);
                let unanswered = refused.err().ok_or("answered")?;
                let Why::TimedOut(why) = unanswered.why() else {
                    return Err(format!("{give_up:?}, {client:?}: {unanswered:?}").into());
                };
                assert!(why.contains("still starting"), "{why}");
            }
        }
        drop(held);
        fs::remove_dir_all(&folder)?;
        Ok(())
    })
}

/// W39-3. It fills its file after those 2 seconds and is asked then: its client has time left.
/// However the machine stands still, this is answered.
#[test]
fn the_only_engine_is_waited_for_while_it_starts() -> Result<(), String> {
    use std::io::{Seek, SeekFrom};
    limited(|| {
        let me = system::this_user()?;
        let mut slow = StandIn::new(&me)?;
        let (run, root) = slow.places();
        let text = fs::read(engine_file(&run, &root))?;
        slow.place._file.set_len(0)?;
        let client = Client::new(&run, LIMIT);
        let asking = thread::spawn(move || client.status(0).map_err(|e| format!("{e:?}")));
        thread::sleep(Duration::from_millis(2500));
        if asking.is_finished() {
            return Err(format!("not waited for: {:?}", joined(asking)?).into());
        }
        slow.place._file.seek(SeekFrom::Start(0))?;
        slow.place._file.write_all(&text)?;
        let lines = vec![slow.hello(PROTOCOL)?, b"{}\n".to_vec()];
        let said = slow.talk(lines, false);
        let answered = joined(asking)??;
        assert_eq!(answered.line(), b"{}\n");
        assert_eq!(answered.passed_over(), [""; 0]);
        joined(said)??;
        Ok(())
    })
}

/// W39-3. Windows says 53 if the machine does not answer and 67 if it has no such share, and
/// the standard library calls both "not found". The errors are made by hand, for 53 the system
/// takes some 20 seconds, and given to each place that asks the disk: the look at the folder,
/// whether a file is held, and its text.
#[cfg(windows)]
#[test]
fn a_share_that_cannot_be_reached_is_not_taken_for_an_empty_place() -> Result<(), String> {
    use crate::client::reach::{engine_in, is_there, looked};
    let place = Path::new("the place");
    for code in [53, 67] {
        let error = || std::io::Error::from_raw_os_error(code);
        let folder = is_there(place, Err(error())).map_err(|why| why.to_string());
        let held = looked(place, Err(error())).map(|_| false);
        let text = engine_in(place, Err(error())).map(|_| false);
        for (said, part) in [
            (folder, "is not known"),
            (held, "is not known"),
            (text, "an engine holds it"),
        ] {
            let why = said.err().ok_or(format!("{code}: taken for nothing"))?;
            assert!(why.contains("cannot reach \"the place\""), "{why}");
            assert!(why.contains(part), "{why}");
        }
    }
    for code in [2, 3] {
        let error = std::io::Error::from_raw_os_error(code);
        let folder = is_there(place, Err(error)).map_err(|why| why.to_string());
        assert_eq!(folder, Ok(false), "nothing is there, {code}");
    }
    Ok(())
}

/// W39-3. The listing by itself: a client looks at the folder first, and the share can go
/// between the two. This machine has no such share, which the system says at once.
#[cfg(windows)]
#[test]
fn engines_on_a_share_that_cannot_be_reached_are_not_listed_as_none() {
    let folder = Path::new(r"\\localhost\kojast-no-such-share\engines");
    let listed = crate::client::reach::running(folder, Instant::now(), &mut Vec::new());
    let why = listed.map(drop).map_err(|why| why.to_string());
    let is_told = |why: &String| why.contains("cannot reach");
    assert!(why.as_ref().is_err_and(is_told), "{why:?}");
}

/// W39-3. No root is named and the only file is passed over: it is that of an engine of 0.1.0,
/// it is not understood, or it may not be looked at. An engine runs, or that is not known, so
/// the reason is the answer, and "no engine" does not stand beside it.
#[test]
fn an_only_engine_that_is_passed_over_is_not_told_as_none() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let folder = new_folder()?;
        let run = folder.join("run/kojast");
        system::prepare(&run, &me)?;
        let assert_told = |name: &str, parts: &[&str]| -> Fallible<()> {
            let refused = Client::new(&run, LIMIT).status(0).map(drop);
            let unanswered = refused.err().ok_or("answered")?;
            let Why::Failed(why) = unanswered.why() else {
                return Err(format!("{name}: {unanswered:?}").into());
            };
            assert!(why.contains(name), "{why}");
            assert!(parts.iter().all(|part| why.contains(part)), "{why}");
            // Said once.
            assert_eq!(unanswered.passed_over(), [""; 0], "{why}");
            Ok(())
        };
        let older = r#"{"protocol":1,"watching":"a","resolved":"a","pipe":null}"#;
        for (name, text, parts) in [
            ("1.engine", older, &["version 1", "restart that engine"][..]),
            (
                "2.engine",
                "nonsense",
                &["held by an engine", "not understood"],
            ),
        ] {
            let held = held_with(&run.join(name), text)?;
            assert_told(name, parts)?;
            drop(held);
            fs::remove_file(run.join(name))?;
        }
        shut(&run.join("3.engine"))?;
        assert_told(
            "3.engine",
            &["cannot look at", "whether an engine runs is not known"],
        )?;
        fs::remove_dir_all(folder)?;
        Ok(())
    })
}

/// Makes what nobody can open as a file.
fn shut(path: &Path) -> Fallible<()> {
    #[cfg(windows)]
    fs::create_dir(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(path, "")?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o000))?;
    }
    Ok(())
}

/// W39-3. The engine that was found ends before it is asked, and another begins. The first here
/// does not listen, so the client is still trying when it ends. The other holds its file from
/// the start, so that there is no moment without an engine, and fills it only then: its client
/// waits for it. However the machine stands still, this is answered.
#[test]
fn an_engine_that_begins_when_the_one_that_was_found_ends_is_asked() -> Result<(), String> {
    use std::io::{Seek, SeekFrom};
    limited(|| {
        let me = system::this_user()?;
        let mut next = StandIn::new(&me)?;
        let (run, root) = next.places();
        let text = fs::read(engine_file(&run, &root))?;
        next.place._file.set_len(0)?;
        let other = next.folder.join("other");
        let gone = claim(&run, Path::new("the other"), &other, 1, &me)?;
        let its_text = fs::read_to_string(engine_file(&run, &other))?;
        drop(gone);
        let first = held_with(&engine_file(&run, &other), &its_text)?;
        let client = Client::new(&run, LIMIT);
        let asking = thread::spawn(move || client.status(0).map_err(|e| format!("{e:?}")));
        // Longer than the client looks at the file that says nothing.
        thread::sleep(Duration::from_secs(3));
        drop(first);
        thread::sleep(Duration::from_millis(200));
        if asking.is_finished() {
            return Err(format!("not looked for anew: {:?}", joined(asking)?).into());
        }
        next.place._file.seek(SeekFrom::Start(0))?;
        next.place._file.write_all(&text)?;
        let said = next.talk(
            vec![
                hello(Path::new("as typed"), &root, PROTOCOL)?,
                b"{}\n".to_vec(),
            ],
            false,
        );
        assert_eq!(joined(asking)??.line(), b"{}\n");
        joined(said)??;
        Ok(())
    })
}

/// W39-3. A client whose time has passed gives no file the 2 seconds that one may take to say
/// something. Ten such files would cost 20 seconds at least, and here they cost next to nothing.
#[test]
fn files_that_say_nothing_cost_no_more_than_the_deadline() -> Result<(), String> {
    limited(|| {
        let me = system::this_user()?;
        let folder = new_folder()?;
        let run = folder.join("run/kojast");
        system::prepare(&run, &me)?;
        let held: Fallible<Vec<_>> = (0..10)
            .map(|n| held_with(&run.join(format!("{n}.engine")), ""))
            .collect();
        let held = held?;
        let start = Instant::now();
        let refused = Client::new(&run, Duration::ZERO).status(0).map(drop);
        let took = start.elapsed();
        let unanswered = refused.err().ok_or("answered")?;
        assert!(
            matches!(unanswered.why(), Why::TimedOut(_)),
            "{unanswered:?}"
        );
        assert_eq!(unanswered.passed_over().len(), 10);
        assert!(took < Duration::from_secs(20), "{took:?}");
        drop(held);
        fs::remove_dir_all(folder)?;
        Ok(())
    })
}

/// W39-3. The longest deadline is as long as the documents say.
#[test]
fn the_longest_deadline_is_49_days() {
    let day = Duration::from_secs(24 * 60 * 60);
    let left = crate::client::reach::deadline(Duration::MAX) - Instant::now();
    assert!(left > 48 * day && left <= 49 * day, "{left:?}");
}
