//! What is asked of an index, and what it answers. The meaning is the product's
//! (`crates/kojast/src/answer.rs`); that it is the same is what `check.rs` finds out.

use kojast::Entry;
use memchr::memmem::Finder;

#[derive(Clone, Debug)]
pub struct Ask {
    pub text: String,
    /// Only what is below this folder; the root's path is empty.
    pub below: Vec<u8>,
    /// Largest first, ties and entries without a size in path order; otherwise path order.
    pub by_size: bool,
    /// The most rows, 0 for all.
    pub limit: usize,
}

impl Ask {
    pub fn text(text: &str) -> Self {
        Ask {
            text: text.into(),
            below: Vec::new(),
            by_size: false,
            limit: 100,
        }
    }

    pub fn most(&self) -> usize {
        if self.limit == 0 {
            usize::MAX
        } else {
            self.limit
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub path: Vec<u8>,
    pub entry: Entry,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub total: usize,
    pub rows: Vec<Row>,
}

/// The fragments of a text, made ready to be looked for.
pub struct Text {
    /// One for each fragment in lower case, the longest first: it is the one looked for in
    /// all names at once, since it is likely to be the rarest.
    pub finders: Vec<Finder<'static>>,
}

impl Text {
    pub fn new(text: &str) -> Self {
        let mut lower: Vec<String> = fragments(text)
            .iter()
            .map(|part| lower_case(part))
            .collect();
        lower.sort_by_key(|part| std::cmp::Reverse(part.len()));
        Text {
            finders: lower
                .iter()
                .map(|part| Finder::new(part).into_owned())
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.finders.is_empty()
    }

    pub fn is_in(&self, name: &[u8]) -> bool {
        let name = lower_name(name);
        self.finders.iter().all(|part| part.find(&name).is_some())
    }
}

/// A name as searches look at it.
pub fn lower_name(name: &[u8]) -> Vec<u8> {
    if name.is_ascii() {
        name.to_ascii_lowercase()
    } else {
        lower_case(&lossy(name)).into_bytes()
    }
}

/// Letter by letter, as the product does it.
fn lower_case(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// What `OsStr::to_string_lossy` gives: on Windows a lone surrogate, three bytes, becomes
/// one replacement character and not three.
fn lossy(name: &[u8]) -> String {
    let mut name = name.to_vec();
    if cfg!(windows) {
        for i in 0..name.len().saturating_sub(2) {
            if name[i] == 0xED && name[i + 1] >= 0xA0 {
                name[i..i + 3].copy_from_slice("\u{FFFD}".as_bytes());
            }
        }
    }
    String::from_utf8_lossy(&name).into_owned()
}

/// Spaces separate; `"` at the beginning of a fragment quotes; `""` within is one `"`.
fn fragments(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut letters = text.chars().peekable();
    while let Some(first) = letters.next() {
        let mut part = String::new();
        if first == '"' {
            while let Some(letter) = letters.next() {
                if letter == '"' && letters.next_if_eq(&'"').is_none() {
                    break;
                }
                part.push(letter);
            }
        } else if first != ' ' {
            part.push(first);
            part.extend(std::iter::from_fn(|| letters.next_if(|&l| l != ' ')));
        }
        if !part.is_empty() {
            found.push(part);
        }
    }
    found
}
