//! Searching the map: which entries match, how many, and in which order they come.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::view::Tidy;
use crate::words::words;
use crate::{Entry, TooManyWords, View, exact_path};

/// What a search asks for.
#[derive(Clone, Copy, Debug)]
pub struct Query<'a> {
    /// The fragments to look for; see [`search`].
    pub text: &'a str,
    /// The order of the rows.
    pub sort: Sort,
    /// The most rows to send, 0 for all.
    pub limit: usize,
    /// Which matches to show.
    pub view: View,
    /// The most paths to name in each list of problems, 0 for all.
    pub problems: usize,
}

/// The order of results.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    /// By path, folder by folder.
    Path,
    /// Largest file first; entries without a size last; ties by path.
    Size,
}

/// One matching entry, still in the index. In JSON the same as a [`Row`].
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Found<'a> {
    /// Path relative to the root.
    #[serde(with = "exact_path")]
    pub path: &'a Path,
    /// What the index knows about it.
    #[serde(flatten)]
    pub entry: &'a Entry,
}

/// What a search found. It borrows from the entries that were searched.
#[derive(Clone, Debug, Default)]
pub struct Matches<'a> {
    /// How many entries match and are not hidden by the view.
    pub total: usize,
    /// How many more match and are hidden by the view.
    pub hidden: usize,
    /// The first of `total` in the order asked for, no more than the limit.
    pub rows: Vec<Found<'a>>,
}

/// Finds every entry whose name (not its folder) contains each fragment of the text, in
/// any order, ignoring case. An empty text matches everything. All are counted,
/// and `rows` has the first `limit` in the order of `sort`, or all if `limit` is 0. Matches
/// that the view hides are counted apart and are not among them.
///
/// The fragments:
/// - Spaces separate them.
/// - One that begins with `"` goes on to the next `"`, spaces included, or to the end if
///   there is none.
/// - Any other `"` is a letter like the rest; between quotes it is written twice.
///
/// Case is ignored letter by letter in any script; accents still count. A part of
/// a name that is not valid Unicode can only be matched by the text around it.
pub fn search<'a>(
    entries: &'a BTreeMap<PathBuf, Entry>,
    query: &Query,
) -> Result<Matches<'a>, TooManyWords> {
    let Query {
        text,
        sort,
        limit,
        view,
        problems: _, // Not about the entries.
    } = *query;
    let fragments = words(text)?;
    let most = if limit == 0 { usize::MAX } else { limit };
    let mut tidy = match view {
        View::All => None,
        View::Tidy => Some(Tidy::new(entries)),
    };
    let mut hidden = 0;
    let mut matches = entries
        .iter()
        .map(|(path, entry)| Found { path, entry })
        .filter(|&Found { path, entry }| {
            let tidy = tidy.as_mut();
            let is_hidden = tidy.map(|tidy| tidy.next_is_in_hidden_folder(path, entry));
            if !name_contains(path, &fragments) {
                return false;
            }
            let is_hidden = is_hidden.is_some_and(|is| is || Tidy::hides_file(path, entry));
            hidden += usize::from(is_hidden);
            !is_hidden
        });
    // In path order only what is sent is held; the rest is counted.
    let (rows, total) = match sort {
        Sort::Path => {
            let first: Vec<_> = matches.by_ref().take(most).collect();
            let total = first.len() + matches.count();
            (first, total)
        }
        Sort::Size => {
            let mut all: Vec<_> = matches.collect();
            let total = all.len();
            // Stable, so ties keep the path order; "no size" is below every size.
            all.sort_by_key(|found| Reverse(found.entry.size));
            all.truncate(most);
            (all, total)
        }
    };
    Ok(Matches {
        total,
        hidden,
        rows,
    })
}

/// Whether the last part of `path`, in lower case, contains each fragment. Makes no new
/// string, except for a name that is not valid Unicode: this runs for every entry.
fn name_contains(path: &Path, lower_fragments: &[String]) -> bool {
    path.file_name().is_some_and(|name| {
        let name = name.to_string_lossy();
        lower_fragments.iter().all(|part| contains(&name, part))
    })
}

