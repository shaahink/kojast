//! What a churn run does to its tree, decided by a seed and nothing else, so that a
//! seed that went red can be run again, on any system. It touches no files.
//!
//! Names come from a small set and are used again soon after they were given up,
//! because that is when old news about a name does harm.

use std::collections::BTreeMap;
use std::fmt;

use crate::Result;
use crate::fixture::{Driver, system_path};

/// One change. Paths are relative to the root, or to the folder outside it, and
/// have `/` between names on every system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Folder(String),
    File {
        path: String,
        size: u64,
        second: i128,
    },
    Append {
        path: String,
        more: u64,
        second: i128,
    },
    DeleteFile(String),
    /// With everything below it.
    DeleteFolder(String),
    /// Also a move, and with a file at `to` a replacement.
    Rename {
        from: String,
        to: String,
    },
    /// Out of the root.
    MoveOut {
        from: String,
        to: String,
    },
    /// Into the root from outside.
    MoveIn {
        from: String,
        to: String,
    },
    HardLink {
        existing: String,
        new: String,
    },
    Hold {
        path: String,
        size: u64,
    },
    WriteHeld {
        path: String,
        more: u64,
    },
    Close(String),
    /// A folder that stays the same one, see [`Driver::touch_folder`].
    Touch(String),
    /// Access to a folder is taken away and given back.
    Flip(String),
}

/// The tree that is there before the watching starts, and the changes after that.
pub struct Script {
    pub before: Vec<Op>,
    pub ops: Vec<Op>,
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Op::Folder(path) => write!(f, "folder {path}"),
            Op::File { path, size, second } => {
                write!(f, "file {path}, {size} bytes, time {second}")
            }
            Op::Append { path, more, second } => {
                write!(f, "append {path}, {more} bytes, time {second}")
            }
            Op::DeleteFile(path) => write!(f, "delete file {path}"),
            Op::DeleteFolder(path) => write!(f, "delete folder {path}"),
            Op::Rename { from, to } => write!(f, "rename {from} -> {to}"),
            Op::MoveOut { from, to } => write!(f, "move out {from} -> OUTSIDE/{to}"),
            Op::MoveIn { from, to } => write!(f, "move in OUTSIDE/{from} -> {to}"),
            Op::HardLink { existing, new } => write!(f, "hard link {existing} = {new}"),
            Op::Hold { path, size } => write!(f, "create and hold open {path}, {size} bytes"),
            Op::WriteHeld { path, more } => write!(f, "write to held {path}, {more} bytes"),
            Op::Close(path) => write!(f, "close {path}"),
            Op::Touch(path) => write!(f, "touch {path}"),
            Op::Flip(path) => write!(f, "flip access to {path}"),
        }
    }
}

impl Op {
    /// Makes the change on the disk, in `tree` or between it and `outside`.
    pub fn run(&self, tree: &mut Driver, outside: &mut Driver) -> Result<()> {
        let time = |second: i128| second * 1_000_000_000;
        match self {
            Op::Folder(path) => tree.folder(system_path(path)),
            Op::File { path, size, second } => {
                tree.file(system_path(path), *size, Some(time(*second)))
            }
            Op::Append { path, more, second } => {
                tree.append(system_path(path), *more, time(*second))
            }
            Op::DeleteFile(path) => tree.delete_file(system_path(path)),
            Op::DeleteFolder(path) => tree.delete_folder(system_path(path)),
            Op::Rename { from, to } => tree.rename(system_path(from), system_path(to)),
            Op::MoveOut { from, to } => tree.move_to(system_path(from), outside, system_path(to)),
            Op::MoveIn { from, to } => outside.move_to(system_path(from), tree, system_path(to)),
            Op::HardLink { existing, new } => {
                tree.hard_link(system_path(existing), system_path(new))
            }
            Op::Hold { path, size } => tree.file_held_open(system_path(path), *size),
            Op::WriteHeld { path, more } => tree.write_held(system_path(path), *more),
            Op::Close(path) => tree.close(system_path(path)),
            Op::Touch(path) => tree.touch_folder(system_path(path)),
            Op::Flip(path) => {
                tree.deny_listing(system_path(path))?;
                tree.allow_listing(system_path(path))
            }
        }
    }
}

