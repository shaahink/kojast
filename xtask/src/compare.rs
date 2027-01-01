//! The three-way comparison: data in, differences out. It reads no files and runs
//! no programs. What counts as a difference is `docs/matches.md`; the numbered decisions
//! of that page are in `decisions.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fmt;

use crate::decisions::{self, Exemption};

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
    Link,
    /// A pipe, socket or device.
    Other,
}

/// What must be true of one path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    pub kind: Kind,
    /// `None` if not known, which leaves the size unchecked.
    pub size: Option<u64>,
    /// Whole seconds since 1970 UTC. `None` if not known, as for a time the driver
    /// did not set.
    pub modified: Option<i128>,
    pub exempt: Option<Exemption>,
}

/// The tree the driver made. Paths are relative to the root and exact.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub entries: BTreeMap<OsString, Expected>,
    /// Folders this user cannot list. What is below them may stay in `entries`.
    pub unlisted: BTreeSet<OsString>,
}

/// One entry as the OS tool or the index reported it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub path: OsString,
    pub kind: Kind,
    pub size: Option<u64>,
    pub modified: Option<i128>,
}

/// Everything the OS tool or the index reported, as it came: a list, so that a
/// path reported twice is seen.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    pub rows: Vec<Row>,
    pub unlisted: Vec<OsString>,
}

/// The listing by the system's own tools.
#[derive(Clone, Debug, Default)]
pub struct OsListing {
    pub listing: Listing,
    /// Where two OS tools contradict each other. Any is a surprise.
    pub conflicts: Vec<String>,
}

/// The ways two listings can differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Missing,
    Extra,
    Duplicate,
    WrongKind,
    WrongSize,
    WrongTime,
    WrongUnlisted,
}

/// One difference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub fault: Fault,
    pub path: OsString,
    pub detail: String,
}

/// What the comparison found.
#[derive(Clone, Debug)]
pub struct Report {
    /// Driver against OS tool: test or platform surprises.
    pub surprises: Vec<Difference>,
    /// OS tool against OS tool: also surprises.
    pub conflicts: Vec<String>,
    /// Index against the disk: product faults. `None` if there was a surprise,
    /// because then nobody knows what the index should hold.
    pub product_faults: Option<Vec<Difference>>,
    /// Files whose size and time were not compared.
    pub exempt: usize,
}

/// The outcome in one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Match,
    ProductFault,
    /// The index never came to rest, so nothing was compared.
    NeverQuiet,
    /// In shadow mode: the map and the blocks do.
    Differs,
    Surprise,
}

/// Compares the driver with the OS tool and then, only if they agree, the index
/// with what they agree on.
pub fn compare(driver: &Tree, os: &OsListing, index: &Listing) -> Report {
    let unlisted = driver.unlisted.iter().map(OsString::as_os_str).collect();
    let mut wanted = driver.clone();
    wanted
        .entries
        .retain(|path, _| !decisions::is_below_an_unlisted_folder(path, &unlisted));
    let exempt = |entry: &&Expected| entry.exempt.is_some_and(decisions::excuses_size_and_time);
    let surprises = differences(&wanted, &os.listing);
    let agreed = surprises.is_empty() && os.conflicts.is_empty();
    Report {
        exempt: wanted.entries.values().filter(exempt).count(),
        product_faults: agreed.then(|| differences(&confirmed(&wanted, &os.listing), index)),
        surprises,
        conflicts: os.conflicts.clone(),
    }
}

/// What the OS tool listed, which the driver has already agreed with, as the truth
/// for the index. It adds the times the driver did not set; only the driver knows
/// which files are exempt.
fn confirmed(driver: &Tree, os: &Listing) -> Tree {
    let entry = |row: &Row| Expected {
        kind: row.kind,
        size: row.size,
        modified: row.modified,
        exempt: driver.entries.get(&row.path).and_then(|e| e.exempt),
    };
    let entries = os.rows.iter().map(|row| (row.path.clone(), entry(row)));
    Tree {
        entries: entries.collect(),
        unlisted: os.unlisted.iter().cloned().collect(),
    }
}

