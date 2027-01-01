//! Fact tests: what the systems really do about pipes, sockets and files that are held,
//! asserted on the real system. `src/serve.rs` and what is below it rely on them and name
//! them in comments. Run as an ordinary user. Every wait has an end.

use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

/// How long to wait for something the system is expected to do at once.
const LIMIT: Duration = Duration::from_secs(20);

/// A new folder, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("kojast-serve-facts-{}-{n}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            match std::fs::create_dir(&folder) {
                // Left from a stopped run whose process had the same number.
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                made => return made.map(|()| Folder(folder)),
            }
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {:?}: {e}", self.0);
        }
    }
}

#[cfg(windows)]
#[path = "../src/serve/windows_calls.rs"]
mod calls;

#[cfg(windows)]
mod windows {
    use super::calls::{
        PIPE_BUFFER, connect, create, disconnect, is_elevated_beside_ordinary_programs, owner_of,
        random, read, this_user, write,
    };
    use super::{Folder, LIMIT, TestResult};
    use std::fs::{self, File, OpenOptions};
    use std::io::{self, ErrorKind, Read, Write};
    use std::os::windows::fs::OpenOptionsExt;
    use std::process::Command;
    use std::time::{Duration, Instant};

    /// `LocalService`, a user that exists everywhere and is not the one who tests.
    const SOMEBODY_ELSE: &str = "S-1-5-19";
    const FILE_SHARE_READ: u32 = 1;

    fn new_name() -> io::Result<String> {
        Ok(format!(r"\\.\pipe\kojast-facts-{:032x}", random()?))
    }

    /// A pipe of ours with one instance, and its name.
    fn pipe() -> io::Result<(File, String)> {
        let (name, me) = (new_name()?, this_user()?);
        Ok((create(&name, &me, &me, true, 1)?, name))
    }