/// SplitMix64: a public-domain generator, small enough to be read at a glance.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Evenly enough for this: 0 to `end`, without `end`.
    fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() % end.max(1) as u64).unwrap_or(0)
    }

    fn pick<'a>(&mut self, from: &[&'a String]) -> Option<&'a String> {
        from.get(self.below(from.len())).copied()
    }
}

/// What the script knows about a name it has made.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Node {
    Folder,
    File,
    /// A file that has, or had, another name.
    Linked,
    /// A file held open. Windows does not let a folder move while one is in it
    /// (`a_folder_cannot_be_renamed_while_something_below_it_is_open`).
    Held,
}

/// The names of new folders and files, which are used again and again. Some have capitals,
/// letters that are not ASCII, or are what the view `tidy` hides, with the file it wants
/// beside `target`. No two differ in case only: on Windows they would be one.
const FOLDERS: [&str; 8] = [
    "d0",
    "d1",
    "d6",
    "Read Me",
    "\u{d6}l",
    "node_modules",
    ".git",
    "target",
];
const FILES: [&str; 8] = [
    "f0",
    "f1",
    "f2",
    "f3",
    "Read Me.TXT",
    "\u{c4}rger",
    "\u{444}\u{430}\u{439}\u{43b}",
    "Cargo.toml",
];

/// Folders with 30 folders in each, in a tree of the usual size.
const BULK: usize = 40;

/// The folder most changes happen in, so that they meet each other. It stays.
const BUSY: &str = "busy";

/// Folders with so many files that listing one takes a while, and changes happen in
/// it meanwhile. Without them a run stays green when listings do not lose to later
/// events (measured: 0 of 60 seeds red). Many, so that one is being listed at any time.
const WIDE: usize = 12;
const WIDE_FILES: usize = 300;

struct Writer {
    random: Random,
    inside: BTreeMap<String, Node>,
    /// What was moved out: top names only, and whether each is a folder.
    outside: BTreeMap<String, BTreeMap<String, Node>>,
    /// Everything moved out so far, so that each gets a new name out there.
    left: usize,
    /// Every edit gets a second of its own (`docs/matches.md`, decision 1).
    second: i128,
}

/// The script of `seed`: a tree big enough that its first scan is still running when
/// the changes start, and `count` changes. `tree` times as many folders make the scan longer.
/// The three together decide everything.
pub fn write(seed: u64, count: usize, tree: usize) -> Script {
    let mut writer = Writer {
        random: Random(seed),
        inside: BTreeMap::new(),
        outside: BTreeMap::new(),
        left: 0,
        second: 1_600_000_000,
    };
    let mut before = writer.tree(tree);
    before.extend(for_the_forms());
    let mut ops = Vec::new();
    while ops.len() < count {
        let held = writer.names(|_, node| node == Node::Held);
        // Every file is closed by the end (decision 6).
        let op = if held.len() >= count - ops.len() {
            held.first().map(|path| Op::Close((*path).clone()))
        } else {
            writer.change()
        };
        // Not every kind of change is possible at every moment; then try another.
        if let Some(op) = op {
            writer.note(&op);
            ops.push(op);
        }
    }
    Script { before, ops }
}

