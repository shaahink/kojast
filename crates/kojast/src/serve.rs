//! The served engine: lets other programs of the same user ask the engine. This
//! file has what an engine does for its clients; `client.rs` is the client's side, and the
//! system's part of both is in `serve/`.
//!
//! **Finding each other.** For each root there is a file in a folder of the user's own,
//! named by a hash of the root. An engine holds that file for as long as it lives, and
//! the system lets go of it when the engine ends, in whatever way. So a file that is held
//! says that an engine runs, and one that is not was left over. Two engines cannot hold
//! the same file, so they cannot both serve one root.
//!
//! **One connection, one question.** The engine says its first line, the client asks with
//! one line and gets one. Each of a few threads does this with one client at a time, with
//! a deadline for each half, and makes the answer itself. So a client that is silent or slow
//! holds up its own place, for some seconds, and nothing else. One that has left is noticed
//! only when its answer is sent: a large one is counted before that, in its turn, and
//! others who want one wait for that as well (`questions.rs`). Eight who wait for their turn
//! hold all the places, so whoever comes then waits until one of them is answered or refused.
//!
//! **A large answer is sent while it is made.** What goes wrong then ends the connection before
//! the end of the line, and a line without its end is no answer.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use crate::Error;
use crate::channel::system;
use crate::client::Why;
use crate::client::reach::{EngineFile, engine_file, exchange, read_engine_file};
use crate::protocol::{PROTOCOL, Refusal, Request, VERSION};
use crate::questions::Questions;
use crate::threads::start;

#[cfg(all(test, any(target_os = "linux", windows)))]
#[path = "serve/tests.rs"]
mod tests;

/// How long an engine tries to get the place of one that does not answer.
const TO_TAKE_OVER: Duration = Duration::from_secs(5);

/// What one client may take.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    /// Clients at once. Others wait.
    pub places: u32,
    /// The longest question, in bytes.
    pub line: usize,
    /// The largest answer, in bytes. A larger one is an error and is not cut.
    pub answer: usize,
    /// For sending the whole question.
    pub to_ask: Duration,
    /// For reading the whole answer and closing the connection. It is the time in which we
    /// wait for the client, and not that in which we make more of the answer.
    pub to_read: Duration,
}

impl Default for Bounds {
    fn default() -> Self {
        Bounds {
            places: 8,
            line: 64 << 10,
            answer: 32 << 20,
            to_ask: Duration::from_secs(5),
            to_read: Duration::from_secs(10),
        }
    }
}

/// Where an engine can be found, and what its clients may take.
#[derive(Clone, Debug)]
pub struct Service {
    /// The folder with a file for each root. Only this user may be able to enter it.
    pub folder: PathBuf,
    /// The same for every client.
    pub bounds: Bounds,
    /// Said to a client whose answer is larger than [`Bounds::answer`], right after the
    /// advice to ask for less: how else to get all of it. May be empty.
    pub or_else: String,
}

impl Service {
    /// In the place where `kojast search` looks. An error if this program should not
    /// serve, because it was started as administrator beside ordinary programs.
    pub fn of_this_user() -> Result<Self, Error> {
        let objection = system::objection().map_err(|e| Error::Service(e.to_string()))?;
        if let Some(objection) = objection {
            return Err(Error::Service(objection.into()));
        }
        Ok(Service {
            folder: service_folder()?,
            bounds: Bounds::default(),
            or_else: String::new(),
        })
    }
}

/// Where the engines of this user can be found. An error if the system names no such
/// folder.
pub fn service_folder() -> Result<PathBuf, Error> {
    system::folder().map_err(Error::Service)
}

/// The right to serve one root, for as long as this lives.
pub(crate) struct Place {
    /// Held. Nothing is written to it any more.
    _file: File,
    pub listeners: Vec<system::Listener>,
}