/// The same as `lower(name).contains(lower_part)`.
fn contains(name: &str, lower_part: &str) -> bool {
    if name.is_ascii() {
        // Then its lower case is ASCII too, byte for byte, and a part that is not
        // ASCII is equal to nothing in it.
        let (name, part) = (name.as_bytes(), lower_part.as_bytes());
        let Some(first) = part.first() else {
            return true;
        };
        let starts = name.len().saturating_sub(part.len() - 1);
        return (0..starts).any(|at| {
            name[at].to_ascii_lowercase() == *first
                && name[at..at + part.len()].eq_ignore_ascii_case(part)
        });
    }
    // One letter can be several in lower case, and a match may begin at any of them.
    let mut rest = lower_letters(name);
    loop {
        let mut here = rest.clone();
        if lower_part.chars().all(|letter| here.next() == Some(letter)) {
            return true;
        }
        if rest.next().is_none() {
            return false;
        }
    }
}

/// The fragments of a query in lower case, by the rules at [`search`]. None is empty.
///
/// All of them have to be in a name, so order and repeats change no answer. Repeats are
/// dropped, and a name of n letters has at most n of each length, so however long the
/// query is, a name is soon found to lack one. The longest are first, as they are in the
/// fewest names, and in none that is shorter.
pub(crate) fn fragments(query: &str) -> Vec<String> {
    let mut fragments = Vec::new();
    let mut rest = query;
    while !rest.is_empty() {
        let fragment;
        (fragment, rest) = match rest.strip_prefix('"') {
            Some(rest) => quoted(rest),
            None => {
                let (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                (word.to_string(), rest)
            }
        };
        if !fragment.is_empty() {
            fragments.push(lower(&fragment));
        }
    }
    fragments.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    fragments.dedup();
    fragments
}

/// Splits what follows an opening quote into the quoted text and what comes after it.
fn quoted(mut rest: &str) -> (String, &str) {
    let mut text = String::new();
    while let Some((part, after)) = rest.split_once('"') {
        text += part;
        let Some(after_two) = after.strip_prefix('"') else {
            return (text, after);
        };
        text.push('"');
        rest = after_two;
    }
    (text + rest, "")
}

/// Letter by letter, because `str::to_lowercase` treats a final sigma differently
/// in a whole name than in the part of it that was typed.
fn lower(text: &str) -> String {
    lower_letters(text).collect()
}

fn lower_letters(text: &str) -> impl Iterator<Item = char> + Clone {
    text.chars().flat_map(char::to_lowercase)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{Path, fragments, lower, name_contains};

    /// A line of 64 kB has room for 32,000 times `e`, and every one of them would be
    /// looked for in every name that has an `e`.
    #[test]
    fn a_fragment_said_again_is_looked_for_once_and_the_longest_first() {
        let query = "e E \"e\" rs readme ".repeat(5000);
        assert_eq!(fragments(&query), ["readme", "rs", "e"]);
    }

    /// What matching means: the plain way to do it, with new strings for every name.
    /// The matching in use must agree with this on everything.
    fn model(path: &Path, fragments: &[&str]) -> bool {
        let lower = |text: &str| -> String { text.chars().flat_map(char::to_lowercase).collect() };
        path.file_name().is_some_and(|name| {
            let name = lower(&name.to_string_lossy());
            fragments.iter().all(|part| name.contains(&lower(part)))
        })
    }

    /// Asks both and gives their answer.
    #[track_caller]
    fn agreed(path: &Path, fragments: &[&str]) -> bool {
        let lowered: Vec<String> = fragments.iter().map(|part| lower(part)).collect();
        let expected = model(path, fragments);
        let found = name_contains(path, &lowered);
        assert_eq!(found, expected, "{path:?} with {fragments:?}");
        found
    }

    /// Part of a name that is not valid Unicode.
    fn odd_part() -> OsString {
        #[cfg(unix)]
        return std::os::unix::ffi::OsStringExt::from_vec(vec![0xFF, 0xC3]);
        #[cfg(windows)]
        return std::os::windows::ffi::OsStringExt::from_wide(&[0xD800]);
    }

    #[test]
    fn matching_agrees_with_the_model_on_nasty_names() {
        let texts = [
            "",
            "ReadMe.TXT",
            "README",
            "aab",
            "aaab",
            "2026-12 (3)",
            "x",
            // Greek; the last letter of the first is a final sigma in lower case.
            "ΟΔΟΣ",
            "οδος",
            "οδοσ",
            "ΟΔΟΣ.txt",
            "Привет МИР",
            // A capital I with a dot is two letters in lower case, "i" and U+0307.
            "\u{130}stanbul",
            "D\u{130}\u{130}X",
            "i\u{307}s",
            "I\u{307}",
            "\u{307}x",
            "ı",
            "Straße",
            "STRASSE",
            "STRA\u{1E9E}E",
            "o\u{FB03}ce",
            "OFFICE",
            // The Kelvin sign: not ASCII, but its lower case is.
            "20 \u{212A}",
            "20 k",
            "É",
            "E\u{301}",
            "\u{FFFD}",
            "𐐀𐐨 emoji 🦀",
            // Paths whose last part is not simply what follows the last separator.
            "Folder/Name",
            "Folder\\Name",
            "folder/",
            "folder/.",
            "folder/..",
            "..",
            ".",
            "/",
            "c:",
            "c:name",
            "c:folder/name",
            "//server/share",
            "\\\\server\\share",
            "\\\\?\\c:\\a/b",
        ];
        let mut names: Vec<OsString> = texts.map(OsString::from).to_vec();
        for text in texts {
            let mut end = OsString::from(text);
            end.push(odd_part());
            let mut middle = end.clone();
            middle.push(text);
            names.extend([end, middle]);
        }
        // Every text, and every part of the lower case of every text.
        let mut fragments: Vec<String> = texts.map(String::from).to_vec();
        for text in texts {
            let letters: Vec<char> = lower(text).chars().collect();
            for start in 0..letters.len() {
                for end in start + 1..=letters.len() {
                    fragments.push(letters[start..end].iter().collect());
                }
            }
        }
        for name in &names {
            let path = Path::new(name);
            assert_eq!(agreed(path, &[]), path.file_name().is_some());
            for (i, fragment) in fragments.iter().enumerate() {
                agreed(path, &[fragment]);
                agreed(path, &[fragment, &fragments[(i * 7 + 1) % fragments.len()]]);
            }
        }

        // The model itself, where it is easy to be wrong.
        for (name, fragment, expected) in [
            ("D\u{130}X", "\u{307}x", true),
            ("D\u{130}X", "di\u{307}x", true),
            ("D\u{130}X", "dix", false),
            ("ΟΔΟΣ", "οδοσ", true),
            ("ΟΔΟΣ", "οδος", false),
            ("20 \u{212A}", "20 K", true),
            ("Straße", "ss", false),
            ("x", "xx", false),
        ] {
            let found = agreed(Path::new(name), &[fragment]);
            assert_eq!(found, expected, "{name:?} with {fragment:?}");
        }
    }

    #[test]
    fn matching_agrees_with_the_model_on_generated_names() {
        // SplitMix64 from a fixed seed: the same pairs on every run and system.
        let mut state = 13_u64;
        let mut below = |limit: usize| {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) % limit as u64) as usize
        };
        let plain = ['a', 'A', 'b', 'B', '.', '1'];
        let nasty = [
            'i', 'I', '\u{130}', '\u{307}', 'σ', 'ς', 'Σ', 'k', '\u{212A}', 'ß', '\u{1E9E}', 'ж',
            'Ж', '/', '\\', ':', '.', '\u{FFFD}',
        ];
        let (mut matched, pairs) = (0, 6000);
        for pair in 0..pairs {
            let letters: &[char] = if pair % 3 == 0 { &plain } else { &nasty };
            let mut text = |most: usize| -> String {
                let length = below(most + 1);
                (0..length).map(|_| letters[below(letters.len())]).collect()
            };
            let mut name = OsString::from(text(12));
            let (more, first, second) = (text(4), text(3), text(2));
            if pair % 5 == 0 {
                name.push(odd_part());
                name.push(more);
            }
            matched += usize::from(agreed(Path::new(&name), &[&first, &second]));
        }
        // Neither answer is rare, so agreeing means something.
        assert!((pairs / 10..pairs * 9 / 10).contains(&matched), "{matched}");
    }
}
