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
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use answers::{Answers, LIMIT};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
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
        self.mount_on(args, &folder)?;
        Ok(folder)
    }

    /// `mount` with `args` on what is there, a folder or a file.
    fn mount_on(&mut self, args: &[&str], on: &Path) -> TestResult {
        run(
            "mount",
            &[args, &[on.to_str().ok_or("not Unicode")?]].concat(),
        )?;
        self.mounted.push(on.to_path_buf());
        Ok(())
    }

    /// The last that was mounted.
    fn unmount(&mut self) -> TestResult {
        let on = self.mounted.pop().ok_or("nothing is mounted")?;
        run("umount", &[on.to_str().ok_or("not Unicode")?])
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
struct Watch(Child, Option<Answers>);

impl Watch {
    fn on(root: &Path) -> std::io::Result<Self> {
        Self::by(Command::new(env!("CARGO_BIN_EXE_kojast")), root)
    }

    /// As the user who called `sudo`, whom a folder can be shut to.
    fn as_user(root: &Path) -> Result<Self, Box<dyn Error>> {
        let mut program = Command::new(env!("CARGO_BIN_EXE_kojast"));
        program.uid(std::env::var("SUDO_UID")?.parse()?);
        program.gid(std::env::var("SUDO_GID")?.parse()?);
        Ok(Self::by(program, root)?)
    }

    fn by(mut program: Command, root: &Path) -> std::io::Result<Self> {
        program.args(["watch", "--root"]).arg(root);
        program.stdin(Stdio::piped()).stdout(Stdio::piped());
        Ok(Watch(program.stderr(Stdio::piped()).spawn()?, None))
    }

    /// The answer to `line`.
    fn ask(&mut self, line: &str) -> Result<Value, Box<dyn Error>> {
        if self.1.is_none() {
            let answers = Answers::of(self.0.stdout.take().ok_or("no output")?);
            let first = answers.json()?;
            assert!(first["watching"].is_string(), "{first}");
            self.1 = Some(answers);
        }
        writeln!(self.0.stdin.as_mut().ok_or("no input")?, "{line}")?;
        self.1.as_ref().ok_or("no output")?.json()
    }

    /// Asks for `line` until the answer `is_so`, which is certain to come if all is well.
    fn until(
        &mut self,
        line: &str,
        what: &str,
        is_so: impl Fn(&Value) -> bool,
    ) -> Result<Value, Box<dyn Error>> {
        let start = Instant::now();
        loop {
            let answer = self.ask(line)?;
            if is_so(&answer) {
                return Ok(answer);
            }
            if start.elapsed() > LIMIT {
                return Err(format!("never {what}: {answer}").into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// When it has so many entries, and all of them for sure.
    fn whole(&mut self, entries: u64, what: &str) -> TestResult {
        self.until("status", what, |status| {
            status["status"] == "complete" && status["entries"] == entries
        })?;
        Ok(())
    }

    /// What it said when it had ended by itself.
    fn ended(&mut self) -> Result<String, Box<dyn Error>> {
        let start = Instant::now();
        while self.0.try_wait()?.is_none() {
            if start.elapsed() > LIMIT {
                return Err("it does not end".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut said = String::new();
        let errors = self.0.stderr.as_mut().ok_or("no errors")?;
        errors.read_to_string(&mut said)?;
        Ok(said)
    }

    /// Its status when nothing is left to be done.
    fn settled(&mut self) -> Result<Value, Box<dyn Error>> {
        self.until("status", "settled", |status| {
            status["state"] != "scanning" && status["pending"] == 0
        })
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
    let said = watch.ended();
    drop(limit);
    let said = said?;
    assert_eq!(refused, Some(Errno::NOSPC));
    let expected = "the system's limit of watches is reached (fs.inotify.max_user_watches)";
    assert!(said.contains(expected), "{said}");
    Ok(())
}

/// Whether the table of mounts is marked "with priority" now, which takes the mark away.
fn has_changed(table: &fs::File) -> Result<bool, Errno> {
    let mut asked = [PollFd::new(table, PollFlags::PRI)];
    poll(&mut asked, Some(&Timespec::default()))?;
    Ok(asked[0].revents().contains(PollFlags::PRI))
}

/// So the watch of a folder cannot tell of it, and the table of mounts can (issue 34).
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mount_brings_no_event_and_the_table_of_mounts_wakes_who_waits() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("table")?;
    let folder = temp.folder("d")?;
    let table = fs::File::open("/proc/self/mountinfo")?;
    assert!(!has_changed(&table)?, "opened just now");

    let queue = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?;
    let all = WatchFlags::ALL_EVENTS - WatchFlags::OPEN - WatchFlags::ACCESS;
    let all = all - WatchFlags::CLOSE_NOWRITE;
    inotify::add_watch(&queue, &temp.root, all)?;
    inotify::add_watch(&queue, &folder, all)?;
    let events = || -> Result<ReadFlags, Errno> {
        let mut buffer = [MaybeUninit::uninit(); 4096];
        let mut reader = Reader::new(&queue, &mut buffer);
        let mut flags = ReadFlags::empty();
        loop {
            match reader.next() {
                Ok(event) => flags |= event.events(),
                Err(Errno::AGAIN) => return Ok(flags),
                Err(e) => return Err(e),
            }
        }
    };
    temp.mount_on(&["-t", "tmpfs", "tmpfs"], &folder)?;
    assert_eq!(events()?, ReadFlags::empty(), "after the mount");
    assert!(has_changed(&table)?);
    assert!(!has_changed(&table)?, "it is said once");
    assert!(fs::read_to_string("/proc/self/mountinfo")?.contains(&*folder.to_string_lossy()));

    // The watch of a folder of the mounted file system ends with that.
    inotify::add_watch(&queue, &folder, all)?;
    temp.unmount()?;
    assert!(has_changed(&table)?);
    assert!(events()?.contains(ReadFlags::UNMOUNT | ReadFlags::IGNORED));
    Ok(())
}

/// Issue 34. The two mounts at the end may both be there before the engine looks, or not.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mount_an_unmount_and_a_second_mount_are_followed() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("follow")?;
    let (root, one, two) = (
        temp.folder("root")?,
        temp.folder("one")?,
        temp.folder("two")?,
    );
    let on = root.join("d");
    fs::create_dir(&on)?;
    fs::write(on.join("own"), "")?;
    fs::write(one.join("a"), "")?;
    for name in ["a", "b", "c"] {
        fs::write(two.join(name), "")?;
    }
    let (one, two) = (one.to_string_lossy(), two.to_string_lossy());
    let mut watch = Watch::on(&root)?;
    watch.whole(2, "the folder and its own file")?;
    temp.mount_on(&["--bind", &two], &on)?;
    watch.whole(4, "what is mounted there")?;
    fs::write(on.join("new"), "")?;
    watch.whole(5, "a new file in it")?;
    temp.unmount()?;
    watch.whole(2, "its own file again")?;
    temp.mount_on(&["--bind", &one], &on)?;
    temp.unmount()?;
    temp.mount_on(&["--bind", &two], &on)?;
    watch.whole(5, "the second mount")?;
    temp.mount_on(&["-t", "tmpfs", "tmpfs"], &on)?; // Over it.
    watch.whole(1, "an empty file system")?;
    Ok(())
}

/// Issue 112. As containers mount single files. The second is of a kind that does not report.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mounted_file_is_followed_by_both_its_paths() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("file")?;
    let (root, source) = (temp.folder("root")?, temp.root.join("source"));
    fs::write(&source, "four")?;
    fs::write(root.join("f"), "")?;
    temp.mount_on(&["--bind", &source.to_string_lossy()], &root.join("f"))?;
    let mut watch = Watch::on(&root)?;
    watch.whole(1, "the file")?;
    for (text, size) in [("eighteen of them..", 18), ("two", 3)] {
        fs::write(&source, text)?;
        watch.until("search f", "of its new size", |found| {
            found["status"] == "complete" && found["results"][0]["size"] == size
        })?;
    }
    temp.unmount()?;
    watch.until("search f", "the file below it", |found| {
        found["status"] == "complete" && found["results"][0]["size"] == 0
    })?;
    temp.mount_on(&["--bind", "/proc/version"], &root.join("f"))?;
    let named = watch.until("status", "named", |status| {
        status["unwatched_folders"]["count"] == 1 && status["pending"] == 0
    })?;
    assert_eq!(named["status"], "partial", "{named}");
    let first = &named["unwatched_folders"]["first"][0];
    assert_eq!(first["path"], "", "{named}");
    let why = first["error"].as_str().unwrap_or_default();
    assert!(why.starts_with("a file is mounted in it"), "{named}");
    temp.unmount()?;
    watch.whole(1, "healthy again")
}

/// Issue 132. Over a file it hides it, as many containers have it.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mounted_device_is_listed_and_not_followed() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("device")?;
    let root = temp.folder("root")?;
    fs::write(root.join("f"), "four")?;
    temp.mount_on(&["--bind", "/dev/null"], &root.join("f"))?;
    let mut watch = Watch::on(&root)?;
    watch.whole(1, "the device")?;
    let found = watch.ask("search f")?;
    assert_eq!(found["results"][0]["kind"], "other", "{found}");
    let count = |status: Value| status["events"].as_u64().ok_or("no count");
    let before = count(watch.ask("status")?)?;
    // Each opens and closes it, so no two of their events are one.
    for _ in 0..1_000 {
        fs::write(root.join("f"), "x")?;
    }
    // What is made after that is reported after it.
    fs::write(root.join("g"), "")?;
    watch.whole(2, "the device and a file")?;
    let events = count(watch.ask("status")?)? - before;
    assert!(events < 100, "{events}");
    Ok(())
}

/// Writes to `source` and waits until the one file that is found by `name` has that size.
fn assert_followed(watch: &mut Watch, source: &Path, name: &str, text: &str) -> TestResult {
    fs::write(source, text)?;
    watch.until(&format!("search {name}"), "of its new size", |found| {
        let is_so = found["results"][0]["size"] == text.len();
        is_so && found["status"] == "complete" && found["total"] == 1
    })?;
    Ok(())
}

#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mounted_file_is_followed_when_its_folder_can_be_entered() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("shut")?;
    let (root, source) = (temp.folder("root")?, temp.root.join("source"));
    let d = root.join("d");
    fs::create_dir(&d)?;
    fs::write(&source, "four")?;
    fs::write(d.join("inner"), "")?;
    temp.mount_on(&["--bind", &source.to_string_lossy()], &d.join("inner"))?;
    let mode = |mode| fs::set_permissions(&d, fs::Permissions::from_mode(mode));
    mode(0)?;
    let mut watch = Watch::as_user(&root)?;
    watch.until("status", "refused", |status| {
        status["refused_folders"]["count"] == 1 && status["pending"] == 0
    })?;
    mode(0o755)?;
    watch.whole(2, "the folder and the file")?;
    assert_followed(&mut watch, &source, "inner", "after it was opened")
}

/// The line of the file in the table is the same before and after.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mounted_file_is_followed_when_what_lay_over_its_folder_is_gone() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("over")?;
    let (root, source) = (temp.folder("root")?, temp.root.join("source"));
    let d = root.join("d");
    fs::create_dir(&d)?;
    fs::write(&source, "four")?;
    fs::write(d.join("inner"), "")?;
    temp.mount_on(&["--bind", &source.to_string_lossy()], &d.join("inner"))?;
    temp.mount_on(&["-t", "tmpfs", "tmpfs"], &d)?;
    let mut watch = Watch::on(&root)?;
    watch.whole(1, "an empty file system")?;
    temp.unmount()?;
    watch.whole(2, "the folder and the file again")?;
    assert_followed(&mut watch, &source, "inner", "after the unmount")
}

/// The table of mounts has another path for it then, and is not marked as changed.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_folder_with_a_mounted_file_is_followed_when_it_is_moved_in() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("moved")?;
    let (root, out) = (temp.folder("root")?, temp.folder("out")?);
    let (source, moved) = (temp.root.join("source"), root.join("in"));
    fs::write(&source, "four")?;
    fs::write(out.join("inner"), "")?;
    temp.mount_on(&["--bind", &source.to_string_lossy()], &out.join("inner"))?;
    let mut watch = Watch::on(&root)?;
    watch.whole(0, "nothing")?;
    fs::rename(&out, &moved)?;
    temp.mounted = vec![moved.join("inner")];
    watch.whole(2, "the folder and the file")?;
    assert_followed(&mut watch, &source, "inner", "after the move")
}

/// Nobody hears that rename, and the table of mounts is not marked as changed by it.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mounted_file_is_followed_when_its_folder_was_renamed_unheard() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("unheard")?;
    let (root, source) = (temp.folder("root")?, temp.root.join("source"));
    let p = root.join("p");
    fs::create_dir_all(p.join("d"))?;
    fs::write(&source, "four")?;
    fs::write(p.join("d/inner"), "")?;
    temp.mount_on(&["--bind", &source.to_string_lossy()], &p.join("d/inner"))?;
    let mode = |mode| fs::set_permissions(&p, fs::Permissions::from_mode(mode));
    mode(0)?;
    let mut watch = Watch::as_user(&root)?;
    watch.until("status", "refused", |status| {
        status["refused_folders"]["count"] == 1 && status["pending"] == 0
    })?;
    fs::rename(p.join("d"), p.join("e"))?;
    temp.mounted = vec![p.join("e/inner")];
    mode(0o755)?;
    watch.whole(3, "two folders and the file")?;
    assert_followed(&mut watch, &source, "inner", "after the rename")
}

/// It is watched as long as nobody asks again, and the rename of it has that done.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mounted_file_that_is_refused_later_has_its_folder_named() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("later")?;
    let (root, source) = (temp.folder("root")?, temp.root.join("source"));
    fs::write(&source, "four")?;
    fs::write(root.join("f"), "")?;
    temp.mount_on(&["--bind", &source.to_string_lossy()], &root.join("f"))?;
    let mut watch = Watch::as_user(&root)?;
    watch.whole(1, "the file")?;
    fs::set_permissions(&source, fs::Permissions::from_mode(0o600))?;
    fs::rename(&source, temp.root.join("moved"))?;
    let named = watch.until("status", "named", |status| {
        status["unwatched_folders"]["count"] == 1 && status["pending"] == 0
    })?;
    assert_eq!(named["status"], "partial", "{named}");
    let first = &named["unwatched_folders"]["first"][0];
    let why = first["error"].as_str().unwrap_or_default();
    assert!(why.starts_with("a file is mounted in it"), "{named}");
    Ok(())
}

