//! A long run: a tree of 200,000 entries, two million changes scattered over it, and a client
//! that asks all the time. Every row it is sent is compared with a search made here, over what
//! the soak itself has made, so the rows sent, the snapshot they come from and the search by one
//! thread, which an engine that is behind uses, are all in what is judged.
//!
//! While changes are on their way nobody can say what the whole index has to hold. So one file
//! in twenty is never changed and has `still` in its name. These are in most folders, the first
//! hundred paths and the hundred largest files are among them, and the questions asked meanwhile
//! are about them alone. Every 100,000 changes the engine is let come to rest, and then every
//! entry is compared, and its memory read. After that it is kept busy with files in one folder
//! alone, and asked for all the others.
//!
//! Not compared: the view `tidy`.

use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::churn::never_quiet;
use crate::compare::{Expected, Kind, Row, Tree, Verdict};
use crate::fixture::{Driver, Workspace, system_path};
use crate::watcher::{NeverQuiet, Watcher};
use crate::{Result, as_typed, index_dump};

pub struct Options {
    pub seed: u64,
    pub changes: usize,
    /// No change is made after so long, however many are left.
    pub minutes: u64,
    pub with_fault: bool,
}

const ENTRIES: usize = 200_000;
const TOPS: usize = 40;
const FOLDERS: usize = 2000;
/// In each folder but every tenth, which gets other names and places instead.
const STILL_IN_A_FOLDER: usize = 5;
/// Files that come first by path and by size.
const FIRST: usize = 200;

/// So many changes between two rests, and between two questions.
const TO_A_REST: usize = 100_000;
const TO_A_QUESTION: usize = 200;

/// For the engine to come to rest and for an answer. Every change can still be to do then.
const PATIENCE: Duration = Duration::from_secs(600);
/// For steps of packing, which the engine makes when it has nothing else to do.
const TO_PACK: Duration = Duration::from_secs(5);
/// At the end, to see what a longer rest gives back.
const LONG_REST: Duration = Duration::from_secs(60);

/// Asked while changes are on their way: a text, an order and the most rows.
const OF_THE_STILL: [(&str, &str, usize); 6] = [
    ("still", "path", 0),
    ("", "size", 100),
    ("7 STILL", "size", 0),
    ("", "path", 100),
    ("still 12", "path", 100),
    ("still", "size", 100),
];

/// About changing files too: asked at rest, and again while the engine is behind with changes
/// that none of these finds. All files have a dot in their names, the noise has none.
const OF_ALL: [(&str, &str, usize); 7] = [
    (".", "path", 0),
    (".", "size", 0),
    ("report", "path", 0),
    ("77 .TXT", "size", 0),
    ("e", "path", 1000),
    ("s1", "path", 0),
    ("zqxjkvbw", "path", 0),
];
/// Every entry, asked only at rest.
const OF_EVERYTHING: [(&str, &str, usize); 2] = [("", "path", 0), ("", "size", 0)];

/// Files of noise before and after each question.
const NOISE: usize = 300;

const WORDS: [&str; 6] = [
    "report",
    "photo",
    "index",
    "a",
    "minutes-of-the-meeting",
    "x",
];
const ENDS: [&str; 4] = ["txt", "rs", "jpeg", "json"];

pub fn run(options: &Options) -> Result<Verdict> {
    let kojast = build(options.with_fault)?;
    let name = format!("kojast-soak-{}", std::process::id());
    let mut workspace = Workspace::new(&std::env::temp_dir().join(name))?;
    let ran = soak(workspace.folder("tree")?, &kojast, options);
    workspace.remove()?;
    ran
}

/// The product as it is given out, as a debug build has other figures.
fn build(with_fault: bool) -> Result<PathBuf> {
    let this = std::env::current_exe()?;
    let beside = this.parent().ok_or("this program is in no folder")?;
    let target = beside.join(if with_fault { "soak-faulted" } else { "soak" });
    let mut build = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
    build
        .args(["build", "--release", "--locked", "--quiet"])
        .args(["--package", "kojast", "--target-dir"])
        .arg(&target);
    if with_fault {
        build
            .args(["--features", index_dump::IGNORES_EVENTS])
            .env(index_dump::FAULT_ALLOWED, "1");
    }
    let built = build.stderr(Stdio::inherit()).status()?;
    if !built.success() {
        return Err(format!("kojast did not build: {built}").into());
    }
    let name = format!("kojast{}", std::env::consts::EXE_SUFFIX);
    Ok(target.join("release").join(name))
}