/// Every way `found` differs from `truth`.
fn differences(truth: &Tree, found: &Listing) -> Vec<Difference> {
    let mut all = Vec::new();
    let mut add = |fault, path: &OsStr, detail| {
        all.push(Difference {
            fault,
            path: path.to_os_string(),
            detail,
        });
    };

    let listed: BTreeSet<&OsStr> = found.rows.iter().map(|row| row.path.as_os_str()).collect();
    for (path, expected) in &truth.entries {
        if !listed.contains(path.as_os_str()) {
            add(Fault::Missing, path, format!("{:?}", expected.kind));
        }
    }
    let mut seen = BTreeSet::new();
    for row in &found.rows {
        let path = row.path.as_os_str();
        if !seen.insert(path) {
            add(Fault::Duplicate, path, "listed again".into());
            continue;
        }
        let Some(expected) = truth.entries.get(path) else {
            add(Fault::Extra, path, format!("{:?}", row.kind));
            continue;
        };
        if row.kind != expected.kind {
            let detail = format!("expected {:?}, found {:?}", expected.kind, row.kind);
            add(Fault::WrongKind, path, detail);
            continue;
        }
        if expected
            .exempt
            .is_some_and(decisions::excuses_size_and_time)
        {
            continue;
        }
        if decisions::size_counts(row.kind) && differs(&expected.size, &row.size) {
            let detail = format!("expected {:?}, found {:?}", expected.size, row.size);
            add(Fault::WrongSize, path, detail);
        }
        if decisions::time_counts(row.kind) && differs(&expected.modified, &row.modified) {
            let detail = format!("expected {:?}, found {:?}", expected.modified, row.modified);
            add(Fault::WrongTime, path, detail);
        }
    }

    let unlisted: BTreeSet<OsString> = found.unlisted.iter().cloned().collect();
    for path in truth.unlisted.difference(&unlisted) {
        add(Fault::WrongUnlisted, path, "not reported".into());
    }
    for path in unlisted.difference(&truth.unlisted) {
        add(Fault::WrongUnlisted, path, "should be listable".into());
    }
    all
}

/// An expected value that is not known allows any found value, but a found value
/// must always be there.
fn differs<T: PartialEq>(expected: &Option<T>, found: &Option<T>) -> bool {
    found.is_none() || (expected.is_some() && expected != found)
}

impl Report {
    pub fn verdict(&self) -> Verdict {
        match &self.product_faults {
            None => Verdict::Surprise,
            Some(faults) if faults.is_empty() => Verdict::Match,
            Some(_) => Verdict::ProductFault,
        }
    }
}

/// Every count `docs/matches.md` asks for, zero or not.
const FAULTS: [(Fault, &str); 7] = [
    (Fault::Missing, "missing"),
    (Fault::Extra, "extra"),
    (Fault::Duplicate, "duplicate"),
    (Fault::WrongKind, "wrong kind"),
    (Fault::WrongSize, "wrong size"),
    (Fault::WrongTime, "wrong time"),
    (Fault::WrongUnlisted, "wrong unlisted folder"),
];

/// Differences shown one by one; the counts always cover all of them.
const SHOWN: usize = 20;

fn counts(differences: &[Difference]) -> String {
    let count = |fault| differences.iter().filter(|d| d.fault == fault).count();
    let counts = FAULTS.map(|(fault, name)| format!("{name} {}", count(fault)));
    counts.join(", ")
}

