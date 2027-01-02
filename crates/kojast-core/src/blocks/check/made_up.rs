//! Names, listings and questions for the check at the usual limits, made up from random
//! numbers.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{MAIN_SEPARATOR, PathBuf};

use super::super::path::{name_bytes, odd_names};
use super::super::random::Random;
use super::TEXTS;
use crate::{Entry, Kind, Query, Sort, View, question};

/// Names that the view `tidy` knows.
const KNOWN: [&str; 12] = [
    ".git",
    "node_modules",
    "Node_Modules",
    "target",
    "Cargo.toml",
    "bin",
    "obj",
    "x.csproj",
    "\u{c4}.csproj",
    "CACHEDIR.TAG",
    "Thumbs.db",
    ".DS_Store",
];

/// ASCII, letters of two, three and four bytes, and those that sort below a separator or
/// whose lower case has another length.
const LETTERS: [&[char]; 6] = [
    &['a', 'b', 'e', 'k', 't', 'x', '0', '7', '.', '_'],
    &['A', 'B', 'E', 'K', 'T', 'X', 'a', 'e', ' ', '-'],
    &[
        '\u{e4}', '\u{c4}', '\u{3a3}', '\u{3c3}', '\u{3c2}', '\u{df}', '\u{436}', '\u{416}',
    ],
    &[
        '\u{6f22}', '\u{20ac}', '\u{fffd}', '\u{ff21}', '\u{ff41}', '\u{1e9e}',
    ],
    &['\u{1f980}', '\u{10400}', '\u{10428}', '\u{1d11e}'],
    &[
        '\u{130}', '\u{212a}', '\u{307}', '\u{2126}', '\u{23a}', 'I', 'i', '\t', '!', '#', '"', '~',
    ],
];

/// What sorts below the separator on every system.
const BELOW_SEPARATOR: [&str; 4] = [" ", "!", "-", "."];

/// About as long as a system lets a name be.
const LONGEST: usize = 250;

pub fn made_up(random: &mut Random, bytes: usize) -> String {
    let pool = random.below(LETTERS.len() + 2);
    let mut name = String::new();
    while name.len() < bytes {
        // The last two are ASCII and a mixture of all.
        let letters = match LETTERS.get(pool) {
            Some(letters) => letters,
            None if pool == LETTERS.len() => LETTERS[0],
            None => random.pick(&LETTERS),
        };
        name.push(*random.pick(letters));
    }
    name
}

/// A name near another one: longer by what sorts below the separator, shorter, or the same
/// but for the case.
pub fn varied(random: &mut Random, name: &OsStr) -> OsString {
    let Some(text) = name.to_str().filter(|text| text.len() < LONGEST) else {
        return made_up(random, 3).into();
    };
    let shorter = || {
        let mut letters = text.chars();
        letters.next_back();
        letters.as_str().to_string()
    };
    match random.below(8) {
        0 | 1 => format!("{text}{}", random.pick(&BELOW_SEPARATOR)).into(),
        2 => format!(
            "{text}{}{}",
            random.pick(&BELOW_SEPARATOR),
            made_up(random, 2)
        )
        .into(),
        3 => shorter().into(),
        4 => {
            let swap = |letter: char| match letter.is_ascii_uppercase() {
                true => letter.to_ascii_lowercase(),
                false => letter.to_ascii_uppercase(),
            };
            text.chars().map(swap).collect::<String>().into()
        }
        5 => text.to_uppercase().into(),
        6 => text.to_lowercase().into(),
        _ => {
            let mut odd = name.to_os_string();
            odd.push(random.pick(&odd_names()));
            odd
        }
    }
}

/// How long the names in a listing are.
#[derive(Clone, Copy)]
pub enum Style {
    Mixed,
    /// So long that the bytes fill a block long before 512 entries do.
    Long,
}

pub fn some_name(random: &mut Random, beside: Option<&OsStr>, style: Style) -> OsString {
    let name: OsString = match (random.below(20), beside) {
        (0, _) => random.pick(&KNOWN).into(),
        (1..6, Some(beside)) => varied(random, beside),
        (6, _) => {
            let mut name = OsString::from(made_up(random, 4));
            name.push(random.pick(&odd_names()));
            let bytes = random.below(20);
            name.push(made_up(random, bytes));
            name
        }
        _ => {
            let bytes = match (style, random.below(10)) {
                (Style::Long, _) => 200 + random.below(LONGEST - 199),
                (_, 0..3) => 1 + random.below(4),
                (_, 3..8) => 8 + random.below(30),
                _ => 1 + random.below(LONGEST),
            };
            made_up(random, bytes).into()
        }
    };
    let mut name = name;
    if MAIN_SEPARATOR == '/' && random.once_in(12) {
        name.push("\\:"); // Two letters like others there.
    }
    if name_bytes(&name).is_some() {
        return name;
    }
    let mut longer = OsString::from("x"); // It was empty, `.` or `..`.
    longer.push(name);
    longer
}

