//! The rows the window holds of one answer, and the order they are shown in. No input or
//! output.
//!
//! The engine orders by path, or by size with the largest first. Any other order is the
//! window's own, and the window arranges rows only when it holds every match: the first
//! rows of a cut answer, put in another order, would be shown as the first of all and are
//! not. [`settle`] decides which it is.

use std::cmp::Ordering;
use std::path::Path;

use kojast::{Row, Sort};

use crate::query::MOST_ROWS;

/// What rows are ordered by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// The whole path: folder by folder, as the index has them.
    Path,
    /// The name alone, ignoring case.
    Name,
    /// The size of a file.
    Size,
    /// The time of the last change.
    Modified,
}

/// An order of rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    /// By what.
    pub by: By,
    /// The largest, the newest or the last in the alphabet first.
    pub descending: bool,
}

impl Order {
    /// The order of a first answer: the engine's, by path.
    pub const USUAL: Order = Order {
        by: By::Path,
        descending: false,
    };

    /// The engine's own order that is this one, if it has it.
    pub fn of_engine(self) -> Option<Sort> {
        match (self.by, self.descending) {
            (By::Path, false) => Some(Sort::Path),
            (By::Size, true) => Some(Sort::Size),
            _ => None,
        }
    }

    /// The order a column gives when it is chosen and the rows are in `self`: the other
    /// direction if they are ordered by it already; else the direction one looks for
    /// first, which is the largest and the newest, and the start of the alphabet.
    pub fn chosen(self, by: By) -> Order {
        let descending = if by == self.by {
            !self.descending
        } else {
            matches!(by, By::Size | By::Modified)
        };
        Order { by, descending }
    }

    /// As words, for the line below the search box.
    pub fn says(self) -> &'static str {
        match (self.by, self.descending) {
            (By::Path, false) => "by path",
            (By::Path, true) => "by path, backwards",
            (By::Name, false) => "by name",
            (By::Name, true) => "by name, backwards",
            (By::Size, true) => "largest first",
            (By::Size, false) => "smallest first",
            (By::Modified, true) => "newest first",
            (By::Modified, false) => "oldest first",
        }
    }
}

/// What to do with an answer so that the rows can be shown in the order that is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Show it: the engine has ordered it so, or the window holds every match and
    /// arranges them.
    Show,
    /// Ask again for every match, at most [`MOST_ROWS`], to arrange them.
    AskAll,
    /// More match than the window ever holds: show them in the engine's order by path
    /// and say so.
    TooMany,
}

/// See [`Step`]. `held` rows came of `total` matches.
pub fn settle(order: Order, held: usize, total: u64) -> Step {
    if order.of_engine().is_some() || held as u64 >= total {
        Step::Show
    } else if total > MOST_ROWS as u64 {
        Step::TooMany
    } else {
        Step::AskAll
    }
}

/// The rows of one answer in the order they are shown.
#[derive(Debug, Default)]
pub struct Listing {
    rows: Vec<Row>,
    /// The place in `rows` of each row shown, if the window has arranged them.
    places: Option<Vec<u32>>,
}

impl Listing {
    /// The rows as the engine sent them, by path or by size.
    pub fn as_sent(rows: Vec<Row>) -> Self {
        Listing { rows, places: None }
    }

    /// Every match, sent by path, in an order of the window's own. Rows that are equal in
    /// it stay in the order of their paths, whichever the direction; a row without a size
    /// comes after all that have one.
    pub fn arranged(rows: Vec<Row>, order: Order) -> Self {
        // A sort that keeps equal rows as they were, on rows that came by path.
        let mut places: Vec<u32> = (0..rows.len() as u32).collect();
        let row = |place: &u32| &rows[*place as usize];
        let turned = |ordering: Ordering| match order.descending {
            true => ordering.reverse(),
            false => ordering,
        };
        match order.by {
            By::Path if order.descending => places.reverse(),
            By::Path => {}
            By::Name => {
                // The keys are made once, not at each comparison.
                let names: Vec<String> = rows.iter().map(|row| lower_name(&row.path)).collect();
                places.sort_by(|a, b| turned(names[*a as usize].cmp(&names[*b as usize])));
            }
            By::Modified => {
                places.sort_by(|a, b| turned(row(a).entry.modified.cmp(&row(b).entry.modified)));
            }
            By::Size => places.sort_by(|a, b| match (row(a).entry.size, row(b).entry.size) {
                (Some(a), Some(b)) => turned(a.cmp(&b)),
                (a, b) => b.is_some().cmp(&a.is_some()),
            }),
        }
        Listing {
            rows,
            places: Some(places),
        }
    }

