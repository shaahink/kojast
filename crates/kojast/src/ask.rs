//! Asking a running engine: the client's side of `serve.rs`.

use std::fs;
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use kojast_core::exact_path;
use serde::{Deserialize, Serialize};

use crate::channel::system;
use crate::protocol::{Hello, PROTOCOL, VERSION};
use crate::threads::start;
use crate::walk::folder_on_disk;

/// Why there is no answer. As text it does not say what to do about it, nor which roots are
/// served: who shows it knows how it can be asked again.
#[derive(Debug)]
pub enum NotAnswered {
    /// None runs, or none for this root.
    NoEngine {
        /// The root that was asked for, if one was.
        asked: Option<PathBuf>,
        /// The roots that are served.
        served: Vec<PathBuf>,
    },
    /// No root was named, and these are served.
    WhichRoot(Vec<PathBuf>),
    /// An engine is there, or may be, and this went wrong.
    Failed(String),
}

impl std::fmt::Display for NotAnswered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotAnswered::NoEngine { asked: None, .. } => write!(f, "no engine is running"),
            NotAnswered::NoEngine {
                asked: Some(asked), ..
            } => write!(f, "no engine is running for {asked:?}"),
            NotAnswered::WhichRoot(_) => write!(f, "several engines are running"),
            NotAnswered::Failed(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for NotAnswered {}

/// What the file of an engine says; see `serve.rs`.
#[derive(Serialize, Deserialize)]
pub(crate) struct EngineFile {
    /// First in every version, and looked at before the rest.
    pub protocol: u32,
    /// Of the engine's program; see [`Hello`].
    pub version: Option<String>,
    #[serde(with = "exact_path")]
    pub watching: PathBuf,
    #[serde(with = "exact_path")]
    pub resolved: PathBuf,
    /// On Windows the name of the pipe.
    pub pipe: Option<String>,
}

/// What every version of a file and of a first line has.
#[derive(Deserialize)]
struct Version {
    protocol: u32,
    /// Of the program. Not in those before 0.2.0, and another protocol may give it any form.
    #[serde(default)]
    version: serde_json::Value,
}

impl Version {
    /// Why this program does not ask `engine`, if the two speak different protocols. It names
    /// both sides.
    fn refused(&self, engine: &str) -> Option<String> {
        let Version { protocol, version } = self;
        let program = match version.as_str() {
            Some(version) => format!("is kojast {}", version.escape_debug()),
            None => "does not name its version".into(),
        };
        (*protocol != PROTOCOL).then(|| {
            format!(
                "{engine} speaks version {protocol} of the protocol and {program}; this program \
                 speaks version {PROTOCOL} and is kojast {VERSION}; restart that engine with \
                 this program"
            )
        })
    }
}

const EXTENSION: &str = "engine";

/// How long a file that is held may be empty before a client that only looks which engines
/// there are passes it over. An engine fills it within milliseconds.
const TO_START: Duration = Duration::from_secs(2);

/// The file for this root in `folder`. The hash is FNV-1a with 64 bits, written out here
/// because the one of the standard library may change with its version.
pub(crate) fn engine_file(folder: &Path, resolved: &Path) -> PathBuf {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in system::bytes_of(resolved) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    folder.join(format!("{hash:016x}.{EXTENSION}"))
}

/// `None` if nothing, or not all, is written yet. An error says why it is of no use.
pub(crate) fn read_engine_file(path: &Path) -> Result<Option<EngineFile>, String> {
    let text = match fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        text => text.map_err(|e| format!("{path:?} cannot be read: {e}"))?,
    };
    let strange = |e| format!("{path:?} is held by an engine and is not understood: {e}");
    let version: Version = match serde_json::from_slice(&text) {
        Err(e) if e.is_eof() => return Ok(None),
        version => version.map_err(strange)?,
    };
    if let Some(why) = version.refused(&format!("the engine that holds {path:?}")) {
        return Err(why);
    }
    serde_json::from_slice(&text).map(Some).map_err(strange)
}

/// What came of a question.
#[derive(Debug)]
pub struct Asked {
    /// The line that the engine answered, with its end.
    pub answer: Result<Vec<u8>, NotAnswered>,
    /// Engines that could not be looked at, and why. If no root was named, the one that
    /// was meant may be among them.
    pub passed_over: Vec<String>,
}

