//! What the window asks of the engine: the line of a search, how many rows it asks for and
//! when it asks for more, which parts of a name a search marks, and what a text holds that
//! the engine does not do. No input or output.
//!
//! The engine has no way to send rows from a place onward, so "more rows" is the same
//! question with a higher limit, and the whole list is replaced by the new answer: rows of
//! two answers are never shown together.

use std::ops::Range;

use kojast::{Query, Sort, View};

/// The rows of a first answer: some screens of them, in under a millisecond of reading.
pub const FIRST_ROWS: usize = 200;

/// The most rows the window ever asks for. At some 200 bytes a row it then holds about
/// 20 MB; beyond that it says how many there are and asks for a narrower search.
pub const MOST_ROWS: usize = 100_000;

/// Each time more rows are wanted, so many times the rows before.
const GROWTH: usize = 10;

/// One question to the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    /// As typed.
    pub text: String,
    /// What the engine is to hide.
    pub view: View,
    /// The engine's order.
    pub sort: Sort,
    /// The most rows.
    pub limit: usize,
}

impl Want {
    /// The line that asks this, without its end: the bytes `kojast search` sends. It asks
    /// for one path of each list of problems, since their counts are always there and the
    /// lists have a question of their own.
    pub fn line(&self) -> String {
        kojast::request(&Query {
            text: &self.text,
            sort: self.sort,
            limit: self.limit,
            view: self.view,
            problems: 1,
        })
    }
}

/// The text as one line: a line break that was pasted separates words, as a space does.
pub fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

/// The limit to ask with when more rows are wanted than the `held` ones, which were asked
/// for with `limit`; `None` if the engine has no more, or the window holds as many as it
/// ever does.
pub fn more_rows(held: usize, limit: usize, total: usize) -> Option<usize> {
    if held >= total || limit >= MOST_ROWS {
        return None;
    }
    Some(limit.saturating_mul(GROWTH).clamp(FIRST_ROWS, MOST_ROWS))
}

/// The words of a search as the engine takes its text apart (`Wanted::new` in
/// `kojast-core`): separated by spaces; one that begins with `"` goes on to the next `"`
/// or to the end; `""` between quotes is one quote. In lower case, letter by letter. The
/// engine does not say which parts of a name matched, so the window works it out again to
/// mark them.
pub fn words(text: &str) -> Vec<String> {
    let parts = parts(text).into_iter();
    parts.map(|(word, _)| lower(&word).collect()).collect()
}

/// The words of a text as written, none empty, and whether each stood between quotes.
fn parts(text: &str) -> Vec<(String, bool)> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (word, is_quoted);
        (word, is_quoted, rest) = match rest.strip_prefix('"') {
            Some(rest) => {
                let (word, rest) = quoted(rest);
                (word, true, rest)
            }
            None => {
                let (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                (word.to_string(), false, rest)
            }
        };
        if !word.is_empty() {
            parts.push((word, is_quoted));
        }
    }
    parts
}

/// What follows an opening quote: the text up to the closing one, and what comes after.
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

/// Letter by letter: a whole name in lower case differs from its letters in lower case
/// where a capital sigma ends a word.
fn lower(text: &str) -> impl Iterator<Item = char> {
    text.chars().flat_map(char::to_lowercase)
}

/// Where the words are in `name`, as ranges of its bytes, in order and not touching: what
/// the list marks. Case is ignored letter by letter, as the engine does.
pub fn marks(name: &str, words: &[String]) -> Vec<Range<usize>> {
    // Each letter of the name in lower case, with the bytes of the letter it came from.
    let letters: Vec<(char, Range<usize>)> = name
        .char_indices()
        .flat_map(|(at, letter)| {
            let bytes = at..at + letter.len_utf8();
            letter.to_lowercase().map(move |low| (low, bytes.clone()))
        })
        .collect();
    let mut found: Vec<Range<usize>> = Vec::new();
    for word in words {
        let word: Vec<char> = word.chars().collect();
        if word.is_empty() || word.len() > letters.len() {
            continue;
        }
        for (start, here) in letters.windows(word.len()).enumerate() {
            if here.iter().map(|(low, _)| low).eq(&word) {
                let end = &letters[start + word.len() - 1].1;
                found.push(here[0].1.start..end.end);
            }
        }
    }
    found.sort_by_key(|range| (range.start, range.end));
    let mut marks: Vec<Range<usize>> = Vec::new();
    for range in found {
        match marks.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => marks.push(range),
        }
    }
    marks
}

