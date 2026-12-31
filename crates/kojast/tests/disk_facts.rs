//! Fact tests: how folders, names and files behave when they are listed, looked at,
//! renamed and deleted, asserted on the real system through the standard library
//! alone. No Kojast code runs here. Code that relies on one of these behaviours names
//! the test in a comment. Run as an ordinary user, on NTFS or ext4.
#![cfg(any(target_os = "linux", windows))]

mod denied;

use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use denied::Denied;

type TestResult = Result<(), Box<dyn Error>>;

/// How long two threads may take to get in each other's way often enough.
const LIMIT: Duration = Duration::from_secs(60);

/// A new folder, removed when dropped. On Windows in the `\\?\` form.
struct Temp(PathBuf);

impl Temp {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("kojast-disk-{}-{n}", std::process::id()));
        fs::create_dir(&folder)?;
        fs::canonicalize(folder).map(Temp)
    }

    fn at(&self, path: impl AsRef<Path>) -> PathBuf {
        self.0.join(path)
    }

    fn names(&self) -> io::Result<BTreeSet<OsString>> {
        names(&self.0)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {:?}: {e}", self.0);
        }
    }
}

fn names(folder: &Path) -> io::Result<BTreeSet<OsString>> {
    let items = fs::read_dir(folder)?;
    items.map(|item| Ok(item?.file_name())).collect()
}

/// What the listing of its folder says about a file: its size and modified time.
fn listed(path: &Path) -> Result<(u64, SystemTime), Box<dyn Error>> {
    for item in fs::read_dir(path.parent().ok_or("no folder")?)? {
        let item = item?;
        if Some(item.file_name().as_os_str()) == path.file_name() {
            let meta = item.metadata()?;
            return Ok((meta.len(), meta.modified()?));
        }
    }
    Err(format!("{path:?} is not listed").into())
}

fn run(command: &mut Command) -> TestResult {
    let output = command.output()?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!("{command:?}: {output:?}").into()),
    }
}

/// `path` as `cmd` and `attrib` take it.
#[cfg(windows)]
fn plain(path: &Path) -> Result<&str, Box<dyn Error>> {
    let path = path.to_str().ok_or("an odd path")?;
    Ok(path.strip_prefix(r"\\?\").unwrap_or(path))
}

#[cfg(unix)]
fn link_to_folder(target: &Path, link: &Path) -> TestResult {
    Ok(std::os::unix::fs::symlink(target, link)?)
}

/// A junction.
#[cfg(windows)]
fn link_to_folder(target: &Path, link: &Path) -> TestResult {
    let mut mklink = Command::new("cmd");
    mklink.args(["/d", "/c", "mklink", "/J"]);
    run(mklink.arg(plain(link)?).arg(plain(target)?))
}

/// Sets the modified time of a folder, so that no test has to wait for the clock.
fn set_folder_time(folder: &Path, time: SystemTime) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS to open a folder.
        options.access_mode(0x100).custom_flags(0x0200_0000);
    }
    options.open(folder)?.set_modified(time)
}