    fn open(name: &str) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).open(name)
    }

    fn code<T>(result: io::Result<T>) -> Option<i32> {
        result.err().and_then(|e| e.raw_os_error())
    }

    /// The client and the pipe once both are connected. A pipe that was used before is
    /// busy until its server waits again, so the client has to try more than once.
    fn meet(mut pipe: File, name: &str) -> Result<(File, File), Box<dyn std::error::Error>> {
        let waiting = std::thread::spawn(move || connect(&mut pipe).map(|()| pipe));
        let start = Instant::now();
        let client = loop {
            match open(name) {
                Err(e) if e.raw_os_error() == Some(231) && start.elapsed() < LIMIT => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                other => break other?,
            }
        };
        Ok((client, waiting.join().map_err(|_| "it panicked")??))
    }

    fn soon() -> Instant {
        Instant::now() + LIMIT
    }

    /// The list is read back by .NET, so not by our own code.
    #[test]
    fn a_pipe_names_one_user_and_refuses_everybody_else() -> TestResult {
        let (name, me) = (new_name()?, this_user()?);
        let _pipe = create(&name, &me, &me, true, 1)?;
        let short = name.trim_start_matches(r"\\.\pipe\");
        // Every user as a SID in full: the short text form of a descriptor writes some
        // well-known users as two letters (the built-in administrator of a hosted
        // runner is `LA`), and then says the same thing in other words.
        let script = format!(
            "$c = New-Object IO.Pipes.NamedPipeClientStream('.', '{short}', 'InOut'); \
             $c.Connect(20000); $sid = [Security.Principal.SecurityIdentifier]; \
             $s = $c.GetAccessControl(); \
             [Security.Principal.WindowsIdentity]::GetCurrent().User.Value; \
             'owner ' + $s.GetOwner($sid).Value; \
             'protected ' + $s.AreAccessRulesProtected; \
             foreach ($r in $s.GetAccessRules($true, $true, $sid)) {{ \
             '{{0}} {{1}} 0x{{2:x}} inherited {{3}}' -f $r.IdentityReference.Value, \
             $r.AccessControlType, [int]$r.PipeAccessRights, $r.IsInherited }}"
        );
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &script])
            .output()?;
        let said = String::from_utf8(output.stdout)?;
        // 0x12019f: read, write, and what belongs to them. Nothing after the one entry.
        let expected = format!(
            "{me}\r\nowner {me}\r\nprotected True\r\n{me} Allow 0x12019f inherited False\r\n"
        );
        assert_eq!(
            said,
            expected,
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        // The owner alone does not open it: the list decides.
        let name = new_name()?;
        let _pipe = create(&name, &me, SOMEBODY_ELSE, true, 1)?;
        assert_eq!(code(open(&name)), Some(5), "access denied");
        // ERROR_INVALID_OWNER: nobody can give a pipe a false owner.
        let forged = create(&new_name()?, SOMEBODY_ELSE, &me, true, 1);
        assert_eq!(code(forged), Some(1307));
        Ok(())
    }

    /// Run as an ordinary user, or on a machine where all programs have the same rights.
    #[test]
    fn a_program_that_was_not_elevated_is_told_so() -> TestResult {
        assert!(!is_elevated_beside_ordinary_programs()?);
        Ok(())
    }

    #[test]
    fn the_owner_of_a_pipe_can_be_asked_by_its_client() -> TestResult {
        let (_pipe, name) = pipe()?;
        assert_eq!(owner_of(&open(&name)?)?, this_user()?);
        // A file of the system belongs to somebody else.
        let system = std::env::var("SystemRoot")? + r"\System32\ntdll.dll";
        assert_ne!(owner_of(&File::open(system)?)?, this_user()?);
        Ok(())
    }

    #[test]
    fn a_pipe_can_be_the_first_of_its_name_only_once() -> TestResult {
        let (name, me) = (new_name()?, this_user()?);
        let first = create(&name, &me, &me, true, 2)?;
        assert_eq!(code(create(&name, &me, &me, true, 2)), Some(5));
        let second = create(&name, &me, &me, false, 2)?;
        // All instances busy is not the same as no pipe.
        assert_eq!(code(create(&name, &me, &me, false, 2)), Some(231));
        let clients = (open(&name)?, open(&name)?);
        assert_eq!(code(open(&name)), Some(231), "busy");
        drop((first, second, clients));
        assert_eq!(code(open(&name)), Some(2), "not found");
        create(&name, &me, &me, true, 2)?;
        Ok(())
    }

    #[test]
    fn what_a_client_has_not_read_is_lost_when_it_is_disconnected() -> TestResult {
        let (mut pipe, name) = pipe()?;
        let mut client = open(&name)?;
        connect(&mut pipe)?;
        assert_eq!(write(&mut pipe, b"answer", soon())?, 6);
        disconnect(&mut pipe)?;
        let mut room = [0; 8];
        assert!(!matches!(client.read(&mut room), Ok(1..)));

        // Until the server waits again, there is no place for the next.
        assert_eq!(code(open(&name)), Some(231));

        // If the server waits until the client has closed, nothing is lost.
        drop(client);
        let (mut client, mut pipe) = meet(pipe, &name)?;
        write(&mut pipe, b"answer", soon())?;
        assert_eq!(client.read(&mut room)?, 6);
        drop(client);
        assert_eq!(read(&mut pipe, &mut room, soon())?, 0);
        Ok(())
    }

    /// The client reads nothing, so the write cannot end by itself.
    #[test]
    fn a_cancelled_read_or_write_has_ended_and_the_pipe_goes_on() -> TestResult {
        let (mut pipe, name) = pipe()?;
        let mut client = open(&name)?;
        connect(&mut pipe)?;
        let mut room = [0; 8];
        let late = |result: io::Result<usize>| result.map_err(|e| e.kind());
        let now = Instant::now();
        assert_eq!(
            late(read(&mut pipe, &mut room, now)),
            Err(ErrorKind::TimedOut)
        );

        let part = vec![b'x'; PIPE_BUFFER as usize];
        let mut written = 0;
        let error = loop {
            match write(&mut pipe, &part, Instant::now() + Duration::from_millis(50)) {
                Ok(length) => written += length,
                Err(e) => break e,
            }
            assert!(written < 100 << 20, "the pipe takes everything");
        };
        assert_eq!(error.kind(), ErrorKind::TimedOut);

        // What was cancelled has left the pipe usable, both ways.
        client.write_all(b"question")?;
        assert_eq!(read(&mut pipe, &mut room, soon())?, 8);
        assert_eq!(&room, b"question");
        client.read_exact(&mut vec![0; written])?;
        assert_eq!(write(&mut pipe, b"answer", soon())?, 6);
        let length = client.read(&mut room)?;
        // The cancelled write may have left some of its bytes before the answer.
        assert!(length > 0);
        Ok(())
    }

    #[test]
    fn a_client_that_came_and_went_does_not_spoil_the_pipe() -> TestResult {
        let (mut pipe, name) = pipe()?;
        // Before the server waits for the first time, a client can come and go.
        drop(open(&name)?);
        assert_eq!(code(connect(&mut pipe)), Some(232), "ERROR_NO_DATA");
        disconnect(&mut pipe)?;
        // Later only while it waits.
        for _ in 0..20 {
            let client;
            (client, pipe) = meet(pipe, &name)?;
            drop(client);
            assert_eq!(read(&mut pipe, &mut [0; 8], soon())?, 0);
            disconnect(&mut pipe)?;
        }
        let (mut client, mut pipe) = meet(pipe, &name)?;
        client.write_all(b"x")?;
        assert_eq!(read(&mut pipe, &mut [0; 8], soon())?, 1);
        Ok(())
    }

    /// The client opens its end for overlapped use, as the server made its own. Then the
    /// calls that stop the server's waiting stop the client's: a read with nothing to read,
    /// and a write that the server does not take. What was cancelled leaves the pipe usable,
    /// and a server that is gone is the end of what it said, as for a plain client.
    #[test]
    fn the_clients_end_of_a_pipe_stops_waiting_at_its_time_too() -> TestResult {
        const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
        let (mut pipe, name) = pipe()?;
        let mut options = OpenOptions::new();
        let options = options.read(true).write(true);
        let mut client = options.custom_flags(FILE_FLAG_OVERLAPPED).open(&name)?;
        connect(&mut pipe)?;
        let mut room = [0; 8];
        let late = |result: io::Result<usize>| result.map_err(|e| e.kind());
        let now = Instant::now();
        assert_eq!(
            late(read(&mut client, &mut room, now)),
            Err(ErrorKind::TimedOut)
        );

        let part = vec![b'x'; PIPE_BUFFER as usize];
        let mut written = 0;
        let error = loop {
            match write(
                &mut client,
                &part,
                Instant::now() + Duration::from_millis(50),
            ) {
                Ok(length) => written += length,
                Err(e) => break e,
            }
            assert!(written < 100 << 20, "the pipe takes everything");
        };
        assert_eq!(error.kind(), ErrorKind::TimedOut);

        // The server reads what the client wrote before its time ran out, and answers.
        let mut taken = 0;
        while taken < written {
            taken += read(&mut pipe, &mut vec![0; PIPE_BUFFER as usize], soon())?;
        }
        assert_eq!(write(&mut pipe, b"half an ans", soon())?, 11);
        drop(pipe);
        let mut said = Vec::new();
        loop {
            let mut room = [0; 64];
            match read(&mut client, &mut room, soon())? {
                0 => break,
                length => said.extend_from_slice(&room[..length]),
            }
        }
        assert_eq!(said, b"half an ans");
        Ok(())
    }

    /// The standard library makes an ordinary end of a server that is gone.
    #[test]
    fn a_server_that_dies_looks_like_the_end_of_its_answer() -> TestResult {
        let (mut pipe, name) = pipe()?;
        let mut client = open(&name)?;
        connect(&mut pipe)?;
        write(&mut pipe, b"half an ans", soon())?;
        drop(pipe);
        let mut said = Vec::new();
        client.read_to_end(&mut said)?;
        assert_eq!(said, b"half an ans");
        Ok(())
    }

    #[test]
    fn a_file_held_for_writing_can_be_read_and_not_held_again() -> TestResult {
        let folder = Folder::new()?;
        let path = folder.0.join("held");
        let hold = || {
            let mut options = OpenOptions::new();
            let options = options.write(true).create(true).truncate(false);
            options.share_mode(FILE_SHARE_READ).open(&path)
        };
        let look = || OpenOptions::new().write(true).open(&path);
        let mut held = hold()?;
        held.write_all(b"text")?;
        assert_eq!(code(hold()), Some(32), "sharing violation");
        assert_eq!(code(look()), Some(32));
        assert_eq!(fs::read(&path)?, b"text");
        drop(held);
        let looking = look()?;
        // Whoever looks is in the way of a new holder as long as it looks.
        assert_eq!(code(hold()), Some(32));
        drop(looking);
        hold()?;
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{Folder, LIMIT, TestResult};
    use rustix::fs::{FlockOperation, flock};
    use rustix::net::{
        AddressFamily, SocketAddrUnix, SocketFlags, SocketType, bind, connect, listen, socket_with,
    };
    use std::fs::{self, OpenOptions};
    use std::io::{BufRead, BufReader, ErrorKind};
    use std::os::fd::OwnedFd;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::process::{Command, Stdio};
    use std::sync::{Mutex, MutexGuard, PoisonError};
    use std::time::Instant;

    #[test]
    fn a_lock_is_refused_to_a_second_holder_and_goes_with_its_process() -> TestResult {
        let folder = Folder::new()?;
        let path = folder.0.join("lock");
        fs::write(&path, "")?;
        // `flock` the program takes the same kind of lock and holds it while `cat` waits.
        let children = no_child_starts();
        let mut holder = Command::new("flock")
            .arg(&path)
            .args(["sh", "-c", "echo held; exec cat"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut line = String::new();
        BufReader::new(holder.stdout.take().ok_or("no output")?).read_line(&mut line)?;
        drop(children);
        assert_eq!(line, "held\n");
        let file = OpenOptions::new().read(true).open(&path)?;
        for how in [
            FlockOperation::NonBlockingLockExclusive,
            FlockOperation::NonBlockingLockShared,
        ] {
            let refused = flock(&file, how).map_err(|e| std::io::Error::from(e).kind());
            assert_eq!(refused, Err(ErrorKind::WouldBlock));
        }
        // Its input ends, so both of its processes end.
        drop(holder.stdin.take());
        holder.wait()?;
        flock(&file, FlockOperation::NonBlockingLockExclusive)?;
        Ok(())
    }

    /// A child that has just been started has a copy of every open file of this program,
    /// close-on-exec or not, until it has become the other program. `spawn` can return a
    /// moment before that. So a test that starts a child holds this until the child has
    /// said something, and a test that needs its sockets to be closed holds it too.
    fn no_child_starts() -> MutexGuard<'static, ()> {
        static CHILDREN: Mutex<()> = Mutex::new(());
        CHILDREN.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gone means that every copy of its socket is closed, see the next test.
    #[test]
    fn a_socket_whose_server_is_gone_refuses_and_its_name_stays() -> TestResult {
        let folder = Folder::new()?;
        let path = folder.0.join("socket");
        let children = no_child_starts();
        drop(UnixListener::bind(&path)?);
        let refused = UnixStream::connect(&path).map_err(|e| e.kind());
        drop(children);
        assert_eq!(refused.err(), Some(ErrorKind::ConnectionRefused));
        let taken = UnixListener::bind(&path).map_err(|e| e.kind());
        assert_eq!(taken.err(), Some(ErrorKind::AddrInUse));
        fs::remove_file(&path)?;
        UnixListener::bind(&path)?;
        Ok(())
    }

    /// A server that takes no client has a queue of them, of the length it asked for and one
    /// more. A client beyond that waits in `connect` for as long as it takes, unless its
    /// socket never waits: then it is told at once, by an error of its own, and can come
    /// again when a client has been taken from the queue.
    #[test]
    fn a_socket_that_never_waits_is_told_at_once_that_the_queue_is_full() -> TestResult {
        let folder = Folder::new()?;
        let address = SocketAddrUnix::new(folder.0.join("socket"))?;
        let kind = (AddressFamily::UNIX, SocketType::STREAM);
        let server = socket_with(kind.0, kind.1, SocketFlags::CLOEXEC, None)?;
        bind(&server, &address)?;
        listen(&server, 1)?;
        let client = || -> rustix::io::Result<OwnedFd> {
            let flags = SocketFlags::NONBLOCK | SocketFlags::CLOEXEC;
            let client = socket_with(kind.0, kind.1, flags, None)?;
            connect(&client, &address).map(|()| client)
        };
        let mut queued = Vec::new();
        let refused = loop {
            match client() {
                Ok(client) => queued.push(client),
                Err(e) => break e,
            }
            assert!(queued.len() < 100, "the queue takes everybody");
        };
        assert_eq!(refused, rustix::io::Errno::AGAIN);
        assert_eq!(queued.len(), 2);
        // One is taken, and there is room for one.
        let taken = rustix::net::accept(&server)?;
        queued.push(client()?);
        assert_eq!(client().err(), Some(rustix::io::Errno::AGAIN));
        drop(taken);
        Ok(())
    }

    /// For the engine: it starts no child processes today, so its socket goes with it. If it
    /// ever starts one, a connect that succeeds is no proof that an engine lives, and one
    /// that is refused still only says that nobody listens now.
    #[test]
    fn a_socket_without_its_server_takes_clients_while_a_child_has_a_copy() -> TestResult {
        let folder = Folder::new()?;
        let path = folder.0.join("socket");
        let _children = no_child_starts();
        let listener = UnixListener::bind(&path)?;
        // The copy is its output, and it waits for its input, which stays open.
        let mut child = Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::from(OwnedFd::from(listener.try_clone()?)))
            .spawn()?;
        drop(listener);
        let taken = UnixStream::connect(&path).map_err(|e| e.kind());
        child.kill()?;
        child.wait()?;
        assert_eq!(taken.err(), None);
        let refused = UnixStream::connect(&path).map_err(|e| e.kind());
        assert_eq!(refused.err(), Some(ErrorKind::ConnectionRefused));
        Ok(())
    }

    #[test]
    fn both_ends_of_a_socket_can_be_asked_for_their_user() -> TestResult {
        let folder = Folder::new()?;
        let path = folder.0.join("socket");
        let listener = UnixListener::bind(&path)?;
        let client = UnixStream::connect(&path)?;
        let (server, _) = listener.accept()?;
        let me = rustix::process::geteuid();
        assert_eq!(rustix::net::sockopt::socket_peercred(&client)?.uid, me);
        assert_eq!(rustix::net::sockopt::socket_peercred(&server)?.uid, me);
        Ok(())
    }

    /// The mode of the folder is what keeps others out, also between the making of the
    /// socket and the setting of its own mode. Our own user stands in for another one:
    /// without the right to enter, it is refused like anybody else.
    #[test]
    fn a_socket_cannot_be_reached_through_a_folder_that_may_not_be_entered() -> TestResult {
        let folder = Folder::new()?;
        let path = folder.0.join("socket");
        let _listener = UnixListener::bind(&path)?;
        let set = |path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode));
        set(&folder.0, 0o600)?;
        let refused = UnixStream::connect(&path).map_err(|e| e.kind());
        set(&folder.0, 0o700)?;
        assert_eq!(refused.err(), Some(ErrorKind::PermissionDenied));
        set(&path, 0o400)?;
        let refused = UnixStream::connect(&path).map_err(|e| e.kind());
        assert_eq!(refused.err(), Some(ErrorKind::PermissionDenied));
        // The sticky bit, which protects both files from a clean-up, does no harm.
        set(&path, 0o1600)?;
        let start = Instant::now();
        UnixStream::connect(&path)?;
        assert!(start.elapsed() < LIMIT);
        Ok(())
    }
}