/// Something in a search text that means more in Everything than it does here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    /// `*` or `?`.
    Wildcard(char),
    /// A character that separates folders, which no name holds.
    Separator(char),
    /// A word that begins like one of Everything's functions, such as `ext:`.
    Function(String),
    /// `|`, which is "or" there.
    Or,
    /// A word that begins with `!`, which is "not" there.
    Not,
}

impl Hint {
    /// What to tell whoever typed it.
    pub fn says(&self) -> String {
        match self {
            Hint::Wildcard(sign) => format!(
                "{sign} is looked for as the character itself: the engine finds parts of \
                 names and has no wildcards yet."
            ),
            Hint::Separator(sign) => format!(
                "no name holds {sign} : the engine looks at names only, not at the folders \
                 they are in, so this finds nothing."
            ),
            Hint::Function(word) => format!(
                "{word} is looked for as these letters: the engine has none of Everything's \
                 functions yet."
            ),
            Hint::Or => "| is looked for as the character itself: every word must be in the \
                         name, and there is no \u{201c}or\u{201d} yet."
                .into(),
            Hint::Not => "! is looked for as the character itself: the engine cannot leave \
                          names out yet."
                .into(),
        }
    }
}

/// What `text` holds, outside quotes, that the engine takes as plain letters. One hint of
/// each kind at most, in the order of the kinds.
pub fn hints(text: &str) -> Vec<Hint> {
    let parts = parts(text);
    let plain = || parts.iter().filter(|(_, is_quoted)| !is_quoted);
    let letters = || plain().flat_map(|(word, _)| word.chars());
    let function = plain().find_map(|(word, _)| {
        let (name, _) = word.split_once(':')?;
        let name = name.to_lowercase();
        FUNCTIONS
            .contains(&name.as_str())
            .then(|| format!("{name}:"))
    });
    let is_not = |word: &str| word.len() > 1 && word.starts_with('!');
    let hints = [
        letters()
            .find(|sign| matches!(sign, '*' | '?'))
            .map(Hint::Wildcard),
        letters()
            .find(|sign| std::path::is_separator(*sign))
            .map(Hint::Separator),
        function.map(Hint::Function),
        letters().any(|sign| sign == '|').then_some(Hint::Or),
        plain().any(|(word, _)| is_not(word)).then_some(Hint::Not),
    ];
    hints.into_iter().flatten().collect()
}

/// The hints for the text of an answer. An engine that says how it read a text (the field
/// `read` of its answer) takes no sign for plain letters in silence, so of its answers the
/// window says nothing of its own.
pub fn plain_letters(text: &str, says_how_read: bool) -> Vec<Hint> {
    if says_how_read {
        return Vec::new();
    }
    hints(text)
}

/// The functions of Everything that are typed most, each with a colon after it there.
#[rustfmt::skip]
const FUNCTIONS: &[&str] = &[
    "ext", "size", "dm", "dc", "da", "datemodified", "datecreated", "path", "nopath", "regex",
    "file", "files", "folder", "folders", "parent", "case", "nocase", "wholeword", "ww", "wfn",
    "startwith", "endwith", "type", "attrib", "content", "depth", "len", "child", "dupe",
    "empty", "root", "wildcards", "count", "sort",
];

#[cfg(test)]
mod tests;
