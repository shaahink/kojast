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

    #[test]
    fn only_a_date_can_follow_the_version_in_a_heading() {
        let notes = |heading: &str| section(&format!("## {heading}\n\na\n"), "0.1.1").is_ok();
        assert!(notes("0.1.1") && notes("0.1.1, 2027-01-02"));
        for wrong in ["DATE", "", "2027-1-2", "2027-01", "2027-01-02 or so", "d", "20x7-01-02"] {
            assert!(!notes(&format!("0.1.1, {wrong}")), "{wrong}");
        }
        assert!(!notes("0.1.1 2027-01-02"));
    }
}
