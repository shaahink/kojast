//! The numbered decisions of `docs/matches.md`, one item each, so that a decision
//! the owner changes is an edit here and nowhere else.
//!
//! Two decisions have no item. Decision 8 (when a live root is quiet) belongs to
//! W4: here the driver has stopped before the index is taken. Decision 9 (marker
//! files are ordinary entries) is the absence of any rule about them; a test in
//! `compare.rs` holds it.

use std::collections::BTreeSet;
use std::ffi::OsStr;
#[cfg(not(windows))]
use std::path::Path;

use crate::compare::Kind;

/// Decision 1: times are equal to the whole second, rounded down. Turns a count of
/// `per_second` units since 1970 into that second.
pub fn whole_second(units: i128, per_second: i128) -> i128 {
    units.div_euclid(per_second)
}

/// Decision 2: folder times are not compared
/// (`a_folder_has_a_new_time_when_a_child_comes_or_goes_but_not_when_one_is_edited`).
/// Decision 3: nor are those of links
/// and other kinds.
pub fn time_counts(kind: Kind) -> bool {
    match kind {
        Kind::File => true,
        Kind::Folder => false,
        Kind::Link | Kind::Other => false,
    }
}

/// Decision 3: only files have a size that is compared.
pub fn size_counts(kind: Kind) -> bool {
    match kind {
        Kind::File => true,
        Kind::Folder | Kind::Link | Kind::Other => false,
    }
}

/// Decision 4: nothing below a link is an entry. `dir /s` walks into links
/// (`dir_enters_links_and_dir_al_lists_them_all`), so its lines below one are dropped.
/// `find` does not (`find_lists_a_link_and_does_not_enter_it`).
#[cfg_attr(not(windows), allow(dead_code, reason = "find does not enter links"))]
pub fn is_below_a_link(path: &OsStr, links: &BTreeSet<&OsStr>) -> bool {
    is_below_any(path, links)
}

/// Why a file's size and time may differ. Its path and kind never may.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exemption {
    /// Decision 5: another name of a hard-linked file that was last written
    /// through a different name, the only one it is reported under
    /// (`a_write_through_one_hard_link_is_reported_under_that_name_only`,
    /// `every_kind_of_edit_is_reported_under_the_name_used`).
    HardLinkSibling,
    /// Decision 6: the driver holds it open for writing. It counts again once it is
    /// closed (`a_closed_file_is_reported_after_its_last_write`).
    OpenForWriting,
}

/// Decisions 5 and 6: whether an exempt file's size and time are left alone.
pub fn excuses_size_and_time(exemption: Exemption) -> bool {
    match exemption {
        Exemption::HardLinkSibling => true,
        Exemption::OpenForWriting => true,
    }
}

/// Decision 7: what the driver put below a folder that cannot be listed is not
/// expected of anyone, so an index entry there is extra.
pub fn is_below_an_unlisted_folder(path: &OsStr, unlisted: &BTreeSet<&OsStr>) -> bool {
    is_below_any(path, unlisted)
}

/// Decision 10: Linux fixtures live on ext4, not on the image's overlayfs. Takes
/// the name printed by `stat -f -c %T`, which is one name for ext2, ext3 and ext4
/// (`stat_calls_ext4_by_the_name_of_ext2_and_ext3`).
#[cfg(not(windows))]
pub fn check_file_system(name: &str, root: &Path) -> Result<(), String> {
    if name == "ext2/ext3" {
        return Ok(());
    }
    Err(format!(
        "{root:?} is on {name}, not ext4 (docs/matches.md, decision 10); \
         in Docker, mount a volume there: -v /tmp/kojast"
    ))
}

/// Whether one of the folders that lead to `path` is in `folders`.
fn is_below_any(path: &OsStr, folders: &BTreeSet<&OsStr>) -> bool {
    // Compared as raw bytes: `Path` would treat some different spellings as equal.
    let path = path.as_encoded_bytes();
    folders.iter().any(|folder| {
        if folder.is_empty() {
            return !path.is_empty(); // The root itself.
        }
        let rest = path.strip_prefix(folder.as_encoded_bytes());
        rest.is_some_and(|rest| rest.starts_with(std::path::MAIN_SEPARATOR_STR.as_bytes()))
    })
}
