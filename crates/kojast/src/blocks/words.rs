//! What is looked for: the text of a search taken apart into words. The rules are those
//! at `search` in `answer.rs`, whose `fragments` this repeats until both are in one crate
//! (task W23); that the answers are the same is what `check.rs` finds out.

/// The most words of a search. Many that all sit at the end of long names would cost
/// seconds (`docs/decisions.md`, K70).
pub const WORDS_MOST: usize = 64;

/// A search has more than [`WORDS_MOST`] words, not counting those within another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyWords;

/// The words of a text in lower case, none empty and none within another: a name that has
/// the longer has the shorter too. The longest is first: it is likely in the fewest names,
/// and is looked for in all names at once.
pub fn words(text: &str) -> Result<Vec<String>, TooManyWords> {
    let mut words = Vec::new();
    let mut letters = text.chars().peekable();
    while let Some(first) = letters.next() {
        let mut word = String::new();
        if first == '"' {
            // To the next quote, or to the end. Two quotes stand for one in the word.
            while let Some(letter) = letters.next() {
                if letter == '"' && letters.next_if_eq(&'"').is_none() {
                    break;
                }
                word.push(letter);
            }
        } else if first != ' ' {
            word.push(first);
            while let Some(letter) = letters.next_if(|letter| *letter != ' ') {
                word.push(letter);
            }
        }
        // Letter by letter, as names are made lower case (`path::lower`).
        let word: String = word.chars().flat_map(char::to_lowercase).collect();
        if !word.is_empty() {
            words.push(word);
        }
    }
    words.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    let mut kept: Vec<String> = Vec::new();
    for word in words {
        if kept.iter().any(|longer| longer.contains(&word)) {
            continue;
        }
        if kept.len() == WORDS_MOST {
            return Err(TooManyWords);
        }
        kept.push(word);
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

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
