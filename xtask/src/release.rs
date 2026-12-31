#[cfg(test)]
mod tests {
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
}
