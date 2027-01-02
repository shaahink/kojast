//! Shadow mode, seen from outside: an engine that holds its index as the map and as the blocks,
//! compares them and ends at the first difference (`crates/kojast/src/shadow.rs`). `churn.rs`
//! runs it on trees of its own; `cargo xtask shadow` here on a real one, for a scan and a burst.
//!
//! No name of the real tree is printed, but for the path that the engine names in a difference.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::compare::Verdict;
use crate::fixture::{Driver, Workspace, system_path};
use crate::watcher::{Differs, Watcher};
use crate::{Result, as_typed, index_dump};

/// What the engine has compared, as it says itself, added up over several engines.
#[derive(Default)]
pub struct Totals {
    changes: Cell<u64>,
    compared: Cell<u64>,
    looks: Cell<u64>,
    answers: Cell<u64>,
    by_one: Cell<u64>,
    packed: Cell<u64>,
    amid: Cell<u64>,
}

impl Totals {
    /// Has every entry compared now, and prints what this engine has compared so far. To be
    /// called once for each engine. The engine ends if there is a difference.
    pub fn compare(&self, watcher: &mut Watcher) -> Result<()> {
        let said = say(watcher, "at the end")?;
        for (name, sum) in [
            ("changes", &self.changes),
            ("compared", &self.compared),
            ("looks", &self.looks),
            ("answers", &self.answers),
            ("by_one", &self.by_one),
            ("packed", &self.packed),
            ("amid", &self.amid),
        ] {
            let more = said[name].as_u64();
            sum.set(sum.get() + more.ok_or("shadow mode does not count")?);
        }
        Ok(())
    }
}

impl std::fmt::Display for Totals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} changes, {} entries after them, {} looks at one path, {} answers, {} of them by one thread; \
             {} steps of packing, {} of the changes between two of them",
            self.changes.get(),
            self.compared.get(),
            self.looks.get(),
            self.answers.get(),
            self.by_one.get(),
            self.packed.get(),
            self.amid.get()
        )
    }
}

fn say(watcher: &mut Watcher, when: &str) -> Result<Value> {
    watcher.send("shadow")?;
    let said: Value = serde_json::from_str(&watcher.answer()?)?;
    let entries = said["entries"].as_u64().ok_or("no shadow mode")?;
    println!("  shadow mode, {when}: every one of {entries} entries is the same; so far {said}");
    Ok(said)
}

/// Texts that match much, little and nothing, one with a quoted space, and some in the case
/// that a name does not have, with letters that are not ASCII too. The last has a sign in
/// quotes, which is looked for as a letter: refused, it would be an error line and no answer.
/// `"FOLDER"` is a folder, in the case it has on the disk and in another. The last seven ask
/// for endings and kinds.
#[rustfmt::skip]
const TEXTS: [&str; 21] = [
    "", "e", "1", "d 1", ".js", "zqxjkvbw", "\"a b\"", "READ me", "\u{e4}", "\u{c4}RGER", "\u{424}",
    "\"!\" e", "\"FOLDER\"", "\"folder\" e", "ext:txt", "*.git", "folder: e", "file: ext:js;tx;TOML",
    "\"FOLDER\" ext:txt;rs", "audio: *.mp3", "folder: *.git",
];

/// The number of different questions for one seed.
const QUESTIONS: usize = TEXTS.len() * 4;

/// The question number `n`: every text with every order and view in turn. The number of rows
/// goes by the seed. `folder` is the one that some are about.
pub fn question(seed: u64, n: usize, folder: &Path) -> String {
    let folder = folder.to_string_lossy();
    let text = match TEXTS[n % TEXTS.len()] {
        text if text.contains("\"FOLDER\"") => text.replace("FOLDER", &folder),
        // With the quotes, or `folder:` would be one too.
        text => text.replace("\"folder\"", &format!("\"{}\"", folder.to_lowercase())),
    };
    let limit = if (seed + n as u64).is_multiple_of(2) {
        100
    } else {
        1
    };
    let sort = ["path", "size"][n / TEXTS.len() % 2];
    let view = ["all", "tidy"][n / TEXTS.len() / 2 % 2];
    json!({
        "search": text,
        "sort": sort,
        "view": view,
        "limit": limit,
        "problems": 1,
    })
    .to_string()
}

