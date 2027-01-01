//! What `serve.rs` and `client/reach.rs` need from Linux: a folder of the user's own, a file that
//! one engine locks, and a socket beside it that only this user can open.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{FlockOperation, flock};
use rustix::net::sockopt::socket_peercred;
use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with};

pub use rustix::process::Uid as User;

/// The client's end: as the engine's end, a socket that never waits by itself.
pub type Client = Stream;

/// Only for this user. The sticky bit keeps the file from being cleared away after some
/// hours, says the XDG base directory specification.
const OURS: u32 = 0o1600;

#[expect(clippy::unnecessary_wraps, reason = "on Windows it can fail")]
pub fn this_user() -> io::Result<User> {
    Ok(rustix::process::geteuid())
}

/// Where the files and sockets are. The system makes the folder above it at login.
pub fn folder() -> Result<PathBuf, String> {
    let named = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let usual = || PathBuf::from(format!("/run/user/{}", rustix::process::geteuid().as_raw()));
    let above = named
        .filter(|folder| folder.is_absolute())
        .unwrap_or_else(usual);
    if !above.is_dir() {
        return Err(format!(
            "there is no folder {above:?}; set XDG_RUNTIME_DIR to a folder that only you can enter"
        ));
    }
    Ok(above.join("kojast"))
}

/// Makes the folder if need be, and checks it.
pub fn prepare(folder: &Path, user: &User) -> Result<(), String> {
    match DirBuilder::new().mode(0o700).create(folder) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => {
            Err(format!("cannot make {folder:?}: {e}"))
        }
        _ => check(folder, user),
    }
}

/// Whether the folder and the one above it are closed to all others. If so, nobody else
/// can reach a socket in it, whatever its own mode
/// (`a_socket_cannot_be_reached_through_a_folder_that_may_not_be_entered`).
pub fn check(folder: &Path, user: &User) -> Result<(), String> {
    let above = folder.parent().ok_or("the folder has none above it")?;
    // The one above may be a link: who can change it is what counts.
    for (path, meta) in [
        (above, fs::metadata(above)),
        (folder, fs::symlink_metadata(folder)),
    ] {
        let meta = meta.map_err(|e| format!("cannot look at {path:?}: {e}"))?;
        if !meta.is_dir() || meta.uid() != user.as_raw() || meta.mode() & 0o077 != 0 {
            return Err(format!(
                "{path:?} is not a folder of this user that is closed to all others (mode 0700)"
            ));
        }
    }
    Ok(())
}

/// Why this program should not serve, if so.
#[expect(clippy::unnecessary_wraps, reason = "on Windows it can fail")]
pub fn objection() -> io::Result<Option<&'static str>> {
    Ok(None)
}

/// The bytes by which a root is told from others.
pub fn bytes_of(root: &Path) -> Vec<u8> {
    root.as_os_str().as_bytes().to_vec()
}

/// Opens the file and locks it until it is closed, which the system does when the
/// process ends. `None` if somebody holds it already, or looks at this moment whether
/// it is held (`a_lock_is_refused_to_a_second_holder_and_goes_with_its_process`). The
/// file is never removed: whoever had it open could then lock a file without a name.
pub fn hold(path: &Path) -> io::Result<Option<File>> {
    let mut options = OpenOptions::new();
    let options = options.write(true).create(true).truncate(false);
    let file = options.mode(0o600).open(path)?;
    if !locks(&file, FlockOperation::NonBlockingLockExclusive)? {
        return Ok(None);
    }
    file.set_permissions(Permissions::from_mode(OURS))?;
    Ok(Some(file))
}

/// Whether an engine holds the file.
pub fn is_held(path: &Path) -> io::Result<bool> {
    Ok(!locks(
        &File::open(path)?,
        FlockOperation::NonBlockingLockShared,
    )?)
}

fn locks(file: &File, how: FlockOperation) -> io::Result<bool> {
    match flock(file, how).map_err(io::Error::from) {
        Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(false),
        other => other.map(|()| true),
    }
}

fn socket_beside(file: &Path) -> PathBuf {
    file.with_extension("sock")
}

/// One place for a client. All places share the socket.
pub struct Listener {
    socket: Arc<UnixListener>,
    user: User,
}