/// Names that the questions about endings and kinds need (`FORMS` in `churn.rs`), and that the
/// changes have none of: an ending without its dot, of two dots, of a kind's table, of a folder, in
/// the middle. No change touches them and they draw no random number, so the changes of a seed are
/// those it had without them.
fn for_the_forms() -> Vec<Op> {
    let folder = |path: &str| Op::Folder(format!("forms{path}"));
    let file = |(path, second): (&str, i128)| Op::File {
        path: format!("forms/{path}"),
        size: 1,
        second,
    };
    let files = [
        "Song.MP3",
        "a.b.rs",
        "ars.txt",
        "film.mp4",
        "main.rs",
        "main.rs.bak",
        "src.rs/inside.rs",
        "src.rs/inside.txt",
        "xrs",
    ];
    let folders = ["", "/old.git", "/src.rs"].map(folder);
    let files = files.into_iter().zip(1_500_000_000..).map(file);
    folders.into_iter().chain(files).collect()
}

impl Writer {
    fn tree(&mut self, times: usize) -> Vec<Op> {
        let mut folders = vec![BUSY.to_string()];
        for n in 0..6 {
            folders.push(format!("{BUSY}/d{n}"));
            folders.push(format!("{BUSY}/d{n}/d{}", (n + 1) % 6));
        }
        let hidden = ["node_modules", ".git", "target"];
        folders.extend(hidden.map(|name| format!("{BUSY}/{name}")));
        for bulk in 0..BULK * times {
            folders.push(format!("bulk{bulk}"));
            folders.extend((0..30).map(|n| format!("bulk{bulk}/d{n}")));
        }
        let mut ops = Vec::new();
        for folder in folders {
            let op = Op::Folder(folder.clone());
            self.note(&op);
            ops.push(op);
            for _ in 0..1 + self.random.below(3) {
                if let Some(path) = self.free_name(&folder, &FILES) {
                    let op = self.file(path);
                    self.note(&op);
                    ops.push(op);
                }
            }
        }
        let beside = format!("{BUSY}/Cargo.toml");
        if !self.inside.contains_key(&beside) {
            let op = self.file(beside);
            self.note(&op);
            ops.push(op);
        }
        for wide in 0..WIDE {
            let folder = Op::Folder(format!("wide{wide}"));
            let files = (0..WIDE_FILES).map(|n| format!("wide{wide}/w{n}"));
            let files: Vec<Op> = files.map(|path| self.file(path)).collect();
            for op in std::iter::once(folder).chain(files) {
                self.note(&op);
                ops.push(op);
            }
        }
        ops
    }

    /// One change, or `None` if what was drawn is not possible now.
    fn change(&mut self) -> Option<Op> {
        match self.random.below(108) {
            0..17 => {
                let path = self.new_name(&FILES)?;
                Some(self.file(path))
            }
            17..31 => Some(Op::Folder(self.new_name(&FOLDERS)?)),
            31..41 => {
                let path = self.file_that(|node| matches!(node, Node::File | Node::Linked))?;
                let more = 1 + self.random.below(5000) as u64;
                let second = self.next_second();
                Some(Op::Append { path, more, second })
            }
            41..51 => self
                .file_that(|node| matches!(node, Node::File | Node::Linked))
                .map(Op::DeleteFile),
            51..55 => self.folder_to_move(false).map(Op::DeleteFolder),
            55..68 => {
                let from = self.file_that(|node| node != Node::Folder)?;
                let to = self.name_near(&from, &FILES)?;
                Some(Op::Rename { from, to })
            }
            68..73 => {
                // Not onto another name of the same file, which does nothing.
                let from = self.file_that(|node| node == Node::File)?;
                let to = self.file_that(|node| matches!(node, Node::File | Node::Linked))?;
                (from != to).then_some(Op::Rename { from, to })
            }
            73..86 => {
                let from = self.folder_to_move(false)?;
                let to = self.name_near(&from, &FOLDERS)?;
                (!is_at_or_below(&to, &from)).then_some(Op::Rename { from, to })
            }
            86..89 => {
                let from = self.folder_to_move(true)?;
                self.left += 1;
                let to = format!("left{}", self.left);
                Some(Op::MoveOut { from, to })
            }
            89..93 => {
                let names: Vec<&String> = self.outside.keys().collect();
                let from = self.random.pick(&names)?.clone();
                let to = self.new_name(&FOLDERS)?;
                Some(Op::MoveIn { from, to })
            }
            93..95 => {
                let existing = self.file_that(|node| matches!(node, Node::File | Node::Linked))?;
                let new = self.new_name(&FILES)?;
                Some(Op::HardLink { existing, new })
            }
            95..97 => {
                let path = self.new_name(&FILES)?;
                let size = self.random.below(5000) as u64;
                Some(Op::Hold { path, size })
            }
            97..99 => {
                let path = self.file_that(|node| node == Node::Held)?;
                let more = 1 + self.random.below(5000) as u64;
                Some(Op::WriteHeld { path, more })
            }
            99 => self.file_that(|node| node == Node::Held).map(Op::Close),
            100..104 => self.choose(|_, node| node == Node::Folder).map(Op::Touch),
            _ => self.choose(|_, node| node == Node::Folder).map(Op::Flip),
        }
    }

