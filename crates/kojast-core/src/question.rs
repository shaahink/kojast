//! How the text of a question is read: one parser, for every client. Its rules are those of
//! `reports/Design note, what a question can say.md`, section 2, and `docs/matches.md` says
//! them for whoever types.
//!
//! A text is taken apart into terms (at [`terms`]). A term is a word, which a name must hold,
//! or something else. **Only one more is built yet, a folder:** a word with a colon, a sign and
//! a part of a path are each told apart here and refused by name, never looked for as
//! letters. The task that builds one turns its refusal into a part of [`HowRead`].

use std::borrow::Cow;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::TooManyWords;
use crate::below::regular;
use crate::search::lower;

/// How a text was read: what was looked for. A part that the text did not name is left out
/// of the JSON, and one that a later engine adds is passed over.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HowRead {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) words: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) below: Option<String>,
}

impl HowRead {
    /// The folder below which was looked, if the text named one: its full path as the text
    /// named it, with the system's separator and none at its end. Of the root it is the root
    /// as the index was given it.
    pub fn below(&self) -> Option<&str> {
        self.below.as_deref()
    }

    /// Every word the text named, in lower case as it is looked for, none twice, the longest
    /// first, counted in bytes of UTF-8: also one that stands within another and is not looked
    /// for by itself. Each stands in the name of every row, so names can be marked by this list.
    pub fn words(&self) -> &[String] {
        &self.words
    }
}

/// Why a text is not searched for.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unread {
    /// It has too many words.
    TooManyWords(TooManyWords),
    /// It holds something that is not built.
    NotBuilt(NotBuilt),
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unread::TooManyWords(why) => why.fmt(f),
            Unread::NotBuilt(why) => why.fmt(f),
        }
    }
}

impl From<TooManyWords> for Unread {
    fn from(why: TooManyWords) -> Self {
        Unread::TooManyWords(why)
    }
}

/// Something in a text that this engine has not built. As text it names it, and says how its
/// letters are looked for where that can be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotBuilt {
    /// As it stands in the text: a sign, a word with its colon, or the term.
    named: String,
    what: What,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    /// A full path after another. Quotes do not make letters of it.
    SecondFolder,
    /// Anything else, with what it asks for, or nothing for a word that asks for nothing
    /// known. In quotes it is letters.
    Other(&'static str),
}

impl fmt::Display for NotBuilt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let named = shown(&self.named);
        let in_quotes = "in quotes it is looked for as letters";
        match self.what {
            What::SecondFolder => write!(f, "below several folders is not built: {named}"),
            What::Other("") => write!(f, "{named} is not built; {in_quotes}"),
            What::Other(asks) => write!(f, "{named} ({asks}) is not built; {in_quotes}"),
        }
    }
}

/// What was typed, for a terminal: escaped as `{:?}` does it, but for a backslash and quotes,
/// on which no terminal acts and which a path should keep as they are.
fn shown(typed: &str) -> String {
    let mut text = String::new();
    for letter in typed.chars() {
        match letter {
            '\\' | '"' | '\'' => text.push(letter),
            _ => text.extend(letter.escape_debug()),
        }
    }
    text
}

/// The signs that mean something outside quotes, each with what it asks for.
const SIGNS: [(char, &str); 6] = [
    ('|', "or"),
    ('!', "not"),
    ('<', "a group"),
    ('>', "a group"),
    ('*', "any letters"),
    ('?', "any letter"),
];

/// The words with a colon that the design takes, each with what it asks for. Any other such
/// word is refused as well, so no list of what other programs know is kept.
const FORMS: [(&str, &str); 12] = [
    ("ext", "an ending"),
    ("file", "files only"),
    ("folder", "folders only"),
    ("size", "a size"),
    ("dm", "a time of change"),
    ("sort", "an order"),
    ("audio", "a kind of file"),
    ("zip", "a kind of file"),
    ("doc", "a kind of file"),
    ("exe", "a kind of file"),
    ("image", "a kind of file"),
    ("video", "a kind of file"),
];

/// What separates the parts of a path, on any system: a text reads the same for every engine.
const SEPARATORS: [char; 2] = ['\\', '/'];

/// Reads `text`. Every term of it is a word or the one folder, or the text is refused.
pub(crate) fn read(text: &str) -> Result<HowRead, NotBuilt> {
    let (mut words, mut below) = (Vec::new(), None);
    for (term, is_quoted) in terms(text) {
        if is_folder(&term, is_quoted) {
            if below.replace(regular(&term)).is_some() {
                return Err(not_built(&term, What::SecondFolder));
            }
        } else if let Some(not_built) = not_a_word(&term, is_quoted) {
            return Err(not_built);
        } else {
            words.push(lower(&term));
        }
    }
    // All of them have to be in a name, so order and repeats change no answer. The longest
    // in bytes are first: they are likely in the fewest names.
    words.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    words.dedup();
    Ok(HowRead { words, below })
}