fn soak(root: PathBuf, kojast: &Path, options: &Options) -> Result<Verdict> {
    let start = Instant::now();
    let limit = Duration::from_secs(options.minutes * 60);
    let mut changer = Changer::new(root, options.seed)?;
    println!("  the tree was made in {:.0?}", start.elapsed());

    let typed = as_typed(changer.tree.root())?;
    let mut watcher = Watcher::start_held(kojast, &typed, None)?.ask_first()?;
    watcher.limit = PATIENCE;
    watcher.status_answer()?; // Those of `ask_first`.
    watcher.status_answer()?;
    let mut client = Client {
        watcher,
        answers: 0,
        behind: 0,
    };
    let mut all_by_one = 0;
    let mut done = 0;
    let mut curve = Vec::new();
    loop {
        let status = match client.watcher.settle(&mut changer.tree)? {
            Ok(status) => status,
            Err(NeverQuiet(status)) => return Ok(never_quiet(&status.text)),
        };
        sleep(TO_PACK);
        let entries = changer.tree.tree.entries.len();
        let memory = |client: &Client| -> Result<f64> {
            Ok(private_bytes(client.watcher.process_id())? as f64 / entries as f64)
        };
        let at_rest = memory(&client)?;
        let (meanwhile, behind) = (client.answers, client.behind);
        let questions = questions(&changer.tree.tree);
        for question in &questions {
            client.watcher.send(&question.line)?;
            if !client.is_right(question, done)? {
                return Ok(Verdict::ProductFault);
            }
        }
        client.answers = meanwhile;
        println!(
            "  {done} changes, {:.0} min: {entries} entries are right; {at_rest:.1} bytes an \
             entry, {:.1} when all were asked for; {} events, lost {} times; so far {meanwhile} \
             answers during changes were right, {behind} of them by an engine that was behind",
            start.elapsed().as_secs_f32() / 60.0,
            memory(&client)?,
            status.events,
            status.lost,
        );
        curve.push((done, at_rest));
        if done >= options.changes || start.elapsed() > limit {
            let asked = memory(&client)?;
            sleep(LONG_REST);
            let rested = memory(&client)?;
            println!(
                "  a minute without a question: from {asked:.1} to {rested:.1} bytes an entry"
            );
            break;
        }

        let (still, others) = questions.split_at(OF_THE_STILL.len());
        let before = client.behind;
        for question in &others[..OF_ALL.len()] {
            changer.make_noise()?;
            client.watcher.send(&question.line)?;
            changer.make_noise()?;
            if !client.is_right(question, done)? {
                return Ok(Verdict::ProductFault);
            }
        }
        changer.end_noise()?;
        all_by_one += client.behind - before;

        let mut asked: Option<&Question> = None;
        for n in 0..TO_A_REST.min(options.changes - done) {
            if n % TO_A_QUESTION == 0 {
                if start.elapsed() > limit {
                    break;
                }
                // Read only now, so that one is always on its way.
                if let Some(question) = asked
                    && !client.is_right(question, done)?
                {
                    return Ok(Verdict::ProductFault);
                }
                let next = &still[n / TO_A_QUESTION % still.len()];
                client.watcher.send(&next.line)?;
                asked = Some(next);
            }
            changer.change()?;
            done += 1;
        }
        if let Some(question) = asked
            && !client.is_right(question, done)?
        {
            return Ok(Verdict::ProductFault);
        }
    }
    client.watcher.stop()?;
    if done < options.changes {
        let (all, minutes) = (options.changes, options.minutes);
        println!("  FEWER CHANGES: {done} of {all}, as the {minutes} minutes were over");
    }
    println!("  {all_by_one} answers about all files came from an engine that was behind");
    if done > 0 && (all_by_one == 0 || client.behind == all_by_one) {
        return Err(
            "the engine was never behind, so too few searches by one thread were judged".into(),
        );
    }
    println!("  bytes an entry after so many changes: {curve:.1?}");
    let after = |changes| curve.iter().find(|(done, _)| *done == changes);
    if let (Some((_, one)), Some((_, two))) = (after(1_000_000), after(2_000_000)) {
        let growth = two / one;
        println!("  the second million: x {growth:.3}; memory_after_2m_changes wants 1.05 at most");
    }
    Ok(Verdict::Match)
}

