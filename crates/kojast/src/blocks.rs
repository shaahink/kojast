//! The compact index: every entry in small blocks, changed in place. Nothing is built yet
//! but its outline, so the model check is red.

mod path;

#[cfg(test)]
mod check;
#[cfg(test)]
mod model;
#[cfg(test)]
mod random;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{Entry, Query, Row};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub entries: usize,
    pub name_bytes: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Misfit {
    NoFolder(PathBuf),
}

pub type Stop = Arc<dyn Fn() -> bool + Send + Sync>;

#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {}

pub struct Wanted;

impl Wanted {
    pub fn new(_: &Query) -> Self {
        Wanted
    }
}

pub struct Caller;

pub struct Hits;

impl Hits {
    pub fn total(&self) -> usize {
        0
    }
    pub fn hidden(&self) -> usize {
        0
    }
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        std::iter::empty()
    }
}

#[cfg(test)]
#[derive(Debug, PartialEq)]
pub struct Reply {
    pub total: usize,
    pub hidden: usize,
    pub rows: Vec<Row>,
}

#[derive(Clone)]
pub struct Blocks;

#[rustfmt::skip]
impl Blocks {
    pub fn with_limits(_: Limits, _: Vec<Row>) -> Result<Self, Misfit> { Ok(Blocks) }
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ { std::iter::empty() }
    pub fn len(&self) -> usize { 0 }
    pub fn get(&self, _: &Path) -> Option<Entry> { None }
    pub fn put(&mut self, _: &Path, _: Entry) -> Result<Option<Entry>, Misfit> { Ok(None) }
    pub fn remove(&mut self, _: &Path) {}
    pub fn clear_below(&mut self, _: &Path) {}
    pub fn set_children(&mut self, _: &Path, _: &BTreeMap<OsString, Entry>, _: &BTreeSet<OsString>)
        -> Result<Vec<OsString>, Misfit> { Ok(Vec::new()) }
    pub fn search(&self, _: &Wanted, _: &Caller, _: &Stop) -> Result<Hits, Stopped> { Ok(Hits) }
    pub fn pack_some(&mut self, _: usize) -> Result<bool, Misfit> { Ok(true) }
    pub fn is_sound(&self) -> Result<(), String> { Ok(()) }
}