/// The terms of a text, none empty, each with whether it stood in quotes:
/// - Spaces separate them.
/// - One that begins with `"` goes on to the next `"`, spaces included, or to the end if
///   there is none.
/// - Any other `"` is a letter like the rest; between quotes it is written twice.
pub(crate) fn terms(text: &str) -> Vec<(Cow<'_, str>, bool)> {
    let mut terms = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let term;
        (term, rest) = match rest.strip_prefix('"') {
            Some(rest) => {
                let (term, rest) = quoted(rest);
                ((Cow::from(term), true), rest)
            }
            None => {
                let (term, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                ((Cow::from(term), false), rest)
            }
        };
        if !term.0.is_empty() {
            terms.push(term);
        }
    }
    terms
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

fn not_built(named: &str, what: What) -> NotBuilt {
    let named = named.to_string();
    NotBuilt { named, what }
}

/// Whether `term` is a full path, which may hold anything, or a drive alone. Quotes make
/// letters of the second only.
fn is_folder(term: &str, is_quoted: bool) -> bool {
    let after_drive = after_drive(term);
    term.starts_with('/')
        || term.starts_with(r"\\")
        || after_drive.is_some_and(|rest| rest.starts_with(SEPARATORS))
        || (!is_quoted && after_drive == Some(""))
}

/// What `term`, which is no folder, is if it is no word. The order is part of the rules: what
/// follows a word with a colon may hold a sign.
fn not_a_word(term: &str, is_quoted: bool) -> Option<NotBuilt> {
    let not_built = |named: &str, what| Some(not_built(named, what));
    // Quotes make letters of everything else.
    if is_quoted {
        return None;
    }
    if let Some(word) = word_with_colon(term) {
        let is_it = |(form, _): &&(&str, &str)| word[..word.len() - 1].eq_ignore_ascii_case(form);
        let asks = FORMS.iter().find(is_it).map_or("", |(_, asks)| asks);
        return not_built(word, What::Other(asks));
    }
    let sign_of = |letter: char| SIGNS.iter().find(|(sign, _)| *sign == letter);
    let is_plain =
        |text: &str| !text.contains(SEPARATORS) && !text.chars().any(|l| sign_of(l).is_some());
    if let Some(ending) = term.strip_prefix("*.")
        && !ending.is_empty()
        && is_plain(ending)
    {
        return not_built(term, What::Other("names that end so"));
    }
    if let Some((sign, asks)) = term.chars().find_map(sign_of) {
        return not_built(sign.encode_utf8(&mut [0; 4]), What::Other(asks));
    }
    if term.contains(SEPARATORS) {
        return not_built(term, What::Other("a part of a path"));
    }
    None
}

/// What follows the letter of a drive and its colon, if `term` begins with them.
fn after_drive(term: &str) -> Option<&str> {
    let mut letters = term.chars();
    let is_letter = letters
        .next()
        .is_some_and(|letter| letter.is_ascii_alphabetic());
    (is_letter && letters.next() == Some(':')).then_some(letters.as_str())
}

/// The word and its colon that `term` begins with: a letter, then letters, digits or
/// hyphens. A colon after anything else makes no such word.
fn word_with_colon(term: &str) -> Option<&str> {
    let colon = term.find(':')?;
    let word = &term[..colon];
    let is_word = word.starts_with(char::is_alphabetic)
        && word
            .chars()
            .all(|letter| letter.is_alphanumeric() || letter == '-');
    is_word.then(|| &term[..=colon])
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::model::go_on;
    use crate::search::name_contains;
    use crate::{Caller, Entry, Index, Kind, Query, Row, Sort, View, Wanted};

    type TestResult = Result<(), String>;

    fn words_of(text: &str) -> Result<Vec<String>, String> {
        let read = read(text).map_err(|why| format!("{text:?}: {why}"))?;
        Ok(read.words)
    }

    /// What is refused in `text`, and the words that say so.
    fn refused(text: &str) -> Result<(String, String), String> {
        match read(text) {
            Ok(read) => Err(format!("{text:?} was read as {:?}", read.words)),
            Err(why) => Ok((why.named.clone(), why.to_string())),
        }
    }

    /// A line of 64 kB has room for 32,000 times `e`, and every one of them would be
    /// looked for in every name that has an `e`.
    #[test]
    fn a_word_said_again_is_named_once_and_the_longest_first() -> TestResult {
        let text = "e E \"e\" rs readme ".repeat(5000);
        assert_eq!(words_of(&text)?, ["readme", "rs", "e"]);
        // One within another is named too: names are marked by this list.
        assert_eq!(words_of("E  ReadMe")?, ["readme", "e"]);
        assert_eq!(read(""), Ok(HowRead::default()));
        Ok(())
    }

    /// Rule 3. Each was looked for as a letter before.
    #[test]
    fn a_sign_outside_quotes_is_refused_and_named() -> TestResult {
        for (text, sign) in [
            ("a|b", "|"),
            ("|", "|"),
            ("file first|second", "|"),
            ("!a", "!"),
            ("a!", "!"),
            ("<a b>", "<"),
            ("a b>", ">"),
            ("a*b", "*"),
            ("*", "*"),
            ("*.", "*"),
            ("*.*", "*"),
            ("*.a?", "*"),
            ("what?", "?"),
            // A quote that does not begin a term opens nothing.
            ("a\"|\"", "|"),
            ("\"a\"|b", "|"),
            ("\"a b\" c?", "?"),
        ] {
            let (named, words) = refused(text)?;
            assert_eq!(named, sign, "{text}");
            for part in [sign, "not built", "quotes"] {
                assert!(words.contains(part), "{text}: {words}");
            }
        }
        Ok(())
    }

    /// Rule 3, and what the refusals promise: in quotes a sign, a colon and a separator are
    /// letters, so a name that holds one is found.
    #[test]
    fn in_quotes_every_sign_is_a_letter() -> TestResult {
        for letters in [
            "a|b",
            "!important",
            "a<b>c",
            "*.txt",
            "what?",
            "ext:rs",
            "regex:x",
            "c:",
            "c:x",
            "src\\main",
            "a/b",
            "\\x",
            "two words|three",
        ] {
            assert_eq!(words_of(&format!("\"{letters}\""))?, [letters], "{letters}");
            // Quotes that are not closed go on to the end.
            assert_eq!(words_of(&format!("\"{letters}"))?, [letters], "{letters}");
        }
        assert_eq!(words_of("\"A|B\" c \"!\"")?, ["a|b", "!", "c"]);
        Ok(())
    }

    /// Rule 2, for a word that nothing knows and for one that other programs know.
    #[test]
    fn a_word_and_a_colon_is_refused_whatever_the_word() -> TestResult {
        for (text, word) in [
            ("regex:x", "regex:"),
            ("date-modified:x", "date-modified:"),
            ("sha256:x", "sha256:"),
            ("nosuchword:x", "nosuchword:"),
            ("REGEX:", "REGEX:"),
            ("ab:", "ab:"),
            ("a::b", "a:"),
            ("c:x", "c:"),
            ("\u{e9}t\u{e9}:x", "\u{e9}t\u{e9}:"),
            ("readme regex:a|b", "regex:"),
        ] {
            let (named, words) = refused(text)?;
            assert_eq!(named, word, "{text}");
            for part in [word, "not built", "quotes"] {
                assert!(words.contains(part), "{text}: {words}");
            }
        }
        // No word before the colon: letters, as a name on Linux can have them.
        for text in [
            "12:30", ":x", "a_b:c", ".ext:rs", "-a:b", "a.b:c", "x :y", "a :",
        ] {
            assert!(read(text).is_ok(), "{text}: {:?}", read(text));
        }
        Ok(())
    }

    /// The forms that the design takes are told apart from the rest and refused by what
    /// they ask for, so that the task that builds one only turns its refusal into an answer.
    #[test]
    fn a_form_that_is_not_built_yet_is_refused_by_its_name() -> TestResult {
        for (text, form, asks) in [
            ("ext:rs", "ext:", "an ending"),
            ("EXT:.rs", "EXT:", "an ending"),
            ("e ext:mp3;flac", "ext:", "an ending"),
            ("file:", "file:", "files only"),
            ("folder:", "folder:", "folders only"),
            ("size:>100mb", "size:", "a size"),
            ("dm:7days", "dm:", "a time of change"),
            ("sort:name-descending", "sort:", "an order"),
            ("audio:", "audio:", "a kind of file"),
            ("zip:", "zip:", "a kind of file"),
            ("doc:", "doc:", "a kind of file"),
            ("exe:", "exe:", "a kind of file"),
            ("image:", "image:", "a kind of file"),
            ("video:", "video:", "a kind of file"),
            ("*.rs", "*.rs", "names that end so"),
            ("*.tar.gz", "*.tar.gz", "names that end so"),
        ] {
            let (named, words) = refused(text)?;
            assert_eq!(named, form, "{text}");
            for part in [form, asks, "not built", "quotes"] {
                assert!(words.contains(part), "{text}: {words}");
            }
        }
        Ok(())
    }

    /// Rule 1. Quotes around a full path keep its spaces and it is still a folder, so the words
    /// that refuse a second one do not say that quotes would help.
    #[test]
    fn a_full_path_is_a_folder_in_quotes_too_and_a_second_is_refused_by_name() -> TestResult {
        for text in [
            "c:\\code",
            "C:\\",
            "c:/code/",
            "c:",
            "Z:",
            "\\\\server\\share\\dir",
            "/srv/dir",
            "/",
            "\"c:\\my dir\"",
            "\"/srv/my dir\"",
            "\"\\\\server\\share\\my dir\"",
        ] {
            let typed = text.trim_matches('"');
            for text in [format!("{text} Cs"), format!("cs {text}")] {
                let read = read(&text).map_err(|why| why.to_string())?;
                assert_eq!(read.below(), Some(&*regular(typed)), "{text}");
                assert_eq!(read.words(), ["cs"], "{text}");
            }
            let (named, words) = refused(&format!("/a {text}"))?;
            assert_eq!(named, typed, "{text}");
            assert!(
                words.starts_with("below several folders is not built: "),
                "{words}"
            );
            assert!(!words.contains("quotes"), "{words}");
        }
        Ok(())
    }

    /// A refusal is read on a terminal, which would act on these letters. The rest stays as
    /// it was typed: a path keeps its single backslashes.
    #[test]
    fn a_refusal_escapes_the_letters_that_a_terminal_acts_on() -> TestResult {
        for (text, named) in [
            ("/ /a\u{202e}b\u{1b}[31m", r"/a\u{202e}b\u{1b}[31m"),
            ("/ \"c:\\x\u{202e} \u{1b}\"", r"c:\x\u{202e} \u{1b}"),
            ("*.r\u{202e}s", r"*.r\u{202e}s"),
            ("a/\u{1b}", r"a/\u{1b}"),
            ("/ c:\\it's \u{e9}", r"c:\it's"),
        ] {
            let (_, words) = refused(text)?;
            assert!(words.contains(named), "{text:?}: {words:?}");
            assert!(!words.contains(['\u{202e}', '\u{1b}']), "{words:?}");
        }
        Ok(())
    }

    /// Rule 3: a separator in a term that is no full path asks for a word of the path.
    #[test]
    fn a_part_of_a_path_is_refused() -> TestResult {
        for text in ["src\\main", "a/b", "\\x", "x\\", "a b/"] {
            let (named, words) = refused(text)?;
            assert_eq!(Some(&*named), text.split(' ').next_back(), "{text}");
            for part in ["a part of a path", "not built", "quotes"] {
                assert!(words.contains(part), "{text}: {words}");
            }
        }
        Ok(())
    }

    /// What a client rests on when it marks names by the words of `read`: each of them
    /// stands in the name of every row, whichever index answers, and a name that has them
    /// all is a row. For each text some name has its longest word and lacks another.
    #[test]
    fn every_word_that_is_named_stands_in_the_name_of_every_row() -> TestResult {
        let names = [
            "Readme.md",
            "README",
            "e",
            "a|b.Rs",
            "a|b.txt",
            "read me",
            "\u{c4}RGER.rs",
            "\u{c4}RGER.txt",
            "zz",
            "x",
        ];
        let row = |name: &&str| Row {
            path: name.into(),
            entry: Entry {
                kind: Kind::File,
                size: None,
                modified: 0,
            },
        };
        let indexes = Index::both(names.iter().map(row).collect());
        let indexes = indexes.map_err(|why| format!("{why:?}"))?;
        let expected: [(&str, &[&str], usize); 7] = [
            ("E  ReadMe", &["readme", "e"], 2),
            ("\"a|b\" RS b.", &["a|b", "b.", "rs"], 1),
            ("\"read me\" d", &["read me", "d"], 1),
            ("\u{e4}rger .RS r", &["\u{e4}rger", ".rs", "r"], 1),
            ("rs R", &["rs", "r"], 2),
            ("", &[], 10),
            ("zz e", &["zz", "e"], 0),
        ];
        for (text, words, total) in expected {
            let query = Query {
                text,
                sort: Sort::Path,
                limit: 0,
                view: View::All,
                problems: 0,
            };
            let wanted = Wanted::new(&query).map_err(|why| why.to_string())?;
            let named = wanted.read().words();
            assert_eq!(named, words, "{text}");
            for index in &indexes {
                let found = index.search(&wanted, &Caller, &go_on());
                let found = found.map_err(|why| why.to_string())?;
                assert_eq!(found.total(), total, "{text}");
                for row in found.rows() {
                    assert!(name_contains(&row.path, named), "{text}: {row:?}");
                }
                let with_all = |name: &&&str| name_contains(Path::new(name), named);
                assert_eq!(names.iter().filter(with_all).count(), total, "{text}");
            }
        }
        Ok(())
    }
}
