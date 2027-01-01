//! What the window asks of the engine: the line of a search, how many rows it asks for and
//! when it asks for more, and which parts of a name a search marks. No input or output.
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
    parts.map(|word| lower(&word).collect()).collect()
}

/// The words of a text as written, none empty.
fn parts(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let word;
        (word, rest) = match rest.strip_prefix('"') {
            Some(rest) => quoted(rest),
            None => {
                let (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                (word.to_string(), rest)
            }
        };
        if !word.is_empty() {
            parts.push(word);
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

#[cfg(test)]
mod tests;
