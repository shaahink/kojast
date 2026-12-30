//! The second experiment (W24a): one part of it for each run, and one record for each
//! part. Counts, sizes and times only; no name of a tree is printed or recorded.
//!
//! `part WHAT WORK RECORD [KEY=NUMBER]...`: `WORK` is a folder with the files of
//! `prepare`; the environment variable `FACTS` holds what the script knows of the run.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Write as _};
use std::path::Path;
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kojast::{Entry, Kind};

use crate::ask::Ask;
use crate::block::Columns;
use crate::blocks::{Blocks, Named};
use crate::held::{self, Alone, Fixed16, Index, System};
use crate::measure::{folder_with, mixed};
use crate::path;
use crate::pool::Way;
use crate::pool::own::Pool;
use crate::random::Random;
use crate::scan::{Listing, Reader};

/// What a run is told, with what holds if it is not told.
struct Told(HashMap<String, usize>);

impl Told {
    fn get(&self, key: &str, usual: usize) -> usize {
        self.0.get(key).copied().unwrap_or(usual)
    }
}

#[derive(Default)]
struct Record {
    metrics: Vec<(String, String, &'static str, Vec<f64>)>,
    texts: Vec<(String, String)>,
    subjects: Vec<(String, usize)>,
}

impl Record {
    fn add(&mut self, name: &str, subject: &str, unit: &'static str, sample: f64) {
        let known = |m: &&mut (String, String, _, _)| m.0 == name && m.1 == subject;
        match self.metrics.iter_mut().find(known) {
            Some(metric) => metric.3.push(sample),
            None => {
                let new = (name.into(), subject.into(), unit, vec![sample]);
                self.metrics.push(new);
            }
        }
    }

    fn time(&mut self, name: &str, subject: &str, time: Duration) {
        self.add(name, subject, "ms", time.as_secs_f64() * 1000.0);
    }

    fn entries(&mut self, subject: &str, entries: usize) {
        if !self.subjects.iter().any(|(known, _)| known == subject) {
            self.subjects.push((subject.into(), entries));
        }
    }

    /// The form of the records of W21: `schema` 1, sizes in bytes, `p95` and `p99` only
    /// with at least 100 samples.
    fn finish(&self, file: &Path, started: &str, tree: &Reader, told: &Told, command: &str) {
        let facts = std::env::var("FACTS").unwrap_or_default();
        let mut text = String::from("{\"schema\": 1,\n");
        if !facts.is_empty() {
            writeln!(text, " {facts},").unwrap();
        }
        let mut told: Vec<_> = told.0.iter().map(|(k, v)| format!("\"{k}={v}\"")).collect();
        told.sort();
        writeln!(
            text,
            " \"part\": {}, \"arguments\": [{}],",
            quoted(command),
            told.join(", ")
        )
        .unwrap();
        writeln!(text, " \"entries\": {},", tree.entries).unwrap();
        writeln!(
            text,
            " \"started\": {}, \"ended\": {},",
            quoted(started),
            quoted(&now())
        )
        .unwrap();
        let pairs: Vec<String> = self
            .texts
            .iter()
            .map(|(name, value)| format!("{}: {}", quoted(name), quoted(value)))
            .collect();
        writeln!(text, " \"questions\": {{{}}},", pairs.join(", ")).unwrap();
        let subjects: Vec<String> = self
            .subjects
            .iter()
            .map(|(name, entries)| format!("{}: {{\"entries\": {entries}}}", quoted(name)))
            .collect();
        writeln!(text, " \"subjects\": {{{}}},", subjects.join(", ")).unwrap();
        text.push_str(" \"metrics\": [\n");
        for (i, (name, subject, unit, samples)) in self.metrics.iter().enumerate() {
            let mut sorted = samples.clone();
            sorted.sort_unstable_by(f64::total_cmp);
            let n = sorted.len();
            let median = (sorted[(n - 1) / 2] + sorted[n / 2]) / 2.0;
            write!(
                text,
                "  {{\"name\": {}, \"subject\": {}, \"unit\": \"{unit}\", \"n\": {n}, \"median\": {}, \"min\": {}, \"max\": {}",
                quoted(name), quoted(subject), number(median), number(sorted[0]), number(sorted[n - 1])
            )
            .unwrap();
            let mut slowest = String::new();
            if n >= 100 {
                let rank = |part: f64| number(sorted[(part * n as f64).ceil() as usize - 1]);
                write!(text, ", \"p95\": {}, \"p99\": {}", rank(0.95), rank(0.99)).unwrap();
                slowest = format!(", slowest 1% {}", rank(0.99));
            }
            let samples: Vec<String> = samples.iter().map(|s| number(*s)).collect();
            let comma = if i + 1 < self.metrics.len() { "," } else { "" };
            writeln!(text, ", \"samples\": [{}]}}{comma}", samples.join(", ")).unwrap();
            println!(
                "  {name}, {subject}: {} {unit} (n {n}, {} to {}{slowest})",
                number(median),
                number(sorted[0]),
                number(sorted[n - 1])
            );
        }
        text.push_str(" ]}\n");
        // Never over a record that is there.
        let new = OpenOptions::new().write(true).create_new(true).open(file);
        let mut new = new.expect("make a record that is not there yet");
        new.write_all(text.as_bytes()).expect("write the record");
    }
}

fn number(value: f64) -> String {
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' | '\\' => out.extend(['\\', letter]),
            letter if letter < ' ' => write!(out, "\\u{:04x}", letter as u32).unwrap(),
            letter => out.push(letter),
        }
    }
    out + "\""
}

