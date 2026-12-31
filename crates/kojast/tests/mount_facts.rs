//! What Linux says of a file system that lies on a folder of another one, and `kojast watch`
//! over such a folder. All that mounts something or changes a limit of the system needs root
//! and is ignored: the hosted run `mounts` runs it (`.github/workflows/ci.yml`), and nothing else
//! may: each of them asks for that first.
#![cfg(target_os = "linux")]

mod answers;

use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use answers::{Answers, LIMIT};
use rustix::fs::inotify::{self, CreateFlags, ReadFlags, Reader, WatchFlags};
use rustix::io::Errno;
use serde_json::Value;

type TestResult = Result<(), Box<dyn Error>>;

const NFS: i64 = 0x6969;
const TMPFS: i64 = 0x0102_1994;
const MOST_WATCHES: &str = "/proc/sys/fs/inotify/max_user_watches";

/// One test at a time: the limit of watches is one for all.
static ALONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An error anywhere but on a machine that GitHub lends for one run: there `sudo` was called by
/// the user `runner`.
fn root_of_a_hosted_machine() -> TestResult {
    let is_hosted = std::env::var("SUDO_USER").is_ok_and(|user| user == "runner");
    match is_hosted && rustix::process::geteuid().is_root() {
        true => Ok(()),
        false => Err("only as root, and only in the hosted run `mounts`".into()),
    }
}

fn run(program: &str, args: &[&str]) -> TestResult {
    let output = Command::new(program).args(args).output()?;
    let said = String::from_utf8_lossy(&output.stderr);
    match output.status.success() {
        true => Ok(()),
        false => Err(format!("{program} {args:?}: {}, {said}", output.status).into()),
    }
}

/// A new folder. When dropped, what was mounted in it is unmounted, the last first, and it is
/// removed.
struct Temp {
    root: PathBuf,
    mounted: Vec<PathBuf>,
}

impl Temp {
    fn new(name: &str) -> std::io::Result<Self> {
        let root = std::env::temp_dir().join(format!("kojast-{name}-{}", std::process::id()));
        fs::create_dir(&root)?;
        let mounted = Vec::new();
        Ok(Temp { root, mounted })
    }

    fn folder(&self, name: &str) -> std::io::Result<PathBuf> {
        let folder = self.root.join(name);
        fs::create_dir(&folder)?;
        Ok(folder)
    }

    /// `mount` with `args`, and a new folder `name` as the last.
    fn mount(&mut self, args: &[&str], name: &str) -> Result<PathBuf, Box<dyn Error>> {
        let folder = self.folder(name)?;
        let on = folder.to_str().ok_or("not Unicode")?;
        run("mount", &[args, &[on]].concat())?;
        self.mounted.push(folder.clone());
        Ok(folder)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        while let Some(folder) = self.mounted.pop() {
            if let Err(e) = run("umount", &[&folder.to_string_lossy()]) {
                eprintln!("{e}");
                return; // What is mounted there is not to be removed.
            }
        }
        if let Err(e) = fs::remove_dir_all(&self.root) {
            eprintln!("could not remove {:?}: {e}", self.root);
        }
    }
}

/// The number of the file system and that of its kind.
fn about(path: &Path) -> Result<(u64, i64), Box<dyn Error>> {
    Ok((fs::metadata(path)?.dev(), rustix::fs::statfs(path)?.f_type))
}

/// A watch of one folder for new names.
struct Names(OwnedFd);

impl Names {
    fn of(folder: &Path) -> Result<Self, Errno> {
        let queue = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?;
        inotify::add_watch(&queue, folder, WatchFlags::CREATE)?;
        Ok(Names(queue))
    }

    /// Those that were reported and not read.
    fn reported(&self) -> Result<Vec<String>, Errno> {
        let mut buffer = [MaybeUninit::uninit(); 4096];
        let mut reader = Reader::new(&self.0, &mut buffer);
        let mut names = Vec::new();
        loop {
            match reader.next() {
                Ok(event) if event.events().contains(ReadFlags::CREATE) => {
                    let name = event.file_name().map(|name| name.to_string_lossy());
                    names.push(name.unwrap_or_default().into_owned());
                }
                Ok(_) => {}
                Err(Errno::AGAIN) => return Ok(names),
                Err(e) => return Err(e),
            }
        }
    }
}

/// `kojast watch`, ended when dropped.
struct Watch(Child);

impl Watch {
    fn on(root: &Path) -> std::io::Result<Self> {
        let mut program = Command::new(env!("CARGO_BIN_EXE_kojast"));
        program.args(["watch", "--root"]).arg(root);
        program.stdin(Stdio::piped()).stdout(Stdio::piped());
        Ok(Watch(program.stderr(Stdio::piped()).spawn()?))
    }

