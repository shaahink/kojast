//! The rows the window holds of one answer, and the order they are shown in. No input or
//! output.
//!
//! The engine orders by path, or by size with the largest first. Any other order is the
//! window's own, and the window arranges rows only when it holds every match: the first
//! rows of a cut answer, put in another order, would be shown as the first of all and are
//! not. [`settle`] decides which it is.

use std::cmp::Ordering;
use std::path::Path;

use kojast::{Reply, Row, Sort};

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

/// Where the rows are held: in the answer they came with, which gives them by reference only
/// and is not copied; or by themselves.
#[derive(Debug)]
pub enum Rows {
    /// All that were sent.
    Sent(Box<Reply>),
    /// A part of them.
    Kept(Vec<Row>),
}

impl From<Reply> for Rows {
    fn from(reply: Reply) -> Self {
        Rows::Sent(Box::new(reply))
    }
}

impl From<Vec<Row>> for Rows {
    fn from(rows: Vec<Row>) -> Self {
        Rows::Kept(rows)
    }
}

impl std::ops::Deref for Rows {
    type Target = [Row];

    fn deref(&self) -> &[Row] {
        match self {
            Rows::Sent(reply) => reply.rows(),
            Rows::Kept(rows) => rows,
        }
    }
}

/// The rows of one answer in the order they are shown.
#[derive(Debug)]
pub struct Listing {
    rows: Rows,
    /// The place in `rows` of each row shown, if the window has arranged them.
    places: Option<Vec<u32>>,
}

impl Listing {
    /// The rows as the engine sent them, by path or by size.
    pub fn as_sent(rows: impl Into<Rows>) -> Self {
        Listing {
            rows: rows.into(),
            places: None,
        }
    }

    /// Every match, sent by path, in an order of the window's own. Rows that are equal in
    /// it stay in the order of their paths, whichever the direction; a row without a size
    /// comes after all that have one.
    pub fn arranged(rows: impl Into<Rows>, order: Order) -> Self {
        let rows = rows.into();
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

    /// Lets go of all rows but the first `most`, and of their memory.
    pub fn keep_first(&mut self, most: usize) {
        if most < self.len() {
            let first: Vec<Row> = (0..most).filter_map(|at| self.row(at).cloned()).collect();
            *self = Listing::as_sent(first);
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
mod tests;
