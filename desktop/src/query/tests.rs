//! The tests of `query.rs`.

use super::*;

fn want(text: &str, limit: usize) -> Want {
    Want {
        text: text.into(),
        view: View::All,
        sort: Sort::Path,
        limit,
    }
}

/// What is typed and chosen reaches the library's question whole, with this window's number of
/// problems.
#[test]
fn a_question_asks_for_what_is_wanted() {
    let asked = Want {
        text: "a \"b\" \u{e9}".into(),
        view: View::Tidy,
        sort: Sort::Size,
        limit: 200,
    };
    let question = asked.question();
    let asks = question.query();
    assert_eq!((asks.text, asks.view), ("a \"b\" \u{e9}", View::Tidy));
    assert_eq!((asks.sort, asks.limit, asks.problems), (Sort::Size, 200, 1));
    let question = want("", 100_000).question();
    let asks = question.query();
    assert_eq!((asks.text, asks.view), ("", View::All));
    assert_eq!((asks.sort, asks.limit), (Sort::Path, 100_000));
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
