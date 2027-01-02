//! Test support: what the blocks are checked against. It is the naive index, a sorted map
//! with a search that looks at every entry (`index/map.rs`), and the answers of both in one
//! form. When the map leaves the product, its files move below this one.

use std::collections::BTreeMap;
use std::path::{MAIN_SEPARATOR_STR, PathBuf};
use std::sync::Arc;

pub(crate) use crate::index::Map as Model;
use crate::index::Map;
use crate::{Entry, Query, Roots, Row, Stop, Stopped, Unread, Wanted};

/// The part of an answer that depends on the entries.
#[derive(Debug, Default, PartialEq)]
pub struct Reply {
    /// Whether the folder that the text names is there. If not, the rest says nothing.
    pub has_folder: bool,
    pub total: usize,
    pub hidden: usize,
    pub rows: Vec<Row>,
}

/// No search is given up.
pub fn go_on() -> Stop {
    Arc::new(|| false)
}

/// What `query` wants of an index whose root is the top of a disk, so that a text names a
/// folder in it as `/folder`.
pub fn wanted(query: &Query) -> Result<Wanted, Unread> {
    let roots = Roots::new(MAIN_SEPARATOR_STR.as_ref(), None);
    Ok(Wanted::new(query)?.within(&roots))
}

impl Map {
    pub fn entries(&self) -> &BTreeMap<PathBuf, Entry> {
        &self.entries
    }

    pub fn answer(&self, query: &Query) -> Result<Reply, String> {
        let what = wanted(query).map_err(|why| why.to_string())?;
        let found = match self.search(&what, &go_on()) {
            Err(Stopped::NotInIndex) => return Ok(Reply::default()),
            found => found.map_err(|why| format!("{why:?}"))?,
        };
        Ok(Reply {
            has_folder: true,
            total: found.total,
            hidden: found.hidden,
            rows: found.rows.into_iter().map(crate::index::row).collect(),
        })
    }
}