/// Also where it leads to nothing, or back up.
#[test]
fn a_link_to_a_folder_is_described_itself_and_not_followed() -> TestResult {
    let temp = Temp::new()?;
    fs::create_dir(temp.at("to"))?;
    fs::create_dir(temp.at("gone"))?;
    for (link, to) in [("link", "to"), ("dangling", "gone"), ("loop", "")] {
        link_to_folder(&temp.at(to), &temp.at(link))?;
    }
    fs::remove_dir(temp.at("gone"))?;
    let mut links = 0;
    for item in fs::read_dir(&temp.0)? {
        let item = item?;
        let is_link = item.file_name() != "to";
        for meta in [item.metadata()?, fs::symlink_metadata(item.path())?] {
            assert_eq!(meta.is_symlink(), is_link, "{item:?}");
            assert_eq!(meta.is_dir(), !is_link, "{item:?}");
            if is_link {
                // Decision 3 of `docs/matches.md`: it differs by system.
                let target = fs::read_link(item.path())?.as_os_str().len();
                let size = if cfg!(windows) { 0 } else { target };
                assert_eq!(meta.len(), size as u64, "{item:?}");
            }
        }
        links += usize::from(is_link);
    }
    assert_eq!(links, 3);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_socket_or_pipe_is_no_file_no_folder_and_no_link() -> TestResult {
    let temp = Temp::new()?;
    drop(std::os::unix::net::UnixListener::bind(temp.at("socket"))?);
    run(Command::new("mkfifo").arg(temp.at("pipe")))?;
    for name in ["socket", "pipe"] {
        let meta = fs::symlink_metadata(temp.at(name))?;
        assert!(
            !meta.is_file() && !meta.is_dir() && !meta.is_symlink(),
            "{name}"
        );
    }
    Ok(())
}

/// How "it is gone" is told from "it cannot be read".
#[test]
fn a_path_that_leads_nowhere_is_not_found_or_not_a_folder() -> TestResult {
    let temp = Temp::new()?;
    fs::write(temp.at("file"), "x")?;
    let below_a_file = match cfg!(windows) {
        true => io::ErrorKind::NotFound,
        false => io::ErrorKind::NotADirectory,
    };
    for (path, kind) in [
        ("missing", io::ErrorKind::NotFound),
        ("missing/x", io::ErrorKind::NotFound),
        ("file/x", below_a_file),
    ] {
        // `collect` puts in this system's separator, which the long form insists on.
        let path = temp.at(Path::new(path).iter().collect::<PathBuf>());
        let looked = fs::symlink_metadata(&path).map(drop).map_err(|e| e.kind());
        let listed = fs::read_dir(&path).map(drop).map_err(|e| e.kind());
        assert_eq!((looked, listed), (Err(kind), Err(kind)), "{path:?}");
    }
    // A file has taken the place of the folder.
    let listed = fs::read_dir(temp.at("file")).map(drop);
    assert_eq!(
        listed.map_err(|e| e.kind()),
        Err(io::ErrorKind::NotADirectory)
    );
    Ok(())
}

/// And never as an empty folder. The folder itself can still be looked at.
#[test]
fn a_folder_that_may_not_be_listed_says_permission_denied() -> TestResult {
    let temp = Temp::new()?;
    fs::create_dir(temp.at("d"))?;
    fs::write(temp.at("d").join("hidden"), "x")?;
    let denied = Denied::listing(temp.at("d"))?;
    let refused = fs::read_dir(temp.at("d")).map(drop);
    assert_eq!(
        refused.map_err(|e| e.kind()),
        Err(io::ErrorKind::PermissionDenied),
        "run this as an ordinary user"
    );
    assert!(fs::symlink_metadata(temp.at("d"))?.is_dir());
    drop(denied);
    assert_eq!(names(&temp.at("d"))?, BTreeSet::from(["hidden".into()]));
    Ok(())
}

/// It can only find a counterexample, not prove that there is none. Every round lists
/// a folder that needs many reads, while two others fill and empty it around the names
/// that stay.
#[test]
fn a_listing_during_changes_has_every_name_that_did_not_change() -> TestResult {
    let temp = Temp::new()?;
    let stay: BTreeSet<OsString> = (0..3000).map(|n| format!("stay {n}").into()).collect();
    for name in &stay {
        File::create_new(temp.at(name))?;
    }
    let stop = AtomicBool::new(false);
    let mut changed = 0;
    let change = |who: &str| -> io::Result<()> {
        let mut n = 0;
        while !stop.load(Ordering::Relaxed) {
            // Among the others in the order of names, with names of any length.
            let (a, b) = (
                format!("stay {}{who}{}", n % 3000, "a".repeat(n % 100)),
                format!("{who}{n}"),
            );
            File::create_new(temp.at(&a))?;
            fs::rename(temp.at(&a), temp.at(&b))?;
            if n >= 500 {
                fs::remove_file(temp.at(format!("{who}{}", n - 500)))?;
            }
            n += 1;
        }
        Ok(())
    };
    let found = thread::scope(|scope| {
        let others = ["x", "y"].map(|who| scope.spawn(move || change(who)));
        let mut last = BTreeSet::new();
        let mut missing = Ok(());
        let start = Instant::now();
        while changed < 200 && start.elapsed() < LIMIT {
            missing = temp.names().and_then(|found| {
                changed += usize::from(found != last);
                let missing: Vec<_> = stay.difference(&found).take(5).collect();
                if !missing.is_empty() {
                    return Err(io::Error::other(format!("not listed: {missing:?}")));
                }
                last = found;
                Ok(())
            });
            if missing.is_err() {
                break;
            }
        }
        stop.store(true, Ordering::Relaxed);
        for other in others {
            other.join().map_err(|_| "it panicked")??;
        }
        Ok::<_, Box<dyn Error>>(missing?)
    });
    found?;
    assert!(changed >= 200, "only {changed} listings met a change");
    Ok(())
}

/// F4 of `docs/matches.md`.
#[test]
fn a_folder_has_a_new_time_when_a_child_comes_or_goes_but_not_when_one_is_edited() -> TestResult {
    let temp = Temp::new()?;
    let folder = temp.at("d");
    fs::create_dir(&folder)?;
    fs::write(folder.join("child"), "x")?;
    let long_ago = UNIX_EPOCH + Duration::from_secs(1000);
    let is_new_after = |change: &dyn Fn() -> io::Result<()>| -> io::Result<bool> {
        set_folder_time(&folder, long_ago)?;
        assert_eq!(fs::symlink_metadata(&folder)?.modified()?, long_ago);
        change()?;
        Ok(fs::symlink_metadata(&folder)?.modified()? != long_ago)
    };
    let edit = || {
        let mut child = OpenOptions::new().append(true).open(folder.join("child"))?;
        child.write_all(b"more")
    };
    assert!(!is_new_after(&edit)?, "edited");
    assert!(
        is_new_after(&|| fs::write(folder.join("new"), "x"))?,
        "added"
    );
    assert!(
        is_new_after(&|| fs::remove_file(folder.join("new")))?,
        "deleted"
    );
    Ok(())
}

/// Read from the folder's listing, as the walk does, and by path. The folder was also
/// listed while the file was open, so that an old answer could have been kept.
#[test]
fn a_listing_has_the_final_size_and_time_of_a_closed_file() -> TestResult {
    let temp = Temp::new()?;
    let time = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    for n in 0..50 {
        let path = temp.at(format!("f{n}"));
        let mut file = File::create_new(&path)?;
        file.write_all(&[0; 5000])?;
        listed(&path)?;
        file.write_all(&[0; 5000])?;
        if n % 2 == 0 {
            file.set_modified(time)?;
        }
        drop(file);
        let from_listing = listed(&path)?;
        let meta = fs::symlink_metadata(&path)?;
        assert_eq!(from_listing, (10_000, meta.modified()?), "{n}");
        assert_eq!(meta.len(), 10_000);
        assert_eq!(meta.modified()? == time, n % 2 == 0);
        // Nothing comes later: the same after someone else has opened and closed it.
        File::open(&path)?.sync_all().or_else(|e| match e.kind() {
            io::ErrorKind::PermissionDenied => Ok(()), // Windows: not open for writing.
            _ => Err(e),
        })?;
        assert_eq!(listed(&path)?, from_listing);
    }
    Ok(())
}

/// What came of replacing one file again and again while a thread read it by its name.
struct Replaced {
    /// How many different files the reader met. Each was whole, else there is an error.
    met: usize,
    /// How often the reader found no file, or was refused.
    missed: usize,
    /// How often the file was not replaced, as access was denied.
    refused: usize,
}

/// Until the reader has met 50 files. Any other error than those counted is returned.
fn replace_while_it_is_read(temp: &Temp) -> Result<Replaced, Box<dyn Error>> {
    let (place, stop) = (temp.at("place"), AtomicBool::new(false));
    let (met, missed) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let content = |n: u8| vec![n; 20_000];
    fs::write(&place, content(0))?;
    let read = || -> io::Result<()> {
        let mut seen = BTreeSet::new();
        while !stop.load(Ordering::Relaxed) {
            let found = match fs::read(&place) {
                Err(e) if is_missed(&e) => {
                    missed.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                found => found?,
            };
            let first = found.first().copied().unwrap_or(0);
            if found != content(first) {
                return Err(io::Error::other("half a file"));
            }
            seen.insert(first);
            met.store(seen.len(), Ordering::Relaxed);
        }
        Ok(())
    };
    let refused = thread::scope(|scope| {
        let reader = scope.spawn(read);
        let replace = || -> io::Result<usize> {
            let mut refused = 0;
            let start = Instant::now();
            let enough = || {
                met.load(Ordering::Relaxed) >= 50 || reader.is_finished() || start.elapsed() > LIMIT
            };
            for n in (0..u32::MAX).take_while(|_| !enough()) {
                fs::write(temp.at("new"), content(n.to_le_bytes()[0]))?;
                match fs::rename(temp.at("new"), &place) {
                    Err(e) if e.kind() == io::ErrorKind::PermissionDenied => refused += 1,
                    done => done?,
                }
            }
            Ok(refused)
        };
        let replaced = replace();
        stop.store(true, Ordering::Relaxed);
        reader.join().map_err(|_| "it panicked")??;
        Ok::<_, Box<dyn Error>>(replaced?)
    })?;
    // The reader is gone, so nothing is in the way of one more.
    fs::write(temp.at("new"), content(1))?;
    fs::rename(temp.at("new"), &place)?;
    assert_eq!(fs::read(&place)?, content(1));
    assert_eq!(temp.names()?, BTreeSet::from(["place".into()]));
    Ok(Replaced {
        met: met.into_inner(),
        missed: missed.into_inner(),
        refused,
    })
}

fn is_missed(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
    )
}

/// Whoever opens the name meanwhile finds the old file or the new one, whole. That
/// this also holds when the machine stops in between is not tested.
#[cfg(target_os = "linux")]
#[test]
fn a_file_is_replaced_by_a_rename_in_one_step() -> TestResult {
    let temp = Temp::new()?;
    let Replaced {
        met,
        missed,
        refused,
    } = replace_while_it_is_read(&temp)?;
    assert!(met >= 50, "the reader met {met} files");
    assert_eq!((missed, refused), (0, 0));
    Ok(())
}

/// On Windows it is not one step. The old name goes first, and whoever opens it before
/// the new one is there finds nothing or is refused; and now and then the system refuses
/// to replace it while it is read. Both are rare and pass (`tracker/phase-3/x10.md`), so
/// they are allowed here and not asked for. Half a file is never found.
#[cfg(windows)]
#[test]
fn a_file_replaced_by_a_rename_is_found_whole_or_for_a_moment_not_at_all() -> TestResult {
    let temp = Temp::new()?;
    let Replaced {
        met,
        missed,
        refused,
    } = replace_while_it_is_read(&temp)?;
    println!("missed {missed} times, not replaced {refused} times");
    assert!(met >= 50, "the reader met {met} files");
    Ok(())
}

/// The refusal made certain: by a program that does not share the right to delete.
#[cfg(windows)]
#[test]
fn a_file_that_could_not_be_replaced_is_still_there_and_so_is_the_new_one() -> TestResult {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let temp = Temp::new()?;
    fs::write(temp.at("place"), "old")?;
    fs::write(temp.at("new"), "new")?;
    let mut options = OpenOptions::new();
    let options = options.read(true).share_mode(FILE_SHARE_READ);
    let open = options.open(temp.at("place"))?;
    let replace = || fs::rename(temp.at("new"), temp.at("place")).map_err(|e| e.kind());
    assert_eq!(replace(), Err(io::ErrorKind::PermissionDenied));
    assert_eq!(fs::read_to_string(temp.at("place"))?, "old");
    assert_eq!(fs::read_to_string(temp.at("new"))?, "new");
    drop(open);
    assert_eq!(replace(), Ok(()));
    assert_eq!(fs::read_to_string(temp.at("place"))?, "new");
    Ok(())
}

#[test]
fn the_disk_keeps_times_before_1970_and_parts_of_a_second() -> TestResult {
    let temp = Temp::new()?;
    let file = File::create_new(temp.at("f"))?;
    for time in [
        UNIX_EPOCH - Duration::from_millis(1500),
        UNIX_EPOCH - Duration::from_nanos(100),
        UNIX_EPOCH + Duration::from_nanos(1_700_000_000_999_999_900),
    ] {
        file.set_times(FileTimes::new().set_modified(time))?;
        assert_eq!(fs::symlink_metadata(temp.at("f"))?.modified()?, time);
        assert_eq!(listed(&temp.at("f"))?.1, time);
    }
    Ok(())
}

/// Nor are names that look the same made the same.
#[test]
fn a_name_need_not_be_unicode_and_is_listed_unchanged() -> TestResult {
    let temp = Temp::new()?;
    #[cfg(unix)]
    let odd: OsString = std::os::unix::ffi::OsStringExt::from_vec(b"odd\xff".to_vec());
    #[cfg(windows)]
    let odd: OsString = std::os::windows::ffi::OsStringExt::from_wide(&[0x6f, 0xD800, 0x61]);
    assert_eq!(odd.to_str(), None);
    let lossy = odd.to_string_lossy().into_owned();
    let names = [odd, lossy.into(), "caf\u{e9}".into(), "cafe\u{301}".into()];
    for name in &names {
        File::create_new(temp.at(name))?;
    }
    assert_eq!(temp.names()?, BTreeSet::from(names));
    Ok(())
}

/// Another folder in its place has others, as long as the first one is there.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_keeps_its_numbers_when_it_is_moved() -> TestResult {
    use std::os::unix::fs::MetadataExt;
    let temp = Temp::new()?;
    let numbers = |path: &str| fs::metadata(temp.at(path)).map(|meta| (meta.dev(), meta.ino()));
    fs::create_dir_all(temp.at("a/b"))?;
    fs::create_dir(temp.at("c"))?;
    let before = numbers("a/b")?;
    fs::rename(temp.at("a"), temp.at("moved"))?;
    fs::rename(temp.at("moved/b"), temp.at("c/d"))?;
    fs::create_dir_all(temp.at("a/b"))?;
    assert_eq!(numbers("c/d")?, before);
    assert_ne!(numbers("a/b")?, before);
    Ok(())
}