struct Client {
    watcher: Watcher,
    answers: usize,
    /// Those of an engine that says it is behind: they were found by one thread (K142).
    behind: usize,
}

impl Client {
    /// Reads the next answer, which is to `question`, and says what is wrong with it.
    fn is_right(&mut self, question: &Question, done: usize) -> Result<bool> {
        let answer: Value = serde_json::from_str(&self.watcher.answer()?)?;
        self.answers += 1;
        self.behind += usize::from(answer["state"] == "behind");
        let Some(why) = question.differs(&answer) else {
            return Ok(true);
        };
        let (line, state) = (&question.line, &answer["state"]);
        println!("  WRONG after {done} changes, state {state}, {line}: {why}");
        Ok(false)
    }
}

/// A question and what has to be answered.
struct Question {
    line: String,
    /// `None` for a text that finds changing files too.
    total: Option<usize>,
    rows: Vec<Row>,
}

/// Those about the still files, then those about all. A naive search: every name is looked at,
/// and all that match are put in order.
fn questions(tree: &Tree) -> Vec<Question> {
    let mut entries: Vec<_> = tree.entries.iter().collect();
    // By path, folder by folder, and not letter by letter.
    entries.sort_by(|a, b| Path::new(a.0).cmp(Path::new(b.0)));
    let count = OF_THE_STILL.len();
    let all = OF_THE_STILL.iter().chain(&OF_ALL).chain(&OF_EVERYTHING);
    let all = all.enumerate();
    all.map(|(n, &(text, sort, limit))| {
        let words = text.to_lowercase();
        let has_all = |path: &Path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let name = name.to_lowercase();
            words.split_whitespace().all(|word| name.contains(word))
        };
        let mut found = entries.clone();
        found.retain(|(path, _)| has_all(Path::new(path)));
        if sort == "size" {
            // The largest first, those without one last. Equal ones stay in the order of paths.
            found.sort_by_key(|(_, entry)| std::cmp::Reverse(entry.size));
        }
        let total = found.len();
        found.truncate(if limit == 0 { total } else { limit });
        let row = |(path, entry): (&OsString, &Expected)| Row {
            path: path.clone(),
            kind: entry.kind,
            size: entry.size,
            modified: entry.modified,
        };
        Question {
            line: json!({"search": text, "sort": sort, "view": "all", "limit": limit}).to_string(),
            total: (n >= count || !text.is_empty()).then_some(total),
            rows: found.into_iter().map(row).collect(),
        }
    })
    .collect()
}

impl Question {
    /// The first thing that is wrong in an answer.
    fn differs(&self, answer: &Value) -> Option<String> {
        let Some(rows) = answer["results"].as_array() else {
            return Some(format!("no rows in {answer}"));
        };
        for (n, (wanted, given)) in self.rows.iter().zip(rows).enumerate() {
            let kind = match wanted.kind {
                Kind::File => "file",
                Kind::Folder => "folder",
                Kind::Link | Kind::Other => "never made here",
            };
            let is_right = given["path"].as_str().map(Path::new) == Some(Path::new(&wanted.path))
                && given["kind"] == kind
                && given["size"].as_u64() == wanted.size
                && given["size"].is_null() == wanted.size.is_none()
                // Not known for a folder and a marker.
                && wanted.modified.is_none_or(|time| given["modified"] == json!(time as i64));
            if !is_right {
                return Some(format!("row {n} is {given} and not {wanted:?}"));
            }
        }
        if rows.len() != self.rows.len() {
            return Some(format!("{} rows and not {}", rows.len(), self.rows.len()));
        }
        let total = answer["total"].as_u64();
        if self
            .total
            .is_some_and(|wanted| total != Some(wanted as u64))
        {
            return Some(format!("a total of {total:?} and not {:?}", self.total));
        }
        let is_cut = total.is_some_and(|total| total > rows.len() as u64);
        (answer["truncated"] != is_cut || answer["hidden"] != 0)
            .then(|| format!("cut {}, hidden {}", answer["truncated"], answer["hidden"]))
    }
}