/// One end of a connection: a client at its place, or the client's own end.
pub struct Stream(UnixStream);

/// Makes `places` for clients, at a socket beside `file`, which the caller must hold:
/// what is there already was then left by an engine that is gone
/// (`a_socket_whose_server_is_gone_refuses_and_its_name_stays`).
pub fn listen(
    file: &Path,
    user: &User,
    places: u32,
) -> io::Result<(Vec<Listener>, Option<String>)> {
    let path = socket_beside(file);
    match fs::remove_file(&path) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let socket = Arc::new(UnixListener::bind(&path)?);
    fs::set_permissions(&path, Permissions::from_mode(OURS))?;
    let one = |_| Listener {
        socket: Arc::clone(&socket),
        user: *user,
    };
    Ok(((0..places).map(one).collect(), None))
}

#[cfg(test)]
impl Listener {
    /// One that can never get a client: its socket does not listen.
    pub fn broken() -> io::Result<Self> {
        let (one, _) = UnixStream::pair()?;
        Ok(Listener {
            socket: Arc::new(std::os::fd::OwnedFd::from(one).into()),
            user: this_user()?,
        })
    }
}

impl Listener {
    /// Waits for a client of our own user; any other is sent away.
    pub fn accept(&mut self) -> io::Result<Stream> {
        loop {
            let (stream, _) = self.socket.accept()?;
            if other_end_of(&stream)? == self.user {
                stream.set_nonblocking(true)?;
                return Ok(Stream(stream));
            }
        }
    }
}

impl Stream {
    /// A second handle of the same end.
    #[cfg(test)]
    pub fn try_clone(&self) -> io::Result<Self> {
        self.0.try_clone().map(Stream)
    }

    /// As `Read::read`, but not beyond `until`.
    pub fn read(&mut self, room: &mut [u8], until: Instant) -> io::Result<usize> {
        self.until(PollFlags::IN, until, |stream| stream.read(room))
    }

    /// As `Write::write`, but not beyond `until`.
    pub fn write(&mut self, bytes: &[u8], until: Instant) -> io::Result<usize> {
        self.until(PollFlags::OUT, until, |stream| stream.write(bytes))
    }

    /// The socket itself never waits. Its own time limit would begin anew for each part
    /// of one write, so a client that reads drop by drop could go on for ever.
    fn until(
        &mut self,
        what: PollFlags,
        until: Instant,
        mut act: impl FnMut(&mut UnixStream) -> io::Result<usize>,
    ) -> io::Result<usize> {
        loop {
            match act(&mut self.0) {
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                other => return other,
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ErrorKind::TimedOut.into());
            }
            let left = Timespec::try_from(left).map_err(io::Error::other)?;
            match poll(&mut [PollFd::new(&self.0, what)], Some(&left)) {
                Err(rustix::io::Errno::INTR) | Ok(_) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}

/// Connects to the engine that holds `file`. An error of the kind `NotFound`,
/// `ConnectionRefused` or `ResourceBusy` means that it may work later. Nothing is sent, and
/// nothing is waited for: the standard library's connect waits, for as long as it takes,
/// while more clients are in the engine's queue than it holds
/// (`a_socket_that_never_waits_is_told_at_once_that_the_queue_is_full`).
pub fn open(file: &Path, _pipe: Option<&str>) -> io::Result<Client> {
    let address = SocketAddrUnix::new(socket_beside(file))?;
    let flags = SocketFlags::NONBLOCK | SocketFlags::CLOEXEC;
    let socket = socket_with(AddressFamily::UNIX, SocketType::STREAM, flags, None)?;
    match connect(&socket, &address) {
        Err(rustix::io::Errno::AGAIN) => Err(ErrorKind::ResourceBusy.into()),
        connected => {
            connected?;
            Ok(Stream(socket.into()))
        }
    }
}

/// The user at the other end (`both_ends_of_a_socket_can_be_asked_for_their_user`).
pub fn server_of(client: &Client) -> io::Result<User> {
    other_end_of(&client.0)
}

fn other_end_of(stream: &UnixStream) -> io::Result<User> {
    Ok(socket_peercred(stream)?.uid)
}
