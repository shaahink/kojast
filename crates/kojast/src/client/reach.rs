//! Finding an engine and talking to it: the file that says where it is, the connection, the
//! first line, and a line read whole. All of it is done on the thread that asks, so a question
//! that gives up leaves no thread behind, and nothing of its connection. Every wait for an
//! engine ends at the deadline it is given, by the system's own calls (`serve/`).
//!
//! **Two waits the deadline does not end: a question to the disk about the root, and one about
//! the folder of the engines.** Only a root written as it is on the disk, which is how an
//! engine's file names it (on Windows the `\\?\` form), is found by that text and the disk is
//! not asked (`named`). Any other root is resolved first, also one written as the engine's user
//! wrote it. The folder is asked whether it is there, it is listed, and its files are opened;
//! this user's own is on the machine itself, but a program may name any. How long the disk
//! takes is the system's: for a share that does not answer, some 20 seconds on Windows, for
//! the root and for the folder alike. Only a thread could give up earlier, and none is started.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use kojast_core::exact_path;
use serde::{Deserialize, Serialize};

use super::Why;
use crate::channel::system;
use crate::protocol::{Hello, PROTOCOL, VERSION};
use crate::walk::folder_on_disk;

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

/// What the disk said about `path`, or `None` if nothing is there. `cannot` begins the error.
fn on_disk<T>(cannot: &str, path: &Path, said: io::Result<T>) -> Result<Option<T>, String> {
    match said {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        said => said
            .map(Some)
            .map_err(|e| format!("{cannot} {path:?}: {e}")),
    }
}