/// Sends the line `request` to the engine of `root`, or to the only one if no root is
/// named, and returns the line it answers, with its end.
///
/// The engines are looked for in `folder`. The root can be written in any way that leads
/// to the same folder. Gives up after `give_up`; then a thread may be left that still
/// waits, so this is for programs that end soon.
pub fn ask(folder: &Path, root: Option<&Path>, request: &str, give_up: Duration) -> Asked {
    let (pass_over, passed_over) = channel();
    let answer = answer(folder, root, request, give_up, pass_over);
    Asked {
        answer,
        passed_over: passed_over.try_iter().collect(),
    }
}

fn answer(
    folder: &Path,
    root: Option<&Path>,
    request: &str,
    give_up: Duration,
    pass_over: Sender<String>,
) -> Result<Vec<u8>, NotAnswered> {
    let user = system::this_user().map_err(|e| failed(format!("who is asking? {e}")))?;
    let (folder, request) = (folder.to_path_buf(), request.to_string());
    let root = root.map(Path::to_path_buf);
    let until = Instant::now() + give_up;
    let (send, answer) = channel();
    // Neither system lets a client of the standard library stop waiting by itself.
    let started = start(move || {
        let root = root.as_deref();
        // Dropped: if nobody listens, it was too late, and `ask` has said so.
        drop(send.send(exchange(&folder, root, &request, &user, until, &pass_over)));
    });
    started.map_err(|e| failed(e.to_string()))?;
    // A little longer, so that the thread can say itself what it was waiting for.
    let answered = answer.recv_timeout(give_up + Duration::from_millis(200));
    answered.unwrap_or_else(|_| {
        let seconds = give_up.as_secs_f32();
        Err(failed(format!(
            "no answer from the engine in {seconds} seconds; perhaps it has too many clients"
        )))
    })
}

fn failed(why: impl Into<String>) -> NotAnswered {
    NotAnswered::Failed(why.into())
}

/// [`ask`], waiting as long as it takes once the engine is there. `user` is who the
/// engine must belong to.
pub(crate) fn exchange(
    folder: &Path,
    root: Option<&Path>,
    request: &str,
    user: &system::User,
    until: Instant,
    pass_over: &Sender<String>,
) -> Result<Vec<u8>, NotAnswered> {
    let mut engine = reach(folder, root, user, until, pass_over)?;
    let line = format!("{request}\n");
    let sent = engine.get_mut().write_all(line.as_bytes());
    // An engine that does not want to read all of it may still have said why.
    whole_line(&mut engine).map_err(|e| match sent {
        Err(sent) => failed(format!("the question could not be sent: {sent}")),
        Ok(()) => e,
    })
}

/// A line with its end. Without that the engine has ended before it had said everything:
/// both systems make an ordinary end of it
/// (`a_server_that_dies_looks_like_the_end_of_its_answer`).
fn whole_line(engine: &mut BufReader<system::Client>) -> Result<Vec<u8>, NotAnswered> {
    let mut line = Vec::new();
    let ended = |how: &str| failed(format!("the engine ended the connection too early{how}"));
    match engine.read_until(b'\n', &mut line) {
        Ok(_) if line.ends_with(b"\n") => Ok(line),
        Ok(_) => Err(ended("")),
        Err(e) => Err(ended(&format!(": {e}"))),
    }
}

/// How things stand with one file.
enum Look {
    NoEngine,
    /// It is held, but says nothing yet.
    Starting,
    Runs(EngineFile),
}

/// An error names the file.
fn look(path: &Path) -> Result<Look, String> {
    match system::is_held(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Look::NoEngine),
        Err(e) => Err(format!("cannot look at {path:?}: {e}")),
        Ok(false) => Ok(Look::NoEngine),
        Ok(true) => Ok(read_engine_file(path)?.map_or(Look::Starting, Look::Runs)),
    }
}

/// The files that are held, and the roots they are for, in the order of the roots. One
/// that says nothing yet is waited for, not long. One that is of no use costs only its own
/// engine: why is sent to `pass_over`.
fn running(
    folder: &Path,
    until: Instant,
    pass_over: &Sender<String>,
) -> Result<Vec<(PathBuf, PathBuf)>, NotAnswered> {
    let broken = |e: io::Error| failed(format!("cannot list {folder:?}: {e}"));
    let items = match fs::read_dir(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        items => items.map_err(broken)?,
    };
    let mut all = Vec::new();
    for item in items {
        let path = item.map_err(broken)?.path();
        if path.extension() != Some(EXTENSION.as_ref()) {
            continue;
        }
        let until = until.min(Instant::now() + TO_START);
        let looked = loop {
            match look(&path) {
                Ok(Look::Starting) if Instant::now() < until => thread::sleep(PAUSE),
                Ok(Look::Starting) => {
                    break Err(format!("{path:?} is held by an engine and says nothing"));
                }
                looked => break looked,
            }
        };
        match looked {
            Ok(Look::Runs(engine)) => all.push((engine.watching, path)),
            Ok(_) => {}
            // Dropped: if nobody listens, the client has given up.
            Err(why) => drop(pass_over.send(format!("passed over: {why}"))),
        }
    }
    all.sort();
    Ok(all.into_iter().map(|(root, path)| (path, root)).collect())
}

