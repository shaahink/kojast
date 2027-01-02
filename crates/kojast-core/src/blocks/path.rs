//! Paths as the blocks compare and keep them: the bytes of `OsStr::as_encoded_bytes`,
//! relative to the root, with one separator of the system between two names. The empty
//! path is the root. On Windows such bytes are UTF-8, except that half of a pair of
//! 16-bit units, which has no meaning by itself, is three bytes that UTF-8 does not allow.
//!
//! All that differs by system in the blocks is in this file.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::path::{Component, MAIN_SEPARATOR_STR, Path};

/// One byte on every system.
pub const SEPARATOR: u8 = MAIN_SEPARATOR_STR.as_bytes()[0];

/// The bytes of a path in the one form the blocks know. `None` if it is not made of names
/// alone, as with `..` or an absolute path: nothing in an index has such a path.
pub fn to_bytes(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(path.as_os_str().len());
    for part in path.components() {
        let Component::Normal(name) = part else {
            return None;
        };
        if !bytes.is_empty() {
            bytes.push(SEPARATOR);
        }
        bytes.extend_from_slice(name.as_encoded_bytes());
    }
    Some(bytes)
}

/// The bytes of a name that is in a folder. `None` if it would not be one name there.
pub fn name_bytes(name: &OsStr) -> Option<&[u8]> {
    let mut parts = Path::new(name).components();
    let is_name = parts.next() == Some(Component::Normal(name)) && parts.next().is_none();
    is_name.then_some(name.as_encoded_bytes())
}

/// The name or path with these bytes, which came from one.
#[cfg(unix)]
pub fn to_os(bytes: Vec<u8>) -> OsString {
    std::os::unix::ffi::OsStringExt::from_vec(bytes)
}

/// The name or path with these bytes, which came from one.
#[cfg(windows)]
pub fn to_os(bytes: Vec<u8>) -> OsString {
    let bytes = match String::from_utf8(bytes) {
        Ok(text) => return text.into(),
        Err(e) => e.into_bytes(),
    };
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len());
    for part in bytes.utf8_chunks() {
        units.extend(part.valid().encode_utf16());
        // A half is `ED`, then two bytes with six bits each. It comes here byte by byte,
        // since no part of it is the beginning of anything in UTF-8.
        for byte in part.invalid() {
            let six = u16::from(byte & 0x3F);
            match (byte, units.last_mut()) {
                (0xED, _) => units.push(0xD),
                (_, Some(half)) => *half = *half << 6 | six,
                (_, None) => {}
            }
        }
    }
    std::os::windows::ffi::OsStringExt::from_wide(&units)
}

/// The names in a path, from the root down.
pub fn names(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    path.split(|byte| *byte == SEPARATOR)
        .filter(|name| !name.is_empty())
}

/// The path of the folder and the name in it.
pub fn split(path: &[u8]) -> (&[u8], &[u8]) {
    match path.iter().rposition(|byte| *byte == SEPARATOR) {
        Some(at) => (&path[..at], &path[at + 1..]),
        None => (&[], path),
    }
}

pub fn join(folder: &[u8], name: &[u8]) -> Vec<u8> {
    let mut path = Vec::with_capacity(folder.len() + 1 + name.len());
    path.extend_from_slice(folder);
    if !path.is_empty() {
        path.push(SEPARATOR);
    }
    path.extend_from_slice(name);
    path
}

/// The first `count` names of `path`, or all if it has no more.
pub fn first_names(path: &[u8], count: usize) -> &[u8] {
    let Some(before_last) = count.checked_sub(1) else {
        return &[];
    };
    let mut ends = (0..path.len()).filter(|at| path[*at] == SEPARATOR);
    &path[..ends.nth(before_last).unwrap_or(path.len())]
}

/// Whether a path is below `folder`, which is not the root.
pub fn is_below(path: &[u8], folder: &[u8]) -> bool {
    let rest = path.strip_prefix(folder);
    rest.is_some_and(|rest| rest.first() == Some(&SEPARATOR))
}

