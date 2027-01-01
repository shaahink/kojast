//! E1: what a search below a folder, a filter and an order cost on the product's blocks.
//!
//!   query-spike check
//!   query-spike folders --index FILE --out FILE
//!   query-spike measure --index FILE --tree NAME [--judged FILE] [--results FILE]
//!
//! `check` compares the fast way with the naive one on a made-up tree. `measure` does so on
//! the saved index, for every question it then times, and gives no figure if one differs.
//! `folders` writes the large folders of an index with their counts, for `everything.py`; that
//! file holds names of the disk and is refused inside a repository.
//! QUERY_FAULT=end|ending|time|case breaks one part of the fast way, to show that `check` sees it.

mod blocks;
mod made_up;
mod search;

use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use serde::Deserialize;
use serde_json::{Value, json};

use blocks::block::Filter;
use blocks::{Limits, Tree, path};
use search::{Order, Question, fast, naive};

pub type Outcome<T> = Result<T, Box<dyn Error>>;

const SAMPLES: usize = 20;
const FIRST: usize = 100;
const DAY: i64 = 86_400;
const MB: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    File,
    Folder,
    Link,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub kind: Kind,
    pub size: Option<u64>,
    pub modified: i64,
}

/// A row of a saved index.
#[derive(Clone, Deserialize)]
#[serde(from = "SavedRow")]
pub struct Raw {
    pub path: PathBuf,
    pub entry: Entry,
}

