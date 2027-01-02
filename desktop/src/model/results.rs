//! The list on the screen: its rows, what is picked, how far one has scrolled, and what
//! the engine said in place of a list.

use std::time::Instant;

use crate::engine::{Cause, List, Refusal, Tried};
use crate::figures::Figures;

/// Where the table is to be scrolled to before it is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scroll {
    /// A row to bring into view.
    pub bring: Option<usize>,
    /// Back to the first row.
    pub to_top: bool,
}

/// A list on its way to the screen, for the timings.
#[derive(Default)]
pub struct Waiting {
    /// The frame that wished for a search whose list is not here yet.
    pub since: Option<Instant>,
    /// A list that a key asked for and that this frame draws for the first time: its
    /// number, and the frame that read the key.
    pub first_drawn: Option<(u64, Instant)>,
    /// The same, one frame later: that frame has been given to the display.
    pub drawn: Option<(u64, Instant)>,
}

/// How the last question for rows ended. It holds while the next one is on its way, so that
/// no line comes and goes with every key, and is then replaced whole. Only the wish for the
/// next rows takes its place at once, since they are wished for once.
#[derive(Debug, Default, PartialEq, Eq)]
pub enum Last {
    /// With a list; or nothing was asked yet.
    #[default]
    Answered,
    /// The next rows of the list on the screen are wished for.
    MoreWished,
    /// The engine sends no more rows of that list, and this is why.
    NoMore(String),
    /// The engine refused it. The list before it stays on the screen.
    Refused(Tried, Refusal),
    /// It went without an answer, and this is why. The list before it stays too.
    Unanswered(Tried, String),
}

/// The list, and where one is in it.
#[derive(Default)]
pub struct Results {
    /// The rows the engine sent last, and what it said with them.
    pub list: Option<Box<List>>,
    /// The words of the list's search, to mark them in the names.
    pub words: Vec<String>,
    /// How the last question for rows ended.
    pub last: Last,
    /// The row that is picked.
    pub picked: Option<usize>,
    /// Where the table goes before it is drawn next.
    pub scroll: Scroll,
    /// What the table last said it drew: the number of its list, and the last row laid
    /// out. The table says so again only when one of the two is another.
    pub in_view: Option<(u64, Option<usize>)>,
    /// What is on its way.
    pub waiting: Waiting,
    /// What the last searches took.
    pub figures: Figures,
}

impl Results {
    /// Whether the engine has refused `text`.
    pub fn refuses(&self, text: &str) -> bool {
        matches!(&self.last, Last::Refused(tried, _) if tried.asked.text == text)
    }

    /// What the last question was, if it brought no rows: those on the screen are then of a
    /// search before it, unless it asked for the same.
    pub fn tried(&self) -> Option<&Tried> {
        match &self.last {
            Last::Refused(tried, _) | Last::Unanswered(tried, _) => Some(tried),
            Last::Answered | Last::MoreWished | Last::NoMore(_) => None,
        }
    }

    /// Whether the last question was for the next rows of the list on the screen, whatever
    /// became of it: they are not asked for again.
    pub fn has_wished_more(&self) -> bool {
        matches!(self.last, Last::MoreWished | Last::NoMore(_))
            || self.tried().is_some_and(|tried| tried.cause == Cause::More)
    }
}