fn now() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let seconds = since.expect("after 1970").as_secs();
    // The day of the calendar from the number of days (H. Hinnant's way).
    let z = seconds / 86_400 + 719_468;
    let (era, day) = (z / 146_097, z % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (day, month) = (day - (153 * month + 2) / 5 + 1, month % 12 + 1);
    let month = (month + 1) % 12 + 1;
    let year = year + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}+0000")
}

/// From `scan` the same entries in path order, and `rounds` times so many mixed changes.
pub fn prepare(work: &Path, rounds: usize, changes: usize) {
    held::sort(&work.join("scan"), &work.join("sorted"));
    if rounds == 0 {
        return;
    }
    let mut map = Index::new("map");
    map.fill("sorted", Reader::open(&work.join("sorted")));
    let Index::Map(mut model) = map else {
        unreachable!()
    };
    let file = File::create(work.join("changes")).expect("make the file");
    let mut file = BufWriter::new(file);
    let mut random = Random(17);
    for _ in 0..rounds {
        let changes = mixed(&mut model, &mut random, changes).0;
        held::write_changes(&mut file, &changes);
    }
    println!(
        "  {rounds} times {changes} changes; {} entries after them",
        model.0.entries.len()
    );
}

pub fn part(what: &str, work: &Path, file: &Path, told: &[&str]) {
    let started = now();
    let told = told.iter().map(|pair| {
        let (key, value) = pair.split_once('=').expect("KEY=NUMBER");
        (key.to_string(), value.parse().expect("KEY=NUMBER"))
    });
    let told = Told(told.collect());
    let mut record = Record::default();
    match what {
        "fill" => fill(work, &told, &mut record),
        "questions" => questions(work, &told, &mut record),
        "changes-memory" => changes_memory(work, &told, &mut record),
        "changes-questions" => changes_questions(work, &told, &mut record),
        "threads" => threads(work, &told, &mut record),
        "listed-again" => listed_again(work, &told, &mut record),
        _ => panic!("no part is called {what}"),
    }
    let tree = Reader::open(&work.join("scan"));
    record.finish(file, &started, &tree, &told, what);
}

