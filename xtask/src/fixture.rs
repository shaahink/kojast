//! The test driver: makes a tree on the real file system and remembers what it
//! made. What it knows never comes from reading the disk back.
//!
//! [`Driver`] has one method per operation and is meant to be reused by any test
//! that changes a tree. [`awkward`] and [`link_loop`] are the two fixed trees that
//! `cargo xtask compare` checks.

#[path = "../../crates/kojast/tests/denied/mod.rs"]
mod denied;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};

use crate::Result;
use crate::compare::{Expected, Kind, Tree};
use crate::decisions::{Exemption, whole_second};
use denied::set_listable;

const NANOSECONDS: i128 = 1_000_000_000;

/// A folder for fixtures. It was empty or missing before, so everything in it may
/// be removed afterwards.
pub struct Workspace {
    root: PathBuf,
    made_root: bool,
    made: Vec<PathBuf>,
}

impl Workspace {
    pub fn new(root: &Path) -> Result<Self> {
        let made_root = match fs::create_dir(root) {
            Ok(()) => true,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => false,
            Err(e) => return Err(format!("cannot create {root:?}: {e}").into()),
        };
        if !made_root && fs::read_dir(root)?.next().is_some() {
            return Err(format!("{root:?} is not empty; compare builds its own tree there").into());
        }
        Ok(Workspace {
            // On Windows the `\\?\` form, which takes names literally ("trail."):
            // `a_dot_at_the_end_of_a_name_counts_only_in_the_long_form`.
            root: fs::canonicalize(root)?,
            made_root,
            made: Vec::new(),
        })
    }

    /// A new folder in the workspace.
    pub fn folder(&mut self, name: &str) -> Result<PathBuf> {
        let folder = self.root.join(name);
        fs::create_dir(&folder)?;
        self.made.push(folder.clone());
        Ok(folder)
    }

    /// Removes everything made. Drop every [`Driver`] first: it gives access back.
    pub fn remove(mut self) -> Result<()> {
        self.clear()
    }

    fn clear(&mut self) -> Result<()> {
        for folder in std::mem::take(&mut self.made) {
            fs::remove_dir_all(&folder).map_err(|e| format!("cannot remove {folder:?}: {e}"))?;
        }
        if std::mem::take(&mut self.made_root) {
            fs::remove_dir(&self.root)?;
        }
        Ok(())
    }
}

impl Drop for Workspace {
    /// Only has work left if [`Workspace::remove`] was never reached.
    fn drop(&mut self) {
        if let Err(e) = self.clear() {
            eprintln!("{e}");
        }
    }
}

/// Makes and changes one tree. Paths are relative to its root and use the system's
/// separator; see [`system_path`].
pub struct Driver {
    root: PathBuf,
    /// What the tree must look like now.
    pub tree: Tree,
    /// Names that are the same file, by a number for the file.
    hard_links: BTreeMap<OsString, usize>,
    next_hard_link: usize,
    held_open: BTreeMap<OsString, File>,
    /// By path relative to the root.
    denied: BTreeSet<OsString>,
}