pub fn some_entry(random: &mut Random) -> Entry {
    let kind = match random.below(12) {
        0 | 1 => Kind::Folder,
        2 => Kind::Link,
        3 => Kind::Other,
        _ => Kind::File,
    };
    let size = match random.below(4) {
        // Alike, so that the order by size has to go by the path.
        0 => random.below(4) as u64,
        1 => *random.pick(&[4_294_967_295, 4_294_967_296, 4_294_967_297, u64::MAX]),
        _ => random.next() >> random.below(64),
    };
    let modified = match random.below(4) {
        0 => *random.pick(&[0, -1, i64::MIN, i64::MAX, 4_294_967_295, 4_294_967_296]),
        _ => 1_800_000_000 - i64::from(u32::try_from(random.next() >> 35).unwrap_or(0)),
    };
    let has_size = (kind == Kind::File) != random.once_in(200);
    Entry {
        kind,
        size: has_size.then_some(size),
        modified,
    }
}

pub fn folder() -> Entry {
    Entry {
        kind: Kind::Folder,
        size: None,
        modified: 0,
    }
}

pub type Listing = BTreeMap<OsString, Entry>;

pub fn some_children(random: &mut Random, count: usize, style: Style) -> Listing {
    let mut listed = Listing::new();
    let mut last: Option<OsString> = None;
    for _ in 0..count {
        let name = some_name(random, last.as_deref(), style);
        listed.insert(name.clone(), some_entry(random));
        last = Some(name);
    }
    listed
}

/// A question of its own text.
#[derive(Clone, Debug)]
pub struct Question {
    text: String,
    sort: Sort,
    view: View,
    limit: usize,
}

impl Question {
    pub fn query(&self) -> Query<'_> {
        Query {
            text: &self.text,
            sort: self.sort,
            limit: self.limit,
            view: self.view,
            problems: 0,
        }
    }
}

pub fn some_question(random: &mut Random, text: String) -> Question {
    Question {
        text,
        sort: *random.pick(&[Sort::Path, Sort::Path, Sort::Size]),
        view: *random.pick(&[View::All, View::Tidy]),
        limit: *random.pick(&[0, 0, 1, 7, 100, 700]),
    }
}

pub fn fixed_questions(random: &mut Random) -> Vec<Question> {
    // A sign is looked for in quotes: outside them it is refused (`question.rs`).
    let more = [
        "db",
        "csproj",
        "\u{1f980}",
        "\u{ff41}",
        "\"!\" -",
        "\t",
        "o",
        // Folders that are there from the beginning; the two are neighbours.
        "/MANY e",
        "\"/Many \"",
        "/long",
        "ext:csproj;db",
        "*.ds_store",
        "folder: e",
        "file:",
    ];
    let texts = TEXTS.iter().chain(&more).map(|text| text.to_string());
    let mut all: Vec<_> = texts.map(|text| some_question(random, text)).collect();
    for sort in [Sort::Path, Sort::Size] {
        for view in [View::All, View::Tidy] {
            let text = String::new();
            let limit = 0;
            all.push(Question {
                text,
                sort,
                view,
                limit,
            });
        }
    }
    all
}

/// `letters` as one term in quotes. Two backslashes at its beginning make a full path, which
/// quotes do not make letters, so it begins at the last of them. That is the one thing left
/// out: a text that is refused for any other reason ends the check.
fn in_quotes(mut letters: &str) -> String {
    while letters.starts_with(r"\\") {
        letters = &letters[1..];
    }
    format!("\"{}\"", letters.replace('"', "\"\""))
}