/// The order of `Path`, which is that of the product's map: name by name, each byte by
/// byte. So it is the order of the bytes with the separator below every other one.
pub fn compare(a: &[u8], b: &[u8]) -> Ordering {
    let same = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let rank = |path: &[u8]| {
        let next = path.get(same).copied();
        next.map(|byte| (byte != SEPARATOR, byte))
    };
    rank(a).cmp(&rank(b)) // The end of a path, `None`, is below everything.
}

/// A name in lower case, as searches look at it: letter by letter, and with U+FFFD for
/// what is not valid Unicode (`name_contains` in `search.rs`).
pub fn lower(name: &[u8]) -> Vec<u8> {
    if name.is_ascii() {
        return name.to_ascii_lowercase();
    }
    let name = match std::str::from_utf8(name) {
        Ok(text) => Cow::Borrowed(text),
        Err(_) => Cow::Owned(to_os(name.to_vec()).to_string_lossy().into_owned()),
    };
    let letters = name.chars().flat_map(char::to_lowercase);
    letters.collect::<String>().into_bytes()
}

/// Whether a name is `wanted`, which is ASCII, as the system compares names: on Windows
/// the case of ASCII letters does not count (`ends_with` in `view.rs`).
pub fn is_same_name(name: &[u8], wanted: &str) -> bool {
    if cfg!(windows) {
        name.eq_ignore_ascii_case(wanted.as_bytes())
    } else {
        name == wanted.as_bytes()
    }
}