    /// How many rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// The row shown at `at`, counted from 0.
    pub fn row(&self, at: usize) -> Option<&Row> {
        match &self.places {
            Some(places) => self.rows.get(*places.get(at)? as usize),
            None => self.rows.get(at),
        }
    }

    /// Where the row of this path is shown, so that the row that was picked stays picked
    /// when a new answer replaces the list.
    pub fn place_of(&self, path: &Path) -> Option<usize> {
        let sent = self.rows.iter().position(|row| row.path == path)?;
        match &self.places {
            Some(places) => places.iter().position(|place| *place as usize == sent),
            None => Some(sent),
        }
    }
}

/// The name of a path in lower case, letter by letter, as the engine compares names.
fn lower_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy()
        .chars()
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kojast::{Entry, Kind};

    fn row(path: &str, size: Option<u64>, modified: i64) -> Row {
        let kind = if size.is_some() {
            Kind::File
        } else {
            Kind::Folder
        };
        Row {
            path: path.replace('/', std::path::MAIN_SEPARATOR_STR).into(),
            entry: Entry {
                kind,
                size,
                modified,
            },
        }
    }

    /// In the order of their paths, as the engine sends them.
    fn rows() -> Vec<Row> {
        vec![
            row("a", None, 50),
            row("a/Zeta.txt", Some(10), 30),
            row("a/alpha.txt", Some(300), 10),
            row("b", None, 20),
            row("b/Alpha.txt", Some(10), 30),
            row("b/beta.txt", Some(0), 40),
        ]
    }

    fn shown(listing: &Listing) -> Vec<String> {
        let rows = (0..listing.len()).filter_map(|at| listing.row(at));
        rows.map(|row| row.path.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    fn order(by: By, descending: bool) -> Order {
        Order { by, descending }
    }

    #[test]
    fn rows_as_sent_keep_their_order() {
        let listing = Listing::as_sent(rows());
        assert_eq!(listing.len(), 6);
        assert_eq!(
            shown(&listing),
            [
                "a",
                "a/Zeta.txt",
                "a/alpha.txt",
                "b",
                "b/Alpha.txt",
                "b/beta.txt"
            ]
        );
        assert!(listing.row(6).is_none());
    }

    #[test]
    fn by_name_ignores_case_and_equal_names_stay_in_path_order() {
        let listing = Listing::arranged(rows(), order(By::Name, false));
        assert_eq!(
            shown(&listing),
            [
                "a",
                "a/alpha.txt",
                "b/Alpha.txt",
                "b",
                "b/beta.txt",
                "a/Zeta.txt"
            ]
        );
        let listing = Listing::arranged(rows(), order(By::Name, true));
        assert_eq!(
            shown(&listing),
            [
                "a/Zeta.txt",
                "b/beta.txt",
                "b",
                "a/alpha.txt",
                "b/Alpha.txt",
                "a"
            ]
        );
    }

    #[test]
    fn by_time_the_newest_or_the_oldest_is_first() {
        let listing = Listing::arranged(rows(), order(By::Modified, true));
        assert_eq!(
            shown(&listing),
            [
                "a",
                "b/beta.txt",
                "a/Zeta.txt",
                "b/Alpha.txt",
                "b",
                "a/alpha.txt"
            ]
        );
        let listing = Listing::arranged(rows(), order(By::Modified, false));
        assert_eq!(
            shown(&listing),
            [
                "a/alpha.txt",
                "b",
                "a/Zeta.txt",
                "b/Alpha.txt",
                "b/beta.txt",
                "a"
            ]
        );
    }

    #[test]
    fn by_size_what_has_no_size_is_last_in_both_directions() {
        let listing = Listing::arranged(rows(), order(By::Size, false));
        assert_eq!(
            shown(&listing),
            [
                "b/beta.txt",
                "a/Zeta.txt",
                "b/Alpha.txt",
                "a/alpha.txt",
                "a",
                "b"
            ]
        );
        let listing = Listing::arranged(rows(), order(By::Size, true));
        assert_eq!(
            shown(&listing),
            [
                "a/alpha.txt",
                "a/Zeta.txt",
                "b/Alpha.txt",
                "b/beta.txt",
                "a",
                "b"
            ]
        );
    }

    #[test]
    fn by_path_backwards_is_the_engines_order_turned_round() {
        let listing = Listing::arranged(rows(), order(By::Path, true));
        assert_eq!(
            shown(&listing),
            [
                "b/beta.txt",
                "b/Alpha.txt",
                "b",
                "a/alpha.txt",
                "a/Zeta.txt",
                "a"
            ]
        );
    }

    #[test]
    fn a_row_is_found_again_by_its_path() {
        let path = |text: &str| row(text, None, 0).path;
        let listing = Listing::arranged(rows(), order(By::Name, false));
        assert_eq!(listing.place_of(&path("b/Alpha.txt")), Some(2));
        assert_eq!(listing.place_of(&path("gone")), None);
        let listing = Listing::as_sent(rows());
        assert_eq!(listing.place_of(&path("b/Alpha.txt")), Some(4));
    }

    #[test]
    fn the_engine_has_two_orders_and_the_window_the_rest() {
        assert_eq!(order(By::Path, false).of_engine(), Some(Sort::Path));
        assert_eq!(order(By::Size, true).of_engine(), Some(Sort::Size));
        for own in [
            order(By::Path, true),
            order(By::Size, false),
            order(By::Name, false),
            order(By::Name, true),
            order(By::Modified, false),
            order(By::Modified, true),
        ] {
            assert_eq!(own.of_engine(), None, "{own:?}");
        }
    }

    #[test]
    fn a_column_chosen_again_turns_and_a_new_one_starts_where_one_looks_first() {
        let usual = Order::USUAL;
        assert_eq!(usual.chosen(By::Path), order(By::Path, true));
        assert_eq!(usual.chosen(By::Path).chosen(By::Path), usual);
        assert_eq!(usual.chosen(By::Name), order(By::Name, false));
        assert_eq!(usual.chosen(By::Size), order(By::Size, true));
        assert_eq!(usual.chosen(By::Modified), order(By::Modified, true));
        assert_eq!(
            order(By::Size, true).chosen(By::Size),
            order(By::Size, false)
        );
    }

    /// The rule that keeps a cut answer from being shown in an order it was not cut by.
    #[test]
    fn the_window_arranges_only_what_it_holds_all_of() {
        let by_name = order(By::Name, false);
        // The engine's own orders are shown as they come, cut or not.
        assert_eq!(settle(Order::USUAL, 200, 3_000_000), Step::Show);
        assert_eq!(settle(order(By::Size, true), 200, 3_000_000), Step::Show);
        // Every match is held.
        assert_eq!(settle(by_name, 150, 150), Step::Show);
        assert_eq!(settle(by_name, 0, 0), Step::Show);
        // More match than came, and the window can hold them all.
        assert_eq!(settle(by_name, 200, 5000), Step::AskAll);
        assert_eq!(settle(by_name, 200, MOST_ROWS as u64), Step::AskAll);
        // It cannot.
        assert_eq!(settle(by_name, 200, MOST_ROWS as u64 + 1), Step::TooMany);
        assert_eq!(settle(by_name, MOST_ROWS, 3_000_000), Step::TooMany);
    }

    #[test]
    fn each_order_has_its_words() {
        assert_eq!(Order::USUAL.says(), "by path");
        assert_eq!(order(By::Path, true).says(), "by path, backwards");
        assert_eq!(order(By::Size, true).says(), "largest first");
        assert_eq!(order(By::Size, false).says(), "smallest first");
        assert_eq!(order(By::Name, false).says(), "by name");
        assert_eq!(order(By::Name, true).says(), "by name, backwards");
        assert_eq!(order(By::Modified, true).says(), "newest first");
        assert_eq!(order(By::Modified, false).says(), "oldest first");
    }
}