fn note(record: &mut Record, when: &str, subject: &str, held: &held::Held) {
    let each = |bytes: f64| bytes / held.entries as f64;
    let mut add =
        |name: &str, unit, value| record.add(&format!("{name}_{when}"), subject, unit, value);
    add("index_alone", "bytes", held.index as f64);
    add(
        "index_alone_per_entry",
        "bytes_per_entry",
        each(held.index as f64),
    );
    if held.structures > 0 {
        add(
            "structures_per_entry",
            "bytes_per_entry",
            each(held.structures as f64),
        );
    }
    if held.blocks > 0 {
        add("blocks", "count", held.blocks as f64);
    }
    add("entries", "count", held.entries as f64);
}

/// What the tree is like, so that a made-up one can be compared with the real one.
fn tree(work: &Path, record: &mut Record) {
    let (mut bytes, mut depths, mut folders, mut other, mut most) = (0, 0, 0, 0, 0);
    let scan = Reader::open(&work.join("scan"));
    let entries = scan.entries as f64;
    for Listing { folder, names } in scan {
        most = names.len().max(most);
        depths += names.len() * path::names(&folder).count();
        for (name, entry) in &names {
            bytes += name.len();
            folders += usize::from(entry.kind == Kind::Folder);
            other += usize::from(!name.is_ascii());
        }
    }
    let mut add = |name: &str, unit, value: f64| record.add(name, "tree", unit, value);
    add("folders", "count", folders as f64);
    add("names_not_ascii", "count", other as f64);
    add("most_names_in_a_folder", "count", most as f64);
    add("name_length", "bytes_per_entry", bytes as f64 / entries);
    add("folders_above_an_entry", "count", depths as f64 / entries);
}

/// Points 1, 3 and 4: each index alone in a process, filled in each way, then packed, then
/// asked twenty questions.
fn fill(work: &Path, told: &Told, record: &mut Record) {
    tree(work, record);
    let mut system = System::new();
    let mut all = vec![
        ("nothing", "by name"),
        ("blocks", "sorted"),
        ("blocks", "by name"),
        ("blocks", "by listing"),
        ("one buffer of 16 KB", "by name"),
        ("one buffer of 16 KB", "by listing"),
        ("one buffer of 8 KB", "by listing"),
    ];
    if told.get("map", 1) == 1 {
        all.extend([("map", "sorted"), ("map", "by name")]);
    }
    let repeats = told.get("repeats", 3);
    for turn in 0..repeats {
        for i in 0..all.len() {
            let (what, how) = all[(i + turn) % all.len()];
            let subject = format!("{what}, {how}");
            let mut alone = Alone::start(what, how, work, &mut system);
            let held = alone.tell("fill", &mut system);
            record.entries(&subject, held.entries);
            record.add("fill_time", &subject, "s", held.seconds);
            note(record, "filled", &subject, &held);
            if what == "nothing" {
                alone.stop(&mut system);
                continue;
            }
            if what != "map" {
                let held = alone.tell("pack", &mut system);
                record.add("pack_time", &subject, "s", held.seconds);
                note(record, "packed", &subject, &held);
            }
            let held = alone.tell("ask", &mut system);
            note(record, "after_20_questions", &subject, &held);
            let most = alone.stop(&mut system);
            record.add("peak_of_the_process", &subject, "bytes", most as f64);
        }
    }
}

fn filled(what: &str, how: &str, work: &Path) -> Index {
    let mut index = Index::new(what);
    let name = if how == "sorted" { "sorted" } else { "scan" };
    index.fill(how, Reader::open(&work.join(name)));
    index
}

fn packed(what: &str, work: &Path) -> Index {
    let mut index = filled(what, "by listing", work);
    index.pack();
    index
}

fn blocks_of(index: Index) -> Blocks {
    match index {
        Index::Blocks(blocks) => blocks,
        _ => unreachable!("asked for blocks"),
    }
}

