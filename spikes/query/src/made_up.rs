//! A made-up tree with the names that go wrong, and random questions about it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::blocks::block::Filter;
use crate::blocks::{Limits, Tree, path};
use crate::search::{Order, Question};
use crate::{Entry, Kind, Outcome, Raw, check_tree, ending, is_right};

struct Random(u64);

impl Random {
    fn below(&mut self, count: usize) -> usize {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % count
    }

    fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[self.below(list.len())]
    }
}

/// Names that differ in case only, that end in half an ending, that begin with a dot, that
/// have an ending twice, that are not ASCII or not even Unicode.
fn some_names() -> Vec<OsString> {
    let texts = [
        "src", "Src", "SRC", "src.rs", "main.rs", "Main.RS", "a.r", "s", "rs", ".rs", "x.", "x.rs.bak", "x.bak.rs",
        "song.mp3", "Song.FLAC", "flac", "mp3", "README", "readme.md", "Readme test.rs", "e", "E", "\u{e9}t\u{e9}.rs",
        "\u{c9}T\u{c9}.RS", "\u{130}stanbul.rs", "stra\u{df}e", "STRASSE", "a b", "a!b", "a", "ab", "a.b", "b~",
        "package.json", "Package-lock.JSON", "zz", "\u{1F980}.rs", "\u{39f}\u{3a3}", "\u{3bf}\u{3c2}",
    ];
    let mut names: Vec<OsString> = texts.map(OsString::from).to_vec();
    names.extend(path::odd_names());
    names
}

fn some_entry(random: &mut Random) -> Entry {
    let kind = *random.pick(&[Kind::File, Kind::File, Kind::File, Kind::File, Kind::Folder, Kind::Folder, Kind::Link, Kind::Other]);
    let sizes = [0, 1, 100 << 20, (100 << 20) + 1, u32::MAX.into(), 1 << 32, 1 << 40];
    let times = [i64::MIN, -1, 0, 1_000_000, 1_000_001, 1_999_999, u32::MAX.into(), 1 << 33];
    Entry {
        kind,
        size: (kind == Kind::File).then(|| *random.pick(&sizes)),
        modified: *random.pick(&times),
    }
}

fn some_rows(random: &mut Random, count: usize) -> Vec<Raw> {
    let names = some_names();
    let mut folders = vec![PathBuf::new()];
    let mut rows = std::collections::BTreeMap::new();
    while rows.len() < count {
        let mut name = random.pick(&names).clone();
        if random.below(3) == 0 {
            name.push(format!("{}", random.below(500)));
        }
        let path = folders[folders.len() - 1 - random.below(folders.len().min(40))].join(name);
        if rows.contains_key(&path) {
            // Goes up again, or a chain of folders would be full of the same names.
            folders.push(folders[random.below(folders.len())].clone());
            continue;
        }
        let entry = some_entry(random);
        if entry.kind == Kind::Folder {
            folders.push(path.clone());
        }
        rows.insert(path, entry);
    }
    rows.into_iter().map(|(path, entry)| Raw { path, entry }).collect()
}

fn other_case(random: &mut Random, folder: &Path) -> Vec<u8> {
    let mut bytes = path::to_bytes(folder).expect("a path of names");
    for byte in &mut bytes {
        if random.below(2) == 0 {
            *byte = if byte.is_ascii_lowercase() { byte.to_ascii_uppercase() } else { byte.to_ascii_lowercase() };
        }
    }
    bytes
}

fn some_question(random: &mut Random, rows: &[Raw]) -> Question {
    let words = ["e", "s", "rs", ".rs", "readme", "\u{e9}", "a b", ".", "x", "\u{fffd}", "none of them"];
    let filters = [
        ending(&["rs"]),
        ending(&["mp3", "flac"]),
        ending(&["json"]),
        Filter::Kind(Kind::Folder),
        Filter::Kind(Kind::File),
        Filter::Kind(Kind::Link),
        Filter::Over(100 << 20),
        Filter::Over(u32::MAX.into()),
        Filter::Since(1_000_001),
        Filter::Since(0),
    ];
    let mut folders = Vec::new();
    for _ in 0..*random.pick(&[0, 1, 1, 2, 5]) {
        let path = &random.pick(rows).path;
        // The entry itself, which may be no folder, or what it is in.
        let folder = if random.below(3) == 0 { path } else { path.parent().unwrap_or(path) };
        if !folder.as_os_str().is_empty() {
            folders.push(match random.below(2) {
                0 => path::to_bytes(folder).expect("a path of names"),
                _ => other_case(random, folder),
            });
        }
    }
    Question {
        words: (0..random.below(3)).map(|_| (*random.pick(&words)).to_owned()).collect(),
        folders,
        filters: (0..random.below(3)).map(|_| random.pick(&filters).clone()).collect(),
        order: *random.pick(&[Order::Path, Order::Name, Order::Size, Order::Time]),
        most: 100,
    }
}

pub fn check() -> Outcome<()> {
    let mut random = Random(41);
    let (mut asked, mut with_rows, mut wrong) = (0, 0, 0);
    let small = |entries| Limits { entries, name_bytes: 60_000 };
    for (count, limits) in [(1, small(1)), (50, small(1)), (400, small(3)), (3000, small(8)), (30_000, Limits::USUAL)] {
        let rows = some_rows(&mut random, count);
        let tree = Tree::new(&rows, limits);
        if let Err(why) = check_tree(&tree, &rows) {
            println!("{count} entries: {why}");
            wrong += 1;
        }
        for _ in 0..400 {
            let question = some_question(&mut random, &rows);
            asked += 1;
            with_rows += usize::from(crate::search::fast(&tree, &question).total > 0);
            if !is_right(&tree, &rows, &question) {
                wrong += 1;
                if wrong < 5 {
                    println!("{count} entries: {question:?}");
                }
            }
        }
    }
    println!("{asked} questions, {with_rows} of them with matches, {wrong} differences from the naive way");
    match wrong {
        0 => Ok(()),
        _ => Err("the fast way is wrong".into()),
    }
}
