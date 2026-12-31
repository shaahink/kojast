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
//! What an answer says of itself is judged as well. At rest it has to be live and complete. Who
//! is asked during a change may not have been told of it by the system yet, so to say "live" then
//! is wrong only if the engine knew better. At the end a folder with 20,000 files is moved in and
//! out as one change: an engine that has said it is behind, or has shown a part of it, was told.
//!
//! Not compared: the view `tidy`, and names that are not lower-case ASCII.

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
    /// A feature that breaks the engine.
    pub fault: Option<&'static str>,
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
/// Files of the folder that is moved in and out, and how often.
const MOVED: usize = 20_000;
const MOVES: usize = 10;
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
    let kojast = build(options.fault)?;
    let name = format!("kojast-soak-{}", std::process::id());
    let mut workspace = Workspace::new(&std::env::temp_dir().join(name))?;
    let outside = workspace.folder("outside")?;
    let ran = soak(workspace.folder("tree")?, &outside, &kojast, options);
    let removed = workspace.remove();
    // First why the soak ended: what cannot be removed may only follow from that.
    let verdict = ran?;
    removed?;
    Ok(verdict)
}

/// The product as it is given out, as a debug build has other figures, but for the counts of what
/// it holds: they add nothing to a piece of memory, only a few steps to getting one.
fn build(fault: Option<&str>) -> Result<PathBuf> {
    let this = std::env::current_exe()?;
    let beside = this.parent().ok_or("this program is in no folder")?;
    let target = beside.join(fault.map_or("soak", |_| "soak-faulted"));
    let features = [Some(index_dump::COUNTS), fault];
    let features: Vec<&str> = features.into_iter().flatten().collect();
    let mut build = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
    build
        .args(["build", "--release", "--locked", "--quiet"])
        .args(["--package", "kojast", "--target-dir"])
        .arg(&target)
        .args(["--features", &features.join(",")])
        .env(index_dump::COUNTS_ALLOWED, "1");
    if fault.is_some() {
        build.env(index_dump::FAULT_ALLOWED, "1");
    }
    let built = build.stderr(Stdio::inherit()).status()?;
    if !built.success() {
        return Err(format!("kojast did not build: {built}").into());
    }
    let name = format!("kojast{}", std::env::consts::EXE_SUFFIX);
    Ok(target.join("release").join(name))
}