/// The root cannot be seen then, but it has not gone. What was mounted on cannot be looked at, so
/// it is taken out and named; what nobody touched stays.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mount_while_the_folder_above_the_root_is_shut_is_followed_when_it_opens() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("above")?;
    let above = temp.folder("above")?;
    let (root, d) = (above.join("root"), above.join("root/d"));
    fs::create_dir_all(&d)?;
    fs::write(root.join("a"), "")?;
    fs::write(d.join("own"), "")?;
    let mode = |mode| fs::set_permissions(&above, fs::Permissions::from_mode(mode));
    let mut watch = Watch::as_user(&root)?;
    watch.whole(3, "the folder and two files")?;
    mode(0)?;
    temp.mount_on(&["-t", "tmpfs", "tmpfs"], &d)?;
    let named = watch.until("status", "of what cannot be seen", |status| {
        let lists = ["unwatched_folders", "refused_folders", "failed_entries"];
        let is_named = lists.iter().any(|list| status[list]["count"] != 0);
        is_named && status["pending"] == 0
    })?;
    mode(0o755)?;
    let opened = watch.whole(2, "one file and what is mounted");
    println!("while it was shut: {named}; when it was open: {opened:?}");
    opened?;
    assert_eq!(named["status"], "partial", "{named}");
    assert_eq!(named["entries"], 1, "{named}");
    Ok(())
}