/// `None` if nothing, or not all, is written yet. An error says why it is of no use.
pub(crate) fn read_engine_file(path: &Path) -> Result<Option<EngineFile>, String> {
    let Some(text) = on_disk("cannot read", path, fs::read(path))? else {
        return Ok(None);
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

fn failed(why: impl Into<String>) -> Why {
    Why::Failed(why.into())
}

/// The time ran out while this was waited for.
fn late(waiting_for: &str) -> Why {
    Why::TimedOut(format!("no answer from the engine: {waiting_for}"))
}

/// A connection to an engine, read a line at a time.
pub(crate) struct Lines {
    pub client: system::Client,
    /// What has come after the end of the last line.
    ahead: Vec<u8>,
}

impl Lines {
    /// The next line with its end, which has to be here by `until`. Without its end the engine
    /// has ended before it had said everything: both systems make an ordinary end of that
    /// (`a_server_that_dies_looks_like_the_end_of_its_answer`). And a line that is not whole by
    /// then is not given out at all: a part of an answer is none. `what` names it. After an
    /// error the connection is of no use: what had come of the line is gone.
    pub fn next(&mut self, until: Instant, what: &str) -> Result<Vec<u8>, Why> {
        let ended = |how: &str| failed(format!("the engine ended the connection too early{how}"));
        let (mut line, mut looked) = (std::mem::take(&mut self.ahead), 0);
        let mut room = vec![0; 64 << 10];
        loop {
            if let Some(end) = line[looked..].iter().position(|byte| *byte == b'\n') {
                self.ahead = line.split_off(looked + end + 1);
                return Ok(line);
            }
            looked = line.len();
            // Asked here too: an engine that always has a little more never makes one read late.
            if Instant::now() >= until {
                return Err(late(&format!("{what} was not whole in time")));
            }
            match self.client.read(&mut room, until) {
                Ok(0) => return Err(ended("")),
                Ok(length) => line.extend_from_slice(&room[..length]),
                Err(e) if e.kind() == ErrorKind::TimedOut => {
                    return Err(late(&format!("{what} was not whole in time")));
                }
                Err(e) => return Err(ended(&format!(": {e}"))),
            }
        }
    }

    /// Sends `line` and its end, by `until`.
    pub fn send(&mut self, line: &str, until: Instant) -> io::Result<()> {
        let line = format!("{line}\n");
        let mut rest = line.as_bytes();
        while !rest.is_empty() {
            if Instant::now() >= until {
                return Err(ErrorKind::TimedOut.into());
            }
            rest = &rest[self.client.write(rest, until)?..];
        }
        Ok(())
    }
}

/// An engine that has said its first line, and is the one that was looked for.
pub(crate) struct Engine {
    pub hello: Hello,
    pub lines: Lines,
}

/// [`exchange`] for the user that this program runs as.
pub(crate) fn ask(
    folder: &Path,
    root: Option<&Path>,
    request: &str,
    until: Instant,
    passed_over: &mut Vec<String>,
) -> Result<(Hello, Vec<u8>), Why> {
    let user = system::this_user().map_err(|e| failed(format!("who is asking? {e}")))?;
    exchange(folder, root, request, &user, until, passed_over)
}

/// Sends the line `request` to the engine of `root`, or to the only one if no root is named,
/// and gives its first line and the line it answers, with its end. `user` is who the engine
/// must belong to. For `passed_over` see [`running`].
pub(crate) fn exchange(
    folder: &Path,
    root: Option<&Path>,
    request: &str,
    user: &system::User,
    until: Instant,
    passed_over: &mut Vec<String>,
) -> Result<(Hello, Vec<u8>), Why> {
    let mut engine = reach(folder, root, user, until, passed_over)?;
    let sent = engine.lines.send(request, until);
    // An engine that does not want to read all of it may still have said why.
    let line = engine.lines.next(until, "its answer");
    let line = line.map_err(|e| match sent {
        Err(sent) if sent.kind() == ErrorKind::TimedOut => late("it did not take the question"),
        Err(sent) => failed(format!("the question could not be sent: {sent}")),
        Ok(()) => e,
    })?;
    Ok((engine.hello, line))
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
    match on_disk("cannot look at", path, system::is_held(path))? {
        None | Some(false) => Ok(Look::NoEngine),
        Some(true) => Ok(read_engine_file(path)?.map_or(Look::Starting, Look::Runs)),
    }
}

/// The files that are held, and the roots they are for, in the order of the roots. One
/// that says nothing yet is waited for, not long. One that is of no use costs only its own
/// engine: why is added to `passed_over`.
fn running(
    folder: &Path,
    until: Instant,
    passed_over: &mut Vec<String>,
) -> Result<Vec<(PathBuf, PathBuf)>, Why> {
    let broken = |e: io::Error| failed(format!("cannot list {folder:?}: {e}"));
    let listed = on_disk("cannot list", folder, fs::read_dir(folder));
    let Some(items) = listed.map_err(failed)? else {
        return Ok(Vec::new());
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
            Err(why) => passed_over.push(format!("passed over: {why}")),
        }
    }
    all.sort();
    Ok(all.into_iter().map(|(root, path)| (path, root)).collect())
}

/// Between two looks at what may change soon.
const PAUSE: Duration = Duration::from_millis(5);

fn wait(until: Instant, why: &str) -> Result<(), Why> {
    if Instant::now() >= until {
        return Err(late(why));
    }
    thread::sleep(PAUSE);
    Ok(())
}

/// That no engine runs for `root`, with those that do.
fn no_engine(
    folder: &Path,
    root: Option<&Path>,
    until: Instant,
    passed_over: &mut Vec<String>,
) -> Why {
    let asked = root.map(|root| std::path::absolute(root).unwrap_or_else(|_| root.into()));
    match running(folder, until, passed_over) {
        Ok(all) => Why::NoEngine {
            asked,
            served: all.into_iter().map(|(_, root)| root).collect(),
        },
        Err(why) => why,
    }
}

/// `root` as it is on the disk, if it is written so and an engine runs for it: then the file
/// that has the name for these words is held and names them as its root on the disk. The
/// disk is asked nothing about `root`: only its text is looked at, made absolute. `None` for
/// every other root, which has to be resolved.
///
/// The words an engine's user wrote for the root are not looked at. They may go through a
/// link, and where a link leads today only the disk says; an engine answers for the folder
/// that it resolved, and says so in its answers if that folder goes.
fn named(folder: &Path, root: &Path) -> Option<PathBuf> {
    // Dropped: why the words cannot be made absolute. The resolving that follows says it.
    let written: PathBuf = std::path::absolute(root).ok()?.components().collect();
    match look(&engine_file(folder, &written)) {
        // Not so for a file that is another root's: two roots with the same hash.
        Ok(Look::Runs(engine)) if engine.resolved == written => Some(written),
        _ => None,
    }
}

/// Connects to an engine and reads its first line. Nothing is sent before it is certain
/// that the engine belongs to `user`, speaks our version, and serves this root. For
/// `passed_over` see [`running`]. Of all that is waited for here, two things do not end at
/// `until`: the resolving of a root that is not written as it is on the disk, and what the
/// disk is asked about `folder`. See the head of this file.
pub(crate) fn reach(
    folder: &Path,
    root: Option<&Path>,
    user: &system::User,
    until: Instant,
    passed_over: &mut Vec<String>,
) -> Result<Engine, Why> {
    // An error is not "no": a folder that cannot be looked at may have engines.
    let looked = on_disk("cannot look at", folder, fs::metadata(folder));
    let is_there = looked.map_err(failed)?.is_some();
    if is_there {
        system::check(folder, user).map_err(failed)?;
    }
    let place = match root {
        Some(root) => {
            // First by the text of the root, which asks the disk nothing about it.
            let resolved = match named(folder, root) {
                Some(resolved) => resolved,
                None => folder_on_disk(root).map_err(|e| failed(e.to_string()))?,
            };
            Some((engine_file(folder, &resolved), resolved))
        }
        None => None,
    };
    if !is_there {
        return Err(no_engine(folder, root, until, passed_over));
    }
    let (path, resolved) = if let Some((path, resolved)) = place {
        (path, Some(resolved))
    } else {
        let mut all = running(folder, until, passed_over)?;
        match (all.pop(), all.is_empty()) {
            (None, _) => {
                return Err(Why::NoEngine {
                    asked: None,
                    served: Vec::new(),
                });
            }
            (Some((path, _)), true) => (path, None),
            (Some(last), false) => {
                all.push(last);
                return Err(Why::WhichRoot(
                    all.into_iter().map(|(_, root)| root).collect(),
                ));
            }
        }
    };
    loop {
        let engine = match look(&path).map_err(failed)? {
            Look::NoEngine => return Err(no_engine(folder, root, until, passed_over)),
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
            return Err(no_engine(folder, root, until, passed_over));
        }
        let root = &engine.watching;
        match system::open(&path, engine.pipe.as_deref()) {
            Ok(client) => return greet(client, &engine, user, until),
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
    until: Instant,
) -> Result<Engine, Why> {
    let root = &engine.watching;
    let theirs = system::server_of(&client);
    if theirs.map_err(|e| failed(format!("cannot tell whose engine this is: {e}")))? != *user {
        return Err(failed(format!(
            "what answers for {root:?} belongs to another user, so nothing was asked"
        )));
    }
    let mut lines = Lines {
        client,
        ahead: Vec::new(),
    };
    // On Linux a client too many is taken into the engine's queue and waits here for a place;
    // on Windows it is told so when it connects.
    let line = lines
        .next(until, "its first line")
        .map_err(|why| match why {
            Why::TimedOut(why) => Why::TimedOut(format!("{why}; perhaps it has too many clients")),
            other => other,
        })?;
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
    Ok(Engine { hello, lines })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// W39-3. Windows says 53 if the machine does not answer and 67 if it has no such share,
    /// and the standard library calls both "not found". The errors are made by hand: for 53
    /// the system takes some 20 seconds.
    #[test]
    fn a_share_that_cannot_be_reached_is_not_taken_for_an_empty_place() {
        let folder = Path::new("the folder");
        let said = |code| {
            let error = io::Error::from_raw_os_error(code);
            on_disk::<()>("cannot look at", folder, Err(error))
        };
        for code in [53, 67] {
            let why = said(code).err().unwrap_or_default();
            for part in ["cannot reach", "the folder", "is not known"] {
                assert!(why.contains(part), "{code}: {why:?}");
            }
        }
        for code in [2, 3] {
            assert_eq!(said(code), Ok(None), "nothing is there, {code}");
        }
    }

    /// W39-3. The listing by itself: a client looks at the folder first, and the share can go
    /// between the two. This machine has no such share, which the system says at once.
    #[test]
    fn engines_on_a_share_that_cannot_be_reached_are_not_listed_as_none() {
        let folder = Path::new(r"\\localhost\kojast-no-such-share\engines");
        let listed = running(folder, Instant::now(), &mut Vec::new());
        let why = listed.map(drop).map_err(|why| why.to_string());
        assert!(
            why.as_ref().is_err_and(|why| why.contains("cannot reach")),
            "{why:?}"
        );
    }
}
