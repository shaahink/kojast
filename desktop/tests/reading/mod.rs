//! How the rules test reads a source text: what of it is a comment or a string, where a
//! module of tests ends, and how many fields a struct has. Not a parser: it knows the
//! quotes and the brackets of the language, and no more.

/// A source text twice, both as long as it is and with the same lines: without its
/// comments, and without the insides of its strings too.
pub struct Lexed {
    /// Comments are spaces.
    pub code: String,
    /// Comments and what stands between two quotes are spaces.
    pub bare: String,
}

/// What the text at a place begins.
enum Piece {
    Comment,
    /// With so many bytes before its inside, and after it.
    Quoted(usize, usize),
    Plain,
}

/// Where the string ends that begins at the beginning of `text`, after `opens` bytes: at
/// `closes`, and not at one that a backslash stands before, if `escapes`.
fn end_of_string(text: &str, opens: usize, closes: &str, escapes: bool) -> usize {
    let mut at = opens;
    while at < text.len() {
        if escapes && text[at..].starts_with('\\') {
            at += 1;
            at += text[at..].chars().next().map_or(0, char::len_utf8);
        } else if text[at..].starts_with(closes) {
            return at + closes.len();
        } else {
            at += text[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    text.len()
}

/// Where the comment ends that begins with `/*`: the language has them inside each other.
fn end_of_block(text: &str) -> usize {
    let (mut at, mut depth) = (0, 0);
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with("/*") {
            (at, depth) = (at + 2, depth + 1);
        } else if rest.starts_with("*/") {
            (at, depth) = (at + 2, depth - 1);
            if depth == 0 {
                return at;
            }
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    text.len()
}

/// The piece that begins `text`, and its length in bytes. `in_a_name`: the letter before it
/// is of a name, so that an `r` there begins no string.
fn piece(text: &str, in_a_name: bool) -> (Piece, usize) {
    let one = text.chars().next().map_or(1, char::len_utf8);
    if text.starts_with("//") {
        return (Piece::Comment, text.find('\n').unwrap_or(text.len()));
    }
    if text.starts_with("/*") {
        return (Piece::Comment, end_of_block(text));
    }
    if text.starts_with('"') {
        return (Piece::Quoted(1, 1), end_of_string(text, 1, "\"", true));
    }
    let after_r = text.strip_prefix("br").or(text.strip_prefix('r'));
    if let (Some(after), false) = (after_r, in_a_name) {
        let signs = after.len() - after.trim_start_matches('#').len();
        if after[signs..].starts_with('"') {
            let opens = text.len() - after.len() + signs + 1;
            let closes = format!("\"{}", "#".repeat(signs));
            let ends = end_of_string(text, opens, &closes, false);
            return (Piece::Quoted(opens, closes.len()), ends);
        }
    }
    // A letter in quotes; a name after one quote is a lifetime.
    let inside = text.strip_prefix('\'').unwrap_or_default();
    let after_one = inside.chars().next().map_or(0, char::len_utf8);
    if inside.starts_with('\\') || inside[after_one..].starts_with('\'') {
        return (Piece::Quoted(1, 1), end_of_string(text, 1, "'", true));
    }
    (Piece::Plain, one)
}

/// `text` as spaces, with its lines.
fn blank(text: &str) -> String {
    let blank = |byte| if byte == b'\n' { '\n' } else { ' ' };
    text.bytes().map(blank).collect()
}

/// Takes a source text apart.
pub fn lexed(text: &str) -> Lexed {
    let (mut code, mut bare) = (String::new(), String::new());
    let mut at = 0;
    while at < text.len() {
        let of_a_name = |letter: char| letter.is_alphanumeric() || letter == '_';
        let in_a_name = text[..at].ends_with(of_a_name);
        let (piece, length) = piece(&text[at..], in_a_name);
        let whole = &text[at..at + length];
        match piece {
            Piece::Plain => {
                code.push_str(whole);
                bare.push_str(whole);
            }
            Piece::Comment => {
                code.push_str(&blank(whole));
                bare.push_str(&blank(whole));
            }
            Piece::Quoted(opens, closes) => {
                code.push_str(whole);
                let ends = (whole.len().saturating_sub(closes)).max(opens);
                bare.push_str(&whole[..opens]);
                bare.push_str(&blank(&whole[opens..ends]));
                bare.push_str(&whole[ends..]);
            }
        }
        at += length;
    }
    Lexed { code, bare }
}

/// The pieces of a list, apart at the commas that stand in no bracket inside it.
fn pieces(list: &str) -> Vec<&str> {
    let (mut depth, mut begins, mut found) = (0, 0, Vec::new());
    for (at, letter) in list.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                found.push(&list[begins..at]);
                begins = at + 1;
            }
            _ => {}
        }
    }
    found.push(&list[begins..]);
    found
        .into_iter()
        .filter(|one| !one.trim().is_empty())
        .collect()
}

/// Every whole path in `tree`, what stands after `use` and `before` it.
fn paths_in(before: &str, tree: &str, found: &mut Vec<String>) {
    let tree = tree.trim();
    match (tree.find('{'), tree.rfind('}')) {
        (Some(opens), Some(closes)) => {
            let before = format!("{before}{}", &tree[..opens]);
            for piece in pieces(&tree[opens + 1..closes]) {
                paths_in(&before, piece, found);
            }
        }
        _ => found.push(format!("{before}{tree}")),
    }
}

/// What a source text without its comments takes in by `use`, each path whole and with the
/// number of the line it begins in, from 0: `use std::{env, fs::File};` takes in `std::env`
/// and `std::fs::File`.
pub fn taken_in(code: &str) -> Vec<(usize, String)> {
    let (mut all, mut at) = (Vec::new(), 0);
    for (number, line) in code.split_inclusive('\n').enumerate() {
        let begins = line.trim_start();
        // `pub use` and `pub(crate) use` too.
        let after = match begins.starts_with("pub") {
            true => begins.split_once(' ').map_or("", |(_, after)| after),
            false => begins,
        };
        if let Some(rest) = after.strip_prefix("use ") {
            let begins = at + line.len() - rest.len();
            let ends = code[begins..].find(';').unwrap_or(code.len() - begins);
            let mut found = Vec::new();
            paths_in("", &code[begins..begins + ends], &mut found);
            all.extend(found.into_iter().map(|path| (number, path)));
        }
        at += line.len();
    }
    all
}

/// How many pieces a list has: what stands between its commas, those inside other brackets
/// apart.
fn pieces_of(list: &str) -> usize {
    let (mut depth, mut count, mut is_empty, mut before) = (0, 0, true, ' ');
    for letter in list.chars() {
        match letter {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            // Not the arrow of a function's type.
            '>' if before != '-' => depth -= 1,
            _ => {}
        }
        if letter == ',' && depth == 0 {
            (count, is_empty) = (count + usize::from(!is_empty), true);
        } else if !letter.is_whitespace() {
            is_empty = false;
        }
        before = letter;
    }
    count + usize::from(!is_empty)
}

/// Where the bracket ends that `text` begins with.
fn end_of_bracket(text: &str) -> usize {
    let (mut depth, mut before) = (0, ' ');
    for (at, letter) in text.char_indices() {
        match letter {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '>' if before != '-' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return at;
        }
        before = letter;
    }
    text.len()
}

/// The structs of a source text and how many fields each has, with names or as a tuple,
/// however it is laid out.
pub fn structs(text: &str) -> Vec<(String, usize)> {
    let bare = lexed(text).bare;
    let mut found = Vec::new();
    for (at, word) in bare.match_indices("struct ") {
        let of_a_name = |letter: char| letter.is_alphanumeric() || letter == '_';
        if bare[..at].ends_with(of_a_name) {
            continue;
        }
        let rest = bare[at + word.len()..].trim_start();
        let name = &rest[..rest.find(|letter| !of_a_name(letter)).unwrap_or(rest.len())];
        let mut rest = rest[name.len()..].trim_start();
        if rest.starts_with('<') {
            rest = rest[end_of_bracket(rest) + 1..].trim_start();
        }
        if rest.starts_with("where") {
            let ends = rest.find(['{', ';']).unwrap_or(rest.len());
            rest = &rest[ends..];
        }
        let fields = if rest.starts_with(['{', '(']) {
            pieces_of(&rest[1..end_of_bracket(rest)])
        } else {
            0
        };
        found.push((name.to_string(), fields));
    }
    found
}
