//! What `serve.rs` and `client/reach.rs` need from Windows: a folder of the user's own, a file
//! that one engine holds, and named pipes that only this user can open.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Instant;

use windows_sys::Win32::Foundation::{ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_SHARING_VIOLATION};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, SECURITY_IDENTIFICATION,
};

use super::windows_calls as calls;

/// A SID as text.
pub type User = String;

/// The client's end of a pipe. It is opened for overlapped use, as the engine's end is, so
/// that reading and writing can stop at a time
/// (`the_clients_end_of_a_pipe_stops_waiting_at_its_time_too`). The standard library's own
/// reading and writing are not for such a file, so it is not given out.
pub struct Client(File);

impl Client {
    /// As `Read::read`, but not beyond `until`; then an error of the kind `TimedOut`.
    pub fn read(&mut self, room: &mut [u8], until: Instant) -> io::Result<usize> {
        calls::read(&mut self.0, room, until)
    }

    /// As `Write::write`, but not beyond `until`; then an error of the kind `TimedOut`.
    pub fn write(&mut self, bytes: &[u8], until: Instant) -> io::Result<usize> {
        calls::write(&mut self.0, bytes, until)
    }

    /// A second handle of the same end.
    #[cfg(test)]
    pub fn try_clone(&self) -> io::Result<Self> {
        self.0.try_clone().map(Client)
    }
}

pub fn this_user() -> io::Result<User> {
    calls::this_user()
}

/// Where the files are that say which engines run. Windows keeps this folder closed to
/// other users.
pub fn folder() -> Result<PathBuf, String> {
    let folder = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let folder = folder.filter(|folder| folder.is_absolute());
    let folder = folder.ok_or("LOCALAPPDATA does not name this user's folder")?;
    Ok(folder.join("kojast"))
}

/// Makes the folder if need be.
pub fn prepare(folder: &Path, _user: &User) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| format!("cannot make {folder:?}: {e}"))
}

/// Whether the folder can be trusted: see [`folder`].
pub fn check(_folder: &Path, _user: &User) -> Result<(), String> {
    Ok(())
}

/// Why this program should not serve, if so.
pub fn objection() -> io::Result<Option<&'static str>> {
    let is_elevated = calls::is_elevated_beside_ordinary_programs()?;
    Ok(is_elevated.then_some(
        "an engine that runs as administrator would show your other programs names that \
         only an administrator can list; start it from an ordinary window",
    ))
}

/// The bytes by which a root is told from others.
pub fn bytes_of(root: &Path) -> Vec<u8> {
    let units = root.as_os_str().encode_wide();
    units.flat_map(u16::to_le_bytes).collect()
}

/// Opens the file and holds it until it is closed, which the system does when the
/// process ends. `None` if somebody holds it already, or looks at this moment whether
/// it is held (`a_file_held_for_writing_can_be_read_and_not_held_again`).
pub fn hold(path: &Path) -> io::Result<Option<File>> {
    let mut options = OpenOptions::new();
    let options = options.write(true).create(true).truncate(false);
    unless_held(options.share_mode(FILE_SHARE_READ).open(path))
}

/// Whether an engine holds the file.
pub fn is_held(path: &Path) -> io::Result<bool> {
    let looked = unless_held(OpenOptions::new().write(true).open(path))?;
    Ok(looked.is_none())
}

fn unless_held(opened: io::Result<File>) -> io::Result<Option<File>> {
    match opened {
        Err(e) if calls::is(&e, ERROR_SHARING_VIOLATION) => Ok(None),
        other => other.map(Some),
    }
}

/// One place for a client.
pub struct Listener(File);

/// A client at its place. When dropped, it is sent away.
pub struct Stream<'a>(&'a mut File);

/// Makes `places` for clients, under a name nobody can know before; also gives the name.
pub fn listen(
    _file: &Path,
    user: &User,
    places: u32,
) -> io::Result<(Vec<Listener>, Option<String>)> {
    let name = format!(r"\\.\pipe\kojast-{:032x}", calls::random()?);
    let one = |n| calls::create(&name, user, user, n == 0, places).map(Listener);
    let listeners = (0..places).map(one).collect::<io::Result<_>>()?;
    Ok((listeners, Some(name)))
}

#[cfg(test)]
impl Listener {
    /// One that can never get a client: it is not a pipe.
    pub fn broken() -> io::Result<Self> {
        File::open("NUL").map(Listener)
    }
}

impl Listener {
    /// Waits for a client. A client that has left already is passed over.
    pub fn accept(&mut self) -> io::Result<Stream<'_>> {
        while let Err(e) = calls::connect(&mut self.0) {
            // `a_client_that_came_and_went_does_not_spoil_the_pipe`
            calls::disconnect(&mut self.0)?;
            if !calls::is(&e, ERROR_NO_DATA) {
                return Err(e);
            }
        }
        Ok(Stream(&mut self.0))
    }
}

impl Stream<'_> {
    /// As `Read::read`, but not beyond `until`.
    pub fn read(&mut self, room: &mut [u8], until: Instant) -> io::Result<usize> {
        calls::read(self.0, room, until)
    }

    /// As `Write::write`, but not beyond `until`.
    pub fn write(&mut self, bytes: &[u8], until: Instant) -> io::Result<usize> {
        calls::write(self.0, bytes, until)
    }
}

impl Drop for Stream<'_> {
    fn drop(&mut self) {
        // Dropped: then waiting for the next client fails too, and is tried again there.
        drop(calls::disconnect(self.0));
    }
}

/// Connects to the engine that listens at `pipe`. An error of the kind `NotFound` or
/// `ResourceBusy` means that it may work later. Nothing is sent, and the engine may learn
/// who we are but not act in our name.
pub fn open(_file: &Path, pipe: Option<&str>) -> io::Result<Client> {
    let pipe = pipe.ok_or(io::ErrorKind::NotFound)?;
    let mut options = OpenOptions::new();
    let options = options.read(true).write(true);
    let opened = options
        .custom_flags(FILE_FLAG_OVERLAPPED)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pipe);
    opened.map(Client).map_err(|e| {
        // Every place is taken, or its last client has just left
        // (`what_a_client_has_not_read_is_lost_when_it_is_disconnected`).
        if calls::is(&e, ERROR_PIPE_BUSY) {
            io::ErrorKind::ResourceBusy.into()
        } else {
            e
        }
    })
}

/// The user at the other end (`the_owner_of_a_pipe_can_be_asked_by_its_client`).
pub fn server_of(client: &Client) -> io::Result<User> {
    calls::owner_of(&client.0)
}
