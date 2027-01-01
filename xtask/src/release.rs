//! The notes of a release: its section of `CHANGELOG.md` (`docs/versions.md`).

use std::path::Path;

use crate::Result;

pub fn print_notes(version: &str) -> Result<()> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../CHANGELOG.md");
    let changelog = std::fs::read_to_string(file)?;
    println!("{}", section(&changelog, version)?);
    Ok(())
}

/// What stands under the heading of `version`, up to the next heading of the same level,
/// without the heading, which the title of a release repeats.
fn section(changelog: &str, version: &str) -> Result<String> {
    let is_heading = |line: &str| line.starts_with("## ");
    let is_wanted = |line: &str| is_heading(line) && is_of(&line["## ".len()..], version);
    let headings = changelog.lines().filter(|line| is_wanted(line)).count();
    if headings > 1 {
        return Err(format!("CHANGELOG.md has {headings} headings for {version}").into());
    }
    let mut lines = changelog.lines();
    if !lines.any(is_wanted) {
        return Err(format!("CHANGELOG.md has no heading for {version}").into());
    }
    let notes: Vec<&str> = lines.take_while(|line| !is_heading(line)).collect();
    let notes = notes.join("\n").trim().to_string();
    if notes.is_empty() {
        return Err(format!("CHANGELOG.md says nothing about {version}").into());
    }
    Ok(notes)
}

/// A heading is the version alone, or the version, a comma and a date.
fn is_of(heading: &str, version: &str) -> bool {
    match heading.strip_prefix(version) {
        Some("") => true,
        Some(more) => more.strip_prefix(", ").is_some_and(is_date),
        None => false,
    }
}

/// Of the form year-month-day, as 2026-12-31.
fn is_date(text: &str) -> bool {
    let is_number = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let parts: Vec<&str> = text.split('-').collect();
    parts.iter().all(|part| is_number(part)) && parts.iter().map(|part| part.len()).eq([4, 2, 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

    #[test]
    fn release_notes_is_a_command() {
        let command = crate::parse(["release-notes", "0.1.0"].map(Into::into).into_iter());
        assert!(command.is_ok(), "{:?}", command.err());
    }

    /// The merge of phase three, which was named after the fact.
    #[test]
    fn the_changelog_has_a_section_for_the_first_version() {
        let heading = "## 0.1.0, 2026-12-31";
        assert!(CHANGELOG.lines().any(|line| line == heading));
    }

    #[test]
    fn the_notes_are_the_section_of_this_version_alone() -> Result<()> {
        let text = "# C\n\n## 0.2.0-dev\n\nnew\n\n## 0.1.0, 2026-12-31\n\n### Added\n\n- a\n\n\
                    ## Phase two\n\nold\n";
        assert_eq!(section(text, "0.2.0-dev")?, "new");
        assert_eq!(section(text, "0.1.0")?, "### Added\n\n- a");
        for none in ["0.1.1", "0.2.0", "0.1", ""] {
            assert!(section(text, none).is_err(), "{none}");
        }
        let first = section(CHANGELOG, "0.1.0")?;
        assert!(first.contains("### Added"), "{first}");
        assert!(!first.contains("\n## "), "{first}");
        Ok(())
    }

    /// Also where the next heading stands on the very next line, and at the end of the file.
    #[test]
    fn an_empty_section_has_no_notes() {
        for text in [
            "## 0.1.1\n## 0.1.0\n\nold\n",
            "## 0.1.1, 2027-01-02\n## 0.1.0, 2026-12-31\n\nold\n",
            "## 0.1.1\n\n## 0.1.0\n\nold\n",
            "## 0.1.1\n\n",
            "## 0.1.1",
        ] {
            let why = section(text, "0.1.1").map_err(|why| why.to_string());
            assert_eq!(why, Err("CHANGELOG.md says nothing about 0.1.1".into()));
        }
    }

    /// Else the notes of one of them would be left out without a word.
    #[test]
    fn two_headings_of_one_version_are_an_error() {
        for second in ["0.1.1", "0.1.1, 2027-01-02"] {
            let text = format!("## 0.1.1\n\na\n\n## 0.1.0\n\nb\n\n## {second}\n\nc\n");
            let why = section(&text, "0.1.1").map_err(|why| why.to_string());
            assert_eq!(why, Err("CHANGELOG.md has 2 headings for 0.1.1".into()));
            assert!(section(&text, "0.1.0").is_ok());
        }
    }

    #[test]
    fn only_a_date_can_follow_the_version_in_a_heading() {
        let notes = |heading: &str| section(&format!("## {heading}\n\na\n"), "0.1.1").is_ok();
        assert!(notes("0.1.1") && notes("0.1.1, 2027-01-02"));
        for wrong in [
            "DATE",
            "",
            "2027-1-2",
            "2027-01",
            "2027-01-02 or so",
            "d",
            "20x7-01-02",
        ] {
            assert!(!notes(&format!("0.1.1, {wrong}")), "{wrong}");
        }
        assert!(!notes("0.1.1 2027-01-02"));
    }
}