/// Renames a file on which something is mounted here, in a namespace where nothing is: here that
/// is refused. The mount goes with it.
fn rename_elsewhere(from: &Path, to: &Path) -> TestResult {
    let (from, to) = (from.to_string_lossy(), to.to_string_lossy());
    let script = r#"umount "$1" && mv -T "$1" "$2""#;
    run("unshare", &["-m", "sh", "-c", script, "sh", &from, &to])
}

/// As another container can do it that has the same folder. The table is not marked as changed.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mounted_file_is_followed_when_another_namespace_renames_it() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    for is_from_outside in [false, true] {
        let mut temp = Temp::new("elsewhere")?;
        let (root, out) = (temp.folder("root")?, temp.folder("out")?);
        let (source, d) = (temp.root.join("source"), root.join("d"));
        fs::create_dir(&d)?;
        fs::write(&source, "four")?;
        let from = if is_from_outside { &out } else { &d }.join("f");
        fs::write(&from, "")?;
        temp.mount_on(&["--bind", &source.to_string_lossy()], &from)?;
        let mut watch = Watch::on(&root)?;
        watch.whole(if is_from_outside { 1 } else { 2 }, "what was there")?;
        rename_elsewhere(&from, &d.join("inner"))?;
        temp.mounted = vec![d.join("inner")];
        watch.until("search inner", "found", |found| found["total"] == 1)?;
        watch.whole(2, "the folder and the file")?;
        assert_followed(&mut watch, &source, "inner", "after the rename")?;
    }
    Ok(())
}