fn write_details(f: &mut fmt::Formatter<'_>, differences: &[Difference]) -> fmt::Result {
    for d in differences.iter().take(SHOWN) {
        let name = FAULTS.iter().find(|(fault, _)| *fault == d.fault);
        let name = name.map_or("difference", |(_, name)| name);
        writeln!(f, "    {name}: {:?} ({})", d.path, d.detail)?;
    }
    if differences.len() > SHOWN {
        writeln!(f, "    and {} more", differences.len() - SHOWN)?;
    }
    Ok(())
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "  driver against OS tool: {}", counts(&self.surprises))?;
        write_details(f, &self.surprises)?;
        for conflict in &self.conflicts {
            writeln!(f, "    OS tools contradict each other: {conflict}")?;
        }
        match &self.product_faults {
            None => writeln!(f, "  index against disk: not judged")?,
            Some(faults) => {
                writeln!(f, "  index against disk: {}", counts(faults))?;
                write_details(f, faults)?;
            }
        }
        writeln!(f, "  exempt files {}", self.exempt)?;
        match self.verdict() {
            Verdict::Match => writeln!(f, "  MATCH: the index matches the disk"),
            Verdict::ProductFault => writeln!(
                f,
                "  PRODUCT FAULT: the index does not match the disk, on which the \
                 driver and the OS tool agree"
            ),
            Verdict::NeverQuiet | Verdict::Differs => Ok(()), // Not found here.
            Verdict::Surprise => writeln!(
                f,
                "  TEST OR PLATFORM SURPRISE: the driver and the OS tool disagree, \
                 so this says nothing about the index"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Fault::*;

    fn path(text: &str) -> OsString {
        text.replace('/', std::path::MAIN_SEPARATOR_STR).into()
    }

    fn row(name: &str, kind: Kind, size: u64, modified: i128) -> Row {
        Row {
            path: path(name),
            kind,
            size: Some(size),
            modified: Some(modified),
        }
    }

    /// A tree with one of everything, and the true listing of it.
    fn agreed() -> (Tree, OsListing, Listing) {
        let rows = vec![
            row("a", Kind::File, 5, 100),
            row("d", Kind::Folder, 4096, 200),
            row("d/b", Kind::File, 0, -3),
            row("link", Kind::Link, 7, 300),
            row("pipe", Kind::Other, 0, 400),
            row("shut", Kind::Folder, 4096, 500),
            row("open", Kind::File, 10, 600),
            row("sibling", Kind::File, 15, 700),
        ];
        let mut tree = Tree::default();
        for row in &rows {
            let is_file = row.kind == Kind::File;
            let expected = Expected {
                kind: row.kind,
                size: row.size.filter(|_| is_file),
                modified: row.modified.filter(|_| is_file),
                exempt: match row.path.to_str() {
                    Some("open") => Some(Exemption::OpenForWriting),
                    Some("sibling") => Some(Exemption::HardLinkSibling),
                    _ => None,
                },
            };
            tree.entries.insert(row.path.clone(), expected);
        }
        let hidden = Expected {
            kind: Kind::File,
            size: Some(1),
            modified: None,
            exempt: None,
        };
        tree.entries.insert(path("shut/hidden"), hidden);
        tree.unlisted.insert(path("shut"));
        let listing = Listing {
            rows,
            unlisted: vec![path("shut")],
        };
        let os = OsListing {
            listing: listing.clone(),
            conflicts: Vec::new(),
        };
        (tree, os, listing)
    }

    fn change(listing: &mut Listing, name: &str, change: impl Fn(&mut Row)) {
        let name = path(name);
        for row in listing.rows.iter_mut().filter(|row| row.path == name) {
            change(row);
        }
    }

    fn short(differences: &[Difference]) -> Vec<(Fault, OsString)> {
        let pairs = differences.iter().map(|d| (d.fault, d.path.clone()));
        pairs.collect()
    }

    /// Breaks the index only, and expects exactly these product faults.
    fn index_faults(break_it: impl Fn(&mut Listing), expected: &[(Fault, &str)]) {
        let (driver, os, mut index) = agreed();
        break_it(&mut index);
        let report = compare(&driver, &os, &index);
        assert_eq!(short(&report.surprises), []);
        let faults = report.product_faults.as_deref().map(short);
        let expected: Vec<_> = expected.iter().map(|(f, p)| (*f, path(p))).collect();
        let verdict = if expected.is_empty() {
            Verdict::Match
        } else {
            Verdict::ProductFault
        };
        assert_eq!(faults, Some(expected));
        assert_eq!(report.verdict(), verdict);
        assert_eq!(report.exempt, 2);
    }

    #[test]
    fn agreement_is_a_match_and_exempt_files_are_counted() {
        index_faults(|_| (), &[]);
    }

    #[test]
    fn a_missing_entry_is_a_product_fault() {
        index_faults(
            |index| index.rows.retain(|row| row.path != "a"),
            &[(Missing, "a")],
        );
    }

    #[test]
    fn an_extra_entry_is_a_product_fault() {
        let extra = |index: &mut Listing| index.rows.push(row("ghost", Kind::File, 1, 1));
        index_faults(extra, &[(Extra, "ghost")]);
    }

    #[test]
    fn a_path_reported_twice_is_a_product_fault() {
        let twice = |index: &mut Listing| index.rows.push(row("a", Kind::File, 5, 100));
        index_faults(twice, &[(Duplicate, "a")]);
    }

    #[test]
    fn a_wrong_kind_is_a_product_fault_and_reported_once() {
        index_faults(
            |index| change(index, "a", |row| row.kind = Kind::Folder),
            &[(WrongKind, "a")],
        );
    }

    #[test]
    fn a_wrong_or_absent_size_is_a_product_fault() {
        for size in [Some(6), None] {
            index_faults(
                |index| change(index, "a", |row| row.size = size),
                &[(WrongSize, "a")],
            );
        }
    }

    #[test]
    fn a_wrong_or_absent_time_is_a_product_fault() {
        for time in [Some(-2), None] {
            index_faults(
                |index| change(index, "d/b", |row| row.modified = time),
                &[(WrongTime, "d/b")],
            );
        }
    }

    #[test]
    fn names_are_compared_exactly() {
        index_faults(
            |index| change(index, "a", |row| row.path = "A".into()),
            &[(Missing, "a"), (Extra, "A")],
        );
        index_faults(
            |index| change(index, "d", |row| row.path = path("d/")),
            &[(Missing, "d"), (Extra, "d/")],
        );
    }

    #[test]
    fn decision_1_times_are_whole_seconds_rounded_down() {
        assert_eq!(decisions::whole_second(1_999, 1_000), 1);
        assert_eq!(decisions::whole_second(-1, 1_000), -1);
        assert_eq!(decisions::whole_second(-1_000, 1_000), -1);
    }

    #[test]
    fn decision_2_folder_times_are_excluded() {
        index_faults(
            |index| change(index, "d", |row| row.modified = Some(0)),
            &[],
        );
    }

    #[test]
    fn decision_3_sizes_and_times_of_folders_links_and_others_are_excluded() {
        for name in ["d", "link", "pipe"] {
            let blank = |row: &mut Row| (row.size, row.modified) = (None, None);
            index_faults(|index| change(index, name, blank), &[]);
        }
    }

    #[test]
    fn decision_4_an_entry_below_a_link_is_extra() {
        let below = |index: &mut Listing| index.rows.push(row("link/x", Kind::File, 1, 1));
        index_faults(below, &[(Extra, "link/x")]);
        let links = BTreeSet::from([OsStr::new("link")]);
        assert!(decisions::is_below_a_link(&path("link/x/y"), &links));
        assert!(!decisions::is_below_a_link(&path("link"), &links));
        assert!(!decisions::is_below_a_link(&path("link2/x"), &links));
    }

    #[test]
    fn decisions_5_and_6_exempt_size_and_time_but_not_path_or_kind() {
        for name in ["sibling", "open"] {
            let stale = |row: &mut Row| (row.size, row.modified) = (Some(1), Some(1));
            index_faults(|index| change(index, name, stale), &[]);
            index_faults(
                |index| change(index, name, |row| row.kind = Kind::Link),
                &[(WrongKind, name)],
            );
            index_faults(
                |index| index.rows.retain(|row| row.path != name),
                &[(Missing, name)],
            );
        }
    }

    #[test]
    fn decision_7_unlisted_folders_must_agree_and_hold_nothing() {
        index_faults(|index| index.unlisted.clear(), &[(WrongUnlisted, "shut")]);
        index_faults(
            |index| index.unlisted.push("d".into()),
            &[(WrongUnlisted, "d")],
        );
        // The driver knows this file is there. The index must not.
        let leaked = |index: &mut Listing| index.rows.push(row("shut/hidden", Kind::File, 1, 1));
        index_faults(leaked, &[(Extra, "shut/hidden")]);
    }

    #[test]
    fn decision_9_marker_files_are_ordinary_entries() {
        let marker = |index: &mut Listing| {
            index.rows.push(row(".kojast-sync-1", Kind::File, 0, 1));
        };
        index_faults(marker, &[(Extra, ".kojast-sync-1")]);
    }

    /// Breaks the OS listing in the way named, with the index at fault as well:
    /// the surprise must win and the index must not be judged.
    fn os_surprise(break_it: impl Fn(&mut OsListing), expected: &[(Fault, &str)]) {
        let (driver, mut os, mut index) = agreed();
        break_it(&mut os);
        index.rows.clear();
        let report = compare(&driver, &os, &index);
        let expected: Vec<_> = expected.iter().map(|(f, p)| (*f, path(p))).collect();
        assert_eq!(short(&report.surprises), expected);
        assert_eq!(report.product_faults, None);
        assert_eq!(report.verdict(), Verdict::Surprise);
    }

    #[test]
    fn driver_and_os_tool_disagreeing_is_a_surprise_not_a_product_fault() {
        os_surprise(
            |os| os.listing.rows.retain(|row| row.path != "a"),
            &[(Missing, "a")],
        );
        os_surprise(
            |os| change(&mut os.listing, "a", |row| row.size = Some(9)),
            &[(WrongSize, "a")],
        );
        // As when run by a user who can read everything.
        os_surprise(
            |os| {
                os.listing.unlisted.clear();
                os.listing.rows.push(row("shut/hidden", Kind::File, 1, 1));
            },
            &[(Extra, "shut/hidden"), (WrongUnlisted, "shut")],
        );
        os_surprise(|os| os.conflicts.push("dir and .NET differ".into()), &[]);
    }

    #[test]
    fn a_time_the_driver_did_not_set_is_checked_against_the_os_tool_alone() {
        let (mut driver, mut os, mut index) = agreed();
        for expected in driver.entries.values_mut() {
            expected.modified = None;
        }
        assert_eq!(compare(&driver, &os, &index).verdict(), Verdict::Match);
        change(&mut index, "a", |row| row.modified = Some(101));
        let report = compare(&driver, &os, &index);
        let faults = report.product_faults.as_deref().map(short);
        assert_eq!(faults, Some(vec![(WrongTime, "a".into())]));
        // Nobody knowing the time must not pass for agreement.
        change(&mut os.listing, "a", |row| row.modified = None);
        assert_eq!(compare(&driver, &os, &index).verdict(), Verdict::Surprise);
    }

    #[test]
    fn the_text_shows_every_count_and_whose_fault_it_is() {
        let (driver, mut os, mut index) = agreed();
        index.rows.retain(|row| row.path != "a");
        let text = compare(&driver, &os, &index).to_string();
        for part in [
            "missing 1",
            "extra 0",
            "duplicate 0",
            "wrong kind 0",
            "wrong size 0",
            "wrong time 0",
            "wrong unlisted folder 0",
            "exempt files 2",
            "PRODUCT FAULT",
        ] {
            assert!(text.contains(part), "no {part:?} in:\n{text}");
        }
        assert!(!text.contains("SURPRISE"), "{text}");
        os.listing.rows.clear();
        let text = compare(&driver, &os, &index).to_string();
        assert!(text.contains("TEST OR PLATFORM SURPRISE"), "{text}");
        assert!(!text.contains("PRODUCT FAULT"), "{text}");
    }
}