/// Gets the place of the engine for `resolved`. From then on clients can connect, and
/// wait until somebody attends to them.
///
/// An error if another engine has the place. One that has it is asked for its status:
/// an answer proves that it lives, and the question makes it notice if its root is gone.
/// Then, or if a client was just looking whether the file is held, the place becomes free
/// soon, so this tries again for a while. That while ends every wait for the other engine,
/// and not a question to the disk about the root: the other is asked for `resolved`, the
/// root as it is on the disk, and the disk is asked about it again if the other's file does
/// not name it yet (`client/reach.rs`).
pub(crate) fn claim(
    folder: &Path,
    watching: &Path,
    resolved: &Path,
    places: u32,
    user: &system::User,
) -> Result<Place, Error> {
    system::prepare(folder, user).map_err(Error::Service)?;
    let path = engine_file(folder, resolved);
    let broken = |e| Error::io("hold", &path, e);
    let start = Instant::now();
    let mut why = "it does not answer".to_string();
    let mut file = loop {
        if let Some(file) = system::hold(&path).map_err(broken)? {
            break file;
        }
        let Some(left) = TO_TAKE_OVER.checked_sub(start.elapsed()) else {
            let why = format!("an engine already serves {watching:?}, but cannot be asked: {why}");
            return Err(Error::Service(why));
        };
        // Not there yet if that engine has only just begun.
        if let Ok(Some(other)) = read_engine_file(&path)
            && other.resolved != resolved
        {
            let other = other.watching;
            return Err(Error::Service(format!(
                "{watching:?} cannot be served beside {other:?}: by chance both have the same \
                 short name"
            )));
        }
        let (status, until) = (Request::status().line(), Instant::now() + left);
        // Whom it has passed over does not matter here: the root is named.
        let mut passed_over = Vec::new();
        match exchange(
            folder,
            Some(resolved),
            &status,
            user,
            until,
            &mut passed_over,
        ) {
            Ok(_) => {
                let why = format!("an engine already serves {watching:?}");
                return Err(Error::Service(why));
            }
            Err(Why::NoEngine { .. }) => {}
            Err(Why::Failed(e) | Why::TimedOut(e)) => why = e,
            Err(e) => return Err(Error::Service(e.to_string())),
        }
        thread::sleep(Duration::from_millis(20));
    };
    // At once, so that what an engine before has left is not taken for ours.
    file.set_len(0).map_err(|e| Error::io("empty", &path, e))?;
    let listened = system::listen(&path, user, places);
    let (listeners, pipe) = listened.map_err(|e| Error::io("listen beside", &path, e))?;
    let engine = EngineFile {
        protocol: PROTOCOL,
        version: Some(VERSION.into()),
        watching: watching.into(),
        resolved: resolved.into(),
        pipe,
    };
    let text = serde_json::to_vec(&engine).map_err(|e| Error::Service(e.to_string()))?;
    file.write_all(&text)
        .map_err(|e| Error::io("write", &path, e))?;
    Ok(Place {
        _file: file,
        listeners,
    })
}

/// Where an engine that goes on says what went wrong. A thread of its own writes, because
/// whoever has the other end may not read; and it writes the same words only once.
#[derive(Clone)]
pub(crate) struct Complaints(Sender<String>);

impl Complaints {
    pub fn to(mut errors: impl Write + Send + 'static) -> Result<Self, Error> {
        let (send, complaints) = channel::<String>();
        start(move || {
            let mut said = HashSet::new();
            for what in complaints {
                if !said.contains(&what) {
                    // Dropped: if this fails, there is no other place to say so.
                    drop(errors.write_all(format!("kojast: {what}\n").as_bytes()));
                    said.insert(what);
                }
            }
        })?;
        Ok(Complaints(send))
    }

    pub fn say(&self, what: String) {
        // Dropped: nothing. The thread ends only after the last of these senders is gone.
        drop(self.0.send(what));
    }
}

