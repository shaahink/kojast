//! How the text of a question is read: one parser, for every client. Its rules are those of
//! `reports/Design note, what a question can say.md`, section 2, and `docs/matches.md` says
//! them for whoever types.
//!
//! A text is taken apart into terms (at [`terms`]). A term is a word, which a name must hold,
//! or something else. **Three more are built yet:** a folder, the endings of a name (`ext:rs`,
//! `*.rs`, `audio:`) and a kind (`file:`, `folder:`). Any other word with a colon, a sign and a
//! part of a path are each told apart here and refused by name, never looked for as letters.
//! The task that builds one turns its refusal into a part of [`HowRead`].

use std::borrow::Cow;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::below::regular;
use crate::search::lower;
use crate::{Kind, TooManyWords, kinds};

/// How a text was read: what was looked for. A part that the text did not name is left out
/// of the JSON, and one that a later engine adds is passed over.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HowRead {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) words: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) below: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) endings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name_ends: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) kind: Option<Kind>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) nothing_fits: bool,
}

/// Every term narrows what the others leave. A part is left out if the text did not ask for it,
/// or if its own terms exclude each other (`ext:mp3 ext:flac`); every other part says what was
/// read.
impl HowRead {
    /// Whether the terms of the text exclude each other (`folder: ext:rs`), so that no entry of
    /// any index can match.
    pub fn nothing_fits(&self) -> bool {
        self.nothing_fits
    }

    /// The endings the text asked for, by `ext:` or by a kind such as `audio:`, in lower case
    /// and without the dot before them, none twice. Every row is a file whose name ends in a
    /// dot and one of them. Empty if it asked for none.
    pub fn endings(&self) -> &[String] {
        &self.endings
    }

    /// What every row's name ends in, a file's or any other's, if the text asked for that: of
    /// `*.rs` it is `.rs`, in lower case and with its dot.
    pub fn name_ends(&self) -> Option<&str> {
        self.name_ends.as_deref()
    }

