//! A folder's listing as one change of the blocks: only what differs is written, and what
//! is new or gone goes in one pass over the blocks concerned.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::Path;

use super::block::Name;
#[cfg(test)]
use super::fault;
use super::{Blocks, Misfit, Place, Swap, depth_below, path};
use crate::{Entry, Kind};

impl Blocks {
    /// Makes the names directly in `folder` those of its listing, except those that later
    /// events have `touched` and those whose details `failed`: they stay as they are known.
    /// A folder that stays keeps what is known below it.
    ///
    /// Gives every name that had an entry and has none now, and every one that was a folder
    /// and is none now, in order. After an error nothing is changed.
    pub fn set_children(
        &mut self,
        folder: &Path,
        listed: &BTreeMap<OsString, Entry>,
        touched: &BTreeSet<OsString>,
        failed: &BTreeSet<OsString>,
    ) -> Result<Vec<OsString>, Misfit> {
        let is_kept = |name: &OsString| touched.contains(name) || failed.contains(name);
        let known = path::to_bytes(folder).and_then(|bytes| Some((self.below(&bytes)?, bytes)));
        let mut names = Vec::with_capacity(listed.len());
        for (name, entry) in listed.iter().filter(|(name, _)| !is_kept(name)) {
            let bytes = path::name_bytes(name).filter(|_| known.is_some());
            let bytes = bytes.ok_or_else(|| Misfit::NoFolder(folder.join(name)))?;
            names.push((bytes, *entry));
        }
        let Some(((mut place, end), bytes)) = known else {
            return Ok(Vec::new()); // Nothing is to be put in, and nothing can be below it.
        };
        let Some(depth) = depth_below(&bytes) else {
            return Err(Misfit::TooLong(folder.to_path_buf()));
        };
        let ready = |(name, entry): (_, Entry)| match Name::new(name, self.limits) {
            Some(name) => Ok((name, entry)),
            None => Err(Misfit::TooLong(folder.join(path::to_os(name.to_vec())))),
        };

        #[cfg(test)]
        let end = match fault::is_on(fault::Fault::SecondBlockForgotten) {
            true => end.min((place.0 + 1, 0)),
            false => end,
        };

        // The names known, listed and kept are each in order, so one pass meets them all.
        let mut listed = names.into_iter().peekable();
        let mut keep = touched
            .union(failed)
            .map(|name| name.as_encoded_bytes())
            .peekable();
        let (mut edits, mut swaps) = (Vec::new(), Vec::new());
        let (mut gone, mut name) = (Vec::new(), Vec::new());
        while place < end {
            let block = &self.list[place.0];
            name.clear();
            name.extend(block.name(place.1));
            let next = self.end_of(place);
            while let Some(new) = listed.next_if(|(listed, _)| **listed < *name) {
                swap_at(&mut swaps, place, place).run.push(ready(new)?);
            }
            while keep.next_if(|kept| **kept < *name).is_some() {}
            let is_kept = keep.peek().is_some_and(|kept| **kept == *name);
            #[cfg(test)]
            let is_kept = is_kept && !fault::is_on(fault::Fault::TouchedIsRemoved);
            if is_kept {
                // It stays, and what is new after it does not go in with what is before it.
                place = next;
                continue;
            }
            if let Some((_, now)) = listed.next_if(|(listed, _)| **listed == *name) {
                let was = block.entry(place.1);
                if now != was {
                    edits.push((place, now));
                }
                if was.kind == Kind::Folder && now.kind != Kind::Folder {
                    gone.push(path::to_os(name.clone()));
                    let below = self.after(place);
                    if below < next {
                        swap_at(&mut swaps, below, next);
                    }
                }
            } else {
                gone.push(path::to_os(name.clone()));
                swap_at(&mut swaps, place, next);
            }
            place = next;
        }
        for new in listed {
            swap_at(&mut swaps, end, end).run.push(ready(new)?);
        }

        // The edits first, while their places are right.
        for (place, entry) in edits {
            self.set(place, entry);
        }
        self.swap(&bytes, depth, &swaps);
        Ok(gone)
    }
}

/// The swap in which the entries between two places go. If the last one ends at the first
/// place, it is that one, made longer: nothing that stays is between them.
fn swap_at<'l, 'a>(swaps: &'l mut Vec<Swap<'a>>, from: Place, to: Place) -> &'l mut Swap<'a> {
    if swaps.last().is_none_or(|last| last.to != from) {
        let run = Vec::new();
        swaps.push(Swap { from, to, run });
    }
    let last = swaps.len() - 1;
    swaps[last].to = to;
    &mut swaps[last]
}
