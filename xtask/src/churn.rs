//! `cargo xtask churn`: changes a tree while `kojast watch` indexes it, waits for the
//! sync marker, and compares the index with the disk. The changes come from
//! `script.rs`, the judgement from `compare.rs`.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use serde_json::json;

use crate::compare::{Kind, OsListing, Tree, Verdict};
use crate::decisions::is_below_an_unlisted_folder;
use crate::fixture::{self, Driver, Workspace};
use crate::script::{self, Op, Script};
use crate::shadow::{Totals, question};
use crate::watcher::{Differs, NeverQuiet, SHADOW_LIMIT, Watcher};
use crate::{Result, as_typed, index_dump, judge_dump};

/// Seeds run by every `cargo test`, and so by the gate's step "tests": one ordinary one, and
/// after it each seed that ever went red for a real reason (none so far). None is ever removed.
pub const KEPT_SEEDS: [u64; 1] = [1];

/// How the engine under test is broken on purpose. Shadow mode has two faults of its own, and
/// takes one or the other by the seed, whichever is named here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// New files are lost for good: every seed finds it.
    NewFiles,
    /// Every fiftieth event is ignored. What a later listing or event heals is not found.
    Events,
}

/// The features of the `kojast` that is judged with this seed.
pub fn features(seed: u64, shadow: bool, fault: Option<Fault>) -> &'static [&'static str] {
    match (shadow, fault) {
        (false, None) => &[],
        (false, Some(Fault::NewFiles)) => &[index_dump::BLOCKS_DROP],
        (false, Some(Fault::Events)) => &[index_dump::IGNORES_EVENTS],
        (true, None) => &[index_dump::SHADOW],
        // Entries are wrong in one, and only answers in the other.
        (true, Some(_)) if seed % 2 == 1 => &[index_dump::SHADOW, index_dump::BLOCKS_KEEP],
        (true, Some(_)) => &[index_dump::SHADOW, index_dump::BLOCKS_HIDE],
    }
}

pub struct Options {
    pub seed: u64,
    pub ops: usize,
    /// How many times as many folders as usual the tree has, see [`script::write`].
    pub tree: usize,
    pub with_fault: bool,
    /// Judges this `kojast`, whatever it was built with, and builds none.
    pub program: Option<PathBuf>,
    /// In shadow mode, and then questions are asked all the time. It adds up what the engine
    /// has compared.
    pub shadow: Option<Totals>,
    /// A folder for the recording, and a line on where and how it was made.
    pub record: Option<(PathBuf, String)>,
}

/// Runs each seed from the one in `options` to `last`, whatever the ones before came to, and
/// gives the worst.
pub fn run_all(mut options: Options, last: u64) -> Result<Verdict> {
    let (mut worst, mut wrong) = (Verdict::Match, Vec::new());
    let seeds = options.seed..=last;
    for seed in seeds.clone() {
        options.seed = seed;
        let verdict = run(&options).map_err(|e| format!("seed {seed}: {e}"))?;
        if verdict != Verdict::Match {
            wrong.push(seed);
        }
        worst = worst.max(verdict);
    }
    println!("churn seeds {seeds:?}: not a match: {wrong:?}");
    if let Some(totals) = &options.shadow {
        println!("compared in shadow mode: {totals}");
    }
    Ok(worst)
}

/// Runs one seed once, in a new folder in the temp folder. A red result is never
/// retried.
pub fn run(options: &Options) -> Result<Verdict> {
    let fault = options.with_fault.then_some(Fault::NewFiles);
    let kojast = match &options.program {
        Some(program) => program.clone(),
        None => index_dump::build(features(options.seed, options.shadow.is_some(), fault))?,
    };
    let name = format!("kojast-churn-{}-{}", options.seed, std::process::id());
    let mut workspace = Workspace::new(&std::env::temp_dir().join(name))?;
    let ran = run_in(&mut workspace, &kojast, options);
    workspace.remove()?;
    ran
}

pub fn run_in(workspace: &mut Workspace, kojast: &Path, options: &Options) -> Result<Verdict> {
    let start = Instant::now();
    let script = script::write(options.seed, options.ops, options.tree);
    let ran = match change_and_compare(workspace, kojast, options, &script) {
        // The engine has said where, on stderr.
        Err(e) if e.is::<Differs>() => {
            println!("churn seed {}: {e}", options.seed);
            Ok(Verdict::Differs)
        }
        ran => ran,
    };
    if !matches!(ran, Ok(Verdict::Match)) {
        println!(
            "the changes of seed {}:\n{}",
            options.seed,
            numbered(&script.ops)
        );
    }
    println!("  took {:.1} s", start.elapsed().as_secs_f32());
    ran
}

