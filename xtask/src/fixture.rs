//! The test driver: makes a tree on the real file system and remembers what it
//! made. What it knows never comes from reading the disk back.
//!
//! [`Driver`] has one method per operation and is meant to be reused by any test
//! that changes a tree. [`awkward`] and [`link_loop`] are the two fixed trees that
//! `cargo xtask compare` checks.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

use crate::Result;
use crate::compare::{Expected, Kind, Tree};
use crate::decisions::{Exemption, whole_second};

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
            // On Windows the `\\?\` form, which takes names literally ("trail.").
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
    held_open: Vec<File>,
    denied: Vec<PathBuf>,
}

impl Driver {
    /// `root` is an empty folder, in the form [`Workspace::folder`] gives.
    pub fn new(root: PathBuf) -> Self {
        Driver {
            root,
            tree: Tree::default(),
            hard_links: BTreeMap::new(),
            held_open: Vec::new(),
            denied: Vec::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn folder(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        at(path, fs::create_dir(self.root.join(path)))?;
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
        let mut file = at(path, File::create_new(self.root.join(path)))?;
        at(path, fill(&mut file, size, modified))?;
        self.remember(path, Kind::File, Some(size), modified);
        Ok(())
    }

    /// Makes a file and keeps it open for writing for as long as the driver lives.
    pub fn file_held_open(&mut self, path: impl AsRef<OsStr>, size: u64) -> Result<()> {
        let path = path.as_ref();
        let mut file = at(path, File::create_new(self.root.join(path)))?;
        at(path, fill(&mut file, size, None))?;
        self.held_open.push(file);
        self.remember(path, Kind::File, Some(size), None);
        if let Some(entry) = self.tree.entries.get_mut(path) {
            entry.exempt = Some(Exemption::OpenForWriting);
        }
        Ok(())
    }

    /// Gives an existing file a second name.
    pub fn hard_link(&mut self, existing: impl AsRef<OsStr>, new: impl AsRef<OsStr>) -> Result<()> {
        let (existing, new) = (existing.as_ref(), new.as_ref());
        let entry = self.known(existing)?.clone();
        let made = fs::hard_link(self.root.join(existing), self.root.join(new));
        at(new, made)?;
        let next = self.hard_links.len();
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

    /// Takes away the right to list a folder until the driver is dropped.
    pub fn deny_listing(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        let folder = self.root.join(path);
        // Noted first, so that a change that half worked is undone as well.
        self.denied.push(folder.clone());
        set_listable(&folder, false)?;
        self.tree.unlisted.insert(path.into());
        Ok(())
    }

    #[cfg(unix)]
    pub fn pipe(&mut self, path: impl AsRef<OsStr>) -> Result<()> {
        let path = path.as_ref();
        run(Command::new("mkfifo").arg("--").arg(self.root.join(path)))?;
        self.remember(path, Kind::Other, None, None);
        Ok(())
    }

    fn known(&self, path: &OsStr) -> Result<&Expected> {
        let entry = self.tree.entries.get(path);
        entry.ok_or_else(|| format!("the driver never made {path:?}").into())
    }

    fn remember(&mut self, path: &OsStr, kind: Kind, size: Option<u64>, modified: Option<i128>) {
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
            if let Err(e) = set_listable(folder, true) {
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
/// loop until the path is too long.
pub fn link_loop(root: PathBuf) -> Result<Driver> {
    let mut d = Driver::new(root);
    d.file("file", 1, Some(0))?;
    d.folder("folder")?;
    let target = d.root().to_path_buf();
    d.link_to_folder(system_path("folder/loop"), &target)?;
    Ok(d)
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

#[cfg(unix)]
fn set_listable(folder: &Path, listable: bool) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if listable { 0o700 } else { 0o000 };
    Ok(fs::set_permissions(
        folder,
        fs::Permissions::from_mode(mode),
    )?)
}

#[cfg(windows)]
fn set_listable(folder: &Path, listable: bool) -> Result<()> {
    // S-1-1-0 is "Everyone" in any language; RD is the right to list a folder.
    let change: &[&str] = if listable {
        &["/remove:d", "*S-1-1-0"]
    } else {
        &["/deny", "*S-1-1-0:(RD)"]
    };
    run(Command::new("icacls")
        .arg(crate::plain(folder)?)
        .args(change))
}

/// These run the system's own tools on real trees, so they are also the tests of
/// what those tools do. Run them as an ordinary user, on ext4 on Linux.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::{Report, Verdict, compare};
    use crate::os_listing;
    use std::sync::atomic::{AtomicU32, Ordering};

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
