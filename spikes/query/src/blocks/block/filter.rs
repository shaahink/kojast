//! New in this experiment: what a filter asks of the columns a block has already.

use super::{Block, bits, kind_bits};
use crate::{Kind, fault};

/// One thing asked of an entry beside its name's words.
#[derive(Clone, Debug)]
pub enum Filter {
    /// The name ends in one of these, each in lower case with its dot; and it is no folder.
    Ending(Vec<Vec<u8>>),
    Kind(Kind),
    /// Larger than so many bytes.
    Over(u64),
    /// Changed at this second or later.
    Since(i64),
}

impl Block {
    /// The text that searches look at.
    pub fn lower_name(&self, at: usize) -> &[u8] {
        &self.names[self.bytes_of(at..at + 1)]
    }

    pub fn modified(&self, at: usize) -> i64 {
        match self.flags[at] & super::WIDE {
            0 => self.times[at].into(),
            _ => self.entry(at).modified,
        }
    }

    /// Takes the bits of the entries out that the filter does not let through.
    pub fn keep(&self, found: &mut [u64], filter: &Filter) {
        match filter {
            Filter::Ending(endings) => self.keep_if(found, |at| {
                let name = self.bytes_of(at..at + 1);
                let ends = |ending: &Vec<u8>| {
                    let start = if fault("ending") { 0 } else { name.start };
                    name.end >= start + ending.len() && self.names[..name.end].ends_with(ending)
                };
                !self.is_folder(at) && endings.iter().any(ends)
            }),
            Filter::Kind(kind) => {
                let wanted = kind_bits(*kind);
                self.keep_if(found, |at| self.flags[at] & super::KIND == wanted);
            }
            Filter::Over(size) => self.keep_if(found, |at| self.size(at).is_some_and(|s| s > *size)),
            Filter::Since(time) => {
                let time = time + i64::from(fault("time"));
                self.keep_if(found, |at| self.modified(at) >= time);
            }
        }
    }

    fn keep_if(&self, found: &mut [u64], is_let_through: impl Fn(usize) -> bool) {
        for (i, word) in found.iter_mut().enumerate() {
            let mut rest = *word;
            while rest != 0 {
                let bit = rest.trailing_zeros();
                rest &= rest - 1;
                *word &= !(u64::from(!is_let_through(i * 64 + bit as usize)) << bit);
            }
        }
    }

    /// Takes the bits out that are not in `from..to`.
    pub fn cut(found: &mut [u64], from: usize, to: usize) {
        for (i, word) in found.iter_mut().enumerate() {
            *word &= bits::within(i, from, to);
        }
    }
}