/// Between two looks at what may change soon.
const PAUSE: Duration = Duration::from_millis(5);

fn wait(until: Instant, why: &str) -> Result<(), NotAnswered> {
    if Instant::now() >= until {
        return Err(failed(format!("no answer from the engine: {why}")));
    }
    thread::sleep(PAUSE);
    Ok(())
}

/// Connects to an engine and reads its first line. Nothing is sent before it is certain
/// that the engine belongs to `user`, speaks our version, and serves this root. For
/// `pass_over` see [`running`].
pub(crate) fn reach(
    folder: &Path,
    root: Option<&Path>,
    user: &system::User,
    until: Instant,
    pass_over: &Sender<String>,
) -> Result<BufReader<system::Client>, NotAnswered> {
    let resolved = root.map(folder_on_disk).transpose();
    let resolved = resolved.map_err(|e| failed(e.to_string()))?;
    let roots = |all: Vec<(PathBuf, PathBuf)>| all.into_iter().map(|(_, root)| root).collect();
    let no_engine = || -> Result<_, NotAnswered> {
        let asked = root.map(|root| std::path::absolute(root).unwrap_or_else(|_| root.into()));
        let served = roots(running(folder, until, pass_over)?);
        Err(NotAnswered::NoEngine { asked, served })
    };
    if !folder.exists() {
        return no_engine();
    }
    system::check(folder, user).map_err(failed)?;
    let path = if let Some(resolved) = &resolved {
        engine_file(folder, resolved)
    } else {
        let mut all = running(folder, until, pass_over)?;
        match (all.pop(), all.is_empty()) {
            (None, _) => {
                return Err(NotAnswered::NoEngine {
                    asked: None,
                    served: Vec::new(),
                });
            }
            (Some((path, _)), true) => path,
            (Some(last), false) => {
                all.push(last);
                return Err(NotAnswered::WhichRoot(roots(all)));
            }
        }
    };
    loop {
        let engine = match look(&path).map_err(failed)? {
            Look::NoEngine => return no_engine(),
            Look::Starting => {
                wait(until, "it is still starting")?;
                continue;
            }
            Look::Runs(engine) => engine,
        };
        // Two roots with the same hash.
        if resolved
            .as_ref()
            .is_some_and(|root| *root != engine.resolved)
        {
            return no_engine();
        }
        let root = &engine.watching;
        match system::open(&path, engine.pipe.as_deref()) {
            Ok(client) => return greet(client, &engine, user),
            // What the file says is still that of an engine before, or the socket is not
            // made yet (`a_socket_whose_server_is_gone_refuses_and_its_name_stays`).
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
                wait(until, "it does not listen")?;
            }
            Err(e) if e.kind() == ErrorKind::ResourceBusy => {
                wait(until, "it has too many clients")?;
            }
            Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                return Err(failed(format!(
                    "the engine of {root:?} may not be asked by this program: {e}"
                )));
            }
            Err(e) => return Err(failed(format!("cannot ask the engine of {root:?}: {e}"))),
        }
    }
}

/// Reads the first line of the engine at the other end, if it is the right one.
pub(crate) fn greet(
    client: system::Client,
    engine: &EngineFile,
    user: &system::User,
) -> Result<BufReader<system::Client>, NotAnswered> {
    let root = &engine.watching;
    let theirs = system::server_of(&client);
    if theirs.map_err(|e| failed(format!("cannot tell whose engine this is: {e}")))? != *user {
        return Err(failed(format!(
            "what answers for {root:?} belongs to another user, so nothing was asked"
        )));
    }
    let mut client = BufReader::new(client);
    let line = whole_line(&mut client)?;
    let strange = |e: serde_json::Error| failed(format!("the engine's first line is strange: {e}"));
    let version: Version = serde_json::from_slice(&line).map_err(strange)?;
    if let Some(why) = version.refused(&format!("the engine of {root:?}")) {
        return Err(failed(why));
    }
    let hello: Hello = serde_json::from_slice(&line).map_err(strange)?;
    if hello.resolved != engine.resolved {
        return Err(failed(format!(
            "the engine that was found for {root:?} serves {:?}",
            hello.watching
        )));
    }
    Ok(client)
}