/// Not so in a folder that was set to ignore case, which needs a file system made for it.
#[cfg(target_os = "linux")]
#[test]
fn a_name_is_found_by_its_exact_bytes_and_nothing_else() -> TestResult {
    let temp = Temp::new()?;
    File::create_new(temp.at("Name"))?;
    File::create_new(temp.at("caf\u{e9}"))?;
    for other in ["name", "NAME", "Name.", "Name ", "cafe\u{301}"] {
        let looked = fs::symlink_metadata(temp.at(other)).map(drop);
        assert_eq!(
            looked.map_err(|e| e.kind()),
            Err(io::ErrorKind::NotFound),
            "{other}"
        );
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_can_be_made_that_only_its_owner_can_read() -> TestResult {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let temp = Temp::new()?;
    let mut options = OpenOptions::new();
    let options = options.write(true).create_new(true).mode(0o600);
    options.open(temp.at("new"))?;
    fs::write(temp.at("old"), "x")?;
    fs::set_permissions(temp.at("old"), fs::Permissions::from_mode(0o644))?;
    // Also under the name it is renamed to, whatever the file there allowed.
    fs::rename(temp.at("new"), temp.at("old"))?;
    let mode = fs::metadata(temp.at("old"))?.permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_rename_between_two_names_of_one_file_does_nothing() -> TestResult {
    let temp = Temp::new()?;
    fs::write(temp.at("a"), "x")?;
    fs::hard_link(temp.at("a"), temp.at("b"))?;
    fs::rename(temp.at("a"), temp.at("b"))?;
    assert_eq!(temp.names()?, BTreeSet::from(["a".into(), "b".into()]));
    Ok(())
}

/// Without the `\\?\` in front, "trail." is a way to say "trail".
#[cfg(windows)]
#[test]
fn a_dot_at_the_end_of_a_name_counts_only_in_the_long_form() -> TestResult {
    let temp = Temp::new()?;
    assert!(temp.0.as_os_str().as_encoded_bytes().starts_with(br"\\?\"));
    for (folder, file) in [("trail.", "with"), ("trail", "without")] {
        fs::create_dir(temp.at(folder))?;
        File::create_new(temp.at(folder).join(file))?;
    }
    let short = PathBuf::from(plain(&temp.at("trail."))?);
    assert_eq!(names(&short)?, BTreeSet::from(["without".into()]));
    let long = temp.at("trail.");
    assert_eq!(names(&long)?, BTreeSet::from(["with".into()]));
    Ok(())
}

#[cfg(windows)]
#[test]
fn hidden_and_system_files_are_listed_like_any_other() -> TestResult {
    use std::os::windows::fs::MetadataExt;
    let temp = Temp::new()?;
    File::create_new(temp.at("secret"))?;
    let secret = temp.at("secret");
    run(Command::new("attrib").args(["+h", "+s", plain(&secret)?]))?;
    assert_eq!(fs::symlink_metadata(&secret)?.file_attributes() & 6, 6);
    assert_eq!(temp.names()?, BTreeSet::from(["secret".into()]));
    run(Command::new("attrib").args(["-h", "-s", plain(&secret)?]))
}

/// Decision 6 of `docs/matches.md`, and why an index is dumped before anything else
/// asks the disk.
#[cfg(windows)]
#[test]
fn the_listing_of_an_open_file_is_old_until_the_file_is_asked() -> TestResult {
    let temp = Temp::new()?;
    let path = temp.at("open");
    let mut file = File::create_new(&path)?;
    file.write_all(&[0; 5000])?;
    assert_eq!(listed(&path)?.0, 0);
    assert_eq!(fs::symlink_metadata(&path)?.len(), 5000);
    assert_eq!(listed(&path)?.0, 5000);
    drop(file);
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_junction_is_deleted_as_a_folder_and_its_target_stays() -> TestResult {
    let temp = Temp::new()?;
    fs::create_dir(temp.at("to"))?;
    fs::write(temp.at("to").join("precious"), "x")?;
    link_to_folder(&temp.at("to"), &temp.at("link"))?;
    assert!(fs::remove_file(temp.at("link")).is_err());
    fs::remove_dir(temp.at("link"))?;
    assert_eq!(temp.names()?, BTreeSet::from(["to".into()]));
    assert_eq!(names(&temp.at("to"))?, BTreeSet::from(["precious".into()]));
    Ok(())
}

/// On NTFS in Windows 11, deleted by the standard library. Older ways of deleting keep
/// the name until the last handle is closed.
#[cfg(windows)]
#[test]
fn a_deleted_name_is_free_at_once_though_the_file_is_still_open() -> TestResult {
    let temp = Temp::new()?;
    let path = temp.at("name");
    fs::write(&path, "x")?;
    let open = File::open(&path)?;
    fs::remove_file(&path)?;
    assert_eq!(temp.names()?, BTreeSet::new());
    fs::create_dir(&path)?;
    let open_folder = fs::read_dir(&path)?;
    fs::remove_dir(&path)?;
    assert_eq!(temp.names()?, BTreeSet::new());
    File::create_new(&path)?;
    drop((open, open_folder));
    assert_eq!(temp.names()?, BTreeSet::from(["name".into()]));
    Ok(())
}
