//! What is typed and chosen: the folder, the text, the view and the order.

use std::path::PathBuf;

use kojast::View;

use crate::args::Connect;
use crate::engine::link::Start;
use crate::engine::{Asked, List};
use crate::listing::Order;

/// What is typed and chosen.
pub struct Search {
    /// The engine's program, for an engine of the window's own.
    pub program: PathBuf,
    /// Which engine to use.
    pub connect: Connect,
    /// The folder this program was started in: one that is named without the way to it is
    /// below it. Empty if the system does not say.
    pub here: PathBuf,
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
            here: PathBuf::new(),
            root_text,
            started: None,
            text: String::new(),
            view: View::All,
            order: Order::USUAL,
        }
    }

    /// The folder `named`, whole, so that it is the same one at the next start, in whatever
    /// folder that is. Otherwise it is as it was given: no link is followed.
    pub fn whole(&self, named: &str) -> PathBuf {
        if self.here.as_os_str().is_empty() {
            return named.into();
        }
        let whole = self.here.join(named);
        // Nothing is asked of the system: the path is whole already, and is put in order.
        std::path::absolute(&whole).unwrap_or(whole)
    }

    /// Whether `list` answers what is typed and chosen now.
    pub fn is_answered_by(&self, list: &List) -> bool {
        self.is_for(&list.asked)
    }

    /// Whether `asked` is what is typed and chosen now.
    pub fn is_for(&self, asked: &Asked) -> bool {
        asked.is_the_search(&self.text, self.view, self.order)
    }
}
