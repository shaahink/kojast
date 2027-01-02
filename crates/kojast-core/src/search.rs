//! What a search asks for and which names match, for whatever holds the entries.

use std::cmp::Reverse;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use memchr::memmem::Finder;
use serde::{Deserialize, Serialize};

use crate::question::{self, HowRead, Unread};
use crate::words::looked_for;
use crate::{Kind, Roots, View};

/// What a search asks for.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Query<'a> {
    /// The text as it was typed; see [`Wanted::new`].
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

impl<'a> Query<'a> {
    /// For `text`: every row by path, nothing hidden and every problem named. The fields
    /// say less.
    pub fn new(text: &'a str) -> Self {
        Query {
            text,
            sort: Sort::Path,
            limit: 0,
            view: View::All,
            problems: 0,
        }
    }
}

/// The order of results.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Sort {
    /// By path, folder by folder.
    Path,
    /// Largest file first; entries without a size last; ties by path.
    Size,
}

/// Asked again and again during a search, by the blocks once for each: whether to give it up.
pub type Stop = Arc<dyn Fn() -> bool + Send + Sync>;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// [`Stop`] said so.
    Asked,
    /// A thread did not finish its share. An answer without it would be wrong.
    ShareLost,
    /// The index has no folder of the name that the text has.
    NotInIndex,
}

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stopped::Asked => "the search was stopped",
            Stopped::ShareLost => "a thread did not finish its part of the search",
            Stopped::NotInIndex => "the index has no such folder",
        })
    }
}

/// Who does the shares of a search.
pub trait Threads {
    /// How many shares can be done at the same time.
    fn count(&self) -> usize;

    /// `share(0)` to `share(count - 1)`, in this order; `None` if one was lost.
    fn share_out<T: Send + 'static>(
        &self,
        count: usize,
        share: impl Fn(usize) -> T + Send + Sync + 'static,
    ) -> Option<Vec<T>>;
}

/// The thread that asks does it all.
pub struct Caller;

impl Threads for Caller {
    fn count(&self) -> usize {
        1
    }

    fn share_out<T: Send + 'static>(
        &self,
        count: usize,
        share: impl Fn(usize) -> T + Send + Sync + 'static,
    ) -> Option<Vec<T>> {
        Some((0..count).map(share).collect())
    }
}

/// What a search is for, made ready to be looked for.
#[derive(Clone)]
pub struct Wanted {
    /// How the text was read, with every word it named.
    read: HowRead,
    /// The words that are looked for, in lower case: those that are within no other.
    pub(crate) words: Vec<String>,
    /// What a name has to hold, for the blocks, the longest first: the words, and the ending if it
    /// is the only one. To look for it among all names at once and then to ask of the few that
    /// have it costs less than to ask of each name how it ends (`spikes/query/README.md`).
    pub(crate) finders: Vec<Finder<'static>>,
    /// What a name can end in, in lower case, each with its dot before it, in order. Empty if it
    /// may end in anything.
    pub(crate) endings: Vec<String>,
    /// The one kind an entry has to be of.
    pub(crate) kind: Option<Kind>,
    /// No entry can match, whatever the rest says. A folder that is not there is still an error.
    pub(crate) nothing_fits: bool,
    pub(crate) sort: Sort,
    /// The most rows.
    pub(crate) most: usize,
    pub(crate) view: View,
    /// The names in lower case that lead from the root to the folder to look below, none for
    /// the root. `None` if that folder cannot be in the index.
    pub(crate) below: Option<Vec<String>>,
}

impl Wanted {
    /// Reads the text of `query`. What is found has each word of it in its name (not its
    /// folder), in any order, ignoring case. An empty text matches everything.
    ///
    /// How a text is taken apart into terms, and which terms are words, is said in
    /// `question.rs`; of what is no word, a folder, endings and a kind narrow what is found and
    /// the rest is refused, and so are too many words.
    ///
    /// Case is ignored letter by letter in any script; accents still count. A part of
    /// a name that is not valid Unicode can only be matched by the text around it.
    ///
    /// A folder that the text names is not in any index before [`Wanted::within`] has said
    /// where the root is.
    pub fn new(query: &Query) -> Result<Self, Unread> {
        let read = question::read(query.text).map_err(Unread::NotBuilt)?;
        let words = looked_for(&read.words)?;
        let with_dot = |ending: &String| format!(".{ending}");
        let endings: Vec<String> = read.endings.iter().map(with_dot).collect();
        let endings = match &read.name_ends {
            Some(end) if endings.is_empty() => vec![end.clone()],
            Some(end) => question::ends_in_both(&endings, std::slice::from_ref(end)),
            None => endings,
        };
        let of_files = (!read.endings.is_empty()).then_some(Kind::File);
        let the_only = (endings.len() == 1).then_some(&endings);
        let mut held: Vec<&String> = words.iter().chain(the_only.into_iter().flatten()).collect();
        held.sort_by_key(|part| Reverse(part.len()));
        let ready = |part: &String| Finder::new(part).into_owned();
        Ok(Wanted {
            finders: held.into_iter().map(ready).collect(),
            words,
            endings,
            kind: read.kind.or(of_files),
            nothing_fits: read.nothing_fits,
            below: read.below.is_none().then(Vec::new),
            read,
            sort: query.sort,
            most: match query.limit {
                0 => usize::MAX,
                limit => limit,
            },
            view: query.view,
        })
    }

    /// For an index of the root with these spellings: finds the folder of the text below it.
    #[must_use]
    pub fn within(mut self, roots: &Roots) -> Self {
        if let Some(folder) = &mut self.read.below {
            self.below = roots.names_to(folder);
            if self.below.as_ref().is_some_and(Vec::is_empty) {
                *folder = roots.given().into();
            }
        }
        self
    }

    /// How the text was read, for the answer.
    pub fn read(&self) -> &HowRead {
        &self.read
    }
}

/// Whether the last part of `path`, in lower case, contains each fragment. Makes no new
/// string, except for a name that is not valid Unicode: this runs for every entry.
pub(crate) fn name_contains(path: &Path, lower_fragments: &[String]) -> bool {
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

/// Letter by letter, because `str::to_lowercase` treats a final sigma differently
/// in a whole name than in the part of it that was typed.
pub(crate) fn lower(text: &str) -> String {
    lower_letters(text).collect()
}

fn lower_letters(text: &str) -> impl Iterator<Item = char> + Clone {
    text.chars().flat_map(char::to_lowercase)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{Path, lower, name_contains};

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
