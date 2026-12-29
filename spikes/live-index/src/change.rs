//! What can happen to an index: the changes `live.rs` makes to its map, and one it does
//! not make yet. Paths are bytes as in `path.rs`.

use kojast::Entry;

#[derive(Clone, Debug)]
pub enum Change {
    /// An event or a listing says what is at this path now.
    Put(Vec<u8>, Entry),
    /// Nothing is at this path now, so nothing is below it either.
    Remove(Vec<u8>),
    /// What was at the first path is at the second, with all below it. The product sees
    /// a removal and a new folder instead, and reads that folder again.
    Rename(Vec<u8>, Vec<u8>),
    /// A folder was read again: these are the names in it, and no others.
    ListAgain(Vec<u8>, Vec<(Vec<u8>, Entry)>),
}
