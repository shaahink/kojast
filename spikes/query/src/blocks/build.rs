//! Making a run of blocks: from entries that come in path order, and from parts of blocks
//! there are. A whole block that nothing has to be added to is shared and not copied.

// Copied from `crates/kojast-core/src/blocks` at e3a3da4, without its tests.

use std::ops::Range;
use std::sync::Arc;

use super::block::{Block, Name};
#[cfg(test)]
use super::fault;
use super::{Limits, path};
use crate::Entry;

pub struct Builder {
    limits: Limits,
    done: Vec<Arc<Block>>,
    /// The block that grows. Empty if the next entry begins one.
    open: Block,
}

impl Builder {
    pub fn new(limits: Limits) -> Self {
        Builder {
            limits,
            done: Vec::new(),
            open: Block::default(),
        }
    }

    /// Puts an entry behind all that is there. `depth` is how many names `folder` has.
    pub fn push(&mut self, folder: &[u8], depth: u16, name: &Name, entry: Entry) {
        let has_room = |block: &Block| block.has_room(self.limits, 1, name.len());
        if self.open.is_empty() {
            // Goes on with a block that was shared, or each run would begin a new one.
            if let Some(last) = self.done.pop_if(|last| has_room(last)) {
                self.open = Arc::unwrap_or_clone(last);
            }
        } else if !has_room(&self.open) {
            self.close();
        }
        if self.open.is_empty() {
            self.open.first = path::join(folder, name.exact);
        }
        self.open.push(depth, name, entry);
    }

    /// Puts these entries of a block behind all that is there.
    pub fn copy(&mut self, block: &Arc<Block>, range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        let name_bytes = block.bytes_of(range.clone()).len();
        let has_room = self.open.has_room(self.limits, range.len(), name_bytes);
        if range == (0..block.len()) && (self.open.is_empty() || !has_room) {
            self.close();
            self.done.push(Arc::clone(block));
            return;
        }
        if !has_room {
            self.close();
        }
        self.add(block, range);
    }

    /// Puts all entries of a block behind all that is there, each block full before the
    /// next begins.
    pub fn fill(&mut self, block: &Block) {
        let mut from = 0;
        while from < block.len() {
            let is_in = |to: &usize| {
                let name_bytes = block.bytes_of(from..*to).len();
                self.open.has_room(self.limits, *to - from, name_bytes)
            };
            let to = (from + 1..=block.len()).take_while(is_in).last();
            match to {
                Some(to) => {
                    self.add(block, from..to);
                    #[cfg(test)]
                    if fault::is_on(fault::Fault::PackingDropsOddName) {
                        self.open.drop_odd_name();
                    }
                    from = to;
                }
                None if self.open.is_empty() => {
                    // Not even one has room, which the limits rule out: it stays alone.
                    self.add(block, from..from + 1);
                    from += 1;
                }
                None => self.close(),
            }
        }
    }

    fn add(&mut self, block: &Block, range: Range<usize>) {
        if self.open.is_empty() {
            self.open.first = block.path(range.start, (0, &block.first));
        }
        self.open.add(block, range);
    }

    fn close(&mut self) {
        if !self.open.is_empty() {
            let mut block = std::mem::take(&mut self.open);
            block.shrink();
            self.done.push(Arc::new(block));
        }
    }

    pub fn finish(mut self) -> Vec<Arc<Block>> {
        self.close();
        self.done
    }
}