    fn file(&mut self, path: String) -> Op {
        let size = self.random.below(5000) as u64;
        let second = self.next_second();
        Op::File { path, size, second }
    }

    fn next_second(&mut self) -> i128 {
        self.second += 1;
        self.second
    }

    fn names(&self, wanted: impl Fn(&str, Node) -> bool) -> Vec<&String> {
        let wanted = |(path, node): &(&String, &Node)| wanted(path, **node);
        let names = self.inside.iter().filter(wanted);
        names.map(|(path, _)| path).collect()
    }

    /// One name for which `wanted` holds: most often in the busy folder or a wide one.
    fn choose(&mut self, wanted: impl Fn(&str, Node) -> bool) -> Option<String> {
        let place = match self.random.below(100) {
            0..50 => BUSY,
            50..80 => "wide",
            _ => "",
        };
        let names = self.names(|path, node| wanted(path, node) && path.starts_with(place));
        let index = names.len();
        let names: Vec<String> = names.into_iter().cloned().collect();
        names.get(self.random.below(index)).cloned()
    }

    fn file_that(&mut self, wanted: impl Fn(Node) -> bool) -> Option<String> {
        self.choose(|_, node| node != Node::Folder && wanted(node))
    }

    /// A folder that may go with everything below it: not the busy one, and with no
    /// file held open. If it is to `leave` the root, also with no hard links.
    fn folder_to_move(&mut self, leave: bool) -> Option<String> {
        let path = self.choose(|path, node| node == Node::Folder && path != BUSY)?;
        let tied = |(other, node): (&String, &Node)| {
            let tied = *node == Node::Held || (leave && *node == Node::Linked);
            tied && is_at_or_below(other, &path)
        };
        (!self.inside.iter().any(tied)).then_some(path)
    }

    /// A free name in some folder.
    fn new_name(&mut self, names: &[&str]) -> Option<String> {
        let folder = self.choose(|_, node| node == Node::Folder)?;
        self.free_name(&folder, names)
    }

    /// A free name for something to be renamed to: half the time in its own folder.
    fn name_near(&mut self, path: &str, names: &[&str]) -> Option<String> {
        match path.rsplit_once('/') {
            Some((folder, _)) if self.random.below(2) == 0 => self.free_name(folder, names),
            _ => self.new_name(names),
        }
    }

    fn free_name(&mut self, folder: &str, names: &[&str]) -> Option<String> {
        let path = format!("{folder}/{}", names[self.random.below(names.len())]);
        (!self.inside.contains_key(&path)).then_some(path)
    }

