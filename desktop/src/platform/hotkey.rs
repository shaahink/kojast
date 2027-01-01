//! The key from anywhere, as the settings write it: `Ctrl+Alt+Space` into the numbers that
//! the system takes. No call to it: that is made on the thread of the icon.

/// What is held down, as `RegisterHotKey` counts it.
const HELD: [(&str, u32); 4] = [("alt", 1), ("ctrl", 2), ("shift", 4), ("win", 8)];

/// Keys with a name, by the system's numbers.
const NAMED: [(&str, u32); 9] = [
    ("space", 0x20),
    ("tab", 0x09),
    ("insert", 0x2D),
    ("home", 0x24),
    ("end", 0x23),
    ("pageup", 0x21),
    ("pagedown", 0x22),
    ("pause", 0x13),
    ("capslock", 0x14),
];

/// A key, and what is held down with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    /// The sum of what is held down.
    pub held: u32,
    /// The number of the key.
    pub key: u32,
}

/// The number of one key: a letter, a digit, F1 to F24, or one with a name.
fn number(name: &str) -> Option<u32> {
    if let [one] = name.as_bytes() {
        return one
            .is_ascii_alphanumeric()
            .then(|| u32::from(one.to_ascii_uppercase()));
    }
    let of_function = name
        .strip_prefix('f')
        .and_then(|number| number.parse().ok());
    if let Some(number @ 1..=24) = of_function {
        return Some(0x70 + number - 1);
    }
    let named = NAMED.iter().find(|(one, _)| *one == name);
    named.map(|(_, number)| *number)
}

/// Reads a key. `None` for an empty text, by which the person has none. The error is for a
/// person.
pub fn parse(text: &str) -> Result<Option<Hotkey>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let wrong = |why: &str| format!("the key from anywhere, \"{text}\", {why}");
    let (mut held, mut key) = (0, None);
    for name in text.split('+') {
        let name = name.trim().to_lowercase();
        let modifier = HELD.iter().find(|(one, _)| *one == name);
        match (modifier, number(&name)) {
            (Some((_, one)), _) => held |= one,
            (None, Some(number)) if key.is_none() => key = Some(number),
            (None, Some(_)) => return Err(wrong("names two keys")),
            (None, None) => return Err(wrong(&format!("has a part that is no key: \"{name}\""))),
        }
    }
    match key {
        None => Err(wrong("names no key")),
        // A letter that no program gets any more, or only a large one of it.
        Some(key) if held & !4 == 0 && !(0x70..0x88).contains(&key) => {
            Err(wrong("needs Ctrl, Alt or Win with it"))
        }
        Some(key) => Ok(Some(Hotkey { held, key })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_read_as_it_is_written() {
        let key = |held, key| Ok(Some(Hotkey { held, key }));
        assert_eq!(parse("Ctrl+Alt+Space"), key(3, 0x20));
        assert_eq!(parse(" alt + CTRL+ space "), key(3, 0x20));
        assert_eq!(parse("Ctrl+Shift+k"), key(6, 0x4B));
        assert_eq!(parse("Win+7"), key(8, 0x37));
        assert_eq!(parse("F12"), key(0, 0x7B));
        assert_eq!(parse("Alt+F24"), key(1, 0x87));
        assert_eq!(parse(""), Ok(None));
    }

    #[test]
    fn a_key_that_cannot_be_is_said_with_its_reason() {
        for (text, why) in [
            ("Ctrl+Alt", "names no key"),
            ("Ctrl+A+B", "names two keys"),
            ("Ctrl+Sapce", "no key: \"sapce\""),
            ("Ctrl+F25", "no key: \"f25\""),
            ("Ctrl++", "no key: \"\""),
            ("K", "needs Ctrl, Alt or Win"),
            ("Shift+K", "needs Ctrl, Alt or Win"),
        ] {
            let said = parse(text).err().unwrap_or_default();
            assert!(said.contains(why) && said.contains(text), "{said}");
        }
    }
}