/// Makes the tree and changes it. The seed decides both.
struct Changer {
    /// Has what the tree must be, too.
    tree: Driver,
    random: u64,
    /// With `/` between names.
    folders: Vec<String>,
    /// The files that change: the number of the folder, and the name.
    files: Vec<(usize, String)>,
    noise: Vec<OsString>,
    made: usize,
    /// Every edit gets a second of its own.
    second: i128,
}

impl Changer {
    fn new(root: PathBuf, seed: u64) -> Result<Self> {
        let mut new = Changer {
            tree: Driver::new(root),
            random: seed,
            folders: Vec::new(),
            files: Vec::new(),
            noise: Vec::new(),
            made: 0,
            second: 1_600_000_000,
        };
        new.tree.folder("a-still")?;
        new.tree.folder("z-noise")?;
        for n in 0..FIRST {
            let time = new.time();
            let path = system_path(&format!("a-still/still-{n}.bin"));
            new.tree.file(path, 100_000 + n as u64 / 2, Some(time))?;
        }
        for top in 0..TOPS {
            new.tree.folder(format!("d{top}"))?;
        }
        for n in 0..FOLDERS {
            let folder = format!("d{}/s{n}", n % TOPS);
            new.tree.folder(system_path(&folder))?;
            for still in 0..if moves(n) { 0 } else { STILL_IN_A_FOLDER } {
                let (time, size) = (new.time(), new.below(3000) as u64);
                let path = system_path(&format!("{folder}/{still}-still-{n}.dat"));
                new.tree.file(path, size, Some(time))?;
            }
            new.folders.push(folder);
        }
        while new.tree.tree.entries.len() < ENTRIES {
            new.make()?;
        }
        Ok(new)
    }

    /// One change, anywhere in the tree. The number of entries stays about the same.
    fn change(&mut self) -> Result<()> {
        if self.below(2000) == 0 {
            // A folder with all that is in it gets a new name, mostly in another folder.
            let n = self.below(FOLDERS / 10) * 10;
            self.made += 1;
            let to = format!("d{}/s{}", self.below(TOPS), FOLDERS + self.made);
            let from = system_path(&self.folders[n]);
            self.tree.rename(from, system_path(&to))?;
            self.folders[n] = to;
            return Ok(());
        }
        let n = self.below(self.files.len());
        let path = self.path(n);
        match self.below(100) {
            0..30 => self.make()?,
            30..60 => {
                self.tree.delete_file(path)?;
                self.files.swap_remove(n);
            }
            60..80 => {
                let (more, time) = (1 + self.below(200) as u64, self.time());
                self.tree.append(path, more, time)?;
            }
            _ => {
                let (folder, name) = (self.below(FOLDERS), self.new_name());
                self.files[n] = (folder, name);
                self.rename_file(&path, &self.path(n))?;
            }
        }
        Ok(())
    }

    fn make(&mut self) -> Result<()> {
        let (folder, name) = (self.below(FOLDERS), self.new_name());
        self.files.push((folder, name));
        let (size, time) = (self.below(3000) as u64, self.time());
        self.tree
            .file(self.path(self.files.len() - 1), size, Some(time))
    }

    fn make_noise(&mut self) -> Result<()> {
        for _ in 0..NOISE {
            let path = system_path(&format!("z-noise/_{}", self.noise.len()));
            self.tree.file(&path, 0, None)?;
            self.noise.push(path);
        }
        Ok(())
    }

    fn end_noise(&mut self) -> Result<()> {
        let mut noise = std::mem::take(&mut self.noise).into_iter();
        noise.try_for_each(|path| self.tree.delete_file(path))
    }

