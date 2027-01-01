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
mod tests {
    use super::*;

    fn want(text: &str, limit: usize) -> Want {
        Want {
            text: text.into(),
            view: View::All,
            sort: Sort::Path,
            limit,
        }
    }

    /// The bytes are those of `each_request_is_byte_for_byte_that_of_version_1` in
    /// `kojast`, with this window's number of problems.
    #[test]
    fn a_question_is_the_line_of_version_1() {
        let asked = Want {
            text: "a \"b\" \u{e9}".into(),
            view: View::Tidy,
            sort: Sort::Size,
            limit: 200,
        };
        assert_eq!(
            asked.line(),
            "{\"limit\":200,\"problems\":1,\"search\":\"a \\\"b\\\" \u{e9}\",\"sort\":\"size\",\
             \"view\":\"tidy\"}"
        );
        assert_eq!(
            want("", 100_000).line(),
            r#"{"limit":100000,"problems":1,"search":"","sort":"path","view":"all"}"#
        );
    }

    #[test]
    fn a_pasted_line_break_separates_words() {
        assert_eq!(one_line("tax\r\n2026\nfinal"), "tax  2026 final");
        assert_eq!(one_line("as typed\t"), "as typed\t");
    }

    #[test]
    fn more_rows_are_ten_times_as_many_up_to_the_most() {
        // The engine has more than were asked for.
        assert_eq!(more_rows(200, 200, 5000), Some(2000));
        assert_eq!(more_rows(2000, 2000, 5000), Some(20_000));
        assert_eq!(more_rows(20_000, 20_000, 3_000_000), Some(MOST_ROWS));
        // All are held, or as many as the window ever holds.
        assert_eq!(more_rows(150, 200, 150), None);
        assert_eq!(more_rows(200, 200, 200), None);
        assert_eq!(more_rows(MOST_ROWS, MOST_ROWS, 3_000_000), None);
        // Fewer came than were asked for though more match: the index changed between the
        // count and the rows, or the answer is of another limit. Asking again is right.
        assert_eq!(more_rows(180, 200, 5000), Some(2000));
    }

    /// The table is that of `a_text_is_taken_apart_as_by_the_product` in `kojast-core`,
    /// without the dropping of a word that is within another, which changes no mark.
    #[test]
    fn a_text_is_taken_apart_as_the_engine_does_it() {
        let expected: [(&str, &[&str]); 12] = [
            ("", &[]),
            ("  ", &[]),
            ("a  B ", &["a", "b"]),
            ("\"a b\" c", &["a b", "c"]),
            ("\"a b", &["a b"]),
            ("\"a\"b", &["a", "b"]),
            ("a\"b c\"", &["a\"b", "c\""]),
            ("\"a\"\"b\"", &["a\"b"]),
            ("\"\"", &[]),
            ("\"\"\"\"", &["\""]),
            ("\"\"\"", &["\""]),
            ("\u{130}X \u{3a3}", &["i\u{307}x", "\u{3c3}"]),
        ];
        for (text, words_of_it) in expected {
            let mut found = words(text);
            found.sort();
            let mut wanted: Vec<String> = words_of_it.iter().map(|word| word.to_string()).collect();
            wanted.sort();
            assert_eq!(found, wanted, "{text:?}");
        }
    }

    #[expect(
        clippy::single_range_in_vec_init,
        reason = "a list of one range is what is meant"
    )]
    #[test]
    fn every_place_of_every_word_is_marked_once() {
        let of = |name: &str, text: &str| marks(name, &words(text));
        assert_eq!(of("ReadMe.TXT", "me"), [4..6]);
        assert_eq!(of("ReadMe.TXT", "ME txt"), [4..6, 7..10]);
        assert_eq!(of("banana", "an"), [1..5]);
        // Two words that overlap or touch are one mark.
        assert_eq!(of("report", "repo port"), [0..6]);
        assert_eq!(of("abcd", "ab cd"), [0..4]);
        assert_eq!(of("aaa", "aa"), [0..3]);
        assert_eq!(of("ReadMe", "x"), []);
        assert_eq!(of("ReadMe", ""), []);
        assert_eq!(of("two words.txt", "\"o w\""), [2..5]);
    }

    /// A capital I with a dot is two letters in lower case; the mark covers the letter
    /// that was written.
    #[expect(
        clippy::single_range_in_vec_init,
        reason = "a list of one range is what is meant"
    )]
    #[test]
    fn a_mark_covers_whole_letters_of_the_name() {
        let of = |name: &str, text: &str| marks(name, &words(text));
        assert_eq!(of("\u{130}stanbul", "i\u{307}s"), [0..3]);
        assert_eq!(of("D\u{130}X", "\u{307}x"), [1..4]);
        assert_eq!(of("\u{39f}\u{394}\u{39f}\u{3a3}", "\u{3b4}\u{3bf}"), [2..6]);
        assert_eq!(of("Stra\u{df}e", "SS"), []);
    }

    #[test]
    fn what_everything_would_take_for_more_is_hinted_at() {
        assert_eq!(hints("report 2026"), []);
        assert_eq!(hints("*.rs"), [Hint::Wildcard('*')]);
        assert_eq!(hints("a?c *x"), [Hint::Wildcard('?')]);
        assert_eq!(hints("src/main"), [Hint::Separator('/')]);
        assert_eq!(hints("ext:rs main"), [Hint::Function("ext:".into())]);
        assert_eq!(hints("SIZE:>1mb"), [Hint::Function("size:".into())]);
        assert_eq!(hints("a | b"), [Hint::Or]);
        assert_eq!(hints("a|b"), [Hint::Or]);
        assert_eq!(hints("main !test"), [Hint::Not]);
        assert_eq!(
            hints("!a *.rs regex:x b|c d/e"),
            [
                Hint::Wildcard('*'),
                Hint::Separator('/'),
                Hint::Function("regex:".into()),
                Hint::Or,
                Hint::Not,
            ]
        );
    }

    #[test]
    fn what_is_plain_here_is_not_hinted_at() {
        // Between quotes it is meant as written.
        assert_eq!(hints("\"*.rs\" \"a | b\" \"ext:\""), []);
        // A word of Everything's is one only with its colon, and only at the start.
        assert_eq!(hints("ext size next:"), []);
        assert_eq!(hints("c: note:"), []);
        // A name can hold these.
        assert_eq!(hints("wow! a!b !"), []);
    }

    #[test]
    fn an_answer_that_says_how_it_was_read_gets_no_line_about_plain_letters() {
        assert_eq!(plain_letters("*.rs", false), [Hint::Wildcard('*')]);
        assert_eq!(plain_letters("*.rs", true), []);
        assert_eq!(plain_letters("a | ext:rs", true), []);
    }

    #[test]
    fn each_hint_says_what_the_engine_does_instead() {
        for (hint, part) in [
            (
                Hint::Wildcard('*'),
                "* is looked for as the character itself",
            ),
            (Hint::Separator('/'), "no name holds /"),
            (
                Hint::Function("ext:".into()),
                "ext: is looked for as these letters",
            ),
            (Hint::Or, "every word must be in the name"),
            (Hint::Not, "! is looked for as the character itself"),
        ] {
            assert!(hint.says().contains(part), "{}", hint.says());
        }
    }
}