#[derive(Deserialize)]
struct SavedRow {
    path: SavedPath,
    #[serde(flatten)]
    entry: Entry,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SavedPath {
    Text(String),
    Units { units: Vec<u16> },
}

impl From<SavedRow> for Raw {
    fn from(row: SavedRow) -> Raw {
        let path: OsString = match row.path {
            SavedPath::Text(text) => text.into(),
            #[cfg(windows)]
            SavedPath::Units { units } => std::os::windows::ffi::OsStringExt::from_wide(&units),
            #[cfg(not(windows))]
            SavedPath::Units { units } => String::from_utf16_lossy(&units).into(),
        };
        Raw {
            path: path.into(),
            entry: row.entry,
        }
    }
}

#[derive(Deserialize)]
struct Saved {
    format: u32,
    index: SavedIndex,
}

#[derive(Deserialize)]
struct SavedIndex {
    root: PathBuf,
    taken_at: i64,
    entries: Vec<Raw>,
}

pub fn fault(name: &str) -> bool {
    static FAULT: OnceLock<String> = OnceLock::new();
    FAULT.get_or_init(|| std::env::var("QUERY_FAULT").unwrap_or_default()) == name
}

fn load(file: &str) -> Outcome<SavedIndex> {
    let text = fs::read(file)?;
    let saved: Saved = serde_json::from_slice(&text)?;
    if saved.format != 1 {
        return Err("a saved index of another format".into());
    }
    Ok(saved.index)
}

/// Every entry has the path and details of its row, and every folder ends where walking says.
fn check_tree(tree: &Tree, rows: &[Raw]) -> Outcome<()> {
    if tree.len() != rows.len() {
        return Err("the tree and the rows differ in number".into());
    }
    let mut number = 0;
    for (b, block) in tree.list.iter().enumerate() {
        let mut known = (0, block.first.clone());
        for at in 0..block.len() {
            known = (at, block.path(at, (known.0, &known.1)));
            let row = &rows[number];
            if path::to_bytes(&row.path).as_ref() != Some(&known.1) || block.entry(at) != row.entry {
                return Err(format!("entry {number} is not its row").into());
            }
            let place = (b, at);
            if block.is_folder(at)
                && tree.end_by_walking(place) != tree.end_by_searching(place, &known.1)
            {
                return Err(format!("the end of folder {number} differs").into());
            }
            number += 1;
        }
    }
    Ok(())
}

/// The fast way gives the naive way's rows: all of them, and the first of them.
pub fn is_right(tree: &Tree, rows: &[Raw], question: &Question) -> bool {
    let expected = naive(rows, question);
    [usize::MAX, FIRST].iter().all(|most| {
        let mut asked = question.clone();
        asked.most = *most;
        let found = fast(tree, &asked);
        let numbers: Vec<usize> = found.places.iter().map(|p| tree.number(*p)).collect();
        found.total == expected.len() && numbers == expected[..expected.len().min(*most)]
    })
}

/// How many entries are below each folder: (count, number of the folder).
fn folder_counts(tree: &Tree) -> Vec<(usize, usize)> {
    let mut counts = Vec::new();
    for (b, block) in tree.list.iter().enumerate() {
        for at in (0..block.len()).filter(|at| block.is_folder(*at)) {
            let below = tree.number(tree.end_by_walking((b, at))) - tree.number((b, at)) - 1;
            counts.push((below, tree.number((b, at))));
        }
    }
    counts
}

/// The folder whose count is nearest to a wanted one, not below or above any of `others`.
fn nearest(counts: &[(usize, usize)], wanted: usize, others: &[(usize, usize)]) -> Option<(usize, usize)> {
    let is_apart = |(below, number): &(usize, usize)| {
        others.iter().all(|(b, n)| number + below < *n || n + b < *number)
    };
    let fits = counts.iter().filter(|folder| is_apart(folder));
    fits.min_by_key(|(below, _)| below.abs_diff(wanted)).copied()
}

fn flipped(path: &[u8]) -> Vec<u8> {
    let flip = |b: &u8| if b.is_ascii_lowercase() { b.to_ascii_uppercase() } else { b.to_ascii_lowercase() };
    path.iter().map(flip).collect()
}

pub fn ending(list: &[&str]) -> Filter {
    Filter::Ending(list.iter().map(|text| format!(".{text}").into_bytes()).collect())
}

/// What is asked: a group, a label without any name from the disk, and the question.
type Asked = (&'static str, String, Question);

fn questions(tree: &Tree, taken_at: i64, judged: Option<Vec<u8>>) -> Vec<Asked> {
    let ask = |words: &str| Question {
        words: words.split_whitespace().map(str::to_lowercase).collect(),
        folders: Vec::new(),
        filters: Vec::new(),
        order: Order::Path,
        most: FIRST,
    };
    let shown = |words: &str| if words.is_empty() { "(everything)".to_owned() } else { words.to_owned() };
    let today = Filter::Since(taken_at.div_euclid(DAY) * DAY);
    let week = Filter::Since((taken_at.div_euclid(DAY) - 7) * DAY);
    let orders = [("name", Order::Name), ("size", Order::Size), ("time", Order::Time)];
    let mut asked: Vec<Asked> = Vec::new();

    for words in ["cargo.toml", "readme", "test", ".rs", ".json", "co", "e", "package json", "zzqqxxyyzz", ""] {
        asked.push(("plain", shown(words), ask(words)));
    }
    let mut filter = |label: &str, words: &str, filters: Vec<Filter>| {
        asked.push(("filter", label.to_owned(), Question { filters, ..ask(words) }));
    };
    filter("ext:rs", "", vec![ending(&["rs"])]);
    filter("ext:rs, looked for as a word first", ".rs", vec![ending(&["rs"])]);
    filter("ext:mp3;flac", "", vec![ending(&["mp3", "flac"])]);
    filter("test ext:rs", "test", vec![ending(&["rs"])]);
    filter("only folders", "", vec![Filter::Kind(Kind::Folder)]);
    filter("e, only folders", "e", vec![Filter::Kind(Kind::Folder)]);
    filter("over 100 MB", "", vec![Filter::Over(100 * MB)]);
    filter("e, over 100 MB", "e", vec![Filter::Over(100 * MB)]);
    filter("changed today", "", vec![today.clone()]);
    filter("e, changed today", "e", vec![today.clone()]);
    filter("changed in the last 7 days", "", vec![week]);

    for words in ["readme", "e", ""] {
        for (label, order) in orders {
            asked.push(("order", format!("{} by {label}", shown(words)), Question { order, ..ask(words) }));
        }
    }
    for (label, order) in orders {
        let question = Question { order, most: usize::MAX, ..ask("e") };
        asked.push(("order of every match", format!("e by {label}"), question));
    }

    let counts = folder_counts(tree);
    let path_of = |(_, number): (usize, usize)| tree.path(tree.place(number));
    let mut scopes: Vec<(String, Vec<Vec<u8>>)> = Vec::new();
    if let Some(largest) = counts.iter().max() {
        scopes.push(("the largest folder".to_owned(), vec![path_of(*largest)]));
    }
    for (label, share) in [("a tenth", 10), ("a hundredth", 100), ("a thousandth", 1000)] {
        if let Some(folder) = nearest(&counts, tree.len() / share, &[]) {
            scopes.push((format!("{label} of the index"), vec![path_of(folder)]));
            if share == 10 {
                scopes.push((format!("{label}, typed in another case"), vec![flipped(&path_of(folder))]));
            }
        }
    }
    let mut five = Vec::new();
    while five.len() < 5
        && let Some(folder) = nearest(&counts, tree.len() / 50, &five)
    {
        five.push(folder);
    }
    scopes.push((format!("{} folders of about a fiftieth each", five.len()), five.into_iter().map(path_of).collect()));
    for (scope, folders) in scopes {
        for words in ["e", "readme", ""] {
            let question = Question { folders: folders.clone(), ..ask(words) };
            asked.push(("below", format!("{}, below {scope}", shown(words)), question));
        }
        let question = Question { folders, filters: vec![ending(&["rs"])], ..ask("") };
        asked.push(("below", format!("ext:rs, below {scope}"), question));
    }

    if let Some(folder) = judged {
        let scoped = |words: &str| Question { folders: vec![folder.clone()], order: Order::Name, ..ask(words) };
        for words in ["e", "readme", "zzqqxxyyzz", ""] {
            asked.push(("judged", shown(words), scoped(words)));
        }
        let mut filter = |label: &str, filters| {
            asked.push(("judged", label.to_owned(), Question { filters, ..scoped("") }));
        };
        filter("ext:rs", vec![ending(&["rs"])]);
        filter("ext:mp3;flac", vec![ending(&["mp3", "flac"])]);
        filter("only folders", vec![Filter::Kind(Kind::Folder)]);
        filter("over 100 MB", vec![Filter::Over(100 * MB)]);
        filter("changed today", vec![today]);
        for (label, order) in &orders[1..] {
            asked.push(("judged", format!("e by {label}"), Question { order: *order, ..scoped("e") }));
        }
    }
    asked
}

/// The answer as a client would want it: the count and the first rows with their paths.
fn answer(tree: &Tree, question: &Question) -> (usize, Vec<(Vec<u8>, Entry)>) {
    let found = fast(tree, question);
    // For an order of every match the places are the answer; a page of rows is built from them.
    let rows = found.places.iter().take(FIRST);
    let rows = rows.map(|place| (tree.path(*place), tree.list[place.0].entry(place.1)));
    (found.total, rows.collect())
}

fn milliseconds(mut work: impl FnMut()) -> Vec<f64> {
    work(); // Not counted.
    (0..SAMPLES)
        .map(|_| {
            let begin = Instant::now();
            work();
            (begin.elapsed().as_secs_f64() * 1e6).round() / 1e3
        })
        .collect()
}

fn figures(samples: Vec<f64>, searched: usize) -> Value {
    let mut sorted = samples.clone();
    sorted.sort_by(f64::total_cmp);
    let median = (sorted[SAMPLES / 2 - 1] + sorted[SAMPLES / 2]) / 2.0;
    let round = |x: f64| (x * 1e3).round() / 1e3;
    json!({"searched": searched, "median_ms": round(median), "min_ms": sorted[0], "max_ms": sorted[SAMPLES - 1],
        "ms_per_million_searched": round(median * 1e6 / searched.max(1) as f64), "samples_ms": samples})
}

fn measure(index: &str, tree_name: &str, judged: Option<&str>, results: Option<&str>) -> Outcome<()> {
    if results.is_some_and(|file| Path::new(file).exists()) {
        return Err("the results are there already; nothing is overwritten".into());
    }
    let saved = load(index)?;
    let rows = saved.entries;
    let tree = Tree::new(&rows, Limits::USUAL);
    check_tree(&tree, &rows)?;
    let judged = match judged {
        None => None,
        Some(file) => {
            // A full path; it is below the root of this index, or it is not asked here.
            let text = fs::read_to_string(file)?;
            let below = Path::new(text.trim()).strip_prefix(&saved.root).ok().and_then(path::to_bytes);
            below.filter(|below| !below.is_empty())
        }
    };
    let asked = questions(&tree, saved.taken_at, judged);
    let wrong: Vec<_> = asked.iter().filter(|(_, _, question)| !is_right(&tree, &rows, question)).collect();
    if !wrong.is_empty() {
        for (group, label, _) in wrong {
            eprintln!("differs from the naive answer: {group}: {label}");
        }
        return Err("no figure is reported".into());
    }
    println!("{} questions, each with the naive way's rows", asked.len());
    drop(rows);
    let Some(results) = results else {
        println!("nothing is timed without --results");
        return Ok(());
    };

    let mut out = Vec::new();
    for (group, label, question) in &asked {
        let found = fast(&tree, question);
        let samples = milliseconds(|| {
            black_box(answer(&tree, black_box(question)));
        });
        let mut figure = figures(samples, found.searched);
        figure["group"] = json!(group);
        figure["question"] = json!(label);
        figure["total"] = json!(found.total);
        println!("{group:<20} {label:<60} {:>8} of {:>8} {} ms", found.total, found.searched, figure["median_ms"]);
        out.push(figure);
    }

    // Finding where a folder ends, by itself: the largest one costs the most to walk.
    let counts = folder_counts(&tree);
    let mut ends = Vec::new();
    if let Some((below, number)) = counts.iter().max().copied() {
        let place = tree.place(number);
        let folder = tree.path(place);
        for (label, samples) in [
            ("walking the depths", milliseconds(|| _ = black_box(tree.end_by_walking(black_box(place))))),
            ("a binary search", milliseconds(|| _ = black_box(tree.end_by_searching(black_box(place), &folder)))),
        ] {
            let mut figure = figures(samples, below);
            figure["way"] = json!(label);
            ends.push(figure);
        }
    }
    let result = json!({"experiment": "E1", "tree": tree_name, "entries": tree.len(), "blocks": tree.list.len(),
        "threads": rayon::current_num_threads(), "saved_index_taken_at": saved.taken_at, "rows_built": FIRST,
        "naive_matcher": "the same rows for every question here", "bytes_added_per_entry": 0,
        "questions": out, "end_of_the_largest_folder": ends});
    fs::write(results, serde_json::to_string_pretty(&result)? + "\n")?;
    Ok(())
}

fn folders(index: &str, out: &str) -> Outcome<()> {
    let folder = std::path::absolute(out)?;
    if folder.ancestors().any(|above| above.join(".git").exists()) {
        return Err("that file would hold names of the disk, and this is inside a repository".into());
    }
    let saved = load(index)?;
    let tree = Tree::new(&saved.entries, Limits::USUAL);
    let mut counts = folder_counts(&tree);
    counts.sort_unstable_by(|a, b| b.cmp(a));
    let large = counts.into_iter().take_while(|(below, _)| *below >= 100_000);
    let line = |(below, number): (usize, usize)| {
        let path = saved.root.join(path::to_os(tree.path(tree.place(number))));
        format!("{below}\t{}\n", path.display())
    };
    fs::write(out, large.map(line).collect::<String>())?;
    Ok(())
}

fn main() -> Outcome<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| {
        let at = arguments.iter().position(|a| a == name)?;
        arguments.get(at + 1).map(String::as_str)
    };
    let need = |name: &str| option(name).ok_or(format!("{name} is missing"));
    match arguments.first().map(String::as_str) {
        Some("check") => made_up::check(),
        Some("folders") => folders(need("--index")?, need("--out")?),
        Some("measure") => measure(need("--index")?, need("--tree")?, option("--judged"), option("--results")),
        _ => Err("check, folders or measure".into()),
    }
}