    /// As [`Driver::rename`], which looks at every entry for those below: here there are none,
    /// and it would take most of the hour.
    fn rename_file(&mut self, from: &OsString, to: &OsString) -> Result<()> {
        let start = Instant::now();
        let root = self.tree.root().to_path_buf();
        while let Err(e) = std::fs::rename(root.join(from), root.join(to)) {
            // On Windows, while the engine looks at it.
            if e.kind() != ErrorKind::PermissionDenied || start.elapsed().as_secs() > 10 {
                return Err(format!("cannot rename {from:?}: {e}").into());
            }
            sleep(Duration::from_millis(1));
        }
        let entry = self.tree.tree.entries.remove(from);
        let entry = entry.ok_or("a file that was never made")?;
        self.tree.tree.entries.insert(to.clone(), entry);
        Ok(())
    }

    fn path(&self, n: usize) -> OsString {
        let (folder, name) = &self.files[n];
        system_path(&format!("{}/{name}", self.folders[*folder]))
    }

    /// One that was never there before.
    fn new_name(&mut self) -> String {
        self.made += 1;
        let (word, end) = (self.below(WORDS.len()), self.below(ENDS.len()));
        format!("{}-{}.{}", WORDS[word], self.made, ENDS[end])
    }

    /// In nanoseconds.
    fn time(&mut self) -> i128 {
        self.second += 1;
        self.second * 1_000_000_000
    }

    /// Evenly enough for this: 0 to `end`, without `end` (splitmix64).
    fn below(&mut self, end: usize) -> usize {
        self.random = self.random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.random;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % end.max(1) as u64) as usize
    }
}

/// Whether the folder of this number gets other names and places. It has no still files.
fn moves(folder: usize) -> bool {
    folder.is_multiple_of(10)
}

/// What the system says that the program holds alone: on Linux its anonymous memory, on
/// Windows its private bytes, as in the records of `bench`.
fn private_bytes(process: u32) -> Result<u64> {
    if std::env::consts::OS == "linux" {
        let rollup = std::fs::read_to_string(format!("/proc/{process}/smaps_rollup"))?;
        let line = rollup
            .lines()
            .find_map(|line| line.strip_prefix("Anonymous:"));
        let kilobytes = line.and_then(|line| line.trim().strip_suffix(" kB"));
        return Ok(kilobytes
            .ok_or("no Anonymous in smaps_rollup")?
            .parse::<u64>()?
            << 10);
    }
    let ask = format!("(Get-Process -Id {process}).PrivateMemorySize64");
    let said = Command::new("pwsh")
        .args(["-NoProfile", "-Command", &ask])
        .output()?;
    Ok(String::from_utf8(said.stdout)?.trim().parse()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each fault of X73 in the rows that are sent, on its own.
    #[test]
    fn an_answer_that_is_wrong_in_one_place_is_seen() -> Result<()> {
        let mut tree = Tree::default();
        for (path, kind, size) in [
            ("b", Kind::Folder, None),
            ("b/still-2", Kind::File, Some(5)),
            ("b/still-1", Kind::File, Some(9)),
            ("b-still", Kind::File, Some(5)),
        ] {
            let entry = Expected {
                kind,
                size,
                modified: size.map(i128::from),
                exempt: None,
            };
            tree.entries.insert(system_path(path), entry);
        }
        let questions = questions(&tree);
        let question = &questions[OF_THE_STILL.len() - 1]; // By size.
        let row = |path: &str, size: u64| {
            let path = system_path(path).to_string_lossy().into_owned();
            json!({"path": path, "kind": "file", "size": size, "modified": size})
        };
        let (a, b, c) = (row("b/still-1", 9), row("b/still-2", 5), row("b-still", 5));
        let answer = |total: usize, rows: &[&Value]| json!({"total": total, "truncated": false, "hidden": 0, "results": rows});
        assert_eq!(question.differs(&answer(3, &[&a, &b, &c])), None);
        let other = row("b/still-2", 6);
        for (what, wrong) in [
            ("the last is missing", answer(3, &[&a, &b])),
            ("one is missing, and not counted", answer(2, &[&a, &b])),
            ("one is there twice", answer(3, &[&a, &b, &b])),
            ("one too many", answer(4, &[&a, &b, &c, &c])),
            ("another order", answer(3, &[&a, &c, &b])),
            ("an old size", answer(3, &[&a, &other, &c])),
            ("a wrong count", answer(4, &[&a, &b, &c])),
            ("an error", json!({"error": "no"})),
        ] {
            assert!(question.differs(&wrong).is_some(), "not seen: {what}");
        }
        Ok(())
    }
}