/// The questions of the first experiment, and one for a common ending. Which file name and
/// which folder are asked for is said nowhere.
fn asks(blocks: &Blocks, told: &Told, record: &mut Record) -> Vec<(&'static str, Ask)> {
    let entries = blocks.len();
    let mut random = Random(17);
    let mut exact = None;
    for attempt in 0..100_000 {
        let block = random.pick(&blocks.list);
        let path = block.path(random.below(block.len()));
        let Ok(name) = std::str::from_utf8(path::name(&path)) else {
            continue;
        };
        // On a tree with few such names, one of any letters.
        let is_plain =
            attempt > 1000 || name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.');
        let is_usable = is_plain && name.len() >= 8 && !name.contains([' ', '"']);
        if is_usable && blocks.answer(&Ask::text(name)).total <= 10 {
            exact = Some(Ask::text(name));
            break;
        }
    }
    let exact = exact.expect("some name is rare");
    let endings = [
        ".js", ".ts", ".dll", ".txt", ".h", ".py", ".so", ".rs", ".json", ".c",
    ];
    let ending = endings
        .into_iter()
        .max_by_key(|ending| blocks.answer(&Ask::text(ending)).total)
        .expect("there are some");
    let (folder, _) = folder_with((entries / 10).min(100_000), blocks);
    let (none, letter) = if told.get("non_latin", 0) == 1 {
        ("\u{444}\u{444}\u{449}\u{449}\u{444}", "\u{434}")
    } else {
        ("zqxjkvbw", "e")
    };
    for (name, text) in [("no_match", none), ("e", letter), ("ending", ending)] {
        record.texts.push((name.into(), text.into()));
    }
    let by_size = |ask: Ask| Ask {
        by_size: true,
        ..ask
    };
    let below = Ask {
        below: folder,
        ..Ask::text("")
    };
    vec![
        ("no_match", Ask::text(none)),
        ("e", Ask::text(letter)),
        ("e_by_size", by_size(Ask::text(letter))),
        ("ending", Ask::text(ending)),
        ("exact_file_name", exact),
        ("package_json", Ask::text("package json")),
        ("below_a_folder", below),
        ("largest", by_size(Ask::text(""))),
    ]
}

/// Each question to each index in turn, the first one another each time. The map, which is
/// far slower, only in every `map_every`th round. All answers are compared once.
fn ask_all(
    record: &mut Record,
    when: &str,
    all: &[(String, Index)],
    asks: &[(&str, Ask)],
    rounds: usize,
    map_every: usize,
) {
    for (name, ask) in asks {
        let expected = all[0].1.answer(ask);
        for (subject, index) in &all[1..] {
            assert!(index.answer(ask) == expected, "MISMATCH: {name}, {subject}");
        }
        record.add(
            &format!("matches_{name}{when}"),
            "all",
            "count",
            expected.total as f64,
        );
    }
    for round in 0..rounds {
        for (name, ask) in asks {
            for i in 0..all.len() {
                let (subject, index) = &all[(i + round) % all.len()];
                if matches!(index, Index::Map(_)) && round % map_every != 0 {
                    continue;
                }
                let start = Instant::now();
                std::hint::black_box(index.answer(ask));
                record.time(&format!("question_{name}{when}"), subject, start.elapsed());
            }
        }
    }
}

/// Gate A's other number: every standard question, median and slowest 1%.
fn questions(work: &Path, told: &Told, record: &mut Record) {
    let (rounds, map_every) = (told.get("rounds", 101), told.get("map_every", 5));
    let mut all: Vec<(String, Index)> = Vec::new();
    let mut add = |subject: &str, index: Index| {
        record.entries(subject, index.len());
        all.push((subject.into(), index));
    };
    if told.get("map", 1) == 1 {
        add("map", filled("map", "sorted", work));
    }
    add("blocks, packed", packed("blocks", work));
    if told.get("few", 0) == 0 {
        add("blocks, sorted", filled("blocks", "sorted", work));
        add("blocks, by name", filled("blocks", "by name", work));
        add(
            "one buffer of 8 KB, packed",
            packed("one buffer of 8 KB", work),
        );
    }
    add(
        "one buffer of 16 KB, packed",
        packed("one buffer of 16 KB", work),
    );
    // The same blocks, not a copy: only who searches them differs.
    let shared = blocks_of(
        match &all.iter().find(|(s, _)| s == "blocks, packed").unwrap().1 {
            Index::Blocks(blocks) => Index::Blocks(blocks.clone()),
            _ => unreachable!(),
        },
    );
    let mut one = shared.clone();
    one.parallel = false;
    all.push(("blocks, packed, one thread".into(), Index::Blocks(one)));
    let asks = asks(&shared, told, record);
    ask_all(record, "", &all, &asks, rounds, map_every);
}

