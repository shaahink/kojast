//! One Kojast for each file of settings: a second start hands what it was asked for to the
//! first and ends. On Windows the first is known by a named object of the session, and is
//! reached through the hidden window of its icon; on Linux by a file that it holds and a
//! socket beside it, in the user's folder for the running session.

use std::path::{Path, PathBuf};

#[cfg(unix)]
mod unix;
#[cfg(windows)]
pub mod windows_calls;

#[cfg(unix)]
pub use unix::First;
#[cfg(windows)]
pub use windows_calls::First;

/// What a start of the program is for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum What {
    /// The window is to be seen.
    #[default]
    Show,
    /// The window is to be seen, or put away if it is in front.
    Toggle,
    /// The window is to be seen with this text in its box.
    Search(String),
    /// Kojast is to end, with its engine.
    Quit,
}

/// What one start asks of the one that runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    /// What for.
    pub what: What,
    /// The folder to search, if the command line names one.
    pub root: Option<PathBuf>,
}

/// The longest text that is taken from another start.
pub const LONGEST: usize = 64 << 10;

impl Ask {
    /// As it is handed over: a word, the text searched for, the folder.
    pub fn as_text(&self) -> String {
        let (word, text) = match &self.what {
            What::Show => ("show", ""),
            What::Toggle => ("toggle", ""),
            What::Search(text) => ("search", text.as_str()),
            What::Quit => ("quit", ""),
        };
        let root = self.root.as_ref().map(|root| root.to_string_lossy());
        [word, text, root.as_deref().unwrap_or_default()].join("\0")
    }

    /// Reads what was handed over. `None` if no start of this program wrote it.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        // Dropped: where it is no text.
        let text = std::str::from_utf8(bytes).ok()?;
        let mut parts = text.split('\0');
        let (word, text, root) = (parts.next()?, parts.next()?, parts.next()?);
        let what = match word {
            "show" => What::Show,
            "toggle" => What::Toggle,
            "search" => What::Search(text.into()),
            "quit" => What::Quit,
            _ => return None,
        };
        let root = (!root.is_empty()).then(|| root.into());
        parts.next().is_none().then_some(Ask { what, root })
    }
}

/// Which start this is.
pub enum Role {
    /// The first: it goes on, and holds this as long as it runs.
    First(First),
    /// Another runs, and was told.
    Second,
}

/// The name of the Kojast with this file of settings: another file is another Kojast.
fn name_of(file: &Path) -> String {
    let whole = std::path::absolute(file);
    let whole = whole.unwrap_or_else(|_| file.to_path_buf());
    // FNV-1a: one number for one text, in every build of this program.
    let number = |sum: u64, byte: u8| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    let text = whole.to_string_lossy().into_owned();
    let sum = text.bytes().fold(0xcbf2_9ce4_8422_2325, number);
    format!("kojast-desktop-{sum:016x}")
}

/// Finds out whether this start is the first with this file of settings, and if not, hands
/// `ask` to the one that is. The error says why it cannot be known: then the window runs
/// beside any other.
pub fn take(file: &Path, ask: &Ask) -> Result<Role, String> {
    First::or_hand_over(&name_of(file), ask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_handed_over_is_read_back_the_same() {
        let root = || Some(PathBuf::from("made up/with a space"));
        for (what, root) in [
            (What::Show, None),
            (What::Toggle, root()),
            (What::Search("two words\nand a line".into()), root()),
            (What::Search(String::new()), None),
            (What::Quit, None),
        ] {
            let ask = Ask { what, root };
            assert_eq!(Ask::read(ask.as_text().as_bytes()), Some(ask));
        }
        for other in ["", "show", "close\0\0", "show\0\0\0more"] {
            assert_eq!(Ask::read(other.as_bytes()), None, "{other:?}");
        }
        assert_eq!(Ask::read(&[0xFF, 0, 0]), None);
    }

    #[test]
    fn each_file_of_settings_has_a_kojast_of_its_own() {
        let (one, other) = (
            name_of(Path::new("one.json")),
            name_of(Path::new("other.json")),
        );
        assert_ne!(one, other);
        // By the whole path, so that it is the same from every folder.
        let whole = std::path::absolute("one.json").map(|whole| name_of(&whole));
        assert!(whole.is_ok_and(|whole| whole == one));
    }
}