impl Driver {
    /// `root` is an empty folder, in the form [`Workspace::folder`] gives.
    pub fn new(root: PathBuf) -> Self {
        Driver {
            root,
            tree: Tree::default(),
            hard_links: BTreeMap::new(),
            next_hard_link: 0,
            held_open: BTreeMap::new(),
            denied: BTreeSet::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn folder(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        at(path, patiently(|| fs::create_dir(self.root.join(path))))?;
        self.remember(path, Kind::Folder, None, None);
        Ok(())
    }

    /// `modified` is in nanoseconds since 1970 UTC; `None` leaves the system's time,
    /// which the driver then does not know.
    pub fn file(
        &mut self,
        path: impl AsRef<OsStr>,
        size: u64,
        modified: Option<i128>,
    ) -> Result<()> {
        let path = path.as_ref();
        let mut file = at(path, patiently(|| File::create_new(self.root.join(path))))?;
        at(path, fill(&mut file, size, modified))?;
        self.remember(path, Kind::File, Some(size), modified);
        Ok(())
    }

    /// Makes a file and keeps it open for writing until [`Driver::close`], or for as
    /// long as the driver lives.
    pub fn file_held_open(&mut self, path: impl AsRef<OsStr>, size: u64) -> Result<()> {
        let path = path.as_ref();
        let mut file = at(path, patiently(|| File::create_new(self.root.join(path))))?;
        at(path, fill(&mut file, size, None))?;
        self.held_open.insert(path.into(), file);
        self.remember(path, Kind::File, Some(size), None);
        if let Some(entry) = self.tree.entries.get_mut(path) {
            entry.exempt = Some(Exemption::OpenForWriting);
        }
        Ok(())
    }

    /// Writes `more` bytes to a file that is held open.
    pub fn write_held(&mut self, path: impl AsRef<OsStr>, more: u64) -> Result<()> {
        let path = path.as_ref();
        let file = self.held_open.get_mut(path);
        let file = file.ok_or_else(|| format!("{path:?} is not held open"))?;
        at(path, fill(file, more, None))?;
        if let Some(entry) = self.tree.entries.get_mut(path) {
            entry.size = entry.size.map(|size| size + more);
        }
        Ok(())
    }

    /// Closes a file that was held open. From now on it must match in full.
    pub fn close(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        let file = self.held_open.remove(path);
        drop(file.ok_or_else(|| format!("{path:?} is not held open"))?);
        if let Some(entry) = self.tree.entries.get_mut(path) {
            entry.exempt = None;
        }
        Ok(())
    }

    /// Deletes one name that is not a folder.
    pub fn delete_file(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        let kind = self.known(path)?.kind;
        // `a_junction_is_deleted_as_a_folder_and_its_target_stays`
        let removed = patiently(|| match cfg!(windows) && kind == Kind::Link {
            true => fs::remove_dir(self.root.join(path)),
            false => fs::remove_file(self.root.join(path)),
        });
        at(path, removed)?;
        self.forget(path);
        Ok(())
    }

    /// Deletes a folder and everything below it.
    pub fn delete_folder(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        self.known(path)?;
        at(path, patiently(|| fs::remove_dir_all(self.root.join(path))))?;
        for path in self.at_or_below(path) {
            self.forget(&path);
        }
        Ok(())
    }

    /// Renames or moves a file, or a folder with everything below it. A file may
    /// take the place of another file.
    pub fn rename(&mut self, from: impl AsRef<OsStr>, to: impl AsRef<OsStr>) -> Result<()> {
        let (from, to) = (from.as_ref(), to.as_ref());
        self.can_move(from)?;
        let file = |path| self.hard_links.get(path);
        if file(from).is_some() && file(from) == file(to) {
            // Linux does nothing at all and calls it a success
            // (`a_rename_between_two_names_of_one_file_does_nothing`).
            return Err(format!("{from:?} and {to:?} are the same file").into());
        }
        at(
            from,
            patiently(|| fs::rename(self.root.join(from), self.root.join(to))),
        )?;
        self.forget(to);
        for old in self.at_or_below(from) {
            let new = moved(&old, from, to)?;
            if let Some(entry) = self.tree.entries.remove(&old) {
                self.tree.entries.insert(new.clone(), entry);
            }
            if let Some(file) = self.hard_links.remove(&old) {
                self.hard_links.insert(new.clone(), file);
            }
            if let Some(file) = self.held_open.remove(&old) {
                self.held_open.insert(new, file);
            }
        }
        Ok(())
    }

    /// Moves a file or folder into the tree of another driver, which must be on the
    /// same volume.
    pub fn move_to(
        &mut self,
        from: impl AsRef<OsStr>,
        other: &mut Driver,
        to: impl AsRef<OsStr>,
    ) -> Result<()> {
        let (from, to) = (from.as_ref(), to.as_ref());
        self.can_move(from)?;
        let paths = self.at_or_below(from);
        let tied = |path| self.hard_links.contains_key(path) || self.held_open.contains_key(path);
        if let Some(path) = paths.iter().find(|path| tied(*path)) {
            return Err(format!("{path:?} is held open or has other names here").into());
        }
        at(
            from,
            patiently(|| fs::rename(self.root.join(from), other.root.join(to))),
        )?;
        for old in paths {
            if let Some(entry) = self.tree.entries.remove(&old) {
                other.tree.entries.insert(moved(&old, from, to)?, entry);
            }
        }
        Ok(())
    }

    /// Gives an existing file a second name.
    pub fn hard_link(&mut self, existing: impl AsRef<OsStr>, new: impl AsRef<OsStr>) -> Result<()> {
        let (existing, new) = (existing.as_ref(), new.as_ref());
        let entry = self.known(existing)?.clone();
        let made = patiently(|| fs::hard_link(self.root.join(existing), self.root.join(new)));
        at(new, made)?;
        self.next_hard_link += 1;
        let next = self.next_hard_link;
        let file = *self.hard_links.entry(existing.into()).or_insert(next);
        self.hard_links.insert(new.into(), file);
        self.tree.entries.insert(new.into(), entry);
        Ok(())
    }

    /// Adds `more` bytes to a file through this name and sets its time. The other
    /// names of the same file become exempt.
    pub fn append(&mut self, path: impl AsRef<OsStr>, more: u64, modified: i128) -> Result<()> {
        let path = path.as_ref();
        let size = self.known(path)?.size.ok_or("only a file can grow")? + more;
        let opened = OpenOptions::new().append(true).open(self.root.join(path));
        at(path, fill(&mut at(path, opened)?, more, Some(modified)))?;
        self.remember(path, Kind::File, Some(size), Some(modified));
        if let Some(file) = self.hard_links.get(path) {
            let names = self.hard_links.iter().filter(|(_, f)| *f == file);
            for (name, _) in names.filter(|(name, _)| *name != path) {
                if let Some(entry) = self.tree.entries.get_mut(name) {
                    // Not compared, but the next write through this name adds to it.
                    entry.size = Some(size);
                    entry.exempt = Some(Exemption::HardLinkSibling);
                }
            }
        }
        Ok(())
    }

    /// A symbolic link on Unix, a junction on Windows, where symbolic links need
    /// extra rights. `target` is a full path to a folder.
    pub fn link_to_folder(&mut self, path: impl AsRef<OsStr>, target: &Path) -> Result<()> {
        let path = path.as_ref();
        make_folder_link(target, &self.root.join(path))?;
        self.remember(path, Kind::Link, None, None);
        Ok(())
    }

    /// Takes away the right to list a folder, until [`Driver::allow_listing`] or
    /// until the driver is dropped.
    pub fn deny_listing(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        // Noted first, so that a change that half worked is undone as well.
        self.denied.insert(path.into());
        set_listable(&self.root.join(path), false)?;
        self.tree.unlisted.insert(path.into());
        Ok(())
    }

    /// Changes a folder that stays the same one, so that a feed has to look at it again. On
    /// Linux its times are set. On Windows that is not enough, and a name like a short one is
    /// made in it and deleted (`feed/windows.rs` in `crates/kojast`).
    pub fn touch_folder(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let folder = self.root.join(path.as_ref());
        #[cfg(windows)]
        {
            File::create_new(folder.join("x~1"))?;
            fs::remove_file(folder.join("x~1"))?;
        }
        #[cfg(unix)]
        {
            let now = std::time::SystemTime::now();
            let times = fs::FileTimes::new().set_accessed(now).set_modified(now);
            File::open(folder)?.set_times(times)?;
        }
        Ok(())
    }

    /// Gives back what [`Driver::deny_listing`] took.
    pub fn allow_listing(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        set_listable(&self.root.join(path), true)?;
        self.denied.remove(path);
        self.tree.unlisted.remove(path);
        Ok(())
    }

    #[cfg(unix)]
    pub fn pipe(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        run(Command::new("mkfifo").arg("--").arg(self.root.join(path)))?;
        self.remember(path, Kind::Other, None, None);
        Ok(())
    }

    /// Known paths that are `path` or lie below it.
    fn at_or_below(&self, path: &OsStr) -> Vec<OsString> {
        let below = |other: &&OsString| rest_below(other, path).is_some();
        self.tree.entries.keys().filter(below).cloned().collect()
    }

    fn can_move(&self, path: &OsStr) -> Result<()> {
        self.known(path)?;
        match self.denied.iter().find(|d| rest_below(d, path).is_some()) {
            Some(denied) => Err(format!("cannot move {denied:?}: access was taken away").into()),
            None => Ok(()),
        }
    }

    /// Notes that one name is gone.
    pub fn forget(&mut self, path: &OsStr) {
        self.tree.entries.remove(path);
        self.hard_links.remove(path);
        self.held_open.remove(path);
        self.denied.remove(path);
        self.tree.unlisted.remove(path);
    }

    fn known(&self, path: &OsStr) -> Result<&Expected> {
        let entry = self.tree.entries.get(path);
        entry.ok_or_else(|| format!("the driver never made {path:?}").into())
    }

    /// Notes what one name must be from now on.
    pub fn remember(
        &mut self,
        path: &OsStr,
        kind: Kind,
        size: Option<u64>,
        modified: Option<i128>,
    ) {
        let entry = Expected {
            kind,
            size,
            modified: modified.map(|time| whole_second(time, NANOSECONDS)),
            exempt: None,
        };
        self.tree.entries.insert(path.into(), entry);
    }
}

impl Drop for Driver {
    /// Gives access back. A failure here is also seen by [`Workspace::remove`],
    /// which then cannot remove the folder and returns an error.
    fn drop(&mut self) {
        for folder in &self.denied {
            if let Err(e) = set_listable(&self.root.join(folder), true) {
                eprintln!("could not give back access to {folder:?}: {e}");
            }
        }
    }
}

/// A tree with every awkward case `docs/matches.md` covers except a link loop, and
/// enough plain files for a fault that hits one entry in a hundred. `outside` is an
/// empty folder that is not below `root`.
pub fn awkward(root: PathBuf, outside: &Path) -> Result<Driver> {
    let mut d = Driver::new(root);
    let at_second = |second: i128| Some(second * NANOSECONDS);

    for n in 0..10 {
        d.folder(format!("bulk{n}"))?;
        for f in 0..40 {
            let path = system_path(&format!("bulk{n}/file{f}.dat"));
            d.file(path, f, at_second(1_600_000_000 + i128::from(f)))?;
        }
    }
    for folder in ["nested", "nested/two", "nested/two/three", "empty"] {
        d.folder(system_path(folder))?;
    }
    d.file(system_path("nested/two/three/deep"), 70_000, at_second(1))?;
    d.file("zero length", 0, at_second(1_234_567_890))?;
    d.file("time not set", 3, None)?;

    // Parts of a second must round down, on both sides of 1970.
    d.file("late in the second", 1, Some(1_700_000_000_999_999_900))?;
    d.file("before 1970", 1, Some(-1_500_000_000))?;

    // Names. The last two look the same but are different names.
    d.folder("سلام")?;
    d.file(system_path("سلام/کتاب 📖.pdf"), 9, at_second(5))?;
    d.file(".hidden", 1, at_second(5))?;
    d.file("caf\u{e9}", 1, at_second(5))?;
    d.file("cafe\u{301}", 2, at_second(5))?;
    let (odd, lossy) = name_that_is_not_unicode();
    d.file(odd, 4, at_second(5))?;
    d.file(lossy, 6, at_second(5))?;

    d.file("hard link 1", 5, at_second(5))?;
    d.hard_link("hard link 1", system_path("nested/hard link 2"))?;
    d.append("hard link 1", 10, 1_650_000_000 * NANOSECONDS)?;
    d.file_held_open("held open", 5_000)?;

    fs::write(outside.join("not in the index"), "x")?;
    d.link_to_folder("link outside", outside)?;
    let inside = d.root().join("nested");
    d.link_to_folder("link inside", &inside)?;
    let gone = outside.join("gone");
    fs::create_dir(&gone)?;
    d.link_to_folder("link dangling", &gone)?;
    fs::remove_dir(&gone)?;

    for folder in ["denied", "nested/denied سلام it's"] {
        let folder = system_path(folder);
        d.folder(&folder)?;
        let mut hidden = folder.clone();
        hidden.push(system_path("/must not appear"));
        d.file(hidden, 1, at_second(5))?;
        d.deny_listing(folder)?;
    }
    only_here(&mut d)?;
    Ok(d)
}

/// Cases that only one system has.
#[cfg(windows)]
fn only_here(d: &mut Driver) -> Result<()> {
    d.file("dot.", 1, Some(0))?;
    d.folder("trail.")?;
    d.file(r"trail.\inside", 1, Some(0))
}

#[cfg(unix)]
fn only_here(d: &mut Driver) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    d.pipe("pipe")?;
    d.file("two\nlines", 1, Some(0))?;
    d.file("back\\slash", 1, Some(0))?;
    d.file("case", 1, Some(0))?;
    d.file("CASE", 2, Some(0))?;
    let folder = OsStr::from_bytes(b"denied \xff\n\\ \"");
    d.folder(folder)?;
    d.deny_listing(folder)
}

/// A folder link that leads back to the root. Small, because `dir /s` walks the
/// loop until the path is too long (`dir_walks_a_loop_until_the_path_is_too_long`).
pub fn link_loop(root: PathBuf) -> Result<Driver> {
    let mut d = Driver::new(root);
    d.file("file", 1, Some(0))?;
    d.folder("folder")?;
    let target = d.root().to_path_buf();
    d.link_to_folder(system_path("folder/loop"), &target)?;
    Ok(d)
}

/// What follows `folder` in `path`, which may be nothing. `None` if
/// `path` is neither `folder` nor below it.
fn rest_below<'a>(path: &'a OsStr, folder: &OsStr) -> Option<&'a Path> {
    // Both were made by the driver, so they are spelled the same way.
    Path::new(path).strip_prefix(folder).ok()
}

