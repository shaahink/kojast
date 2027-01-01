//! What is looked for: the words of a search. How its text is taken apart is said in
//! `question.rs`.

/// The most words of a search. Many that all sit at the end of long names would cost
/// seconds (`docs/decisions.md`, K70).
pub const WORDS_MOST: usize = 64;

/// A search has more than [`WORDS_MOST`] words, not counting those within another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyWords;

impl std::fmt::Display for TooManyWords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the search has more than {WORDS_MOST} words, not counting those within another"
        )
    }
}

/// Those of `named` that are looked for: none within another, since a name that has the
/// longer has the shorter too. `named` has the longest in bytes first, and so has this: the first is
/// likely in the fewest names, and is looked for in all names at once.
pub(crate) fn looked_for(named: &[String]) -> Result<Vec<String>, TooManyWords> {
    let mut kept: Vec<String> = Vec::new();
    for word in named {
        if kept.iter().any(|longer| longer.contains(word)) {
            continue;
        }
        if kept.len() == WORDS_MOST {
            return Err(TooManyWords);
        }
        kept.push(word.clone());
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::question::read;

    /// The words of a text that are looked for.
    fn words(text: &str) -> Result<Vec<String>, TooManyWords> {
        let named = read(text);
        assert!(named.is_ok(), "{text:?}: {named:?}");
        looked_for(&named.unwrap_or_default().words)
    }

    #[test]
    fn a_text_is_taken_apart_as_by_the_product() {
        let expected: [(&str, &[&str]); 13] = [
            ("", &[]),
            ("  ", &[]),
            ("a  B ", &["a", "b"]),
            ("rs readme e E", &["readme", "rs"]),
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
            assert_eq!(
                words(text),
                Ok(words_of_it.iter().map(|word| word.to_string()).collect()),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_word_within_another_is_dropped() {
        let expected = ["readme".to_string(), "e.rs".into(), "x".into()];
        let text = "e Read me README rs e.rs X \"e\" adme";
        assert_eq!(words(text), Ok(expected.to_vec()));
        // 64 kB of them are one word.
        assert_eq!(words(&"e E ".repeat(16_000)), Ok(vec!["e".into()]));
    }

    #[test]
    fn more_than_64_words_are_refused() {
        // None is within another, and each comes three times, once as a part.
        let text = |count: u32| -> String {
            let word = |i| format!("{i:03} x{i:03} {i:03}x{i:03} ");
            (100..100 + count).map(word).collect()
        };
        assert_eq!(words(&text(64)).map(|words| words.len()), Ok(64));
        assert_eq!(words(&text(65)), Err(TooManyWords));
    }
}