/// After how many rounds of changes there is a look: 100,000, 500,000 and two million if a
/// round has 100,000.
const LOOKS: [usize; 3] = [1, 5, 20];

/// Point 2, memory: each index alone, filled by listing and packed, then changed.
fn changes_memory(work: &Path, told: &Told, record: &mut Record) {
    let count = told.get("changes", 100_000);
    let mut system = System::new();
    let all = ["blocks", "one buffer of 16 KB", "one buffer of 8 KB", "map"];
    for turn in 0..told.get("repeats", 3) {
        for i in 0..all.len() {
            let what = all[(i + turn) % all.len()];
            let mut alone = Alone::start(what, "by listing", work, &mut system);
            alone.tell("fill", &mut system);
            let held = alone.tell("pack", &mut system);
            record.entries(what, held.entries);
            note(record, "before_changes", what, &held);
            for round in 1..=LOOKS[2] {
                let held = alone.tell(&format!("change {count}"), &mut system);
                record.add("round_of_changes", what, "ms", held.seconds * 1000.0);
                if LOOKS.contains(&round) {
                    note(
                        record,
                        &format!("after_{}_changes", round * count),
                        what,
                        &held,
                    );
                }
            }
            if what != "map" {
                let held = alone.tell("pack", &mut system);
                record.add("pack_time_after_changes", what, "s", held.seconds);
                note(record, "packed_after_changes", what, &held);
            }
            alone.stop(&mut system);
        }
    }
}

/// Point 2, questions: all in one process and in turn.
fn changes_questions(work: &Path, told: &Told, record: &mut Record) {
    let count = told.get("changes", 100_000);
    let (rounds, map_every) = (told.get("rounds", 101), told.get("map_every", 5));
    let mut all: Vec<(String, Index)> =
        ["map", "blocks", "one buffer of 16 KB", "one buffer of 8 KB"]
            .into_iter()
            .map(|what| (what.to_string(), packed(what, work)))
            .collect();
    let Index::Blocks(blocks) = &all[1].1 else {
        unreachable!()
    };
    let mut asks = asks(blocks, told, record);
    asks.retain(|(name, _)| ["no_match", "e", "e_by_size"].contains(name));
    ask_all(record, "_before_changes", &all, &asks, rounds, map_every);
    let mut file = BufReader::new(File::open(work.join("changes")).expect("prepared"));
    for round in 1..=LOOKS[2] {
        for _ in 0..count {
            let change = held::read_change(&mut file);
            all.iter_mut().for_each(|(_, index)| index.apply(&change));
        }
        if LOOKS.contains(&round) {
            let entries = all[0].1.len();
            assert!(
                all.iter().all(|(_, index)| index.len() == entries),
                "MISMATCH"
            );
            let when = format!("_after_{}_changes", round * count);
            ask_all(record, &when, &all, &asks, rounds, map_every);
        }
    }
}

