//! What is typed and chosen: the folder, the text, the view and the order.

use std::path::PathBuf;

use kojast::View;

use crate::args::Connect;
use crate::engine::List;
use crate::engine::link::Start;
use crate::listing::Order;

/// What is typed and chosen.
pub struct Search {
    /// The engine's program, for an engine of the window's own.
    pub program: PathBuf,
    /// Which engine to use.
    pub connect: Connect,
    /// The field for the folder.
    pub root_text: String,
    /// The folder an engine was last wished for, and how.
    pub started: Option<Start>,
    /// The search box.
    pub text: String,
    /// All, or the tidy view.
    pub view: View,
    /// The order that was asked for.
    pub order: Order,
}

impl Search {
    /// Nothing typed yet, in the view of everything and the usual order.
    pub fn new(program: PathBuf, connect: Connect, root_text: String) -> Self {
        Search {
            program,
            connect,
            root_text,
            started: None,
            text: String::new(),
            view: View::All,
            order: Order::USUAL,
        }
    }

    /// Whether `list` answers what is typed and chosen now.
    pub fn is_answered_by(&self, list: &List) -> bool {
        let asked = &list.asked;
        (asked.text.as_str(), asked.view, asked.order)
            == (self.text.as_str(), self.view, self.order)
    }
}