pub struct Options {
    /// The tree, which other programs may be changing.
    pub root: PathBuf,
    /// A folder in it, for a new folder in which files are made and removed.
    pub scratch: PathBuf,
    pub files: usize,
    pub with_fault: bool,
}

/// How long the first scan may take, and catching up after a burst.
const PATIENCE: Duration = Duration::from_secs(3600);

/// The files of a burst are in folders of so many.
const IN_A_FOLDER: usize = 500;

/// One scan and one burst of a real tree.
pub fn run(options: &Options) -> Result<Verdict> {
    let faulted = [index_dump::SHADOW, index_dump::BLOCKS_KEEP];
    let kojast = index_dump::build(&faulted[..1 + usize::from(options.with_fault)])?;
    std::fs::create_dir_all(&options.scratch)?;
    let root = options.root.canonicalize()?;
    if !options.scratch.canonicalize()?.starts_with(&root) {
        return Err("the scratch folder is not in the root".into());
    }
    let stem = format!("kojast-shadow-{}", std::process::id());
    let mut workspace = Workspace::new(&options.scratch.join(&stem))?;
    let ran = scan_and_burst(&mut workspace, &kojast, &as_typed(&root)?, options, &stem);
    workspace.remove()?;
    match ran {
        Err(e) if e.is::<Differs>() => {
            println!("{e}"); // The engine has said where, on stderr.
            Ok(Verdict::Differs)
        }
        ran => ran,
    }
}

fn scan_and_burst(
    workspace: &mut Workspace,
    kojast: &Path,
    root: &Path,
    options: &Options,
    stem: &str,
) -> Result<Verdict> {
    let mut tree = Driver::new(workspace.folder("burst")?);
    let start = Instant::now();
    let seconds = |start: Instant| start.elapsed().as_secs_f32();
    let burst = as_typed(tree.root())?;
    let mut watcher = Watcher::start_near(kojast, root)?;
    let mut asked = 0;
    loop {
        asked += 1;
        watcher.send(&question(0, asked, &burst))?;
        // Dropped: how many, or that the folder is not listed yet.
        let _ = watcher.found_or_refused()?;
        let status = watcher.status()?;
        if status.state != "scanning" && status.pending == 0 {
            break;
        }
        if start.elapsed() > PATIENCE {
            return Err("the first scan did not end".into());
        }
        sleep(Duration::from_millis(500));
    }
    println!("  the first scan took {:.1} s", seconds(start));
    say(&mut watcher, "after the scan")?;
    ask_all(&mut watcher, &burst)?;

    // Asked now and then during the burst; the answers are read after it.
    let start = Instant::now();
    let mut waiting = 0;
    let mut ask = |watcher: &mut Watcher, n: usize| -> Result<()> {
        if n.is_multiple_of(IN_A_FOLDER) {
            waiting += 1;
            watcher.send(&question(1, waiting, &burst))?;
        }
        Ok(())
    };
    let folders = options.files.div_ceil(IN_A_FOLDER);
    let folder = |n: usize| format!("{stem}-folder-{n}");
    let file = |n: usize| format!("{}/{stem}-{n}.tmp", folder(n / IN_A_FOLDER));
    for n in 0..folders {
        tree.folder(folder(n))?;
    }
    for n in 0..options.files {
        tree.file(system_path(&file(n)), n as u64, None)?;
        ask(&mut watcher, n)?;
    }
    // Every third file grows, every seventh goes, and every fourth folder gets another name.
    for n in 0..options.files {
        if n % 3 == 0 {
            tree.append(system_path(&file(n)), 9, 1_600_000_000_000_000_000)?;
        }
        if n % 7 == 0 {
            tree.delete_file(system_path(&file(n)))?;
        }
        ask(&mut watcher, n)?;
    }
    for n in (0..folders).step_by(4) {
        tree.rename(folder(n), format!("{stem}-renamed-{n}"))?;
    }
    // Made last, so an index that has it was told of everything before.
    tree.file(format!("{stem}-made"), 1, None)?;
    println!("  the burst took {:.1} s to make", seconds(start));
    for _ in 0..waiting {
        watcher.found()?;
    }
    let made = tree.tree.entries.len() as u64;
    if !until(&mut watcher, &format!("{stem}-made"), 1)? || count(&mut watcher, stem)? != made + 1 {
        println!("  NOT RIGHT after the burst: {made} names were made");
        return Ok(Verdict::ProductFault);
    }
    println!(
        "  the index was right {:.1} s after the first of it",
        seconds(start)
    );
    say(&mut watcher, "after the burst")?;
    ask_all(&mut watcher, &burst)?;

    let start = Instant::now();
    let names: Vec<_> = tree.tree.entries.keys().cloned().collect();
    for name in names
        .iter()
        .filter(|name| Path::new(name).components().count() == 1)
    {
        match tree.tree.entries.get(name).map(|entry| entry.size) {
            Some(None) => tree.delete_folder(name)?,
            _ => tree.delete_file(name)?,
        }
    }
    // The folder above has the stem in its name too.
    if !until(&mut watcher, stem, 1)? {
        println!("  NOT RIGHT after the burst was removed");
        return Ok(Verdict::ProductFault);
    }
    println!(
        "  the index was right {:.1} s after the first removal",
        seconds(start)
    );
    ask_all(&mut watcher, &burst)?;
    let totals = Totals::default();
    totals.compare(&mut watcher)?;
    println!("  compared in all: {totals}");
    watcher.stop()?;
    Ok(Verdict::Match)
}

