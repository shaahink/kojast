//! What is looked for: the text of a search taken apart into words. The rules are those
//! at `search` in `answer.rs`, whose `fragments` this repeats until both are in one crate
//! (task W23); that the answers are the same is what `check.rs` finds out.

/// The words of a text in lower case, none empty and none twice, the longest first: as
/// they are in the fewest names, the first is the one to look for in all names at once.
pub fn words(text: &str) -> Vec<String> {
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
    words.dedup();
    words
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
            ("rs readme e E", &["readme", "rs", "e"]),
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
            assert_eq!(words(text), words_of_it, "{text:?}");
        }
    }
}