fn change_and_compare(
    workspace: &mut Workspace,
    kojast: &Path,
    options: &Options,
    script: &Script,
) -> Result<Verdict> {
    let mut tree = Driver::new(workspace.folder("tree")?);
    let mut outside = Driver::new(workspace.folder("outside")?);
    for op in &script.before {
        op.run(&mut tree, &mut outside)?;
    }
    let feed_file = options
        .record
        .as_ref()
        .map(|(folder, _)| folder.join("feed.bin"));
    let root = as_typed(tree.root())?;
    let held = Watcher::start_held(kojast, &root, feed_file.as_deref())?;

    // The first half as fast as possible, while the first scan runs. The status is
    // asked for after each change, but the answers are read later, so that the index
    // gets no time to catch up. The scan is held until the first change is made and the
    // first question asked, so at least that one falls into it. It can come before the
    // root is watched; the others come after that, and race with the scan.
    let (during, after) = script.ops.split_at(script.ops.len() / 2);
    let (first, others) = during.split_first().ok_or("too few changes")?;
    first.run(&mut tree, &mut outside)?;
    let mut watcher = held.ask_first()?;
    if options.shadow.is_some() {
        watcher.limit = SHADOW_LIMIT;
    }
    // Shadow mode compares answers too.
    let folder = |tree: &Driver, n: usize| {
        let entries = tree.tree.entries.iter();
        let folders = entries.filter(|(_, entry)| entry.kind == Kind::Folder);
        let folders: Vec<_> = folders.map(|(path, _)| path).collect();
        let some = n.checked_rem(folders.len()).map(|at| folders[at]);
        some.map_or(root.clone(), |path| root.join(path))
    };
    let asks = |tree: &Driver, n: usize| {
        let shadow = options.shadow.as_ref();
        shadow.map(|_| question(options.seed, n, &folder(tree, n)))
    };
    for (n, op) in others.iter().enumerate() {
        op.run(&mut tree, &mut outside)?;
        watcher.send("status")?;
        asks(&tree, n).map_or(Ok(()), |question| watcher.send(&question))?;
    }
    if watcher.status_answer()?.state != "scanning" {
        return Err("the first scan was not held, so a change during it was not tested".into());
    }
    watcher.status_answer()?; // The second question was asked with the first.
    let (mut in_scan, mut refused) = (1, 0);
    for _ in others {
        in_scan += usize::from(watcher.status_answer()?.state == "scanning");
        if options.shadow.is_some() {
            refused += usize::from(watcher.found_or_refused()?.is_err());
        }
    }
    println!("churn seed {}, {} changes", options.seed, script.ops.len());
    println!("  {in_scan} {RACED}");
    // The second half on an index that is live.
    let live = match watcher.wait_until_live()? {
        Ok(status) => status,
        Err(NeverQuiet(status)) => return Ok(never_quiet(&status.text)),
    };
    for (n, op) in after.iter().enumerate() {
        op.run(&mut tree, &mut outside)?;
        asks(&tree, others.len() + n).map_or(Ok(()), |question| watcher.send(&question))?;
    }
    for _ in after.iter().filter(|_| options.shadow.is_some()) {
        refused += usize::from(watcher.found_or_refused()?.is_err());
    }

    let status = match watcher.settle(&mut tree)? {
        Ok(status) => status,
        Err(NeverQuiet(status)) => return Ok(never_quiet(&status.text)),
    };
    println!("  quiet: {}", status.text);
    println!(
        "  {} events were applied, {} of them after the first scan",
        status.events,
        status.events - live.events
    );
    if fixture::repeated() > 0 {
        println!(
            "  {} times a change was refused because something was open, and tried again",
            fixture::repeated()
        );
    }
    // Before the OS tool runs (`docs/matches.md`, "Who is compared with whom").
    let dump = watcher.dump()?;
    let (mut verdict, listing) = judge_dump(&tree, &dump)?;
    if options.shadow.is_some() {
        println!("  {refused} questions named a folder that the index did not have yet");
    }
    if verdict == Verdict::Match {
        verdict = ask_for_folders(&mut watcher, &tree.tree, &root)?;
    }
    if verdict == Verdict::Match {
        let root = root.to_string_lossy().replace('"', "\"\"");
        verdict = ask_for_forms(&tree.tree, |text| {
            let text = text.replace("ROOT", &root);
            let asked = json!({"search": text, "view": "all", "limit": 100, "problems": 1});
            watcher.send(&asked.to_string())?;
            watcher.found()
        })?;
    }
    if let Some(totals) = &options.shadow {
        totals.compare(&mut watcher)?;
    }
    watcher.stop()?;
    if let Some((folder, note)) = &options.record {
        record(folder, note, options, script, &listing)?;
    }
    Ok(verdict)
}

/// At most so many are asked for in one run.
const FOLDERS: usize = 200;

/// Asks a quiet index, which is the same as the tree, for the folders of the tree, the root, and
/// one that there never was: how many entries are below each. Only now is it known whether a
/// folder that the index refuses is there: in the midst of the changes one can be on its way.
fn ask_for_folders(watcher: &mut Watcher, tree: &Tree, root: &Path) -> Result<Verdict> {
    // Without regard to case, letter by letter, as the engine finds a folder.
    let lower = |path: &Path| -> PathBuf {
        let path = path.to_string_lossy();
        let path: String = path.chars().flat_map(char::to_lowercase).collect();
        path.into()
    };
    let unlisted = tree.unlisted.iter().map(OsString::as_os_str).collect();
    let listed = tree.entries.iter();
    let listed = listed.filter(|(path, _)| !is_below_an_unlisted_folder(path, &unlisted));
    let listed: Vec<_> = listed
        .map(|(path, entry)| (lower(Path::new(path)), entry.kind))
        .collect();
    let folders = tree.entries.iter();
    let folders = folders.filter(|(_, entry)| entry.kind == Kind::Folder);
    let folders: Vec<_> = folders.map(|(path, _)| path.to_str()).collect();
    let each = folders.len().div_ceil(FOLDERS).max(1);
    let (mut there, mut not_there) = (0, 0);
    let some = folders.into_iter().step_by(each).flatten();
    for folder in some.chain(["", "no such folder"]) {
        let named = lower(Path::new(folder));
        let is_known = |(path, kind): &(PathBuf, Kind)| *path == named && *kind == Kind::Folder;
        let is_known = folder.is_empty() || listed.iter().any(is_known);
        let is_below = |(path, _): &&(PathBuf, Kind)| *path != named && path.starts_with(&named);
        let below = listed.iter().filter(is_below).count() as u64;
        let path = root.join(folder);
        let text = format!("\"{}\"", path.to_string_lossy().replace('"', "\"\""));
        let asked = json!({"search": text, "view": "all", "limit": 1, "problems": 1});
        watcher.send(&asked.to_string())?;
        let found = watcher.found_or_refused()?;
        if found.as_ref().ok() != is_known.then_some(&below) {
            let is_there = if is_known { "is there" } else { "is not there" };
            println!("  WRONG below {path:?}, which {is_there}, with {below} below it: {found:?}");
            return Ok(Verdict::ProductFault);
        }
        there += usize::from(is_known);
        not_there += usize::from(!is_known);
    }
    println!(
        "  below each of {there} folders is what is on the disk, and {not_there} are refused, \
         which are not in the index"
    );
    Ok(Verdict::Match)
}