    /// The kind of every row, if the text named one by `file:` or `folder:`.
    pub fn kind(&self) -> Option<Kind> {
        self.kind
    }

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
    /// A form that is built, but not as it was typed, with what to write in its place.
    Instead(&'static str),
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
            What::Instead(form) => write!(f, "{named} is not built: {form}; {in_quotes}"),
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

/// The words with a colon that the design takes and that are not built yet, each with what it
/// asks for. Any other such word is refused as well, so no list of what other programs know is
/// kept.
const FORMS: [(&str, &str); 3] = [
    ("size", "a size"),
    ("dm", "a time of change"),
    ("sort", "an order"),
];

/// What to write in place of a form that is built but was not typed so.
const WRITE_ENDING: &str = "write the ending behind the colon, as in ext:rs";
const WRITE_WHOLE: &str = "write each ending in full, without a sign, as in ext:mp3;flac";
const WRITE_EACH: &str = "an ending of the list is empty, write it as in ext:mp3;flac";
const WRITE_BARE: &str = "write endings without quotation marks, as in ext:mp3;flac";
const WRITE_SPACE: &str = "write a space behind the colon, as in folder: src";

/// What separates the parts of a path, on any system: a text reads the same for every engine.
const SEPARATORS: [char; 2] = ['\\', '/'];

/// Reads `text`. Every term of it is a word or one of the forms that are built, or the text is
/// refused.
pub(crate) fn read(text: &str) -> Result<HowRead, NotBuilt> {
    let (mut read, mut asked) = (HowRead::default(), Asked::default());
    for (term, is_quoted) in terms(text) {
        if is_folder(&term, is_quoted) {
            if read.below.replace(regular(&term)).is_some() {
                return Err(not_built(&term, What::SecondFolder));
            }
        } else if is_quoted {
            read.words.push(lower(&term)); // Quotes make letters of everything else.
        } else {
            match word_with_colon(&term) {
                Some(word) => asked.take_form(&term, word)?,
                None => asked.take_end_of_name(&term, &mut read.words)?,
            }
        }
    }
    asked.narrow(&mut read);
    // All of them have to be in a name, so order and repeats change no answer. The longest
    // in bytes are first: they are likely in the fewest names.
    let words = &mut read.words;
    words.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    words.dedup();
    Ok(read)
}

/// What the terms asked for that are neither words nor a folder, each for itself.
#[derive(Default)]
struct Asked {
    /// Of each `ext:` or kind its endings, each with its dot before it.
    endings: Vec<Vec<String>>,
    /// Of each `*.rs` the one end.
    name_ends: Vec<Vec<String>>,
    kinds: Vec<Kind>,
}

impl Asked {
    /// Takes in `*.` with an ending; else `term` is a word, or refused.
    fn take_end_of_name(&mut self, term: &str, words: &mut Vec<String>) -> Result<(), NotBuilt> {
        if let Some(ending) = term.strip_prefix("*.")
            && is_ending(ending)
        {
            self.name_ends.push(vec![format!(".{}", lower(ending))]);
            return Ok(());
        }
        if let Some((sign, asks)) = term.chars().find_map(sign_of) {
            return Err(not_built(&sign.to_string(), What::Other(asks)));
        }
        if term.contains(SEPARATORS) {
            return Err(not_built(term, What::Other("a part of a path")));
        }
        words.push(lower(term));
        Ok(())
    }

    /// Takes in a term that begins with `word`, which ends with a colon. What follows the colon
    /// may hold a sign, so this is asked first.
    fn take_form(&mut self, term: &str, word: &str) -> Result<(), NotBuilt> {
        let form = word[..word.len() - 1].to_ascii_lowercase();
        let value = &term[word.len()..];
        if form == "ext" {
            let endings = endings_in(value).map_err(|write| not_built(term, What::Instead(write)));
            self.endings.push(endings?);
            return Ok(());
        }
        let kind = match &*form {
            "file" => Some(Kind::File),
            "folder" => Some(Kind::Folder),
            _ => None,
        };
        let table = kinds::endings_of(&form);
        if kind.is_none() && table.is_none() {
            let asks = FORMS.iter().find(|(known, _)| *known == form);
            let asks = asks.map_or("", |(_, asks)| asks);
            return Err(not_built(word, What::Other(asks)));
        }
        if !value.is_empty() {
            return Err(not_built(term, What::Instead(WRITE_SPACE)));
        }
        self.kinds.extend(kind);
        let with_dots = |table: &[&str]| table.iter().map(|ending| format!(".{ending}")).collect();
        self.endings.extend(table.map(with_dots));
        Ok(())
    }

    /// Puts into `read` what is left of each part when its own terms have narrowed each other, and
    /// whether the parts leave anything together.
    fn narrow(self, read: &mut HowRead) {
        let endings = self.endings.into_iter().reduce(|a, b| ends_in_both(&a, &b));
        let name_ends = self
            .name_ends
            .into_iter()
            .reduce(|a, b| ends_in_both(&a, &b));
        let is_one_kind = self.kinds.iter().all(|kind| *kind == self.kinds[0]);
        read.kind = self.kinds.first().copied().filter(|_| is_one_kind);
        let is_empty = |ends: &Option<Vec<String>>| ends.as_ref().is_some_and(Vec::is_empty);
        let of_both = endings.as_ref().zip(name_ends.as_ref());
        read.nothing_fits = !is_one_kind
            || is_empty(&endings)
            || is_empty(&name_ends)
            || is_empty(&of_both.map(|(a, b)| ends_in_both(a, b)))
            || (endings.is_some() && read.kind == Some(Kind::Folder));
        let bare = |ending: String| ending[1..].to_string();
        read.endings = endings.into_iter().flatten().map(bare).collect();
        read.name_ends = name_ends.and_then(|mut ends| ends.pop());
    }
}

/// The endings of a list behind `ext:`, in lower case and in order, each with a dot before it; or
/// what to write in place of the list.
fn endings_in(list: &str) -> Result<Vec<String>, &'static str> {
    if list.contains('"') {
        return Err(WRITE_BARE); // A letter in it, and the term would end at a space.
    }
    let mut endings = Vec::new();
    for ending in list.split(';') {
        let bare = ending.strip_prefix("*.").or(ending.strip_prefix('.'));
        let ending = bare.unwrap_or(ending);
        if !is_ending(ending) {
            return Err(match (ending.is_empty(), list.contains(';')) {
                (true, true) => WRITE_EACH,
                (true, false) => WRITE_ENDING,
                (false, _) => WRITE_WHOLE,
            });
        }
        endings.push(format!(".{}", lower(ending)));
    }
    endings.sort_unstable();
    endings.dedup();
    Ok(endings)
}

/// What a name ends in that ends in one of `some` and in one of `others`, in order: of `.gz` and
/// `.tar.gz` the longer. Empty if no name can.
pub(crate) fn ends_in_both(some: &[String], others: &[String]) -> Vec<String> {
    let pairs = some.iter().flat_map(|a| others.iter().map(move |b| (a, b)));
    let longer = pairs.filter_map(|(a, b)| match a.ends_with(b.as_str()) {
        true => Some(a),
        false => Some(b).filter(|b| b.ends_with(a.as_str())),
    });
    let mut both: Vec<String> = longer.cloned().collect();
    both.sort_unstable();
    both.dedup();
    both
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

fn sign_of(letter: char) -> Option<&'static (char, &'static str)> {
    SIGNS.iter().find(|(sign, _)| *sign == letter)
}

/// Whether `text` can be what a name ends in after a dot: no sign in it, and no separator.
fn is_ending(text: &str) -> bool {
    !text.is_empty() && !text.contains(SEPARATORS) && text.chars().all(|l| sign_of(l).is_none())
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
            ("size:>100mb", "size:", "a size"),
            ("dm:7days", "dm:", "a time of change"),
            ("sort:name-descending", "sort:", "an order"),
            ("ext:rs Size:1", "Size:", "a size"),
        ] {
            let (named, words) = refused(text)?;
            assert_eq!(named, form, "{text}");
            for part in [form, asks, "not built", "quotes"] {
                assert!(words.contains(part), "{text}: {words}");
            }
        }
        Ok(())
    }

    /// DK-E3. What each text is read as, whole: what a part does not name is not there.
    #[test]
    fn endings_and_kinds_are_read_as_what_they_ask_for() -> TestResult {
        let endings = |endings: &[&str]| HowRead {
            endings: endings.iter().map(ToString::to_string).collect(),
            ..HowRead::default()
        };
        let name_ends = |end: &str| HowRead {
            name_ends: Some(end.into()),
            ..HowRead::default()
        };
        let kind = |kind| HowRead {
            kind: Some(kind),
            ..HowRead::default()
        };
        let audio = kinds::endings_of("audio").ok_or("no table")?;
        for (text, expected) in [
            ("ext:rs", endings(&["rs"])),
            ("EXT:.Rs", endings(&["rs"])),
            ("ext:*.rs", endings(&["rs"])),
            ("ext:mp3;.FLAC;*.mp3;Mp3", endings(&["flac", "mp3"])),
            ("ext:c;cs;css", endings(&["c", "cs", "css"])),
            ("ext:tar.gz", endings(&["tar.gz"])),
            // Only one dot is passed over, and a colon is a letter here as in any name.
            ("ext:..rs", endings(&[".rs"])),
            ("ext:a:b", endings(&["a:b"])),
            ("ext:\u{c4}\u{130}", endings(&["\u{e4}i\u{307}"])),
            ("*.Rs", name_ends(".rs")),
            ("*.tar.gz", name_ends(".tar.gz")),
            ("*..rs", name_ends("..rs")),
            ("*.\u{c4}", name_ends(".\u{e4}")),
            // A quotation mark is a letter here, as in any name of Linux.
            ("*.a\"b", name_ends(".a\"b")),
            // Terms of one part: what is left of them, in whatever order.
            ("ext:gz;rs ext:tar.gz;c", endings(&["tar.gz"])),
            ("ext:tar.gz ext:gz;rs ext:z;gz", endings(&["tar.gz"])),
            ("audio: ext:mp3;ogg;rs", endings(&["mp3", "ogg"])),
            ("*.gz *.x.tar.gz *.tar.gz", name_ends(".x.tar.gz")),
            ("*.rs *..rs", name_ends("..rs")),
            ("file: FILE:", kind(Kind::File)),
            ("file:", kind(Kind::File)),
            ("FOLDER:", kind(Kind::Folder)),
            ("Audio:", endings(audio)),
        ] {
            let read = |text: &str| read(text).map_err(|why| format!("{text}: {why}"));
            assert_eq!(read(text)?, expected, "{text}");
            // The order of the terms says nothing, and the other parts stay as they are.
            for text in [format!("{text} B /a Word"), format!("word /a b {text}")] {
                let words = vec!["word".into(), "b".into()];
                let below = Some(regular("/a"));
                let expected = HowRead {
                    words,
                    below,
                    ..expected.clone()
                };
                assert_eq!(read(&text)?, expected, "{text}");
            }
        }
        // Nothing is left, whatever comes after it.
        for text in [
            "*.a *.b",
            "*.b *.a *.b",
            "ext:a ext:b ext:a",
            "file: folder: file:",
        ] {
            let nothing = HowRead {
                nothing_fits: true,
                ..HowRead::default()
            };
            assert_eq!(
                read(text).map_err(|why| why.to_string())?,
                nothing,
                "{text}"
            );
        }
        let both = read("folder: *.rs").map_err(|why| why.to_string())?;
        assert_eq!(
            (both.kind(), both.name_ends()),
            (Some(Kind::Folder), Some(".rs"))
        );
        Ok(())
    }

    /// What the design gives no meaning to is refused, and the words say what to write in place
    /// of it.
    #[test]
    fn a_form_that_is_typed_otherwise_is_refused_with_what_to_write() -> TestResult {
        for (text, named, write) in [
            ("ext:", "ext:", WRITE_ENDING),
            ("song ext: x", "ext:", WRITE_ENDING),
            ("ext:.", "ext:.", WRITE_ENDING),
            ("ext:*.", "ext:*.", WRITE_ENDING),
            ("ext:mp3;", "ext:mp3;", WRITE_EACH),
            ("ext:;mp3", "ext:;mp3", WRITE_EACH),
            ("ext:mp*", "ext:mp*", WRITE_WHOLE),
            ("ext:mp3;fl?c", "ext:mp3;fl?c", WRITE_WHOLE),
            ("ext:*", "ext:*", WRITE_WHOLE),
            ("ext:a/b", "ext:a/b", WRITE_WHOLE),
            ("ext:a\\b", "ext:a\\b", WRITE_WHOLE),
            ("ext:\"rs", "ext:\"rs", WRITE_BARE),
            ("ext:a\"*;", "ext:a\"*;", WRITE_BARE),
            ("folder:src", "folder:src", WRITE_SPACE),
            ("FILE:a|b", "FILE:a|b", WRITE_SPACE),
            ("audio:song", "audio:song", WRITE_SPACE),
        ] {
            let (is_named, words) = refused(text)?;
            assert_eq!(is_named, named, "{text}");
            for part in [named, "not built", write, "quotes"] {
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
            ("ext:r\u{202e}s*", r"ext:r\u{202e}s*"),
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