/// It is another folder then, and nobody asks anything.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn a_mount_on_the_root_ends_it() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("on-root")?;
    let root = temp.folder("root")?;
    fs::write(root.join("own"), "")?;
    let mut watch = Watch::on(&root)?;
    watch.whole(1, "its own file")?;
    temp.mount_on(&["-t", "tmpfs", "tmpfs"], &root)?;
    let said = watch.ended()?;
    assert!(said.contains("keep watching"), "{said}");
    Ok(())
}

/// Each lands before, while or after its folder is listed: as it comes.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn mounts_during_the_first_scan_are_followed() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("scan")?;
    let (root, source) = (temp.folder("root")?, temp.folder("source")?);
    for name in ["a", "b"] {
        fs::write(source.join(name), "")?;
    }
    for n in 0..2000 {
        fs::create_dir_all(root.join(format!("{:02}/{n}", n % 40)))?;
    }
    let source = source.to_string_lossy();
    let mut watch = Watch::on(&root)?;
    for n in 0..20 {
        let on = root.join(format!("{:02}/{}", n % 40, n + 1960));
        temp.mount_on(&["--bind", &source], &on)?;
    }
    watch.whole(40 + 2000 + 2 * 20, "all that is mounted")
}

/// The time that the process has had of the processor, in hundredths of a second.
fn hundredths(process: u32) -> Result<u64, Box<dyn Error>> {
    let stat = fs::read_to_string(format!("/proc/{process}/stat"))?;
    let (_, after_name) = stat.rsplit_once(')').ok_or("no name")?;
    let fields: Vec<_> = after_name.split_whitespace().collect();
    let number = |at: usize| -> Result<u64, Box<dyn Error>> {
        Ok(fields.get(at).ok_or("too short")?.parse()?)
    };
    Ok(number(11)? + number(12)?)
}

