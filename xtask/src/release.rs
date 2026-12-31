//! The notes of a release: its section of `CHANGELOG.md` (`docs/versions.md`).

use std::path::Path;

use crate::Result;

pub fn print_notes(version: &str) -> Result<()> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../CHANGELOG.md");
    let changelog = std::fs::read_to_string(file)?;
    println!("{}", section(&changelog, version)?);
    Ok(())
}

/// What stands under the heading `## VERSION, DATE`, without the heading, which the title of
/// a release repeats. A version that is not released yet has no date, so it has no notes.
fn section<'a>(changelog: &'a str, version: &str) -> Result<&'a str> {
    let heading = format!("\n## {version}, ");
    let (_, rest) = changelog.split_once(&heading).ok_or(format!(
        "CHANGELOG.md has no heading \"## {version}, DATE\""
    ))?;
    let (_, rest) = rest.split_once('\n').unwrap_or_default();
    let notes = rest.split("\n## ").next().unwrap_or_default().trim();
    if notes.is_empty() {
        return Err(format!("CHANGELOG.md says nothing about {version}").into());
    }
    Ok(notes)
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
        let text = "# C\n\n## 0.2.0-dev\n\nnew\n\n## 0.1.1, d\n\n## 0.1.0, d\n\n### Added\n\n- a\n\n## Phase two\n\nold\n";
        assert_eq!(section(text, "0.1.0")?, "### Added\n\n- a");
        for none in ["0.1.1", "0.2.0", "0.2.0-dev", "0.1", ""] {
            assert!(section(text, none).is_err(), "{none}");
        }
        let first = section(CHANGELOG, "0.1.0")?;
        assert!(first.starts_with("### Added"), "{first}");
        assert!(!first.contains("\n## "), "{first}");
        Ok(())
    }
}
