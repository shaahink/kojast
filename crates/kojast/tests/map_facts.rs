//! Fact tests: what the Linux change feed says of a file that is changed through a shared
//! memory map, asserted on the real system. No Kojast code runs here. Run as an ordinary user.
//!
//! Apart from `inotify_facts.rs`, and one at a time: these start a program, and between the
//! fork and the start that program has a copy of every descriptor of this process. A file
//! that another test closes at that moment stays open a little longer, and `CLOSE_WRITE`
//! comes late.
#![cfg(target_os = "linux")]

use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use rustix::fs::inotify::{self, CreateFlags, ReadFlags, Reader, WatchFlags};
use rustix::io::Errno;

type TestResult = Result<(), Box<dyn Error>>;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Seconds until the program is ended, so that no step waits for longer.
const LIMIT: &str = "20";

/// One step for each line it gets. In Python, as a map needs `unsafe` in Rust; through
/// `ctypes`, as Python's own `mmap` keeps a copy of the descriptor open. It ends when its
/// input does.
const MAPPER: &str = r#"
import ctypes, os, sys
c = ctypes.CDLL(None)
c.mmap.restype = ctypes.c_void_p
c.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t] + [ctypes.c_int] * 3 + [ctypes.c_long]
c.munmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
for step in sys.stdin:
    if step == "map and close\n":
        file = os.open(sys.argv[1], os.O_RDWR)
        at = c.mmap(None, 4096, 3, 1, file, 0)
        assert at != ctypes.c_void_p(-1).value
        os.close(file)
    elif step == "write\n":
        ctypes.memmove(at, b"new", 3)
    else:
        assert c.munmap(at, 4096) == 0
    print("done", flush=True)
"#;

/// A watched folder with one file, changed at `UNIX_EPOCH`, and the program that maps it.
struct Probe {
    test: &'static str,
    folder: PathBuf,
    feed: OwnedFd,
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Probe {
    /// `None`, and said past the capture of the test's output, if there is no Python.
    fn new(below: &Path, test: &'static str) -> Result<Option<Self>, Box<dyn Error>> {
        if Command::new("python3").arg("--version").output().is_err() {
            writeln!(io::stderr(), "SKIPPED {test}: no python3 here")?;
            return Ok(None);
        }
        let folder = below.join(format!("{test}-{}", std::process::id()));
        fs::create_dir(&folder)?;
        let mut file = File::create(folder.join("a"))?;
        file.write_all(&[0; 4096])?;
        file.set_modified(UNIX_EPOCH)?;
        drop(file);
        let mut child = Command::new("timeout")
            .args([LIMIT, "python3", "-c", MAPPER])
            .arg(folder.join("a"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take().ok_or("no input")?;
        let output = BufReader::new(child.stdout.take().ok_or("no output")?);
        let feed = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?;
        // Of the mask in `feed/linux.rs`, all that is about what is in a file.
        let mask = WatchFlags::MODIFY | WatchFlags::ATTRIB | WatchFlags::CLOSE_WRITE;
        inotify::add_watch(&feed, &folder, mask)?;
        Ok(Some(Probe {
            test,
            folder,
            feed,
            child,
            input,
            output,
        }))
    }

    /// Has the program do this, and gives the events since the last step and the time of
    /// change that is on the disk now.
    fn step(&mut self, step: &str) -> Result<(Vec<ReadFlags>, SystemTime), Box<dyn Error>> {
        writeln!(self.input, "{step}")?;
        let mut said = String::new();
        self.output.read_line(&mut said)?;
        let test = self.test;
        assert_eq!(said, "done\n", "{test}: {step} failed or took {LIMIT} s");
        let time = fs::symlink_metadata(self.folder.join("a"))?.modified()?;
        Ok((self.events()?, time))
    }

    fn events(&self) -> Result<Vec<ReadFlags>, Errno> {
        let mut buffer = [MaybeUninit::uninit(); 4096];
        let mut reader = Reader::new(&self.feed, &mut buffer);
        let mut all = Vec::new();
        loop {
            match reader.next() {
                Ok(event) => all.push(event.events()),
                Err(Errno::AGAIN) => return Ok(all),
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill().and_then(|()| self.child.wait()) {
            eprintln!("could not end the program: {e}");
        }
        if let Err(e) = fs::remove_dir_all(&self.folder) {
            eprintln!("could not remove {:?}: {e}", self.folder);
        }
    }
}

/// A map keeps the file open, also when its descriptor is closed: `CLOSE_WRITE` comes when
/// the map is gone, and by then the time is final. Until then nothing is said, though the
/// time on the disk moves with the write. On ext4, as the temporary folder is.
#[test]
fn a_change_through_a_map_is_reported_when_the_map_is_gone() -> TestResult {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let test = "a_change_through_a_map_is_reported_when_the_map_is_gone";
    let Some(mut probe) = Probe::new(&std::env::temp_dir(), test)? else {
        return Ok(());
    };
    assert_eq!(probe.step("map and close")?, (vec![], UNIX_EPOCH));
    let (events, written) = probe.step("write")?;
    assert_eq!(events, []);
    assert!(written > UNIX_EPOCH);
    let closed = vec![ReadFlags::CLOSE_WRITE];
    assert_eq!(probe.step("unmap")?, (closed, written));
    Ok(())
}

/// On overlayfs, which containers have, a map does not keep the file open: `CLOSE_WRITE`
/// comes with the descriptor, before the change, and nothing after it. Decision 11 of
/// `docs/matches.md`. In the image that the gate uses `/var/tmp` is on overlayfs.
#[test]
fn a_change_through_a_map_on_overlayfs_is_not_reported() -> TestResult {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let test = "a_change_through_a_map_on_overlayfs_is_not_reported";
    let below = Path::new("/var/tmp");
    if rustix::fs::statfs(below)?.f_type != 0x794c_7630 {
        writeln!(io::stderr(), "SKIPPED {test}: {below:?} is not on it")?;
        return Ok(());
    }
    let Some(mut probe) = Probe::new(below, test)? else {
        return Ok(());
    };
    let closed = vec![ReadFlags::CLOSE_WRITE];
    assert_eq!(probe.step("map and close")?, (closed.clone(), UNIX_EPOCH));
    let (events, written) = probe.step("write")?;
    assert_eq!(events, []);
    assert!(written > UNIX_EPOCH);
    assert_eq!(probe.step("unmap")?, (vec![], written));
    // Whoever opens it for writing and closes it gets it reported.
    let file = OpenOptions::new()
        .write(true)
        .open(probe.folder.join("a"))?;
    drop(file);
    assert_eq!(probe.events()?, closed);
    Ok(())
}
