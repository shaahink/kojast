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
        let _ = Query {
            text: "",
            sort: self.sort,
            limit: 0,
            view: self.view,
            problems: 0,
        };
        String::new()
    }
}

/// The text as one line: a line break that was pasted separates words, as a space does.
pub fn one_line(text: &str) -> String {
    text.to_string()
}

/// The limit to ask with when more rows are wanted than the `held` ones, which were asked
/// for with `limit`; `None` if the engine has no more, or the window holds as many as it
/// ever does.
pub fn more_rows(held: usize, limit: usize, total: usize) -> Option<usize> {
    let _ = (held, limit, total, GROWTH);
    None
}

/// The words of a search as the engine takes its text apart (`Wanted::new` in
/// `kojast-core`): separated by spaces; one that begins with `"` goes on to the next `"`
/// or to the end; `""` between quotes is one quote. In lower case, letter by letter. The
/// engine does not say which parts of a name matched, so the window works it out again to
/// mark them.
pub fn words(text: &str) -> Vec<String> {
    let _ = text;
    Vec::new()
}

/// Where the words are in `name`, as ranges of its bytes, in order and not touching: what
/// the list marks. Case is ignored letter by letter, as the engine does.
pub fn marks(name: &str, words: &[String]) -> Vec<Range<usize>> {
    let _ = (name, words);
    Vec::new()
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
        String::new()
    }
}

/// What `text` holds, outside quotes, that the engine takes as plain letters. One hint of
/// each kind at most, in the order of the kinds.
pub fn hints(text: &str) -> Vec<Hint> {
    let _ = text;
    Vec::new()
}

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
    fn each_hint_says_what_the_engine_does_instead() {
        for (hint, part) in [
            (Hint::Wildcard('*'), "* is looked for as the character itself"),
            (Hint::Separator('/'), "no name holds /"),
            (Hint::Function("ext:".into()), "ext: is looked for as these letters"),
            (Hint::Or, "every word must be in the name"),
            (Hint::Not, "! is looked for as the character itself"),
        ] {
            assert!(hint.says().contains(part), "{}", hint.says());
        }
    }
}