/// The path that `old`, at or below `from`, has after `from` became `to`.
fn moved(old: &OsStr, from: &OsStr, to: &OsStr) -> Result<OsString> {
    let rest = rest_below(old, from).ok_or("a path is not where it was")?;
    let mut new = PathBuf::from(to);
    new.extend(rest); // Not `join`, which would end in a separator for an empty rest.
    Ok(new.into())
}

/// `path` with this system's separator instead of `/`.
pub fn system_path(path: &str) -> OsString {
    path.replace('/', std::path::MAIN_SEPARATOR_STR).into()
}

/// A name that is not valid Unicode, and what a lossy conversion makes of it.
fn name_that_is_not_unicode() -> (OsString, OsString) {
    #[cfg(unix)]
    let odd: OsString = std::os::unix::ffi::OsStringExt::from_vec(b"odd\xff.txt".to_vec());
    #[cfg(windows)]
    let odd: OsString = {
        let units = "odd".encode_utf16().chain([0xD800]);
        let units: Vec<u16> = units.chain(".txt".encode_utf16()).collect();
        std::os::windows::ffi::OsStringExt::from_wide(&units)
    };
    let lossy = odd.to_string_lossy().into_owned();
    (odd, lossy.into())
}

fn fill(file: &mut File, size: u64, modified: Option<i128>) -> io::Result<()> {
    io::copy(&mut io::Read::take(io::repeat(b'x'), size), file)?;
    file.flush()?;
    let Some(modified) = modified else {
        return Ok(());
    };
    let distance = u64::try_from(modified.unsigned_abs()).map_err(io::Error::other)?;
    let distance = Duration::from_nanos(distance);
    file.set_modified(if modified < 0 {
        UNIX_EPOCH - distance
    } else {
        UNIX_EPOCH + distance
    })
}