    /// Its status when nothing is left to be done.
    fn settled(&mut self) -> Result<Value, Box<dyn Error>> {
        let answers = Answers::of(self.0.stdout.take().ok_or("no output")?);
        let first = answers.json()?;
        assert!(first["watching"].is_string(), "{first}");
        let start = Instant::now();
        loop {
            writeln!(self.0.stdin.as_mut().ok_or("no input")?, "status")?;
            let status = answers.json()?;
            if status["state"] != "scanning" && status["pending"] == 0 {
                return Ok(status);
            }
            if start.elapsed() > LIMIT {
                return Err(format!("it does not settle: {status}").into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // It has often ended already.
        if let Err(e) = self.0.kill().and_then(|()| self.0.wait()) {
            eprintln!("could not end kojast watch: {e}");
        }
    }
}

/// The status names one folder, `path`, and this as the kind of its file system.
fn assert_names(status: &Value, path: &str, kind: &str) {
    assert_eq!(status["status"], "partial", "{status}");
    let named = &status["unwatched_folders"];
    assert_eq!(named["count"], 1, "{status}");
    assert_eq!(named["first"][0]["path"], path, "{status}");
    let why = named["first"][0]["error"].as_str().unwrap_or_default();
    let expected = format!("on another file system ({kind})");
    assert!(why.starts_with(&expected), "{status}");
}

/// On a folder that every Linux has, with a few files that nobody makes or deletes.
#[test]
fn a_root_that_does_not_report_every_change_is_followed_and_named() -> TestResult {
    let _alone = alone();
    let status = Watch::on(Path::new("/proc/sys/fs/inotify"))?.settled()?;
    assert_names(&status, "", "proc");
    assert!(status["entries"].as_u64() >= Some(3), "{status}");
    Ok(())
}

/// A `tmpfs` has numbers of its own; what is mounted a second time, elsewhere, has those of its
/// file system, so nothing tells it from the folder around it. Both report what changes.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_tmpfs_and_a_folder_mounted_twice_report_every_change() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("mounts")?;
    let of_root = about(&temp.root)?;
    let source = temp.folder("source")?;
    let tmpfs = temp.mount(&["-t", "tmpfs", "tmpfs"], "tmpfs")?;
    let second = temp.mount(&["--bind", &source.to_string_lossy()], "second")?;
    let (device, kind) = about(&tmpfs)?;
    assert_eq!(kind, TMPFS);
    assert_ne!(device, of_root.0);
    assert_eq!(about(&second)?, of_root);

    let (in_tmpfs, in_second) = (Names::of(&tmpfs)?, Names::of(&second)?);
    fs::write(tmpfs.join("a"), "")?;
    fs::write(source.join("b"), "")?;
    assert_eq!(in_tmpfs.reported()?, ["a"]);
    assert_eq!(in_second.reported()?, ["b"], "made under its other path");

    let status = Watch::on(&temp.root)?.settled()?;
    assert_eq!(status["status"], "complete", "{status}");
    Ok(())
}

/// The machine is its own server.
#[test]
#[ignore = "installs a server and mounts something: only in the hosted run `mounts`"]
fn a_change_on_the_server_brings_no_event_to_who_has_mounted_it() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    run("apt-get", &["update", "-q"])?;
    run("apt-get", &["install", "-q", "-y", "nfs-kernel-server"])?;
    run("systemctl", &["start", "nfs-server"])?;
    let mut temp = Temp::new("nfs")?;
    let served = temp.folder("served")?;
    let watched = temp.folder("watched")?;
    let export = format!("127.0.0.1:{}", served.display());
    let options = "rw,no_root_squash,no_subtree_check,insecure,fsid=1";
    run("exportfs", &["-o", options, &export])?;
    let mounted = temp.mount(&["-t", "nfs", "-o", "vers=4,noac", &export], "watched/nfs");
    let seen = mounted.and_then(|mounted| {
        let names = Names::of(&mounted)?;
        fs::write(served.join("on the server"), "")?;
        let is_there = mounted.join("on the server").exists();
        let of_server = names.reported()?;
        fs::write(mounted.join("here"), "")?;
        fs::create_dir(mounted.join("below"))?;
        let status = Watch::on(&watched)?.settled()?;
        let of_root = Watch::on(&mounted)?.settled()?;
        let kinds = (about(&watched)?, about(&mounted)?);
        Ok((
            is_there,
            of_server,
            names.reported()?,
            kinds,
            status,
            of_root,
        ))
    });
    drop(temp); // Before the server lets go of it.
    run("exportfs", &["-u", &export])?;
    let (is_there, of_server, of_here, (around, nfs), status, of_root) = seen?;
    assert!(is_there);
    assert_eq!(of_server, [""; 0]);
    assert_eq!(of_here, ["here", "below"]);
    assert_eq!(nfs.1, NFS);
    assert_ne!(nfs.0, around.0);
    assert_names(&status, "nfs", "nfs");
    assert_eq!(status["entries"], 4, "all that is there: {status}");
    assert_names(&of_root, "", "nfs");
    Ok(())
}

/// The limit of the machine, put back when dropped.
struct Limit(String);

impl Limit {
    fn of(watches: &str) -> std::io::Result<Self> {
        let before = Limit(fs::read_to_string(MOST_WATCHES)?);
        fs::write(MOST_WATCHES, watches)?;
        Ok(before)
    }
}

impl Drop for Limit {
    fn drop(&mut self) {
        if let Err(e) = fs::write(MOST_WATCHES, &self.0) {
            eprintln!("could not put the limit of watches back: {e}");
        }
    }
}

/// With a limit of none, whatever else has watches as root.
#[test]
#[ignore = "changes a limit of the system: only in the hosted run `mounts`"]
fn a_folder_over_the_limit_of_watches_is_refused_with_no_space() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let temp = Temp::new("limit")?;
    let limit = Limit::of("0")?;
    let refused = Names::of(&temp.root).err();
    let mut watch = Watch::on(&temp.root)?;
    let start = Instant::now();
    while watch.0.try_wait()?.is_none() {
        if start.elapsed() > LIMIT {
            return Err("it does not end".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    drop(limit);
    assert_eq!(refused, Some(Errno::NOSPC));
    let mut said = String::new();
    let errors = watch.0.stderr.as_mut().ok_or("no errors")?;
    errors.read_to_string(&mut said)?;
    let expected = "the system's limit of watches is reached (fs.inotify.max_user_watches)";
    assert!(said.contains(expected), "{said}");
    Ok(())
}