/// Prints what `make` costs who watches `root`, which has `entries` and gets `more` by it: first
/// the time, and a second time how often the table of mounts is read, and of how many names it is
/// asked whether something is mounted there. Each reading begins with a step back to the start of
/// the table, and nothing else in the program takes one, or has that flag in its question.
fn print_cost(
    what: &str,
    root: &Path,
    (mut entries, more): (u64, u64),
    make: impl Fn(bool) -> std::io::Result<()>,
) -> TestResult {
    let kojast = env!("CARGO_BIN_EXE_kojast");
    let steps = root.with_extension("steps");
    for is_counted in [false, true] {
        let mut program = Command::new(if is_counted { "strace" } else { kojast });
        if is_counted {
            program.args(["-f", "--seccomp-bpf", "-e", "trace=lseek,statx", "-o"]);
            program.arg(&steps).arg(kojast);
        }
        let mut watch = Watch::by(program, root)?;
        watch.whole(entries, "what was there")?;
        let before = hundredths(watch.0.id())?;
        let start = Instant::now();
        make(is_counted)?;
        let made = start.elapsed();
        entries += more;
        watch.whole(entries, what)?;
        let followed = start.elapsed();
        if !is_counted {
            let used = hundredths(watch.0.id())? - before;
            println!("{what}: made in {made:?}, followed after {followed:?}, processor {used}0 ms");
            continue;
        }
        drop(watch.0.stdin.take()); // It ends by itself then.
        watch.ended()?;
        let steps = fs::read_to_string(&steps)?;
        let count = |what| steps.lines().filter(|line| line.contains(what)).count();
        let (readings, questions) = (count("SEEK_SET"), count("AT_STATX_DONT_SYNC"));
        println!("{what}: the table was read {readings} times, {questions} names were asked about");
    }
    Ok(())
}

/// Makes `folders` with `files` in each, and one more file as the last.
fn make_many(root: &Path, name: &str, folders: u64, files: u64) -> std::io::Result<()> {
    for n in 0..folders {
        let folder = root.join(format!("{name}-{n}"));
        fs::create_dir(&folder)?;
        for file in 0..files {
            fs::write(folder.join(file.to_string()), "")?;
        }
    }
    fs::write(root.join(format!("{name}-last")), "")
}