/// Makes one change, on Windows again if access is denied, for up to ten seconds.
///
/// There a folder cannot be renamed while anything below it is open
/// (`a_folder_cannot_be_renamed_while_something_below_it_is_open`). Kojast opens files for
/// moments to look at them, so this happens to any program that changes a tree while
/// it is indexed. It is no fault of the index, and nothing was changed when it happens;
/// a folder that was only half deleted is deleted further. A deleted name, on the other
/// hand, can be used again at once
/// (`a_deleted_name_is_free_at_once_though_the_file_is_still_open`).
fn patiently<T>(change: impl Fn() -> io::Result<T>) -> io::Result<T> {
    let start = Instant::now();
    loop {
        match change() {
            Err(e)
                if cfg!(windows)
                    && e.kind() == io::ErrorKind::PermissionDenied
                    && start.elapsed() < Duration::from_secs(10) =>
            {
                REPEATED.fetch_add(1, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(1));
            }
            done => return done,
        }
    }
}

/// How often [`patiently`] had to try again so far.
pub fn repeated() -> usize {
    REPEATED.load(Ordering::Relaxed)
}

static REPEATED: AtomicUsize = AtomicUsize::new(0);

fn at<T>(path: &OsStr, done: io::Result<T>) -> Result<T> {
    done.map_err(|e| format!("fixture {path:?}: {e}").into())
}

