//! Names are chosen by whoever makes the file, and a terminal acts on some characters
//! instead of showing them. Those are escaped, in the text for people and in JSON.

use std::borrow::Cow;
use std::io::{self, Write};

use serde::Serialize;
use serde_json::ser::{Formatter, Serializer};

/// Whether a reader of a terminal can be misled by this character: a control character
/// (Unicode's category Cc), one that changes direction (all that have the property
/// `Bidi_Control`), a line or paragraph separator (U+2028, U+2029), or one of the
/// invisible ones that are met most: zero-width space, joiners and no-break space, word
/// joiner, soft hyphen. The list is that of finding S1 in `tracker/phase-3/findings.md`,
/// spelled out by hand. It is not all that Unicode calls a format character (Cf).
pub fn is_misleading(letter: char) -> bool {
    letter.is_control()
        || matches!(letter,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
            | '\u{2028}' | '\u{2029}'
            | '\u{00AD}' | '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}')
}

/// JSON on one line, or a part of it, with these characters as `\uXXXX`. The value is the
/// same: in JSON they can only stand inside a string, never as part of an escape, and
/// there JSON takes both forms for the same character. All have four digits.
pub fn escaped(json: &str) -> Cow<'_, str> {
    if !json.contains(is_misleading) {
        return Cow::Borrowed(json);
    }
    let mut text = String::with_capacity(json.len() + 16);
    for letter in json.chars() {
        if is_misleading(letter) {
            text += &format!("\\u{:04x}", u32::from(letter));
        } else {
            text.push(letter);
        }
    }
    Cow::Owned(text)
}

/// As `serde_json::to_writer`, but [`escaped`].
pub fn write_json(out: impl Write, value: &impl Serialize) -> serde_json::Result<()> {
    value.serialize(&mut Serializer::with_formatter(out, Escaping))
}

struct Escaping;

impl Formatter for Escaping {
    /// Gets what is between the characters that `serde_json` escapes itself.
    fn write_string_fragment<W>(&mut self, out: &mut W, fragment: &str) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        out.write_all(escaped(fragment).as_bytes())
    }
}