/// Texts that some names have, that two neighbours have only together, or that none has.
pub fn some_text(random: &mut Random, entries: &BTreeMap<PathBuf, Entry>) -> String {
    let skip = random.below(entries.len().max(1));
    let mut names = entries.keys().skip(skip);
    let mut next = || {
        let name = names.next().and_then(|path| path.file_name());
        let name = name.unwrap_or(OsStr::new("")).to_string_lossy();
        name.chars().collect::<Vec<char>>()
    };
    let (name, after) = (next(), next());
    if name.is_empty() {
        return "e".into();
    }
    let quoted = |letters: &[char]| in_quotes(&letters.iter().collect::<String>());
    match random.below(4) {
        0 => {
            let from = name.len() - 1 - random.below(name.len().min(3));
            let both = [
                &name[from..],
                &after[..after.len().min(1 + random.below(3))],
            ];
            quoted(&both.concat())
        }
        1 => quoted(&name),
        2 => {
            let words = name.chunks(3).step_by(2).take(4).map(quoted);
            words.collect::<Vec<_>>().join(" ")
        }
        _ => {
            let from = random.below(name.len());
            let part = &name[from..(from + 1 + random.below(4)).min(name.len())];
            let part = part.iter().collect::<String>().to_uppercase();
            // A part with a sign in it is refused as it stands: the same words in quotes.
            match question::read(&part) {
                Ok(_) => part,
                Err(_) => {
                    let words = question::terms(&part).into_iter();
                    let words = words.map(|(word, _)| in_quotes(&word));
                    words.collect::<Vec<_>>().join(" ")
                }
            }
        }
    }
}

/// A text that names the folder of an entry, in the case of the disk or in another, alone or
/// with a word. Now and then it is the entry itself, which can be no folder.
pub fn some_folder(random: &mut Random, entries: &BTreeMap<PathBuf, Entry>) -> String {
    let entry = entries.keys().nth(random.below(entries.len().max(1)));
    let entry = entry.map_or_else(PathBuf::new, PathBuf::clone);
    let folder = match random.once_in(4) {
        true => entry,
        false => entry.parent().map_or_else(PathBuf::new, PathBuf::from),
    };
    let mut folder = folder.to_string_lossy().replace('"', "\"\"");
    if random.once_in(2) {
        folder = folder.to_uppercase();
    }
    format!("\"/{folder}\" {}", random.pick(&["", "", "e", "a"]))
}

/// A text that asks for what follows a dot in some name, whole or without its last letter, alone
/// or among others, and now and then for a word or a kind too.
pub fn some_ending(random: &mut Random, entries: &BTreeMap<PathBuf, Entry>) -> String {
    let names = entries.keys().filter_map(|path| path.file_name()?.to_str());
    let with_dot: Vec<&str> = names.filter(|name| name.contains('.')).collect();
    if with_dot.is_empty() {
        return "ext:a".into();
    }
    let name = random.pick(&with_dot);
    let dots: Vec<usize> = name.match_indices('.').map(|(at, _)| at + 1).collect();
    let mut ending = name[*random.pick(&dots)..].to_string();
    if random.once_in(4) {
        ending.pop();
    }
    if random.once_in(2) {
        ending = ending.to_uppercase();
    }
    let form = match random.below(3) {
        0 => format!("*.{ending}"),
        1 => format!("ext:{ending}"),
        _ => format!("ext:b;{ending};.txt;e"),
    };
    let text = format!(
        "{form} {}",
        random.pick(&["", "", "a", "folder:", "file:", "*.a", "ext:b;a.b"])
    );
    // Refused, if what follows the dot is nothing or has a sign in it.
    question::read(&text).map_or("ext:a;e;t".into(), |_| text)
}

/// Where `/` separates, a backslash is a letter of a name, and two of them can come together.
#[test]
fn every_made_up_text_can_be_asked_for() {
    let names = [r"\\:", r"\\\", r"ab\", r"\:x", r"a\\:b", "a !", "x"];
    let entries = names.map(|name| (name.into(), folder())).into();
    let mut random = Random(1);
    let mut with_backslash = 0;
    for _ in 0..2000 {
        let text = some_text(&mut random, &entries);
        let read = question::read(&text).map_err(|why| why.to_string());
        let words = read.as_ref().map(|read| read.words());
        assert!(words.is_ok(), "{text}: {words:?}");
        let begins_so = |word: &String| word.starts_with('\\');
        with_backslash += usize::from(words.is_ok_and(|words| words.iter().any(begins_so)));
    }
    let is_a_letter = MAIN_SEPARATOR == '/';
    assert!(!is_a_letter || with_backslash > 100, "{with_backslash}");
}