/// Point 5: one question on several threads in four ways, with one client and with eight
/// that ask in the same moment. Between questions it is still for 2 ms, as a client is.
fn threads(work: &Path, told: &Told, record: &mut Record) {
    let processors = thread::available_parallelism().map_or(1, |n| n.get());
    let blocks = blocks_of(packed("blocks", work));
    record.entries("blocks, packed", blocks.len());
    let mut asks = asks(&blocks, told, record);
    asks.retain(|(name, _)| ["no_match", "e", "e_by_size"].contains(name));
    let blocks = Arc::new(blocks);
    let ways = [
        ("rayon", Way::Rayon),
        (
            "our own pool",
            Way::Own(Pool::new(processors).expect("start threads")),
        ),
        ("started for each question", Way::Started(processors)),
        ("one thread", Way::One),
    ];
    for (name, ask) in &asks {
        let expected = blocks.answer(ask);
        for (subject, way) in &ways {
            assert!(
                blocks.answer_by(ask, way) == expected,
                "MISMATCH: {name}, {subject}"
            );
        }
    }
    let samples = told.get("samples", 400);
    for clients in [1, 8] {
        let barrier = Barrier::new(clients);
        let times = Mutex::new(Vec::new());
        thread::scope(|scope| {
            for _ in 0..clients {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    for round in 0..samples.div_ceil(clients) {
                        for (name, ask) in &asks {
                            for i in 0..ways.len() {
                                let (subject, way) = &ways[(i + round) % ways.len()];
                                thread::sleep(Duration::from_millis(2));
                                barrier.wait();
                                let start = Instant::now();
                                std::hint::black_box(blocks.answer_by(ask, way));
                                mine.push((*name, *subject, start.elapsed()));
                            }
                        }
                    }
                    times.lock().expect("no client panicked").extend(mine);
                });
            }
        });
        let suffix = if clients == 1 {
            "one_client"
        } else {
            "eight_clients"
        };
        for (name, subject, time) in times.into_inner().expect("no client panicked") {
            record.time(&format!("question_{name}_{suffix}"), subject, time);
        }
    }
}

const FOLDER: &[u8] = b"listed again by the experiment";

/// A folder with `children` names, every hundredth a folder with ten files in it.
fn large_folder(children: usize) -> Named {
    let mut random = Random(6);
    (0..children)
        .map(|i| {
            let kind = if i % 100 == 0 {
                Kind::Folder
            } else {
                Kind::File
            };
            let entry = Entry {
                kind,
                size: (kind == Kind::File).then_some(random.next() % 1_000_000),
                modified: 1_800_000_000,
            };
            (
                format!("Child {i:05} {:x}.txt", random.next() >> 40).into_bytes(),
                entry,
            )
        })
        .collect()
}