    /// Remembers what `op` does to the names.
    fn note(&mut self, op: &Op) {
        match op {
            Op::Folder(path) => drop(self.inside.insert(path.clone(), Node::Folder)),
            Op::File { path, .. } => drop(self.inside.insert(path.clone(), Node::File)),
            Op::Hold { path, .. } => drop(self.inside.insert(path.clone(), Node::Held)),
            Op::Close(path) => drop(self.inside.insert(path.clone(), Node::File)),
            Op::Append { .. } | Op::WriteHeld { .. } | Op::Touch(_) | Op::Flip(_) => {}
            Op::HardLink { existing, new } => {
                self.inside.insert(existing.clone(), Node::Linked);
                self.inside.insert(new.clone(), Node::Linked);
            }
            Op::DeleteFile(path) | Op::DeleteFolder(path) => drop(self.take(path)),
            Op::Rename { from, to } => {
                let taken = self.take(from);
                self.put(to, taken);
            }
            Op::MoveOut { from, to } => {
                let taken = self.take(from);
                self.outside.insert(to.clone(), taken);
            }
            Op::MoveIn { from, to } => {
                let taken = self.outside.remove(from).unwrap_or_default();
                self.put(to, taken);
            }
        }
    }

    /// Removes `path` and all below it; the keys are what follows `path`.
    fn take(&mut self, path: &str) -> BTreeMap<String, Node> {
        let mut taken = BTreeMap::new();
        self.inside.retain(|other, node| {
            let is_in = is_at_or_below(other, path);
            if is_in {
                taken.insert(other[path.len()..].to_string(), *node);
            }
            !is_in
        });
        taken
    }

    fn put(&mut self, path: &str, taken: BTreeMap<String, Node>) {
        let moved = taken.into_iter();
        let moved = moved.map(|(rest, node)| (format!("{path}{rest}"), node));
        self.inside.extend(moved);
    }
}

fn is_at_or_below(path: &str, folder: &str) -> bool {
    let rest = path.strip_prefix(folder);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(ops: &[Op]) -> String {
        ops.iter().map(|op| format!("{op}\n")).collect()
    }

    /// FNV-1a, to pin a script without storing it.
    fn hash(text: &str) -> u64 {
        text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    /// The same number on every system. It changes when the generator is changed, and
    /// then the seeds kept as tests no longer stand for the runs that went red.
    #[test]
    fn a_seed_always_gives_the_same_script() {
        let script = write(1, 200, 1);
        let text = text(&script.before) + &text(&script.ops);
        assert_eq!(hash(&text), 6_658_992_710_282_332_913, "{text}");
        // And without the names that no change touches it is the script from before they came.
        let others = text.lines().filter(|line| !line.contains(" forms"));
        let others: String = others.map(|line| format!("{line}\n")).collect();
        assert_eq!(hash(&others), 8_814_338_387_489_639_163);
    }

    /// The gate runs the same seed again on a larger tree, and that can go red too.
    #[test]
    fn a_larger_tree_is_as_much_the_seed_s_as_the_usual_one() {
        let of = |times| {
            let script = write(2, 200, times);
            let folders = script.before.iter();
            let bulk = folders.filter(|op| op.to_string().starts_with("folder bulk"));
            (bulk.count(), text(&script.before) + &text(&script.ops))
        };
        assert_eq!(of(1).0, 1240);
        assert_eq!(of(4).0, 4960);
        assert_eq!(of(4), of(4));
    }

    #[test]
    fn a_script_does_every_kind_of_change_and_closes_its_files() {
        let mut kinds = std::collections::BTreeSet::new();
        for seed in 1..=10 {
            let script = write(seed, 200, 1);
            assert_eq!(script.ops.len(), 200);
            assert!(script.before.len() > 2500);
            let mut open = 0;
            for op in &script.ops {
                open += i32::from(matches!(op, Op::Hold { .. }));
                open -= i32::from(matches!(op, Op::Close(_)));
                let words = op.to_string();
                kinds.extend(words.split(' ').next().map(str::to_string));
            }
            assert_eq!(open, 0);
        }
        let all = "append close create delete file flip folder hard move rename touch write";
        assert!(
            kinds.iter().map(String::as_str).eq(all.split(' ')),
            "{kinds:?}"
        );
    }
}