/// Names that are not valid Unicode, each in its own way: on Linux bytes that are no
/// UTF-8, on Windows a lone surrogate (`a_name_need_not_be_unicode_and_is_listed_unchanged`).
#[cfg(test)]
pub fn odd_names() -> Vec<OsString> {
    #[cfg(unix)]
    let odd = |before: &str, after: &str| {
        let bytes = [before.as_bytes(), b"\xFF", after.as_bytes()].concat();
        std::os::unix::ffi::OsStringExt::from_vec(bytes)
    };
    #[cfg(windows)]
    let odd = |before: &str, after: &str| {
        let units = before.encode_utf16().chain([0xD800]);
        let units: Vec<u16> = units.chain(after.encode_utf16()).collect();
        std::os::windows::ffi::OsStringExt::from_wide(&units)
    };
    vec![odd("x", "Y"), odd("", ""), odd("\u{c4}a", ".csproj")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some_paths() -> Vec<OsString> {
        let texts = [
            "",
            "a",
            "A",
            "a b",
            "a!",
            "a.b",
            "a~",
            "ab",
            "\u{e4}",
            "\u{10428}",
            "\u{fffd}",
        ];
        let mut names: Vec<OsString> = texts.map(OsString::from).to_vec();
        names.extend(odd_names());
        let mut paths = names.clone();
        for folder in &names {
            for name in &names {
                let path = Path::new(folder).join(name);
                paths.push(path.join("a").into());
                paths.push(path.into());
            }
        }
        paths
    }

    #[test]
    fn a_path_comes_back_from_its_bytes() {
        for path in some_paths() {
            let bytes = to_bytes(Path::new(&path)).unwrap_or(b"none".to_vec());
            assert_eq!(Path::new(&to_os(bytes)), Path::new(&path));
        }
    }

    /// Every half there is, alone, doubled, and beside text and a whole pair.
    #[cfg(windows)]
    #[test]
    fn every_lone_surrogate_comes_back() {
        use std::os::windows::ffi::OsStringExt;
        for half in 0xD800..=0xDFFF {
            let units = [0x41, half, 0x20AC, half, 0xD83E, 0xDD80, half];
            // Two low halves, or two high ones, side by side are no pair.
            for units in [&units[..], &[half], &[half, half]] {
                let name = OsString::from_wide(units);
                assert_eq!(to_os(name.as_encoded_bytes().to_vec()), name);
            }
        }
    }

    #[test]
    fn the_order_is_that_of_the_map() {
        let paths = some_paths();
        for a in &paths {
            for b in &paths {
                let (a, b) = (Path::new(a), Path::new(b));
                let bytes = to_bytes(a).zip(to_bytes(b));
                let order = bytes.map(|(a, b)| compare(&a, &b));
                assert_eq!(order, Some(a.cmp(b)), "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn a_path_is_taken_apart_and_joined() {
        let path: Vec<u8> = join(&join(b"a", b"b c"), b"d");
        assert_eq!(names(&path).collect::<Vec<_>>(), [&b"a"[..], b"b c", b"d"]);
        assert_eq!(split(&path), (&join(b"a", b"b c")[..], &b"d"[..]));
        assert_eq!(split(b"a"), (&b""[..], &b"a"[..]));
        assert_eq!(names(b"").count(), 0);
        assert_eq!(first_names(&path, 0), b"");
        assert_eq!(first_names(&path, 1), b"a");
        assert_eq!(first_names(&path, 2), join(b"a", b"b c"));
        assert_eq!(first_names(&path, 9), path);
    }

    #[test]
    fn what_is_no_name_is_refused() {
        for name in ["", ".", "..", "a/b", "/", "a/"] {
            assert_eq!(name_bytes(OsStr::new(name)), None, "{name:?}");
        }
        assert_eq!(name_bytes(OsStr::new("a b")), Some(&b"a b"[..]));
        // Windows takes this for a drive and what is in it.
        let is_refused = name_bytes(OsStr::new("a:b")).is_none();
        assert_eq!(is_refused, cfg!(windows));
        assert_eq!(to_bytes(Path::new("a/../b")), None);
        assert_eq!(to_bytes(Path::new("/a")), None);
        // `/` separates on both systems, and there is one form for a path.
        assert_eq!(
            to_bytes(Path::new("a//b/./c/")),
            Some(join(&join(b"a", b"b"), b"c"))
        );
    }

    /// Finding X25 in `tracker/phase-3/findings.md`: a disk written by Linux can hold such a
    /// name, and Windows reads it as a drive. An event's path is taken and a listing is
    /// refused, so the two disagree. Task W30 closes it: the engine then records such a name
    /// as failed before it gets here. Until then this pins what the blocks do.
    #[cfg(windows)]
    #[test]
    fn a_name_like_a_drive_is_put_but_not_listed() -> Result<(), String> {
        use super::super::tests::{file, folder, row};
        use super::super::{Blocks, Misfit};
        let blocks = Blocks::from_rows(vec![row("x", folder())]);
        let mut blocks = blocks.map_err(|why| format!("{why:?}"))?;
        let then = blocks.clone();

        let path = Path::new(r"x\a:b");
        assert_eq!(blocks.put(path, file(1)), Ok(None));
        assert_eq!(blocks.get(path), Some(file(1)));
        let rows = [row("x", folder()), row(path, file(1))];
        assert!(blocks.rows().eq(rows));

        let mut blocks = then;
        let listed = [("a:b".into(), file(1))].into();
        let given = blocks.set_children(
            "x".as_ref(),
            &listed,
            &Default::default(),
            &Default::default(),
        );
        let map = crate::model::Model::from_rows(vec![row("x", folder())]);
        let mut map = map.map_err(|why| why.to_string())?;
        let none = Default::default();
        assert_eq!(map.set_children("x".as_ref(), &listed, &none, &none), given);
        // Even the path in the error has lost its folder: joined, the name replaces it.
        assert_eq!(given, Err(Misfit::NoFolder("a:b".into())));
        assert!(blocks.rows().eq([row("x", folder())]));
        Ok(())
    }

    #[test]
    fn the_case_of_a_name_counts_as_on_the_system() {
        assert!(is_same_name(b".DS_Store", ".DS_Store"));
        assert!(!is_same_name(b".DS_Store2", ".DS_Store"));
        assert_eq!(is_same_name(b".ds_store", ".DS_Store"), cfg!(windows));
    }

    /// The same as the plain way through `to_string_lossy`.
    #[test]
    fn lower_case_is_that_of_the_products_search() {
        for name in some_paths() {
            let letters = name.to_string_lossy();
            let expected: String = letters.chars().flat_map(char::to_lowercase).collect();
            assert_eq!(
                lower(name.as_encoded_bytes()),
                expected.into_bytes(),
                "{name:?}"
            );
        }
    }
}