/// Attends to clients, each listener on a thread of its own, until the engine ends.
pub(crate) fn attend(
    listeners: Vec<system::Listener>,
    hello: &[u8],
    questions: &Arc<Questions>,
    bounds: Bounds,
    complaints: &Complaints,
) -> Result<(), Error> {
    for mut listener in listeners {
        let (hello, complaints) = (hello.to_vec(), complaints.clone());
        let questions = Arc::clone(questions);
        start(move || {
            loop {
                match listener.accept() {
                    // What goes wrong with one client is that client's trouble: it has
                    // left or was too slow, and nobody is there to be told.
                    Ok(stream) => match talk(stream, &hello, &questions, &bounds) {
                        Ok(Engine::Ends) => return,
                        Ok(Engine::GoesOn) | Err(_) => {}
                    },
                    // Such as too many open files. The place must not be lost for it.
                    Err(e) => {
                        complaints.say(format!("clients cannot be answered: {e}; trying again"));
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        })?;
    }
    Ok(())
}

enum Engine {
    GoesOn,
    Ends,
}

/// One client, from its coming to its leaving.
fn talk(
    mut stream: system::Stream,
    hello: &[u8],
    questions: &Questions,
    bounds: &Bounds,
) -> io::Result<Engine> {
    let (until, mut left) = (Instant::now() + bounds.to_ask, bounds.to_ask);
    let write = |part: &[u8], until| stream.write(part, until);
    write_all(hello, &mut left, Instant::now, write)?;
    let line = read_line(&mut stream, bounds.line, until)?;
    // One for all pieces.
    let mut left = bounds.to_read;
    let mut to = |piece: &[u8]| {
        let write = |part: &[u8], until| stream.write(part, until);
        write_all(piece, &mut left, Instant::now, write)
    };
    match line {
        Line::None => return Ok(Engine::GoesOn),
        Line::Wrong(why) => to(&why.line())?,
        Line::Text(line) => match questions.answer_to(&line, bounds.answer, &mut to) {
            Some(sent) => sent?,
            None => return Ok(Engine::Ends),
        },
    }
    let until = Instant::now() + left;
    // Until it closes: what it has not read yet would be lost
    // (`what_a_client_has_not_read_is_lost_when_it_is_disconnected`), and what it still
    // sends is dropped.
    drop_the_rest(|room| stream.read(room, until), until)?;
    Ok(Engine::GoesOn)
}

/// Until there is no more, or until the deadline: a client that always has more to send
/// never makes a single read late.
fn drop_the_rest(
    mut read: impl FnMut(&mut [u8]) -> io::Result<usize>,
    until: Instant,
) -> io::Result<()> {
    let mut rest = [0; 4096];
    while read(&mut rest)? > 0 {
        if Instant::now() >= until {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    Ok(())
}

/// Has `write` write all of `bytes`, a part at a time and each until a deadline, and takes the
/// time it needs from what is `left`. The clock is given, for the tests.
fn write_all(
    mut bytes: &[u8],
    left: &mut Duration,
    now: impl Fn() -> Instant,
    mut write: impl FnMut(&[u8], Instant) -> io::Result<usize>,
) -> io::Result<()> {
    while !bytes.is_empty() {
        let begin = now();
        let written = write(bytes, begin + *left);
        *left = left.saturating_sub(now().saturating_duration_since(begin));
        bytes = &bytes[written?..];
        // A client that takes a little each time never makes a single write late.
        if !bytes.is_empty() && left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    Ok(())
}

enum Line {
    Text(String),
    /// Not to be answered as a question; this is why.
    Wrong(Refusal),
    /// The client has closed its end before the line had one.
    None,
}

fn read_line(stream: &mut system::Stream, most: usize, until: Instant) -> io::Result<Line> {
    let (mut line, mut room) = (Vec::new(), [0; 4096]);
    loop {
        let length = stream.read(&mut room, until)?;
        if length == 0 {
            return Ok(Line::None);
        }
        let end = room[..length].iter().position(|byte| *byte == b'\n');
        line.extend(&room[..end.unwrap_or(length)]);
        if line.len() > most {
            return Ok(Line::Wrong(Refusal::LineTooLong(most)));
        }
        if end.is_some() {
            break;
        }
        if Instant::now() >= until {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    let text = String::from_utf8(line);
    Ok(text.map_or(Line::Wrong(Refusal::NotText), Line::Text))
}