/// Whether an entry with this name, in lower case, and this kind is asked for.
type IsAskedFor = fn(&str, Kind) -> bool;

/// Texts that ask for an ending or a kind, each with the folder it is below, if any, and with what
/// it means, said here once more and not taken from Kojast. `ROOT` is the root of the tree.
///
/// Some have to find nothing: an ending that the tree has only in part (`tx` of `.TXT`) or only on
/// folders (`git`), and two that exclude each other. Others find less than an engine that is wrong
/// would: `xrs` has the letters of `rs` and no dot, `a.b.rs` has two dots, and of two terms, or of
/// a term and a folder, none may be dropped.
const FORMS: [(&str, &str, IsAskedFor); 18] = [
    ("ext:txt", "", |name, kind| {
        is_file(kind) && name.ends_with(".txt")
    }),
    ("ext:toml;.TXT", "", |name, kind| {
        is_file(kind) && (name.ends_with(".txt") || name.ends_with(".toml"))
    }),
    ("ext:tx", "", |name, kind| {
        is_file(kind) && name.ends_with(".tx")
    }),
    ("ext:tom;tx", "", |name, kind| {
        is_file(kind) && (name.ends_with(".tom") || name.ends_with(".tx"))
    }),
    ("ext:git", "", |name, kind| {
        is_file(kind) && name.ends_with(".git")
    }),
    ("*.Git", "", |name, _| name.ends_with(".git")),
    ("ext:rs", "", |name, kind| {
        is_file(kind) && name.ends_with(".rs")
    }),
    ("*.rs", "", |name, _| name.ends_with(".rs")),
    // The one ending of its table that the tree has.
    ("audio:", "", |name, kind| {
        is_file(kind) && name.ends_with(".mp3")
    }),
    ("folder:", "", |_, kind| kind == Kind::Folder),
    ("file:", "", |_, kind| is_file(kind)),
    ("folder: e", "", |name, kind| {
        kind == Kind::Folder && name.contains('e')
    }),
    ("folder: *.rs", "", |name, kind| {
        kind == Kind::Folder && name.ends_with(".rs")
    }),
    ("ext:rs;txt *.b.rs", "", |name, kind| {
        is_file(kind) && name.ends_with(".b.rs")
    }),
    ("ext:mp3;rs audio:", "", |name, kind| {
        is_file(kind) && name.ends_with(".mp3")
    }),
    ("ext:rs ext:txt", "", |_, _| false),
    (
        "\"ROOT/forms/src.rs\" ext:rs",
        "forms/src.rs",
        |name, kind| is_file(kind) && name.ends_with(".rs"),
    ),
    ("\"ROOT/forms\" *.txt file:", "forms", |name, kind| {
        is_file(kind) && name.ends_with(".txt")
    }),
];

fn is_file(kind: Kind) -> bool {
    kind == Kind::File
}