fn run(command: &mut Command) -> Result<()> {
    let output = command.output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!("{command:?} failed: {output:?}").into())
}

#[cfg(unix)]
fn make_folder_link(target: &Path, link: &Path) -> Result<()> {
    Ok(std::os::unix::fs::symlink(target, link)?)
}

#[cfg(windows)]
fn make_folder_link(target: &Path, link: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    // The paths go in as variables, which spares quoting them for cmd.
    run(Command::new("cmd")
        .raw_arg(r#"/d /s /c "mklink /J "%KOJAST_LINK%" "%KOJAST_TARGET%"""#)
        .env("KOJAST_LINK", crate::plain(link)?)
        .env("KOJAST_TARGET", crate::plain(target)?))
}

/// These run the system's own tools on real trees, so they are also the tests of
/// what those tools do. Run them as an ordinary user, on ext4 on Linux.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::{Report, Verdict, compare};
    use crate::os_listing;
    use std::sync::atomic::AtomicU32;

    /// Builds a tree in the temp folder, lets `check` look at it, and removes it.
    fn with_workspace(check: impl FnOnce(&mut Workspace) -> Result<()>) -> Result<()> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("kojast-xtask-{}-{n}", std::process::id());
        let mut workspace = Workspace::new(&std::env::temp_dir().join(name))?;
        let checked = check(&mut workspace);
        workspace.remove()?;
        checked
    }

    fn driver_against_os_tool(driver: &Driver) -> Result<Report> {
        let os = os_listing::list(driver.root())?;
        Ok(compare(&driver.tree, &os, &os.listing))
    }

    #[test]
    fn os_tools_agree_with_the_driver_on_the_awkward_tree() -> Result<()> {
        with_workspace(|workspace| {
            let (root, outside) = (workspace.folder("tree")?, workspace.folder("outside")?);
            let driver = awkward(root, &outside)?;
            assert!(driver.tree.entries.len() > 400);
            let report = driver_against_os_tool(&driver)?;
            assert_eq!(report.verdict(), Verdict::Match, "\n{report}");
            assert_eq!(report.exempt, 2);
            Ok(())
        })
    }

    /// Every operation that changes a tree which is already there.
    #[test]
    fn os_tools_agree_with_the_driver_after_changes() -> Result<()> {
        with_workspace(|workspace| {
            let mut d = Driver::new(workspace.folder("tree")?);
            let mut outside = Driver::new(workspace.folder("outside")?);
            for folder in ["a", "a/b", "a/b/c", "keep"] {
                d.folder(system_path(folder))?;
            }
            for file in ["a/one", "a/b/two", "a/b/c/three", "a-not-below", "keep/x"] {
                d.file(system_path(file), 3, Some(0))?;
            }
            d.file_held_open("held", 5)?;
            d.write_held("held", 6)?;
            d.rename("held", "held 2")?;
            d.hard_link("a-not-below", "sibling")?;
            d.append("a-not-below", 2, NANOSECONDS)?;
            d.append("sibling", 2, 2 * NANOSECONDS)?;
            assert!(d.rename("sibling", "a-not-below").is_err());

            d.rename("a", system_path("keep/moved"))?;
            d.rename(system_path("keep/moved/b/two"), system_path("keep/x"))?;
            d.move_to(system_path("keep/moved/b"), &mut outside, "b")?;
            outside.move_to(system_path("b/c"), &mut d, "back")?;
            d.delete_file(system_path("back/three"))?;
            outside.delete_folder("b")?;
            assert!(outside.tree.entries.is_empty());

            let report = driver_against_os_tool(&d)?;
            assert_eq!(report.verdict(), Verdict::Match, "\n{report}");
            assert_eq!(report.exempt, 2, "one held open, one sibling");
            d.close("held 2")?;
            let report = driver_against_os_tool(&d)?;
            assert_eq!(report.verdict(), Verdict::Match, "\n{report}");
            assert_eq!(report.exempt, 1);
            let names: Vec<_> = d.tree.entries.keys().cloned().collect();
            let expected = [
                "a-not-below",
                "back",
                "held 2",
                "keep",
                "keep/moved",
                "keep/moved/one",
                "keep/x",
                "sibling",
            ];
            assert_eq!(names, expected.map(system_path));
            Ok(())
        })
    }

    #[test]
    fn os_tools_agree_with_the_driver_on_a_link_loop() -> Result<()> {
        with_workspace(|workspace| {
            let driver = link_loop(workspace.folder("tree")?)?;
            let report = driver_against_os_tool(&driver)?;
            assert_eq!(report.verdict(), Verdict::Match, "\n{report}");
            Ok(())
        })
    }

    #[test]
    fn an_empty_root_is_an_empty_listing_and_a_missing_one_is_an_error() -> Result<()> {
        with_workspace(|workspace| {
            let root = workspace.folder("tree")?;
            let os = os_listing::list(&root)?;
            assert!(os.listing.rows.is_empty() && os.conflicts.is_empty());
            assert!(os_listing::list(&root.join("missing")).is_err());
            Ok(())
        })
    }

    #[test]
    fn a_lie_by_the_driver_is_a_surprise() -> Result<()> {
        with_workspace(|workspace| {
            let mut driver = link_loop(workspace.folder("tree")?)?;
            driver.remember(OsStr::new("never made"), Kind::Folder, None, None);
            let report = driver_against_os_tool(&driver)?;
            assert_eq!(report.verdict(), Verdict::Surprise, "\n{report}");
            assert_eq!(report.surprises.len(), 1);
            Ok(())
        })
    }

    /// See `a_folder_cannot_be_renamed_while_something_below_it_is_open`; an index that
    /// follows the tree looks at files all the time.
    #[cfg(windows)]
    #[test]
    fn a_change_that_someone_is_in_the_way_of_is_made_when_they_are_gone() -> Result<()> {
        with_workspace(|workspace| {
            let mut driver = Driver::new(workspace.folder("tree")?);
            driver.folder("d")?;
            driver.file(system_path("d/f"), 1, Some(0))?;
            let open = File::open(driver.root().join(r"d\f"))?;
            let closing = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                drop(open);
            });
            driver.rename("d", "e")?;
            closing.join().map_err(|_| "it panicked")?;
            let report = driver_against_os_tool(&driver)?;
            assert_eq!(report.verdict(), Verdict::Match, "\n{report}");
            Ok(())
        })
    }

    #[test]
    fn a_folder_with_files_in_it_is_not_used_as_a_workspace() -> Result<()> {
        with_workspace(|workspace| {
            let folder = workspace.folder("mine")?;
            fs::write(folder.join("precious"), "x")?;
            assert!(Workspace::new(&folder).is_err());
            assert!(folder.join("precious").exists());
            Ok(())
        })
    }
}