/// Point 6. A snapshot is held during each listing, so that a block that was written
/// again is another one after it, and can be counted.
fn listed_again(work: &Path, told: &Told, record: &mut Record) {
    let children = told.get("children", 10_000);
    let listing = large_folder(children);
    // One in a hundred edited, one in a thousand gone and as many new.
    let mut other = listing.clone();
    other
        .iter_mut()
        .skip(7)
        .step_by(100)
        .for_each(|(_, entry)| entry.modified += 1);
    for i in (0..children / 1000 * 1000).step_by(1000) {
        other[i + 1].0.extend(b" new");
    }
    let mut old = blocks_of(packed("blocks", work));
    let mut new = old.clone();
    let mut fixed = match packed("one buffer of 16 KB", work) {
        Index::Fixed16(blocks) => blocks,
        _ => unreachable!(),
    };
    let mut model = match filled("map", "sorted", work) {
        Index::Map(model) => model,
        _ => unreachable!(),
    };
    record.entries("all", old.len());
    let folder = Entry {
        kind: Kind::Folder,
        size: None,
        modified: 1_800_000_000,
    };
    old.put(FOLDER, folder);
    new.put(FOLDER, folder);
    fixed.put(FOLDER, folder);
    model.put(crate::model::to_path(FOLDER), folder);
    let mut list =
        |record: &mut Record, name: &str, folder: &[u8], names: &Named, is_slow_too: bool| {
            if is_slow_too {
                list_one(
                    record,
                    name,
                    "blocks, name by name",
                    &mut old,
                    |b: &mut Blocks| b.list_again(folder, names),
                );
            }
            list_one(record, name, "blocks, one change", &mut new, |b| {
                _ = b.set_children(folder, names.clone())
            });
            list_one(
                record,
                name,
                "one buffer of 16 KB, one change",
                &mut fixed,
                |b: &mut Fixed16| _ = b.set_children(folder, names.clone()),
            );
            let start = Instant::now();
            model.reconcile(folder, names);
            record.time(&format!("{name}_time"), "map", start.elapsed());
        };
    list(record, "large_folder_first_time", FOLDER, &listing, true);
    for (name, _) in listing.iter().step_by(100) {
        let below = path::join(FOLDER, name);
        list(
            record,
            "ten_files_first_time",
            &below,
            &large_folder(10)[1..].to_vec(),
            true,
        );
    }
    // The first way compares every name with every name, so it is asked less often.
    for turn in 0..told.get("rounds", 101) {
        let is_slow_too = turn % told.get("slow_every", 20) == 0;
        list(
            record,
            "large_folder_unchanged",
            FOLDER,
            &listing,
            is_slow_too,
        );
    }
    for turn in 0..told.get("rounds", 101) {
        // Both ways in turn, and the slow one an even number of times.
        let is_slow_too = turn % told.get("slow_every", 20) < 2;
        let names = if turn % 2 == 0 { &other } else { &listing };
        list(
            record,
            "large_folder_a_little_changed",
            FOLDER,
            names,
            is_slow_too,
        );
    }
    drop(list);
    assert_eq!(
        new.len(),
        model.0.entries.len(),
        "MISMATCH: how many entries"
    );
    assert_eq!(
        fixed.len(),
        model.0.entries.len(),
        "MISMATCH: how many entries"
    );
    // The whole tree listed again with nothing changed, as after lost events. The folder
    // above is not in the scan, so it goes with the listing of the root first.
    model.remove(&crate::model::to_path(FOLDER));
    old.remove(FOLDER);
    new.remove(FOLDER);
    fixed.remove(FOLDER);
    let scan = || Reader::open(&work.join("scan"));
    whole(record, "blocks, name by name", &mut old, scan(), |b, l| {
        b.list_again(&l.folder, &l.names)
    });
    whole(record, "blocks, one change", &mut new, scan(), |b, l| {
        _ = b.set_children(&l.folder, l.names)
    });
    whole(
        record,
        "one buffer of 16 KB, one change",
        &mut fixed,
        scan(),
        |b, l| _ = b.set_children(&l.folder, l.names),
    );
    let mut spent = Duration::ZERO;
    for listing in scan() {
        let start = Instant::now();
        model.reconcile(&listing.folder, &listing.names);
        spent += start.elapsed();
    }
    record.add("whole_tree_unchanged_time", "map", "s", spent.as_secs_f64());
}

type Of<B> = crate::blocks::BlocksOf<B>;

fn rewritten<B>(before: &Of<B>, after: &Of<B>) -> usize {
    let known: std::collections::HashSet<_> = before.list.iter().map(Arc::as_ptr).collect();
    after
        .list
        .iter()
        .filter(|block| !known.contains(&Arc::as_ptr(block)))
        .count()
}

fn list_one<B: crate::block::Store>(
    record: &mut Record,
    name: &str,
    subject: &str,
    blocks: &mut Of<B>,
    list: impl FnOnce(&mut Of<B>),
) {
    let snapshot = blocks.clone();
    let start = Instant::now();
    list(blocks);
    record.time(&format!("{name}_time"), subject, start.elapsed());
    let count = rewritten(&snapshot, blocks) as f64;
    record.add(&format!("{name}_blocks_rewritten"), subject, "count", count);
}

fn whole<B: crate::block::Store>(
    record: &mut Record,
    subject: &str,
    blocks: &mut Of<B>,
    scan: Reader,
    mut list: impl FnMut(&mut Of<B>, crate::scan::Listing),
) {
    let snapshot = blocks.clone();
    let mut spent = Duration::ZERO;
    for listing in scan {
        let start = Instant::now();
        list(blocks, listing);
        spent += start.elapsed();
    }
    record.add(
        "whole_tree_unchanged_time",
        subject,
        "s",
        spent.as_secs_f64(),
    );
    let count = rewritten(&snapshot, blocks) as f64;
    record.add(
        "whole_tree_unchanged_blocks_rewritten",
        subject,
        "count",
        count,
    );
}