#[cfg(test)]
thread_local! {
    /// How many of [`FORMS`] this thread has asked for.
    static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Asks a quiet index, which is the same as the tree, for each of [`FORMS`]: how many entries
/// there are. What the map and the blocks both take wrongly is no difference between the two, so
/// shadow mode does not see it; this does.
fn ask_for_forms(tree: &Tree, mut ask: impl FnMut(&str) -> Result<u64>) -> Result<Verdict> {
    let unlisted = tree.unlisted.iter().map(OsString::as_os_str).collect();
    let listed = tree.entries.iter();
    let listed = listed.filter(|(path, _)| !is_below_an_unlisted_folder(path, &unlisted));
    let listed: Vec<(&Path, String, Kind)> = listed
        .map(|(path, entry)| {
            let path = Path::new(path);
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let name = name.chars().flat_map(char::to_lowercase).collect();
            (path, name, entry.kind)
        })
        .collect();
    let mut said = Vec::new();
    for (text, below, is_asked_for) in FORMS {
        // Only a test makes a tree without it; the trees of churn's scripts have each.
        if !below.is_empty() && !listed.iter().any(|(path, ..)| *path == Path::new(below)) {
            continue;
        }
        let is_it = |(path, name, kind): &&(&Path, String, Kind)| {
            let is_below =
                below.is_empty() || (path.starts_with(below) && *path != Path::new(below));
            is_below && is_asked_for(name, *kind)
        };
        let wanted = listed.iter().filter(is_it).count() as u64;
        let found = ask(text)?;
        #[cfg(test)]
        ASKED.set(ASKED.get() + 1);
        if found != wanted {
            println!("  WRONG for {text:?}: {found} are found and {wanted} are on the disk");
            return Ok(Verdict::ProductFault);
        }
        said.push(format!("{text} {wanted}"));
    }
    println!("  as many as on the disk: {}", said.join(", "));
    Ok(Verdict::Match)
}

pub fn never_quiet(status: &str) -> Verdict {
    println!("  NEVER QUIET: no compare is made. Last status: {status}");
    Verdict::NeverQuiet
}

/// Follows the number of changes that fell into the first scan, one at least. The gate adds
/// them up (`check.rs`).
pub const RACED: &str = "changes were made before the first scan was finished";

fn numbered(ops: &[Op]) -> String {
    let lines = ops.iter().enumerate();
    lines
        .map(|(n, op)| format!("{:>5} {op}\n", n + 1))
        .collect()
}

/// Writes what is needed to make sense of `feed.bin`, which `kojast watch` has already
/// written, beside it.
fn record(
    folder: &Path,
    note: &str,
    options: &Options,
    script: &Script,
    os: &OsListing,
) -> Result<()> {
    let before: String = script.before.iter().map(|op| format!("{op}\n")).collect();
    let ops = numbered(&script.ops);
    let script = format!("BEFORE WATCHING\n{before}WHILE WATCHING\n{ops}then the marker\n");
    fs::write(folder.join("script.txt"), script)?;
    let mut rows: Vec<String> = Vec::new();
    for row in &os.listing.rows {
        let (size, time) = (row.size.unwrap_or(0), row.modified.unwrap_or(0));
        rows.push(format!(
            "{:?} {size} {time} {}\n",
            row.kind,
            row.path.to_string_lossy()
        ));
    }
    rows.sort();
    fs::write(folder.join("listing.txt"), rows.concat())?;

    let bytes = fs::metadata(folder.join("feed.bin"))?.len();
    let manifest = format!(
        "date: {}\nsystem: {}\nrecorded with: cargo xtask churn --seed {} --ops {} --tree {} \
         --record\n\
         how: {note}\nfeed.bin: {bytes} bytes, as read from the feed, sha256 {}\n\
         script.txt: the changes that produced it\n\
         listing.txt: kind, size, modified second and path at the end, by the OS tool\n",
        date()?,
        system()?,
        options.seed,
        options.ops,
        options.tree,
        sha256(&folder.join("feed.bin"))?,
    );
    Ok(fs::write(folder.join("manifest.txt"), manifest)?)
}

#[cfg(not(windows))]
fn date() -> Result<String> {
    said_by("date", &["-u", "+%Y-%m-%d"])
}

#[cfg(windows)]
fn date() -> Result<String> {
    let now = "[DateTime]::UtcNow.ToString('yyyy-MM-dd')";
    said_by("pwsh", &["-NoProfile", "-Command", now])
}

#[cfg(not(windows))]
fn system() -> Result<String> {
    said_by("uname", &["-srvm"])
}

/// With the build number, and the file system of the temp folder.
#[cfg(windows)]
fn system() -> Result<String> {
    let version = said_by("cmd", &["/d", "/c", "ver"])?;
    let drive = "(Get-Item $env:TEMP).PSDrive.Name";
    let drive = format!("[IO.DriveInfo]::new({drive}).DriveFormat");
    let format = said_by("pwsh", &["-NoProfile", "-Command", &drive])?;
    Ok(format!("{}, {format}", version.trim()))
}

#[cfg(not(windows))]
fn sha256(file: &Path) -> Result<String> {
    let line = said_by("sha256sum", &[file.to_str().ok_or("an odd path")?])?;
    let hash = line.split(' ').next();
    Ok(hash.ok_or("sha256sum said nothing")?.to_string())
}

/// The second line of three is the hash.
#[cfg(windows)]
fn sha256(file: &Path) -> Result<String> {
    let file = file.to_str().ok_or("an odd path")?;
    let lines = said_by("certutil", &["-hashfile", file, "SHA256"])?;
    let hash = lines.lines().nth(1).map(str::trim);
    let hash = hash.filter(|hash| hash.len() == 64);
    Ok(hash.ok_or("certutil gave no hash")?.to_string())
}

/// What a system program prints.
fn said_by(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program).args(args).output()?;
    if !output.status.success() {
        return Err(format!("{program} failed: {output:?}").into());
    }
    Ok(String::from_utf8(output.stdout)?.trim_end().to_string())
}

