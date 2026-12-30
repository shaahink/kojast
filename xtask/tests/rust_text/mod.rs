//! Reading Rust text just well enough for the checks in `rules.rs` and `citations.rs`:
//! which part is a comment, and where an item ends. It is no parser.
#![allow(dead_code, reason = "each test program uses a part of it")]

/// Rust text taken apart: the code, with strings empty, and the comments. Both have the
/// lines of the text. A comment within a comment ends both.
pub fn apart(text: &str) -> (String, String) {
    let (mut code, mut comments) = (String::new(), String::new());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let comment = if rest.starts_with("//") {
            Some(rest.find('\n').unwrap_or(rest.len()))
        } else if rest.starts_with("/*") {
            Some(rest.find("*/").map_or(rest.len(), |at| at + 2))
        } else {
            None
        };
        let length = comment.or_else(|| literal(rest));
        let (part, after) = rest.split_at(length.unwrap_or(first.len_utf8()));
        let line_ends = "\n".repeat(part.matches('\n').count());
        let (of_code, of_comments) = match (comment, length) {
            (Some(_), _) => (line_ends, part.into()),
            (None, Some(_)) => (format!("\"\"{line_ends}"), line_ends),
            (None, None) => (part.into(), line_ends),
        };
        code.push_str(&of_code);
        comments.push_str(&of_comments);
        rest = after;
    }
    (code, comments)
}

/// How long the string or character is that `text` begins with, if it does.
fn literal(text: &str) -> Option<usize> {
    if let Some(after) = text.strip_prefix('r') {
        let quoted = after.trim_start_matches('#');
        let hashes = after.len() - quoted.len();
        let end = format!("\"{}", "#".repeat(hashes));
        let inside = quoted.strip_prefix('"')?;
        return Some(1 + hashes + 1 + inside.find(&end)? + end.len());
    }
    if text.starts_with('"') {
        let mut is_escaped = false;
        for (at, c) in text.char_indices().skip(1) {
            match c {
                _ if is_escaped => is_escaped = false,
                '\\' => is_escaped = true,
                '"' => return Some(at + 1),
                _ => {}
            }
        }
    }
    let inside = text.strip_prefix('\'')?;
    if inside.starts_with('\\') {
        return Some(1 + 2 + inside.get(2..)?.find('\'')? + 1);
    }
    let length = inside.chars().next()?.len_utf8();
    inside[length..].starts_with('\'').then_some(length + 2) // Or it is a lifetime.
}

pub fn words(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !c.is_alphanumeric() && c != '_')
}

/// Where the first thing in brackets ends, or the text before `,` or `;` if that is first.
pub fn end_of_first(code: &str) -> usize {
    let mut depth = 0;
    for (at, c) in code.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth <= 1 => return at + 1,
            ')' | ']' | '}' => depth -= 1,
            ',' | ';' if depth == 0 => return at + 1,
            _ => {}
        }
    }
    code.len()
}

/// Where the item ends that begins here, perhaps with more attributes. They, the parameters
/// and the body are each in brackets.
pub fn end_of_item(code: &str) -> usize {
    let mut end = 0;
    while !code[..end].ends_with(['}', ';', ',']) && end < code.len() {
        end += end_of_first(&code[end..]);
    }
    end
}
