//! The kinds of files that a text can name by one word, `audio:` and its kin: for each a table of
//! endings. `audio:` asks for what `ext:` with the whole table asks for, and the answer says in
//! `read` which endings that were. `docs/matches.md` lists each table.
//!
//! An ending is in one table at the most, and one that is as often something else is in none:
//! `ts` is a video and the source of a program, `iso` is no archive to everybody.

/// Each word without its colon, with its endings in lower case and in order.
#[rustfmt::skip]
const TABLES: [(&str, &[&str]); 6] = [
    ("audio", &[
        "aac", "aif", "aiff", "amr", "ape", "au", "flac", "m4a", "m4b", "mid", "midi", "mka",
        "mp2", "mp3", "oga", "ogg", "opus", "wav", "wma",
    ]),
    ("doc", &[
        "csv", "doc", "docm", "docx", "dot", "dotx", "epub", "htm", "html", "odp", "ods", "odt",
        "pdf", "potx", "pps", "ppsx", "ppt", "pptm", "pptx", "rtf", "txt", "xls", "xlsb", "xlsm",
        "xlsx",
    ]),
    ("exe", &["appimage", "bat", "cmd", "com", "exe", "msi", "msix", "msp", "scr"]),
    ("image", &[
        "avif", "bmp", "cr2", "dng", "gif", "heic", "heif", "ico", "jfif", "jpeg", "jpg", "jxl",
        "nef", "png", "psd", "svg", "tga", "tif", "tiff", "webp",
    ]),
    ("video", &[
        "3gp", "asf", "avi", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts",
        "ogv", "vob", "webm", "wmv",
    ]),
    ("zip", &[
        "7z", "arj", "bz2", "cab", "gz", "jar", "lz", "lz4", "lzh", "lzma", "rar", "tar", "tbz2",
        "tgz", "txz", "xz", "z", "zip", "zst",
    ]),
];

/// The endings of the kind with this word, in lower case. `None` if no kind has it.
pub(crate) fn endings_of(word: &str) -> Option<&'static [&'static str]> {
    let table = TABLES.iter().find(|(known, _)| *known == word);
    table.map(|(_, endings)| *endings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::lower;

    /// A repeat would be named twice in `read`, and an ending that is not in lower case, or that
    /// has its dot, is never found.
    #[test]
    fn each_ending_is_in_one_table_as_it_is_looked_for() {
        let mut all: Vec<&str> = Vec::new();
        for (word, endings) in TABLES {
            assert_eq!(endings_of(word), Some(endings));
            assert!(endings.is_sorted(), "{word}");
            all.extend(endings);
        }
        for ending in &all {
            assert_eq!(lower(ending), *ending);
            assert!(!ending.contains(['.', ';', '*']), "{ending}");
            assert_eq!(
                all.iter().filter(|other| *other == ending).count(),
                1,
                "{ending}"
            );
        }
        assert_eq!(endings_of("ext"), None);
    }

    /// Who types `audio:` has to be able to read what it stands for.
    #[test]
    fn the_document_lists_each_table() {
        let document = include_str!("../../../docs/matches.md");
        for (word, endings) in TABLES {
            let row = format!("| `{word}:` | {} |", endings.join(", "));
            assert!(document.contains(&row), "not in docs/matches.md: {row}");
        }
    }
}