/// Gives each of the many that are called so its other name, and makes one more file as the last.
fn rename_many(root: &Path, what: &str, many: u64, again: bool) -> std::io::Result<()> {
    for n in 0..many {
        let name = |is: bool| root.join(format!("{what}-{is}-{n}"));
        fs::rename(name(again), name(!again))?;
    }
    fs::write(root.join(format!("{what}-renamed-{again}")), "")
}

/// As a build does it, beside the mounts that the machine has. It prints the cost.
#[test]
#[ignore = "installs a program: only in the hosted run `mounts`"]
fn many_new_folders_are_followed_beside_a_short_table() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    run("apt-get", &["update", "-q"])?;
    run("apt-get", &["install", "-q", "-y", "strace"])?;
    let temp = Temp::new("build")?;
    let root = temp.folder("root")?;
    let table = fs::read_to_string("/proc/self/mountinfo")?;
    let start = Instant::now();
    for _ in 0..100 {
        fs::read("/proc/self/mountinfo")?;
    }
    let read = start.elapsed() / 100;
    println!("{} mounts, read alone in {read:?}", table.lines().count());
    for (folders, files) in [(2_000, 10), (10_000, 2)] {
        let what = format!("{folders} new folders with {files} files each");
        let root = root.join(folders.to_string());
        fs::create_dir(&root)?;
        let more = folders * (1 + files) + 1;
        print_cost(&what, &root, (0, more), |again| {
            make_many(&root, &again.to_string(), folders, files)
        })?;
    }
    let root = temp.folder("files")?;
    for n in 0..2_000 {
        fs::write(root.join(format!("file-false-{n}")), "")?;
    }
    print_cost("2000 renamed files", &root, (2_000, 1), |again| {
        rename_many(&root, "file", 2_000, again)
    })
}

/// A host of many containers. It prints what a long table costs, and no time is asked for here.
#[test]
#[ignore = "mounts something: only in the hosted run `mounts`"]
fn one_more_mount_beside_ten_thousand_is_followed() -> TestResult {
    root_of_a_hosted_machine()?;
    let _alone = alone();
    let mut temp = Temp::new("many")?;
    let (root, source) = (temp.folder("root")?, temp.folder("source")?);
    fs::write(source.join("a"), "")?;
    let on = root.join("d");
    fs::create_dir(&on)?;
    let many = temp.mount(&["-t", "tmpfs", "tmpfs"], "root/many")?;
    for n in 0..10_000 {
        let folder = many.join(n.to_string());
        fs::create_dir(&folder)?;
        let folder = folder.to_str().ok_or("not Unicode")?;
        run("mount", &["-n", "-i", "--bind", folder, folder])?;
    }
    let start = Instant::now();
    let table = fs::read("/proc/self/mountinfo")?;
    let read = start.elapsed();
    let mut watch = Watch::on(&root)?;
    watch.whole(2 + 10_000, "all of them")?;
    let mut followed = Vec::new();
    for _ in 0..5 {
        for (is_mounted, entries) in [(true, 10_003), (false, 10_002)] {
            match is_mounted {
                true => temp.mount_on(&["--bind", &source.to_string_lossy()], &on)?,
                false => temp.unmount()?,
            }
            let start = Instant::now();
            watch.whole(entries, "the one more")?;
            followed.push(start.elapsed());
        }
    }
    println!(
        "{} bytes, read alone in {read:?}; followed after {followed:?}",
        table.len()
    );
    drop(watch);
    run("apt-get", &["install", "-q", "-y", "strace"])?;
    let what = "2000 new folders beside ten thousand mounts";
    print_cost(what, &root, (10_002, 2_001), |again| {
        make_many(&root, &format!("new-{again}"), 2_000, 0)
    })?;
    // Fewer: each was heard twice once, and the table read as often.
    for n in 0..200 {
        fs::create_dir(root.join(format!("folder-false-{n}")))?;
    }
    let there = 10_002 + 2 * 2_001 + 200;
    let what = "200 renamed folders beside ten thousand mounts";
    print_cost(what, &root, (there, 1), |again| {
        rename_many(&root, "folder", 200, again)
    })?;
    for n in 0..2_000 {
        fs::write(root.join(format!("file-false-{n}")), "")?;
    }
    let what = "2000 renamed files beside ten thousand mounts";
    print_cost(what, &root, (there + 2 + 2_000, 1), |again| {
        rename_many(&root, "file", 2_000, again)
    })?;
    temp.mounted.clear();
    run("umount", &["-l", many.to_str().ok_or("not Unicode")?]) // With all that is below it.
}
