//! `kojast watch --serve`: lets other programs of the same user ask the engine. This
//! file has what an engine does for its clients; `ask.rs` is the client's side, and the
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
//! a deadline for each half. The thread that owns the index only turns an answer into
//! bytes. So a client that is silent, slow or gone holds up its own place, for some
//! seconds, and nothing else.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::ask::{EngineFile, NotAnswered, ask, engine_file, read_engine_file};
use crate::engine::{Post, error_line, question, start};
use crate::misleading::write_json;
use crate::{Error, exact_path};

#[cfg(target_os = "linux")]
#[path = "serve/linux.rs"]
pub(crate) mod system;
#[cfg(windows)]
#[path = "serve/windows.rs"]
pub(crate) mod system;
#[cfg(not(any(target_os = "linux", windows)))]
#[path = "serve/none.rs"]
pub(crate) mod system;
#[cfg(windows)]
#[path = "serve/windows_calls.rs"]
mod windows_calls;

#[cfg(all(test, any(target_os = "linux", windows)))]
#[path = "serve/tests.rs"]
mod tests;

/// Goes up with every change to a line that a client or an engine sends.
pub(crate) const PROTOCOL: u32 = 1;

pub(crate) const NOT_TEXT: &str = "the line is not valid UTF-8";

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
    /// For reading the whole answer once it is there, and closing the connection.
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
        })
    }
}

/// Where the engines of this user can be found. An error if the system names no such
/// folder.
pub fn service_folder() -> Result<PathBuf, Error> {
    system::folder().map_err(Error::Service)
}

/// The first line of an engine, on every way in.
#[derive(Serialize, Deserialize)]
pub(crate) struct Hello {
    /// The root as its user wrote it, made absolute. For showing.
    #[serde(with = "exact_path")]
    pub watching: PathBuf,
    /// The root as the system resolves it: the same for every way to write it.
    #[serde(with = "exact_path")]
    pub resolved: PathBuf,
    pub protocol: u32,
}

/// The first line, with its end.
pub(crate) fn hello(watching: &Path, resolved: &Path, protocol: u32) -> Result<Vec<u8>, Error> {
    let hello = Hello {
        watching: watching.into(),
        resolved: resolved.into(),
        protocol,
    };
    let mut line = Vec::new();
    write_json(&mut line, &hello).map_err(|e| Error::Service(e.to_string()))?;
    line.push(b'\n');
    Ok(line)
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
/// soon, so this tries again for a while.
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
        match ask(folder, Some(resolved), "status", left).answer {
            Ok(_) => {
                let why = format!("an engine already serves {watching:?}");
                return Err(Error::Service(why));
            }
            Err(NotAnswered::NoEngine { .. }) => {}
            Err(NotAnswered::Failed(e)) => why = e,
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

/// Attends to clients, each listener on a thread of its own, until the owner of the
/// index is gone.
pub(crate) fn attend(
    listeners: Vec<system::Listener>,
    hello: &[u8],
    post: &Post,
    bounds: Bounds,
    complaints: &Complaints,
) -> Result<(), Error> {
    for mut listener in listeners {
        let (hello, post, complaints) = (hello.to_vec(), post.clone(), complaints.clone());
        start(move || {
            loop {
                match listener.accept() {
                    // What goes wrong with one client is that client's trouble: it has
                    // left or was too slow, and nobody is there to be told.
                    Ok(stream) => match talk(stream, &hello, &post, &bounds) {
                        Ok(Owner::Gone) => return,
                        Ok(Owner::There) | Err(_) => {}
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

enum Owner {
    There,
    Gone,
}

/// One client, from its coming to its leaving.
fn talk(
    mut stream: system::Stream,
    hello: &[u8],
    post: &Post,
    bounds: &Bounds,
) -> io::Result<Owner> {
    let until = Instant::now() + bounds.to_ask;
    write_all(&mut stream, hello, until)?;
    let answer = match read_line(&mut stream, bounds.line, until)? {
        Line::None => return Ok(Owner::There),
        Line::Wrong(why) => error_line(&why),
        Line::Text(line) => match question(post, line, bounds.answer) {
            Some(answer) => answer,
            None => return Ok(Owner::Gone),
        },
    };
    let until = Instant::now() + bounds.to_read;
    write_all(&mut stream, &answer, until)?;
    // Until it closes: what it has not read yet would be lost
    // (`what_a_client_has_not_read_is_lost_when_it_is_disconnected`), and what it still
    // sends is dropped.
    drop_the_rest(|room| stream.read(room, until), until)?;
    Ok(Owner::There)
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

fn write_all(stream: &mut system::Stream, mut bytes: &[u8], until: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        bytes = &bytes[stream.write(bytes, until)?..];
        // A client that takes a little each time never makes a single write late.
        if !bytes.is_empty() && Instant::now() >= until {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    Ok(())
}

enum Line {
    Text(String),
    /// Not to be answered as a question; this is why.
    Wrong(String),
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
            return Ok(Line::Wrong(format!("the line is longer than {most} bytes")));
        }
        if end.is_some() {
            break;
        }
        if Instant::now() >= until {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    let text = String::from_utf8(line);
    Ok(text.map_or_else(|_| Line::Wrong(NOT_TEXT.into()), Line::Text))
}
