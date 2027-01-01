//! The list on the screen: its rows, what is picked, how far one has scrolled, and what
//! the engine said in place of a list.

use std::time::Instant;

use crate::engine::List;
use crate::engine::answers::Refusal;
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

/// The list, and where one is in it.
#[derive(Default)]
pub struct Results {
    /// The rows the engine sent last, and what it said with them.
    pub list: Option<Box<List>>,
    /// The words of the list's search, to mark them in the names.
    pub words: Vec<String>,
    /// The text of the search that the engine refused last, and its refusal. The list of
    /// the text before it stays on the screen.
    pub refused: Option<(String, Refusal)>,
    /// Why the engine sends no more rows of this list.
    pub no_more: Option<String>,
    /// A question that went without an answer.
    pub unanswered: Option<String>,
    /// The search in the box is one that got no answer: the rows stay those of the one before
    /// it, until a list comes.
    pub is_left: bool,
    /// The row that is picked.
    pub picked: Option<usize>,
    /// Where the table goes before it is drawn next.
    pub scroll: Scroll,
    /// What the table last said it drew: the number of its list, and the last row laid
    /// out. The table says so again only when one of the two is another.
    pub in_view: Option<(u64, Option<usize>)>,
    /// The list for which more rows were asked for, so that they are asked for once.
    pub more_wished: Option<u64>,
    /// What is on its way.
    pub waiting: Waiting,
    /// What the last searches took.
    pub figures: Figures,
}

impl Results {
    /// Whether the engine has refused `text`.
    pub fn refuses(&self, text: &str) -> bool {
        let refused = self.refused.as_ref();
        refused.is_some_and(|(refused, _)| refused == text)
    }
}