fn ask_all(watcher: &mut Watcher, folder: &Path) -> Result<()> {
    (0..QUESTIONS).try_for_each(|n| {
        watcher.send(&question(0, n, folder))?;
        watcher.found().map(drop)
    })
}

/// How many names have this text.
fn count(watcher: &mut Watcher, text: &str) -> Result<u64> {
    watcher.send(&json!({"search": text, "view": "all", "limit": 1}).to_string())?;
    watcher.found()
}

/// Waits until `wanted` names have this text and nothing else is to be applied.
fn until(watcher: &mut Watcher, text: &str, wanted: u64) -> Result<bool> {
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        if count(watcher, text)? == wanted && watcher.status()?.pending == 0 {
            return Ok(true);
        }
        sleep(Duration::from_millis(200));
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A form that is not asked for, or that is spoiled on its way into the question, is compared
    /// by nobody, and everything stays green.
    #[test]
    fn each_text_is_asked_as_it_is_written_by_both_orders_and_in_both_views() -> Result<()> {
        let mut asked = Vec::new();
        for n in 0..QUESTIONS {
            let question: Value = serde_json::from_str(&question(1, n, Path::new("/Tmp/A")))?;
            let part = |name: &str| question[name].as_str().unwrap_or_default().to_string();
            asked.push([part("search"), part("sort"), part("view")]);
        }
        for text in [
            "\"/Tmp/A\"",
            "\"/tmp/a\" e",
            "ext:txt",
            "*.git",
            "folder: e",
            "file: ext:js;tx;TOML",
            // Joined: with a folder, and with another of the same form.
            "\"/Tmp/A\" ext:txt;rs",
            "audio: *.mp3",
            "folder: *.git",
        ] {
            for sort in ["path", "size"] {
                for view in ["all", "tidy"] {
                    let wanted = [text, sort, view].map(String::from);
                    assert!(asked.contains(&wanted), "{wanted:?} is not asked");
                }
            }
        }
        Ok(())
    }
}