fn soak(root: PathBuf, outside: &Path, kojast: &Path, options: &Options) -> Result<Verdict> {
    let start = Instant::now();
    let limit = Duration::from_secs(options.minutes * 60);
    let mut changer = Changer::new(root, options.seed)?;
    let block = outside.join("block");
    let mut made = Driver::new(outside.to_path_buf());
    made.folder("block")?;
    for n in 0..MOVED {
        if n % 500 == 0 {
            made.folder(system_path(&format!("block/b{}", n / 500)))?;
        }
        made.file(
            system_path(&format!("block/b{}/moved-{n}", n / 500)),
            0,
            None,
        )?;
    }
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
    let (mut all_by_one, mut admitted, mut done) = (0, 0, 0);
    let (mut curve, mut own) = (Vec::new(), Vec::new());
    let mut counts = Counts::of(client.watcher.process_id());
    loop {
        let status = match client.watcher.settle(&mut changer.tree)? {
            Ok(status) => status,
            Err(NeverQuiet(status)) => return Ok(never_quiet(&status.text)),
        };
        sleep(TO_PACK);
        let entries = changer.tree.tree.entries.len();
        let memory = |client: &Client| -> Result<f64> {
            Ok(memory_of(client.watcher.process_id())?.0 as f64 / entries as f64)
        };
        let (at_rest, resident) = memory_of(client.watcher.process_id())?;
        let each = |bytes: u64| bytes as f64 / entries as f64;
        let at_rest = each(at_rest);
        let held = counts.read()?;
        println!(
            "  MEMORY {done} changes, {entries} entries, bytes an entry: private {at_rest:.1}, \
             resident {:.1}, our own {:.1}, of them the index {:.1} in {} blocks; {} pieces; \
             so far {} MiB asked for in {} calls",
            each(resident),
            each(held.held),
            each(held.index),
            held.blocks,
            held.pieces,
            held.asked >> 20,
            held.calls,
        );
        println!(
            "  HEAP {done} changes, bytes an entry: private {at_rest:.1} = given out {:.1} + kept \
             {:.1} + not the heap's {:.1}; our own {:.1}",
            each(held.given),
            each(held.committed) - each(held.given),
            at_rest - each(held.committed),
            each(held.held),
        );
        own.push((done, each(held.held)));
        sleep(TO_PACK);
        let later = memory(&client)?;
        let (meanwhile, behind) = (client.answers, client.behind);
        let questions = questions(&changer.tree.tree);
        for question in &questions {
            client.watcher.send(&question.line)?;
            if !client.is_right(question, done, true)? {
                return Ok(Verdict::ProductFault);
            }
        }
        client.answers = meanwhile;
        println!(
            "  {done} changes, {:.0} min: {entries} entries are right; {at_rest:.1} bytes an \
             entry, {later:.1} five seconds later, {:.1} when all were asked for; {} events, lost {} times; so far {meanwhile} \
             answers during changes were right, {behind} of them by an engine that was behind",
            start.elapsed().as_secs_f32() / 60.0,
            memory(&client)?,
            status.events,
            status.lost,
        );
        // The base is read like the others: after everything was asked for once, and at rest.
        let base = if done == 0 {
            sleep(TO_PACK);
            memory(&client)?
        } else {
            at_rest
        };
        curve.push((done, base));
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
            if !client.is_right(question, done, false)? {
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
                    && !client.is_right(question, done, false)?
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
            && !client.is_right(question, done, false)?
        {
            return Ok(Verdict::ProductFault);
        }
    }
    for n in 0..MOVES * 2 {
        let into = n % 2 == 0;
        let (from, to) = (&block, &changer.tree.root().join("z-moved"));
        let (from, to) = if into { (from, to) } else { (to, from) };
        rename(from, to)?;
        let wanted = if into { MOVED as u64 } else { 0 };
        let before = MOVED as u64 - wanted;
        let (start, mut was_told) = (Instant::now(), false);
        loop {
            client.watcher.send(r#"{"search":"moved-","limit":1}"#)?;
            let text = client.watcher.answer()?;
            let answer = serde_json::from_str(&text)?;
            if let Some(why) = knew_better(&mut was_told, &answer, before, wanted) {
                println!("  WRONG, a folder was moved: {why}");
                return Ok(Verdict::ProductFault);
            }
            if answer["total"] == wanted && answer["state"] == "live" {
                break;
            }
            admitted += usize::from(was_told);
            if start.elapsed() > PATIENCE {
                return Ok(never_quiet(&text));
            }
        }
    }
    client.watcher.stop()?;
    if done < options.changes {
        let (all, minutes) = (options.changes, options.minutes);
        println!("  FEWER CHANGES: {done} of {all}, as the {minutes} minutes were over");
    }
    println!("  {all_by_one} answers about all files came from an engine that was behind");
    println!("  {admitted} answers came while a moved folder was known and not all in");
    if let Some(what) = too_little(done, client.answers, client.behind, all_by_one, admitted) {
        return Err(format!("too little was soaked: {what}").into());
    }
    println!("  bytes an entry after so many changes: {curve:.1?}");
    if let Some(said) = growth(&curve) {
        println!("  {said}");
    }
    println!("  our own bytes an entry after so many changes: {own:.1?}");
    for nth in 0..done / MILLION {
        if let (Some(process), Some(own)) = (million(&curve, nth), million(&own, nth)) {
            println!(
                "  million {}: private {:.1} ({:.1} to {:.1}), our own {:.1} ({:.1} to {:.1}), \
                 x {:.2}",
                nth + 1,
                process.mean,
                process.lowest,
                process.highest,
                own.mean,
                own.lowest,
                own.highest,
                process.mean / own.mean,
            );
        }
    }
    match grown(&own) {
        None => println!("  NOT JUDGED: whether our own bytes grow, as that takes two million"),
        Some((growth, true)) => {
            println!("  WRONG: our own bytes grow, x {growth:.3} in the second million");
            return Ok(Verdict::ProductFault);
        }
        Some((growth, false)) => println!("  our own bytes: x {growth:.3} in the second million"),
    }
    Ok(Verdict::Match)
}

/// What there was none of, though without it a run without a fault says nothing.
fn too_little(
    done: usize,
    answers: usize,
    behind: usize,
    all_by_one: usize,
    admitted: usize,
) -> Option<&'static str> {
    [
        (done, "no change was made"),
        (answers, "nothing was asked during changes"),
        (
            behind.saturating_sub(all_by_one),
            "it was never behind during changes",
        ),
        (all_by_one, "it was never behind when asked for all files"),
        (
            admitted,
            "no answer came while a moved folder was not all in",
        ),
    ]
    .into_iter()
    .find_map(|(count, what)| (count == 0).then_some(what))
}

/// The second million of changes against the first, by the means of all readings at rest: one
/// reading goes up and down by a third. The last figure is that of two single readings.
fn growth(curve: &[(usize, f64)]) -> Option<String> {
    let (one, two) = (million(curve, 0)?, million(curve, 1)?);
    let base = curve.first()?.1;
    Some(format!(
        "bytes an entry: {base:.1} at first; {:.1} in the first million ({:.1} to {:.1}), {:.1} in \
         the second ({:.1} to {:.1}): x {:.3}, and memory_after_2m_changes wants 1.05 at most; \
         by the two single readings x {:.3}",
        one.mean,
        one.lowest,
        one.highest,
        two.mean,
        two.lowest,
        two.highest,
        two.mean / one.mean,
        two.last / one.last,
    ))
}

const MILLION: usize = 1_000_000;

/// The readings at rest in one million of changes.
struct Million {
    mean: f64,
    lowest: f64,
    highest: f64,
    last: f64,
}

/// `None` if the changes did not come to its end.
fn million(curve: &[(usize, f64)], nth: usize) -> Option<Million> {
    let (from, to) = (nth * MILLION, (nth + 1) * MILLION);
    let in_it = curve
        .iter()
        .filter(|(done, _)| (from + 1..=to).contains(done));
    let all: Vec<f64> = in_it.map(|(_, bytes)| *bytes).collect();
    Some(Million {
        mean: all.iter().sum::<f64>() / all.len() as f64,
        lowest: all.iter().copied().fold(f64::INFINITY, f64::min),
        highest: all.iter().copied().fold(0.0, f64::max),
        last: curve.iter().find(|(done, _)| *done == to)?.1,
    })
}

/// How much our own bytes are in the second million against the first, by the means, and whether
/// that is too much. It is the process that the target is for, but part of that is the
/// allocator's, which no line of ours can keep flat.
fn grown(own: &[(usize, f64)]) -> Option<(f64, bool)> {
    let growth = million(own, 1)?.mean / million(own, 0)?.mean;
    Some((growth, growth > 1.05))
}

/// What the engine counts of its own memory (`crates/kojast/src/counts.rs`).
struct Counts {
    file: PathBuf,
    beat: u64,
}

struct Held {
    held: u64,
    index: u64,
    blocks: u64,
    pieces: u64,
    asked: u64,
    calls: u64,
    given: u64,
    committed: u64,
}

impl Counts {
    fn of(process: u32) -> Self {
        let name = format!("kojast-counts-{process}.json");
        Counts {
            file: std::env::temp_dir().join(name),
            beat: 0,
        }
    }

    /// The latest. An error if none came since the last call: an old one would never grow.
    fn read(&mut self) -> Result<Held> {
        let read: Value = serde_json::from_str(&std::fs::read_to_string(&self.file)?)?;
        let of = |name: &str| read[name].as_u64().ok_or(format!("no count of {name}"));
        let beat = of("beat")?;
        if beat <= self.beat {
            return Err("the engine does not count any more".into());
        }
        self.beat = beat;
        Ok(Held {
            held: of("held")?,
            index: of("index")?,
            blocks: of("blocks")?,
            pieces: of("pieces")?,
            asked: of("asked")?,
            calls: of("calls")?,
            given: of("given")?,
            committed: of("committed")?,
        })
    }
}

impl Drop for Counts {
    fn drop(&mut self) {
        // Dropped: it is a file of some bytes in the temp folder.
        let _ = std::fs::remove_file(&self.file);
    }
}

/// What is wrong with what an answer says of itself, whatever it found.
fn dishonest(answer: &Value, at_rest: bool) -> Option<String> {
    let is_live = answer["state"] == "live";
    let is_complete = answer["status"] == "complete";
    let nothing_waits = answer["pending"] == 0;
    let has_no = |name: &str| answer[name]["count"] == 0;
    let has_all = answer["reasons"] == json!([])
        && nothing_waits
        && ["unwatched_folders", "refused_folders", "failed_entries"]
            .into_iter()
            .all(has_no);
    // During changes an entry can fail for a moment: then it is live, and not complete.
    let is_honest = if at_rest || is_complete {
        is_live && is_complete && has_all
    } else {
        !is_live || nothing_waits && answer["reasons"] != json!([])
    };
    (!is_honest).then(|| {
        let mut said = answer.clone();
        said["results"].take();
        format!("it says of itself {said}")
    })
}

/// Whether an answer calls itself live or complete with neither all nor nothing of a folder
/// that was moved, by an engine that `was_told` of the move: then it has said so in an answer
/// before, or has shown a part.
fn knew_better(was_told: &mut bool, answer: &Value, before: u64, wanted: u64) -> Option<String> {
    if let Some(why) = dishonest(answer, false) {
        return Some(why);
    }
    let found = &answer["total"];
    if *found == wanted {
        return None;
    }
    let is_sure = answer["state"] == "live" || answer["status"] == "complete";
    *was_told |= !is_sure || *found != before;
    (is_sure && *was_told).then(|| format!("live or complete with {found} of {wanted} files"))
}

struct Client {
    watcher: Watcher,
    answers: usize,
    /// Those of an engine that says it is behind: they were found by one thread (K142).
    behind: usize,
}

impl Client {
    /// Reads the next answer, which is to `question`, and says what is wrong with it.
    fn is_right(&mut self, question: &Question, done: usize, at_rest: bool) -> Result<bool> {
        let answer: Value = serde_json::from_str(&self.watcher.answer()?)?;
        self.answers += 1;
        self.behind += usize::from(answer["state"] == "behind");
        let wrong = question.differs(&answer);
        let Some(why) = wrong.or_else(|| dishonest(&answer, at_rest)) else {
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
    /// How many files change, but for one more or less.
    wanted: usize,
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
            wanted: 0,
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
        new.wanted = new.files.len();
        Ok(new)
    }

    /// One change, anywhere in the tree. The number of entries stays the same, but for one.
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
            // One and the other in turn, so that readings are about as many entries.
            0..60 if self.files.len() < self.wanted => self.make()?,
            0..60 => {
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
        let root = self.tree.root();
        rename(&root.join(from), &root.join(to))?;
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

fn rename(from: &Path, to: &Path) -> Result<()> {
    let start = Instant::now();
    while let Err(e) = std::fs::rename(from, to) {
        // On Windows, while the engine looks at it.
        if e.kind() != ErrorKind::PermissionDenied || start.elapsed().as_secs() > 10 {
            return Err(format!("cannot rename {from:?}: {e}").into());
        }
        sleep(Duration::from_millis(1));
    }
    Ok(())
}

/// Whether the folder of this number gets other names and places. It has no still files.
fn moves(folder: usize) -> bool {
    folder.is_multiple_of(10)
}

/// What the system says that the program holds alone: on Linux its anonymous memory, on
/// Windows its private bytes, as in the records of `bench`. And what of it all is in memory now:
/// on Windows the working set.
fn memory_of(process: u32) -> Result<(u64, u64)> {
    if std::env::consts::OS == "linux" {
        let rollup = std::fs::read_to_string(format!("/proc/{process}/smaps_rollup"))?;
        let of = |name: &str| -> Result<u64> {
            let line = rollup.lines().find_map(|line| line.strip_prefix(name));
            let kilobytes = line.and_then(|line| line.trim().strip_suffix(" kB"));
            Ok(kilobytes
                .ok_or("smaps_rollup lacks a line")?
                .parse::<u64>()?
                << 10)
        };
        return Ok((of("Anonymous:")?, of("Rss:")?));
    }
    let ask =
        format!("$p = Get-Process -Id {process}; \"$($p.PrivateMemorySize64) $($p.WorkingSet64)\"");
    let said = Command::new("pwsh")
        .args(["-NoProfile", "-Command", &ask])
        .output()?;
    let said = String::from_utf8(said.stdout)?;
    let (private, resident) = said
        .trim()
        .split_once(' ')
        .ok_or("two figures were asked for")?;
    Ok((private.parse()?, resident.parse()?))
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

    fn says(state: &str, status: &str, reasons: &[&str], pending: u64, total: u64) -> Value {
        let none = json!({"count": 0, "first": []});
        json!({"state": state, "status": status, "reasons": reasons, "pending": pending,
            "unwatched_folders": none, "refused_folders": none, "failed_entries": none,
            "total": total})
    }

    #[test]
    fn what_an_answer_says_of_itself_is_judged() {
        let good = says("live", "complete", &[], 0, 1);
        let behind = says("behind", "partial", &["behind"], 3, 1);
        assert_eq!(dishonest(&good, true), None);
        assert_eq!(dishonest(&good, false), None);
        assert_eq!(dishonest(&behind, false), None);
        assert_eq!(
            dishonest(&says("live", "partial", &["failed"], 0, 1), false),
            None
        );
        let mut failed = good.clone();
        failed["failed_entries"]["count"] = json!(1);
        let mut unwatched = good.clone();
        unwatched["unwatched_folders"]["count"] = json!(1);
        for (what, wrong, at_rest) in [
            ("behind at rest", behind, true),
            (
                "denied at rest",
                says("live", "partial", &["denied"], 0, 1),
                true,
            ),
            ("a failed entry at rest", failed, true),
            ("an unwatched folder", unwatched, false),
            (
                "complete, and changes wait",
                says("live", "complete", &[], 3, 1),
                false,
            ),
            (
                "live, and changes wait",
                says("live", "partial", &["behind"], 3, 1),
                false,
            ),
            (
                "complete and behind",
                says("behind", "complete", &[], 0, 1),
                false,
            ),
        ] {
            assert!(dishonest(&wrong, at_rest).is_some(), "not seen: {what}");
        }
    }

    /// The engine that says it is live in every second answer while it is behind.
    #[test]
    fn who_knew_of_a_change_may_not_say_live_without_it() {
        let live = |total| says("live", "complete", &[], 0, total);
        let behind = |total| says("behind", "partial", &["behind"], 1, total);
        let judge = |answers: &[Value]| {
            let mut was_told = false;
            let mut answers = answers.iter();
            answers.any(|answer| knew_better(&mut was_told, answer, 0, 9).is_some())
        };
        // At first nobody can say whether the system has told it.
        assert!(!judge(&[live(0), live(0), behind(0), behind(4), live(9)]));
        assert!(judge(&[live(0), behind(0), live(0)]));
        assert!(judge(&[behind(4), live(4)]));
        assert!(judge(&[live(0), live(4)]));
    }

    #[test]
    fn a_soak_that_did_nothing_is_no_match() {
        assert_eq!(too_little(9, 8, 7, 6, 5), None);
        for nothing in [
            too_little(0, 0, 0, 0, 0),
            too_little(0, 8, 7, 6, 5),
            too_little(9, 0, 7, 6, 5),
            too_little(9, 8, 6, 6, 5),
            too_little(9, 8, 7, 0, 5),
            too_little(9, 8, 7, 6, 0),
        ] {
            assert!(nothing.is_some());
        }
        for zero in ["--minutes", "--changes"] {
            let args = ["soak", zero, "0"].map(OsString::from);
            assert!(crate::parse(args.into_iter()).is_err(), "{zero} 0");
        }
    }

    /// The process may keep what was given back. What the engine holds itself may not grow.
    #[test]
    fn growth_of_what_the_engine_holds_itself_is_wrong() {
        let flat = [
            (0, 9.0),
            (MILLION / 2, 40.0),
            (MILLION, 50.0),
            (2 * MILLION, 47.0),
        ];
        assert!(grown(&flat).is_some_and(|(_, is_wrong)| !is_wrong));
        let grows = [
            (0, 9.0),
            (MILLION / 2, 40.0),
            (MILLION, 50.0),
            (2 * MILLION, 48.0),
        ];
        assert!(grown(&grows).is_some_and(|(_, is_wrong)| is_wrong));
        assert!(grown(&grows[..3]).is_none());
    }

    #[test]
    fn the_growth_is_that_of_all_readings_and_not_of_two() -> Result<()> {
        let curve = [
            (0, 50.0),
            (500_000, 80.0),
            (1_000_000, 120.0),
            (1_500_000, 130.0),
            (2_000_000, 90.0),
        ];
        assert_eq!(growth(&curve[..4]), None);
        let said = growth(&curve).ok_or("nothing")?;
        for part in [
            "50.0 at first",
            "80.0 to 120.0",
            "90.0 to 130.0",
            "x 1.100",
            "x 0.750",
        ] {
            assert!(said.contains(part), "{part} is not in {said}");
        }
        Ok(())
    }
}
