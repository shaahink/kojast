//! The first Kojast on Linux: it holds a file, and listens at a socket beside it.

use std::fs::{File, TryLockError};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{Ask, LONGEST, Role};

/// How long a second start tries to reach the first, which may itself have just begun.
const TO_REACH: Duration = Duration::from_secs(2);

/// How long one that connects has to say what it wants.
const TO_SAY: Duration = Duration::from_secs(1);

/// The one that runs.
pub struct First {
    /// Held as long as this lives: whoever holds it is the first.
    _held: File,
    socket: PathBuf,
    listener: UnixListener,
}

impl First {
    /// In the user's folder for the running session, which the system empties at its end
    /// and nobody else can enter.
    pub fn or_hand_over(name: &str, ask: &Ask) -> Result<Role, String> {
        let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let folder = folder.filter(|folder| folder.has_root());
        let folder =
            folder.ok_or("the system names no folder for the session (XDG_RUNTIME_DIR)")?;
        Self::in_folder(&folder, name, ask).map_err(|e| e.to_string())
    }

    fn in_folder(folder: &Path, name: &str, ask: &Ask) -> io::Result<Role> {
        let socket = folder.join(format!("{name}.sock"));
        let until = Instant::now() + TO_REACH;
        let held = File::create(folder.join(format!("{name}.lock")))?;
        loop {
            match held.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(e)) => return Err(e),
            }
            match hand_over(&socket, ask) {
                Ok(()) => return Ok(Role::Second),
                Err(e) if Instant::now() >= until => return Err(e),
                // Not there yet, or at its end: then the file is free soon.
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        // Dropped: the error that there is none, left over from one that was ended.
        drop(std::fs::remove_file(&socket));
        Ok(Role::First(First {
            listener: UnixListener::bind(&socket)?,
            socket,
            _held: held,
        }))
    }

    /// Listens from now on, on a thread of its own that ends with the process.
    pub fn listen(&self, tell: impl Fn(Ask) + Send + 'static) -> io::Result<()> {
        let listener = self.listener.try_clone()?;
        let thread = std::thread::Builder::new().name("instance".into());
        let heard = move || {
            for stream in listener.incoming() {
                // Dropped: why one of them was not understood. It says so to its person.
                if let Some(ask) = stream.ok().and_then(|stream| heard(stream).ok().flatten()) {
                    tell(ask);
                }
            }
        };
        thread.spawn(heard).map(drop)
    }
}

impl Drop for First {
    fn drop(&mut self) {
        // Dropped: the error that it is gone already.
        drop(std::fs::remove_file(&self.socket));
    }
}

/// What one that connected wants. It is told that it was heard.
fn heard(mut stream: UnixStream) -> io::Result<Option<Ask>> {
    stream.set_read_timeout(Some(TO_SAY))?;
    let mut said = Vec::new();
    (&stream).take(LONGEST as u64).read_to_end(&mut said)?;
    let ask = Ask::read(&said);
    if ask.is_some() {
        stream.write_all(b"heard")?;
    }
    Ok(ask)
}

fn hand_over(socket: &Path, ask: &Ask) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(TO_REACH))?;
    stream.write_all(ask.as_text().as_bytes())?;
    stream.shutdown(Shutdown::Write)?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    match answer.as_str() {
        "heard" => Ok(()),
        _ => Err(io::Error::other("the Kojast that runs did not take it")),
    }
}

#[cfg(test)]
mod tests {
    use super::super::What;
    use super::*;
    use crate::settings::tests::Folder;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn a_second_start_is_told_to_the_first_and_a_third_is_first_when_that_has_ended() -> TestResult
    {
        let folder = Folder::new("instance")?;
        let (show, search) = (Ask::default(), |text: &str| Ask {
            what: What::Search(text.into()),
            root: None,
        });
        // What one that was ended has left behind is in nobody's way.
        drop(UnixListener::bind(folder.0.join("made-up.sock"))?);
        let Role::First(first) = First::in_folder(&folder.0, "made-up", &show)? else {
            return Err("the first is not the first".into());
        };
        let (send, told) = std::sync::mpsc::channel();
        // Dropped: nothing. The other end is held below.
        first.listen(move |ask| drop(send.send(ask)))?;
        for text in ["one", "two"] {
            let second = First::in_folder(&folder.0, "made-up", &search(text))?;
            assert!(matches!(second, Role::Second));
            assert_eq!(told.recv_timeout(TO_REACH)?, search(text));
        }
        // Another name is another Kojast.
        let other = First::in_folder(&folder.0, "other", &show)?;
        assert!(matches!(other, Role::First(_)));

        drop(first);
        let third = First::in_folder(&folder.0, "made-up", &show)?;
        assert!(matches!(third, Role::First(_)));
        Ok(())
    }
}
