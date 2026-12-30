//! Sizes and times on a real tree. Prints counts, sizes and times; no name or path of
//! the tree is printed or written anywhere, and the root only if it is a whole drive or
//! a folder directly in one.

use std::collections::HashSet;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use kojast::{Entry, Kind};

use crate::ask::{Answer, Ask, Row};
use crate::block::Columns;
use crate::blocks::{BLOCK_MAX, Blocks};
use crate::change::Change;
use crate::check;
use crate::delta::Delta;
use crate::hold::Holder;
use crate::model::{Model, bytes, to_path};
use crate::path;
use crate::random::Random;
use crate::tried;

const CHANGES: usize = 100_000;
const MOVED: usize = 100_000;

/// Median, least and greatest.
pub type Times = (Duration, Duration, Duration);

/// Runs `f` twice for nothing and then `runs` times (only once if `runs` is 1).
pub fn times<T>(runs: usize, mut f: impl FnMut() -> T) -> Times {
    if runs > 1 {
        for _ in 0..2 {
            std::hint::black_box(f());
        }
    }
    let all = (0..runs).map(|_| timed(&mut f).0).collect();
    median(all)
}

fn median(mut all: Vec<Duration>) -> Times {
    all.sort_unstable();
    (all[all.len() / 2], all[0], all[all.len() - 1])
}

fn timed<T>(f: impl FnOnce() -> T) -> (Duration, T) {
    let start = Instant::now();
    let value = std::hint::black_box(f());
    (start.elapsed(), value)
}