/// Real changes, seen by the real program.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::Expected;
    use crate::fixture::system_path;
    use crate::watcher::{LIMIT, PAUSE, Status};
    use std::collections::BTreeSet;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Names and kinds as in the trees of churn. `/` ends a folder.
    fn tree_of(names: &[&str]) -> Tree {
        let mut tree = Tree::default();
        for name in names {
            let (path, kind) = match name.strip_suffix('/') {
                Some(folder) => (folder, Kind::Folder),
                None => (*name, Kind::File),
            };
            let entry = Expected {
                kind,
                size: None,
                modified: None,
                exempt: None,
            };
            tree.entries.insert(system_path(path), entry);
        }
        tree
    }

    /// An engine that is wrong by one entry in a single answer, whichever it is. So every form is
    /// asked for and compared.
    #[test]
    fn one_wrong_answer_to_a_form_is_seen() -> Result<()> {
        let tree = at_the_beginning();
        for (form, ..) in FORMS {
            let verdict = ask_for_forms(&tree, |text| {
                Ok(by_engine(&tree, text, Wrong::Nothing)? + u64::from(text == form))
            })?;
            assert_eq!(verdict, Verdict::ProductFault, "{form}");
        }
        Ok(())
    }

    /// What an engine can do wrong with the form, in the map and the blocks alike.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Wrong {
        Nothing,
        /// `main.rs.bak` has `.rs` in it.
        Anywhere,
        /// `xrs` ends in `rs`.
        NoDot,
        /// Of `a.b.rs` only `.b.rs` is compared.
        FirstDotOnly,
        /// Of two terms of the form the second is dropped.
        FirstTermOnly,
        /// Below a folder no ending is asked for.
        NoEndingBelow,
    }

    /// How many entries of `tree` such an engine finds. It reads the few forms that churn asks for
    /// with its own code; a folder is `"ROOT/its/path"`, which churn makes a full path of.
    fn by_engine(tree: &Tree, text: &str, wrong: Wrong) -> Result<u64> {
        const AUDIO: &str = "mp3;flac;wav;ogg;m4a";
        let (below, rest) = match text.strip_prefix("\"ROOT/") {
            Some(rest) => rest.split_once('"').ok_or("no end of the folder")?,
            None => ("", text),
        };
        let mut is_first = true;
        let mut terms = Vec::new();
        for term in rest.split(' ').filter(|term| !term.is_empty()) {
            let is_form = term.contains([':', '*']);
            if is_form && !is_first && wrong == Wrong::FirstTermOnly {
                continue;
            }
            is_first &= !is_form;
            terms.push(term.to_lowercase());
        }
        let ends = |name: &str, ending: &str| match wrong {
            Wrong::NoEndingBelow if !below.is_empty() => true,
            Wrong::Anywhere => name.contains(&format!(".{ending}")),
            Wrong::NoDot => name.ends_with(ending),
            Wrong::FirstDotOnly => name.split_once('.').is_some_and(|(_, end)| end == ending),
            _ => name.ends_with(&format!(".{ending}")),
        };
        let mut found = 0;
        for (path, entry) in &tree.entries {
            let path = Path::new(path);
            let name = path.file_name().unwrap_or_default();
            let name = name.to_string_lossy().to_lowercase();
            let fits = |term: &String| match &**term {
                "file:" => entry.kind == Kind::File,
                "folder:" => entry.kind == Kind::Folder,
                "audio:" => {
                    entry.kind == Kind::File && AUDIO.split(';').any(|ending| ends(&name, ending))
                }
                term => match (term.strip_prefix("ext:"), term.strip_prefix("*.")) {
                    (Some(list), _) => {
                        let is_one = |ending: &str| ends(&name, ending.trim_start_matches('.'));
                        entry.kind == Kind::File && list.split(';').any(is_one)
                    }
                    (_, Some(ending)) => ends(&name, ending),
                    _ => name.contains(term),
                },
            };
            let is_below = below.is_empty() || (path != below && path.starts_with(below));
            found += u64::from(is_below && terms.iter().all(fits));
        }
        Ok(found)
    }

    /// The tree that churn begins with, as the script of its first seed makes it.
    fn at_the_beginning() -> Tree {
        let mut names = Vec::new();
        for op in script::write(1, 200, 1).before {
            match op {
                Op::Folder(path) => names.push(path + "/"),
                Op::File { path, .. } => names.push(path),
                _ => {}
            }
        }
        tree_of(&names.iter().map(String::as_str).collect::<Vec<_>>())
    }

    #[track_caller]
    fn assert_seen(wrong: Wrong) -> Result<()> {
        let tree = at_the_beginning();
        let right = ask_for_forms(&tree, |text| by_engine(&tree, text, Wrong::Nothing))?;
        assert_eq!(right, Verdict::Match, "an engine that is right");
        let verdict = ask_for_forms(&tree, |text| by_engine(&tree, text, wrong))?;
        assert_eq!(verdict, Verdict::ProductFault, "{wrong:?} is not seen");
        Ok(())
    }

    #[test]
    fn an_ending_matched_anywhere_is_seen() -> Result<()> {
        assert_seen(Wrong::Anywhere)
    }

    #[test]
    fn an_ending_taken_without_its_dot_is_seen() -> Result<()> {
        assert_seen(Wrong::NoDot)
    }

    #[test]
    fn a_name_of_two_dots_of_which_only_the_first_is_looked_at_is_seen() -> Result<()> {
        assert_seen(Wrong::FirstDotOnly)
    }

    #[test]
    fn a_second_term_of_the_form_that_is_dropped_is_seen() -> Result<()> {
        assert_seen(Wrong::FirstTermOnly)
    }

    #[test]
    fn an_ending_that_is_not_asked_for_below_a_folder_is_seen() -> Result<()> {
        assert_seen(Wrong::NoEndingBelow)
    }

    /// A form that no file of the tree answers to is compared as 0 with 0, whatever its table is.
    #[test]
    fn a_kind_of_file_has_rows_in_the_tree() -> Result<()> {
        let tree = at_the_beginning();
        let mut rows = None;
        ask_for_forms(&tree, |text| {
            let found = by_engine(&tree, text, Wrong::Nothing)?;
            if text == "audio:" {
                rows = Some(found);
            }
            Ok(found)
        })?;
        assert!(
            rows.is_some_and(|rows| rows > 0),
            "audio: has {rows:?} rows"
        );
        Ok(())
    }

    /// Green before and after: what is below a folder that cannot be listed is not in the index.
    #[test]
    fn what_is_below_an_unlisted_folder_is_not_counted() -> Result<()> {
        let mut tree = tree_of(&["open/", "open/a.txt", "shut/", "shut/b.txt"]);
        let mut index = tree_of(&["open/", "open/a.txt", "shut/"]);
        tree.unlisted.insert("shut".into());
        index.unlisted.insert("shut".into());
        let verdict = ask_for_forms(&tree, |text| by_engine(&index, text, Wrong::Nothing))?;
        assert_eq!(verdict, Verdict::Match);
        Ok(())
    }

    struct Live {
        tree: Driver,
        outside: Driver,
        watcher: Watcher,
    }

    impl Live {
        /// Waits until the index is quiet and compares it with the disk.
        fn check(&mut self) -> Result<Status> {
            let status = self.quiet()?;
            self.matches()?;
            Ok(status)
        }

        fn quiet(&mut self) -> Result<Status> {
            let settled = self.watcher.settle(&mut self.tree)?;
            Ok(settled.map_err(|NeverQuiet(s)| format!("never quiet: {}", s.text))?)
        }

        /// Checks, then says how many events have been applied, with none on its way. The
        /// marker is not enough for that: it is seen when it is created, and that it was
        /// closed is an event of its own, which can come after the answer. So the marker
        /// is renamed: only the last event of all puts the new name into the index.
        fn events(&mut self) -> Result<u64> {
            let marker = self.check()?.marker.ok_or("no marker")?;
            let last = format!("seen{marker}");
            self.tree.rename(&marker, &last)?;
            let start = Instant::now();
            while start.elapsed() < LIMIT {
                let rows = self.watcher.dump()?.listing.rows;
                if rows.iter().any(|row| row.path == last.as_str()) {
                    return Ok(self.watcher.status()?.events);
                }
                std::thread::sleep(PAUSE);
            }
            Err(format!("{last:?} never came").into())
        }

        fn matches(&mut self) -> Result<()> {
            let dump = self.watcher.dump()?;
            assert_eq!(judge_dump(&self.tree, &dump)?.0, Verdict::Match);
            Ok(())
        }
    }

    fn kojast() -> Result<&'static Path> {
        static BUILT: OnceLock<std::result::Result<PathBuf, String>> = OnceLock::new();
        let built = BUILT.get_or_init(|| index_dump::build(&[]).map_err(|e| e.to_string()));
        Ok(built.as_ref().map_err(String::clone)?)
    }

    fn in_workspace(check: impl FnOnce(&mut Workspace) -> Result<()>) -> Result<()> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("kojast-live-{}-{n}", std::process::id());
        let mut workspace = Workspace::new(&std::env::temp_dir().join(name))?;
        let checked = check(&mut workspace);
        workspace.remove()?;
        checked
    }

    /// Makes the folders and files of `before` (a folder ends in `/`), watches them
    /// until they are indexed, and lets `change` go on from there.
    fn live(before: &[&str], change: impl FnOnce(&mut Live) -> Result<()>) -> Result<()> {
        in_workspace(|workspace| {
            let mut tree = Driver::new(workspace.folder("tree")?);
            let outside = Driver::new(workspace.folder("outside")?);
            for path in before {
                match path.strip_suffix('/') {
                    Some(folder) => tree.folder(system_path(folder))?,
                    None => tree.file(system_path(path), 1, Some(0))?,
                }
            }
            let watcher = Watcher::start(kojast()?, tree.root(), None)?;
            let mut live = Live {
                tree,
                outside,
                watcher,
            };
            live.check()?;
            change(&mut live)?;
            live.check()?;
            live.watcher.stop()
        })
    }

    #[test]
    fn files_made_in_a_new_folder_before_it_is_watched_are_found() -> Result<()> {
        live(&[], |live| {
            for n in 0..300 {
                live.tree.folder(format!("a{n}"))?;
                live.tree.folder(system_path(&format!("a{n}/b")))?;
                live.tree
                    .file(system_path(&format!("a{n}/b/c")), n, Some(0))?;
            }
            Ok(())
        })
    }

    #[test]
    fn a_renamed_folder_is_followed_to_its_new_path() -> Result<()> {
        live(&["a/", "a/b/", "a/b/c/", "a/b/c/file", "x/"], |live| {
            live.tree.rename(system_path("a/b"), system_path("x/new"))?;
            live.tree.file(system_path("x/new/c/early"), 1, Some(0))?;
            live.check()?;
            live.tree.file(system_path("x/new/c/late"), 1, Some(0))?;
            // The old name is another folder now.
            live.tree.folder(system_path("a/b"))?;
            live.tree.folder(system_path("a/b/c"))?;
            live.tree.file(system_path("a/b/c/other"), 1, Some(0))?;
            live.tree
                .rename(system_path("x/new/c"), system_path("x/new/d"))?;
            live.tree
                .append(system_path("x/new/d/file"), 5, 1_000_000_000)
        })
    }

    #[test]
    fn a_folder_that_left_the_root_is_no_longer_watched() -> Result<()> {
        live(&["a/", "a/b/", "a/b/file"], |live| {
            live.tree.move_to("a", &mut live.outside, "gone")?;
            let before = live.events()?;
            let marker = live.events()? - before;
            for n in 0..50 {
                live.outside
                    .file(system_path(&format!("gone/b/{n}")), 1, Some(0))?;
            }
            let after = live.events()?;
            assert_eq!(after - before, 2 * marker, "events from outside the root");
            live.outside.move_to("gone", &mut live.tree, "back")?;
            live.check()?;
            live.tree.delete_file(system_path("back/b/7"))
        })
    }

    /// On Linux only, because Windows has no `kill -STOP`. There the same is tested in
    /// `crates/kojast/tests/watch.rs`, by holding up the thread that reads the feed.
    ///
    /// The program is stopped while twice as many events are made as the queue of the
    /// system holds, so events are certain to be lost, the marker among them.
    #[cfg(target_os = "linux")]
    #[test]
    fn after_an_overflow_the_index_is_read_again_and_right() -> Result<()> {
        let limit = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events")?;
        let limit: u64 = limit.trim().parse()?;
        live(&["a/", "a/b/", "a/b/file", "many/", "x"], |live| {
            let program = live.watcher.process_id().to_string();
            let signal = |name: &str| said_by("kill", &[name, &program]);
            signal("-STOP")?;
            wait_until_stopped(&program)?; // Until then it still reads events.
            for n in 0..limit {
                // Two different events each, so that none are joined
                // (`equal_events_in_a_row_are_joined_until_they_are_read`).
                live.tree.folder(system_path(&format!("many/{n}")))?;
                live.tree.delete_folder(system_path(&format!("many/{n}")))?;
            }
            // None of this is reported.
            live.tree
                .rename(system_path("a/b"), system_path("many/b"))?;
            live.tree.folder(system_path("a/b"))?;
            live.tree.file(system_path("a/b/unseen"), 7, Some(0))?;
            live.tree.delete_file("x")?;
            signal("-CONT")?;
            let status = live.quiet()?;
            assert!(status.lost > 0, "nothing was lost: {}", status.text);
            live.matches()?;
            // The new watches work.
            live.tree.file(system_path("many/b/later"), 1, Some(0))?;
            live.tree.delete_file(system_path("a/b/unseen"))
        })
    }

    /// `kill` returns when the signal is sent, not when every thread has stopped.
    #[cfg(target_os = "linux")]
    fn wait_until_stopped(program: &str) -> Result<()> {
        let start = Instant::now();
        while start.elapsed() < LIMIT {
            let mut all_stopped = true;
            for thread in fs::read_dir(format!("/proc/{program}/task"))? {
                let stat = fs::read_to_string(thread?.path().join("stat"))?;
                // The state follows the name, which is in brackets.
                let (_, state) = stat.rsplit_once(") ").ok_or("an odd stat file")?;
                all_stopped &= state.starts_with('T');
            }
            if all_stopped {
                return Ok(());
            }
            std::thread::sleep(PAUSE);
        }
        Err("the program does not stop".into())
    }

    #[test]
    fn a_folder_replaced_by_a_link_to_another_does_not_stop_that_one() -> Result<()> {
        live(&["a/", "a/b/", "other/", "other/b/", "other/b/x"], |live| {
            let other = live.tree.root().join("other");
            for _ in 0..100 {
                live.tree.delete_folder("a")?;
                live.tree.link_to_folder("a", &other)?;
                live.tree.delete_file("a")?;
                live.tree.folder("a")?;
                live.tree.folder(system_path("a/b"))?;
            }
            live.tree.delete_folder("a")?;
            live.tree.link_to_folder("a", &other)?;
            live.check()?;
            live.tree.file(system_path("other/b/y"), 1, Some(0))
        })
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn odd_names_come_through_the_feed_unchanged() -> Result<()> {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        live(&[], |live| {
            // The longest name there can be, and one that fills its record exactly.
            let (long, full) = ("n".repeat(255), "n".repeat(15));
            for name in [b"odd\xff" as &[u8], b"two\nlines", b"back\\slash", b" "] {
                live.tree.folder(OsStr::from_bytes(name))?;
                let below = [name, b"/", name].concat();
                live.tree.file(OsStr::from_bytes(&below), 1, Some(0))?;
            }
            live.tree.file(long, 1, Some(0))?;
            live.tree.file(full, 1, Some(0))
        })
    }

    #[cfg(windows)]
    #[test]
    fn odd_names_come_through_the_feed_unchanged() -> Result<()> {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        live(&[], |live| {
            let odd = OsString::from_wide(&[0xD800, 0x61]);
            // The last three look like short names and are not.
            let plain = ["trail.", "space ", "سلام", "A~1", "b~1.txt", "c~"];
            for name in plain.map(OsString::from).into_iter().chain([odd]) {
                live.tree.folder(&name)?;
                let below = Path::new(&name).join(&name);
                live.tree.file(&below, 1, Some(0))?;
                live.tree.rename(&below, Path::new(&name).join("d~1"))?;
            }
            live.check()?;
            live.tree.delete_file(system_path("A~1/d~1"))?;
            live.tree.file("n".repeat(255), 1, Some(0))
        })
    }

    /// The names differ in case only, so on Windows the old one still finds the file.
    #[test]
    fn a_rename_to_another_case_leaves_one_name() -> Result<()> {
        live(&["Folder/", "Folder/a", "File"], |live| {
            live.tree.rename("File", "FILE")?;
            live.tree.rename("Folder", "folder")?;
            live.check()?;
            live.tree.file(system_path("folder/b"), 1, Some(0))?;
            live.tree
                .rename(system_path("folder/a"), system_path("folder/A"))
        })
    }

    /// See `a_change_through_a_short_name_is_reported_under_the_short_name`.
    #[cfg(windows)]
    #[test]
    fn changes_made_through_short_names_are_found_under_the_long_ones() -> Result<()> {
        let before = [
            "a long folder/",
            "a long folder/one long file.text",
            "a long folder/two long file.text",
            "a long folder/below/",
            "a long folder/below/x",
            "long name in the root",
        ];
        live(&before, |live| {
            let root = live.tree.root().to_path_buf();
            let short = |path: &str| root.join(system_path(path));
            // The driver is told what each change comes to under the long names.
            let made = |live: &mut Live, path: &str, size: Option<u64>| {
                let kind = size.map_or(Kind::Folder, |_| Kind::File);
                live.tree.remember(&system_path(path), kind, size, None);
            };
            let gone = |live: &mut Live, path: &str| live.tree.forget(&system_path(path));

            fs::write(short("ALONGF~1/new"), "123")?;
            made(live, "a long folder/new", Some(3));
            fs::write(short("ALONGF~1/ONELON~1.TEX"), "1234")?;
            made(live, "a long folder/one long file.text", Some(4));
            live.check()?;

            fs::remove_file(short("ALONGF~1/TWOLON~1.TEX"))?;
            gone(live, "a long folder/two long file.text");
            live.check()?;
            fs::remove_file(short("LONGNA~1"))?;
            gone(live, "long name in the root");
            live.check()?;

            fs::rename(short("ALONGF~1/below"), short("ALONGF~1/below2"))?;
            gone(live, "a long folder/below/x");
            gone(live, "a long folder/below");
            made(live, "a long folder/below2", None);
            made(live, "a long folder/below2/x", Some(1));
            Ok(())
        })
    }

    #[test]
    fn a_folder_that_loses_and_regains_access_is_followed() -> Result<()> {
        live(&["a/", "a/b/", "a/b/file"], |live| {
            live.tree.deny_listing("a")?;
            live.check()?;
            live.tree.allow_listing("a")?;
            live.check()?;
            live.tree.file(system_path("a/b/later"), 1, Some(0))?;
            live.tree.folder("c")?;
            live.tree.deny_listing("c")
        })
    }

    /// The only folder an ordinary user can make unwatched is the root, on both systems, and
    /// it stays so. Every answer on the way there goes through the checker of
    /// `index_dump.rs`, so an index that has such a folder and does not say `degraded` is
    /// an error of the checker, and not a wait for a word that never comes.
    #[test]
    fn an_index_with_an_unwatched_root_says_so_to_the_checker() -> Result<()> {
        in_workspace(|workspace| {
            let mut tree = Driver::new(workspace.folder("tree")?);
            tree.file("file", 1, Some(0))?;
            let mut watcher = Watcher::start(kojast()?, tree.root(), None)?;
            let live = watcher.wait_until_live()?;
            live.map_err(|NeverQuiet(s)| format!("never live: {}", s.text))?;
            tree.deny_listing("")?;
            let start = Instant::now();
            loop {
                let dump = watcher.dump()?;
                if dump.reasons.iter().any(|reason| reason == "degraded") {
                    assert_eq!(dump.status, "partial");
                    return watcher.stop();
                }
                assert!(start.elapsed() < LIMIT, "never degraded: {dump:?}");
                std::thread::sleep(PAUSE);
            }
        })
    }

    /// Windows reports what happens in there
    /// (`names_below_a_folder_that_cannot_be_listed_are_reported`). It is no entry
    /// all the same (`docs/matches.md`, decision 7), until the folder can be listed.
    #[cfg(windows)]
    #[test]
    fn what_is_reported_below_an_unlisted_folder_stays_out() -> Result<()> {
        live(&["a/", "a/b/", "a/b/file"], |live| {
            live.tree.deny_listing("a")?;
            live.tree.file(system_path("a/hidden"), 1, Some(0))?;
            live.tree.file(system_path("a/b/hidden"), 1, Some(0))?;
            live.check()?;
            live.tree.folder(system_path("a/later"))?;
            live.tree.delete_file(system_path("a/b/file"))?;
            live.check()?;
            live.tree.allow_listing("a")
        })
    }

    /// The tree is empty, so its scan takes less time than one change. If the scan were not
    /// held, nearly every round would end with an error.
    #[test]
    fn a_change_is_made_during_the_first_scan_however_fast_it_is() -> Result<()> {
        for _ in 0..10 {
            in_workspace(|workspace| {
                let folder = |name: &str| Op::Folder(name.into());
                let script = Script {
                    before: Vec::new(),
                    ops: vec![folder("during"), folder("after")],
                };
                let options = Options {
                    seed: 0,
                    ops: script.ops.len(),
                    tree: 1,
                    with_fault: false,
                    program: None,
                    shadow: None,
                    record: None,
                };
                let verdict = change_and_compare(workspace, kojast()?, &options, &script)?;
                assert_eq!(verdict, Verdict::Match);
                Ok(())
            })?;
        }
        Ok(())
    }

    /// What `op` does to the files. The paths of those outside the root begin with a slash.
    fn note(op: &Op, files: &mut BTreeSet<String>) {
        // The files at or below a path go; what is given is the rest of their paths.
        let take = |files: &mut BTreeSet<String>, top: &str| -> Vec<String> {
            let rest = |path: &String| Some(path.strip_prefix(top)?.to_string());
            let is_in = |rest: &String| rest.is_empty() || rest.starts_with('/');
            let rests: Vec<_> = files.iter().filter_map(rest).filter(is_in).collect();
            files.retain(|path| !rest(path).as_ref().is_some_and(is_in));
            rests
        };
        let (from, to) = match op {
            Op::File { path, .. } | Op::Hold { path, .. } | Op::HardLink { new: path, .. } => {
                files.insert(path.clone());
                return;
            }
            Op::DeleteFile(path) | Op::DeleteFolder(path) => {
                take(files, path);
                return;
            }
            Op::Rename { from, to } => (from.clone(), to.clone()),
            Op::MoveOut { from, to } => (from.clone(), format!("/{to}")),
            Op::MoveIn { from, to } => (format!("/{from}"), to.clone()),
            _ => return, // No file comes or goes.
        };
        let moved = take(files, &from).into_iter();
        files.extend(moved.map(|rest| format!("{to}{rest}")));
    }

    /// Why no seed of the gate can miss the fault [`Fault::NewFiles`], whatever the timing: the
    /// script alone leaves a file whose name the fault loses, at a path that no file had before
    /// the index was live. The rule for names is `blocks_drop` in
    /// `crates/kojast-core/src/fault.rs`, written here again because no code is shared.
    #[test]
    fn every_seed_of_the_gate_ends_with_a_file_that_the_fault_loses() {
        let is_lost = |path: &str| {
            let name = path.rsplit('/').next().unwrap_or(path);
            name.bytes().map(u32::from).sum::<u32>().is_multiple_of(8)
        };
        for seed in crate::check::FAULTED_SEEDS {
            let script = script::write(seed, 200, 1);
            let (during, after) = script.ops.split_at(script.ops.len() / 2);
            let mut files = BTreeSet::new();
            script.before.iter().for_each(|op| note(op, &mut files));
            let mut before = files.clone();
            for op in during {
                note(op, &mut files);
                before.extend(files.iter().cloned());
            }
            after.iter().for_each(|op| note(op, &mut files));
            let is_new = |path: &&String| !path.starts_with('/') && !before.contains(*path);
            let lost = files.iter().filter(is_new).filter(|path| is_lost(path));
            assert_ne!(lost.count(), 0, "seed {seed}");
        }
    }

    #[test]
    fn kept_seeds_stay_green() -> Result<()> {
        for seed in KEPT_SEEDS {
            in_workspace(|workspace| {
                let options = Options {
                    seed,
                    ops: 200,
                    tree: 1,
                    with_fault: false,
                    program: None,
                    shadow: None,
                    record: None,
                };
                let before = ASKED.get();
                let verdict = run_in(workspace, kojast()?, &options)?;
                assert_eq!(verdict, Verdict::Match, "seed {seed}");
                // Nobody would see it if a run did not ask for endings and kinds any more.
                assert_eq!(ASKED.get() - before, FORMS.len(), "seed {seed}");
                Ok(())
            })?;
        }
        Ok(())
    }
}