pub fn millis((median, least, most): Times) -> String {
    format!("{:>6.2} ({:.2} to {:.2})", ms(median), ms(least), ms(most))
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

pub fn powershell(script: &str) -> String {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output();
    let out = out.expect("start powershell");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn machine() {
    let facts = "
        $os = Get-CimInstance Win32_OperatingSystem; $cpu = Get-CimInstance Win32_Processor
        Add-Type -AssemblyName System.Windows.Forms
        $power = [System.Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus
        $admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')
        \"started         $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz')\"
        \"windows         build $($os.BuildNumber)\"
        \"cpu             $($cpu.Name.Trim()), $($cpu.NumberOfCores) cores, $($cpu.NumberOfLogicalProcessors) threads, $($cpu.LoadPercentage)% busy now\"
        \"ram             $([math]::Round($os.TotalVisibleMemorySize / 1MB, 1)) GiB, $([math]::Round($os.FreePhysicalMemory / 1MB, 1)) GiB free\"
        \"power           $power\"
        \"elevated        $admin\"";
    println!("MACHINE\n{}", powershell(facts));
}

pub fn run(root: &Path) {
    println!("Compact live index, experiment W17 (`spikes/live-index`)\n");
    println!("Counts, sizes and times only. No name or path of the tree is in this file.");
    let shown = if root.components().count() <= 3 {
        root.display().to_string()
    } else {
        "(withheld)".into()
    };
    println!("command         live-index-spike measure {shown}\n");
    machine();

    let (walk_time, index) = timed(|| kojast::walk(root).expect("walk the root"));
    let mut model = Model(index);
    let entries = model.0.entries.len();
    let refused = model.0.refused.len();
    println!(
        "\nTHE TREE\n  walk {:.1} s (the product's `kojast::walk`), {entries} entries, {refused} folders refused, {} entries failed",
        walk_time.as_secs_f64(),
        model.0.failed.len()
    );
    let folders = model
        .0
        .entries
        .values()
        .filter(|entry| entry.kind == Kind::Folder)
        .count();
    let names = || model.0.entries.keys().map(|p| path::name(bytes(p)));
    let name_bytes: usize = names().map(<[u8]>::len).sum();
    let path_bytes: usize = model.0.entries.keys().map(|p| bytes(p).len()).sum();
    println!(
        "  {folders} folders; a name has {:.1} bytes, a path {:.1}; {} names are not ASCII",
        name_bytes as f64 / entries as f64,
        path_bytes as f64 / entries as f64,
        names().filter(|name| !name.is_ascii()).count()
    );

    let rows = |model: &Model| -> Blocks {
        Blocks::build(
            BLOCK_MAX,
            model.0.entries.iter().map(|(p, e)| (bytes(p), *e)),
        )
    };
    let build = times(5, || rows(&model));
    let mut blocks = rows(&model);
    println!(
        "\nBUILD the blocks from the walk's sorted map, one thread: {} ms",
        millis(build)
    );
    let mut delta = Delta::new(rows(&model));
    compare_all(&model, &blocks, &delta);

    let mut random = Random(17);
    let (folder, count) = folder_with(MOVED, &blocks);
    println!("  the folder asked about and moved has {count} entries below it");
    let asks = asks(&model, folder.clone(), &mut random);

    println!(
        "\nQUERIES, in ms: median of 21 after 2 for nothing (least to greatest). Whole answer: the total and"
    );
    println!(
        "the first 100 rows with their paths. `map` is the product's `kojast::search` on its map, except below"
    );
    println!("a folder, which is a range of the map. In turn, in this one process.");
    println!("\n  Nothing changed yet:");
    queries(&asks, &model, &blocks, &delta);
    let quick = times(21, || model.largest_without_full_sort());
    println!(
        "  the 100 largest on the map without sorting all: {} ms",
        millis(quick)
    );

    println!("\nA FOLDER MOVED with {count} entries below it, in ms");
    let to = b"moved by the experiment".to_vec();
    let there = Change::Rename(folder.clone(), to.clone());
    let back = Change::Rename(to.clone(), folder.clone());
    let mut all = Vec::new();
    for _ in 0..11 {
        all.push(timed(|| check::apply(&mut blocks, &there)).0);
        all.push(timed(|| check::apply(&mut blocks, &back)).0);
    }
    println!(
        "  as one change:  blocks {} (22 moves)",
        millis(median(all))
    );
    let (time, ()) = timed(|| delta.apply(&there));
    println!("                  delta  {:.1}", ms(time));
    let (time, ()) = timed(|| model.apply(&there));
    println!("                  map    {:.1}", ms(time));
    check::apply(&mut blocks, &there);
    compare_all(&model, &blocks, &delta);
    println!("  Queries after it (the delta holds what was moved):");
    let mut moved_asks = asks.clone();
    moved_asks
        .iter_mut()
        .filter(|(_, ask)| !ask.below.is_empty())
        .for_each(|(_, ask)| ask.below = to.clone());
    queries(&moved_asks, &model, &blocks, &delta);

    // As the product learns of a move: the old name is gone, a folder appeared, and its
    // listings bring everything below it one name at a time.
    let all = Ask {
        below: to.clone(),
        limit: 0,
        ..Ask::text("")
    };
    let mut listed = vec![Change::Remove(to.clone())];
    let place = blocks.find(&to).expect("it was moved there");
    listed.push(Change::Put(folder.clone(), blocks.row(place).entry));
    let new_path = |row: &Row| [&folder, &row.path[to.len()..]].concat();
    listed.extend(
        blocks
            .answer(&all)
            .rows
            .iter()
            .map(|row| Change::Put(new_path(row), row.entry)),
    );
    println!(
        "  as the product sees it, {} changes one by one (a removal, then a new name each):",
        listed.len()
    );
    let (time, ()) = timed(|| listed.iter().for_each(|change| model.apply(change)));
    println!("                  map    {:.1}", ms(time));
    let ask = Ask::text("e");
    blocks = with_questions("blocks", blocks, &listed, &ask, false);
    delta = Delta::new(rows(&model));
    drop(listed);
    compare_all(&model, &blocks, &delta);

    println!(
        "\n{CHANGES} MIXED CHANGES all over the tree: 45% edits, 25% new files, 17% files removed, 8% files"
    );
    println!(
        "renamed, 3% new folders, 1% small folders renamed, 1% small folders removed (seed 17). In ms."
    );
    let start_entries = model.0.entries.len();
    // For the processes that only hold an index, further down.
    let initial = blocks.clone();
    let (changes, time) = mixed(&mut model, &mut random, CHANGES);
    println!("  map    {:.0}", ms(time));
    let (time, ()) = timed(|| changes.iter().for_each(|change| delta.apply(change)));
    println!("  delta  {:.0}", ms(time));
    blocks = with_questions("blocks", blocks, &changes, &ask, false);
    let mut alone = initial.clone();
    let (time, ()) = timed(|| {
        changes
            .iter()
            .for_each(|change| check::apply(&mut alone, change))
    });
    println!(
        "  blocks {:.0} with nobody asking, {} entries before and {} after",
        ms(time),
        start_entries,
        alone.len()
    );
    drop(alone);
    compare_all(&model, &blocks, &delta);
    println!("  Queries with them in the index:");
    queries(&asks, &model, &blocks, &delta);

    println!("\nMERGE of the delta into a new base (only the variant `delta` has one), in ms");
    let (pause, ()) = timed(|| delta.begin_merge(BLOCK_MAX));
    let (rest, _) = timed(|| delta.finish_merge());
    println!(
        "  nothing else going on: {:.0}; of it {:.1} at the start holds up changes and questions",
        ms(pause + rest),
        ms(pause)
    );
    compare_all(&model, &blocks, &delta);
    // Again, with changes before it and during it.
    let (before, _) = mixed(&mut model, &mut random, CHANGES);
    before.iter().for_each(|change| delta.apply(change));
    let (during, _) = mixed(&mut model, &mut random, CHANGES);
    println!("  with {CHANGES} changes in the delta, and {CHANGES} more coming while it goes on:");
    delta = with_questions("delta", delta, &during, &ask, true);
    before
        .iter()
        .chain(&during)
        .for_each(|change| check::apply(&mut blocks, change));
    compare_all(&model, &blocks, &delta);
    println!("  Queries after it (what came during the merge is in the delta):");
    queries(&asks, &model, &blocks, &delta);
    drop((delta, blocks));

    tried::run(&initial);
    let mut rounds = vec![changes, before, during];
    while rounds.len() < 5 {
        rounds.push(mixed(&mut model, &mut random, CHANGES).0);
    }
    drop(model);
    memory(&["blocks", "delta", "map"], &initial, &rounds);
}

/// Only the size of the process that holds the blocks, over more changes.
pub fn run_memory(root: &Path, rounds: usize) {
    let mut model = Model(kojast::walk(root).expect("walk the root"));
    let initial = Blocks::build(
        BLOCK_MAX,
        model.0.entries.iter().map(|(p, e)| (bytes(p), *e)),
    );
    let mut random = Random(17);
    let rounds: Vec<_> = (0..rounds)
        .map(|_| mixed(&mut model, &mut random, CHANGES).0)
        .collect();
    drop(model);
    memory(&["blocks"], &initial, &rounds);
}

/// Something that takes changes and answers questions, behind a lock.
trait Live: Send {
    fn change(&mut self, change: &Change);
    /// For questions, asked without the lock if there can be a snapshot.
    fn snapshot(&self) -> Option<Blocks>;
    fn ask(&self, ask: &Ask) -> Answer;
    fn begin_merge(&mut self) {}
    fn is_merge_ready(&self) -> bool {
        false
    }
    fn finish_merge(&mut self) -> usize {
        0
    }
}

impl Live for Blocks {
    fn change(&mut self, change: &Change) {
        check::apply(self, change);
    }
    fn snapshot(&self) -> Option<Blocks> {
        Some(self.clone())
    }
    fn ask(&self, ask: &Ask) -> Answer {
        self.answer(ask)
    }
}

impl Live for Delta {
    fn change(&mut self, change: &Change) {
        self.apply(change);
    }
    fn snapshot(&self) -> Option<Blocks> {
        None
    }
    fn ask(&self, ask: &Ask) -> Answer {
        self.answer(ask)
    }
    fn begin_merge(&mut self) {
        Delta::begin_merge(self, BLOCK_MAX);
    }
    fn is_merge_ready(&self) -> bool {
        Delta::is_merge_ready(self)
    }
    fn finish_merge(&mut self) -> usize {
        Delta::finish_merge(self)
    }
}

/// Makes the changes, 100 at a time under the lock, while another thread asks the same
/// question again and again. With `merge`, a merge begins before the first change and
/// its result is taken when it is ready.
fn with_questions<T: Live>(what: &str, index: T, changes: &[Change], ask: &Ask, merge: bool) -> T {
    let index = Mutex::new(index);
    let lock = || index.lock().expect("no thread panicked");
    let is_done = AtomicBool::new(false);
    // The system's lock is not fair: without this, whoever makes the changes takes it
    // again before the asker wakes, and a question waits for all of them.
    let is_asker_waiting = AtomicBool::new(false);
    let lock_after_asker = || {
        while is_asker_waiting.load(Ordering::Acquire) {
            thread::yield_now();
        }
        lock()
    };
    let mut asked = Vec::new();
    let mut lines = Vec::new();
    thread::scope(|scope| {
        let asker = scope.spawn(|| {
            let mut asked = Vec::new();
            while !is_done.load(Ordering::Relaxed) {
                let (time, _) = timed(|| {
                    is_asker_waiting.store(true, Ordering::Release);
                    let index = lock();
                    is_asker_waiting.store(false, Ordering::Release);
                    match index.snapshot() {
                        Some(snapshot) => {
                            drop(index);
                            snapshot.answer(ask)
                        }
                        None => index.ask(ask),
                    }
                });
                asked.push(time);
                thread::sleep(Duration::from_millis(1));
            }
            asked
        });
        let start = Instant::now();
        let mut merging = merge;
        if merge {
            let mut index = lock();
            let (time, ()) = timed(|| index.begin_merge());
            lines.push(format!(
                "holds up everything at its start for {:.1}",
                ms(time)
            ));
        }
        let mut finish = |index: &mut T| {
            let taken = start.elapsed();
            let (time, again) = timed(|| index.finish_merge());
            lines.push(format!("new base ready and taken after {:.0}; {again} changes made again, which holds up everything for {:.1}", ms(taken), ms(time)));
        };
        for some in changes.chunks(100) {
            let mut index = lock_after_asker();
            some.iter().for_each(|change| index.change(change));
            if merging && index.is_merge_ready() {
                finish(&mut index);
                merging = false;
            }
        }
        let applied = start.elapsed();
        while merging {
            let mut index = lock();
            if index.is_merge_ready() {
                finish(&mut index);
                merging = false;
            }
            drop(index);
            thread::sleep(Duration::from_millis(1));
        }
        lines.push(format!(
            "all changes in after {:.0} with somebody asking all the time",
            ms(applied)
        ));
        is_done.store(true, Ordering::Relaxed);
        asked = asker.join().expect("the asker does not panic");
    });
    for line in lines {
        println!("  {what:<6} {line}");
    }
    let count = asked.len();
    if count > 0 {
        println!(
            "  {what:<6} `e` meanwhile, waiting included: {} in {count} questions",
            millis(median(asked))
        );
    }
    index.into_inner().expect("no thread panicked")
}

type Named = (&'static str, Ask);

fn asks(model: &Model, folder: Vec<u8>, random: &mut Random) -> Vec<Named> {
    // A name of the tree that few entries have; which one is not said.
    let all = model.0.entries.len();
    let rare = loop {
        let path = model
            .0
            .entries
            .keys()
            .nth(random.below(all))
            .expect("in range");
        let name = String::from_utf8_lossy(path::name(bytes(path))).into_owned();
        let is_plain =
            name.len() >= 8 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.');
        if is_plain && model.answer(&Ask::text(&name)).total <= 10 {
            break name;
        }
    };
    vec![
        ("no match", Ask::text("zqxjkvbw")),
        ("e", Ask::text("e")),
        ("package json", Ask::text("package json")),
        ("a rare name", Ask::text(&rare)),
        (
            "below a folder",
            Ask {
                below: folder,
                ..Ask::text("")
            },
        ),
        (
            "100 largest",
            Ask {
                by_size: true,
                ..Ask::text("")
            },
        ),
        (
            "e, 100 largest",
            Ask {
                by_size: true,
                ..Ask::text("e")
            },
        ),
    ]
}

fn queries(asks: &[Named], model: &Model, blocks: &Blocks, delta: &Delta) {
    let mut one_thread = blocks.clone();
    one_thread.parallel = false;
    println!(
        "  {:<15} {:>9}  {:<26} {:<26} {:<26} {:<26}",
        "", "matches", "map", "blocks", "blocks, one thread", "delta"
    );
    for (what, ask) in asks {
        let expected = model.answer(ask);
        assert!(blocks.answer(ask) == expected, "MISMATCH: blocks, {what}");
        assert!(
            one_thread.answer(ask) == expected,
            "MISMATCH: blocks, one thread, {what}"
        );
        assert!(delta.answer(ask) == expected, "MISMATCH: delta, {what}");
        println!(
            "  {what:<15} {:>9}  {:<26} {:<26} {:<26} {:<26}",
            expected.total,
            millis(times(21, || model.answer(ask))),
            millis(times(21, || blocks.answer(ask))),
            millis(times(21, || one_thread.answer(ask))),
            millis(times(21, || delta.answer(ask)))
        );
    }
}

/// Every entry of both variants against the map.
fn compare_all(model: &Model, blocks: &Blocks, delta: &Delta) {
    let mut expected = model.0.entries.iter();
    for block in &blocks.list {
        block.each_path(|at, path| {
            let same = expected
                .next()
                .is_some_and(|(p, e)| bytes(p) == path && *e == block.entry(at));
            assert!(same, "MISMATCH: blocks, all entries");
        });
    }
    assert!(
        expected.next().is_none(),
        "MISMATCH: blocks, entries missing"
    );
    let all = delta.answer(&Ask {
        limit: 0,
        ..Ask::text("")
    });
    assert_eq!(
        all.total,
        model.0.entries.len(),
        "MISMATCH: delta, how many"
    );
    let is_same = |(row, (p, e)): (&Row, (&std::path::PathBuf, &Entry))| {
        bytes(p) == row.path && *e == row.entry
    };
    assert!(
        all.rows.iter().zip(&model.0.entries).all(is_same),
        "MISMATCH: delta, all entries"
    );
    println!(
        "  (compared: all {} entries of both variants are those of the map)",
        all.total
    );
}

/// The folder with the fewest entries below it that are at least `wanted`.
pub fn folder_with(wanted: usize, blocks: &Blocks) -> (Vec<u8>, usize) {
    let mut open: Vec<(Vec<u8>, usize)> = Vec::new();
    let mut best = (Vec::new(), usize::MAX);
    let mut seen = 0;
    let mut close = |(path, start): (Vec<u8>, usize), seen: usize| {
        let count = seen - start;
        if count >= wanted && count < best.1 {
            best = (path, count);
        }
    };
    for block in &blocks.list {
        block.each_path(|at, path| {
            while open.len() > block.depth(at) {
                close(open.pop().expect("not empty"), seen);
            }
            seen += 1;
            open.push((path.to_vec(), seen));
        });
    }
    open.into_iter().for_each(|folder| close(folder, seen));
    if best.0.is_empty() {
        assert!(wanted > 1, "no folder has anything below it");
        return folder_with(wanted / 2, blocks); // No folder is so large.
    }
    best
}

/// Makes `count` changes to the map and returns them, with the time the map took for them.
pub fn mixed(model: &mut Model, random: &mut Random, count: usize) -> (Vec<Change>, Duration) {
    let step = model.0.entries.len() / 400_000 + 1;
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for (path, entry) in model.0.entries.iter().step_by(step) {
        let list = if entry.kind == Kind::Folder {
            &mut folders
        } else {
            &mut files
        };
        list.push(bytes(path).to_vec());
    }
    let mut used = HashSet::new();
    let mut changes = Vec::new();
    let mut spent = Duration::ZERO;
    while changes.len() < count {
        let number = random.next();
        let file = random.pick(&files);
        let folder = random.pick(&folders);
        let kind = |path: &[u8]| model.0.entries.get(&to_path(path)).map(|entry| entry.kind);
        if kind(folder) != Some(Kind::Folder) {
            continue; // It went with a folder that was removed or renamed.
        }
        let is_small = || {
            let folder = to_path(folder);
            let below = model.0.entries.range(folder.clone()..);
            below
                .take(500)
                .take_while(|(path, _)| path.starts_with(&folder))
                .count()
                < 500
        };
        let new_file = path::join(folder, format!("New file {number:x}.txt").as_bytes());
        let entry = |kind| Entry {
            kind,
            size: (kind == Kind::File).then_some(number % 1_000_000),
            modified: 1_800_000_000 + (number % 1000) as i64,
        };
        let is_file = kind(file).is_some_and(|kind| kind != Kind::Folder);
        let change = match random.below(100) {
            0..45 if is_file => Change::Put(file.clone(), entry(Kind::File)),
            45..70 => Change::Put(new_file, entry(Kind::File)),
            70..87 if is_file => Change::Remove(file.clone()),
            87..95 if is_file => Change::Rename(file.clone(), new_file),
            95..98 => Change::Put(new_file, entry(Kind::Folder)),
            98 if is_small() && used.insert(folder.clone()) => {
                let parent = &folder[..folder.len() - path::name(folder).len()];
                Change::Rename(
                    folder.clone(),
                    [parent, format!("Renamed {number:x}").as_bytes()].concat(),
                )
            }
            99 if is_small() => Change::Remove(folder.clone()),
            _ => continue,
        };
        spent += timed(|| model.apply(&change)).0;
        changes.push(change);
    }
    (changes, spent)
}

/// `rounds`: 100,000 mixed changes each, one after the other.
fn memory(which: &[&str], initial: &Blocks, rounds: &[Vec<Change>]) {
    println!(
        "\nMEMORY, each index alone in a process of its own that got its entries through a pipe"
    );
    println!(
        "  structures: what the index says it holds (for the maps, by the shape of their nodes); private and"
    );
    println!(
        "  peak: what Windows says of the process, peak since its start. Mixed changes as above."
    );
    let mut now = initial.clone();
    let mut counts = vec![now.len()];
    for round in rounds {
        round
            .iter()
            .for_each(|change| check::apply(&mut now, change));
        counts.push(now.len());
    }
    drop(now);
    for &what in which {
        let mut holder = Holder::start(what);
        println!(
            "  {what}: an empty process has {:.1} MB private",
            holder.held_empty() as f64 / 1e6
        );
        for block in &initial.list {
            block.each_path(|at, path| holder.entry(path, block.entry(at)));
        }
        holder.tell(b'b');
        let show = |holder: &mut Holder, entries: usize, when: &str| {
            let held = holder.held();
            let each = |bytes: usize| bytes as f64 / entries as f64;
            println!(
                "    {when:<34} {entries:>8} entries, bytes per entry: structures {:>6.1}, private {:>6.1}; private {:>6.1} MB, peak {:>6.1} MB",
                each(held.structures),
                each(held.private),
                held.private as f64 / 1e6,
                held.peak as f64 / 1e6
            );
        };
        show(&mut holder, counts[0], "built");
        holder.tell(b'q');
        show(&mut holder, counts[0], "after 20 questions");
        for (i, round) in rounds.iter().enumerate() {
            round.iter().for_each(|change| holder.change(change));
            let entries = counts[i + 1];
            show(
                &mut holder,
                entries,
                &format!("after {} changes", (i + 1) * CHANGES),
            );
            if i == 0 {
                holder.tell(b'q');
                show(&mut holder, entries, "after 20 questions more");
            }
            if what == "delta" {
                holder.tell(b'm');
                show(&mut holder, entries, "after a merge");
            }
        }
        if what == "blocks" {
            holder.tell(b't');
            show(
                &mut holder,
                counts[rounds.len()],
                "after packing all blocks anew",
            );
        }
        holder.stop();
    }
}
