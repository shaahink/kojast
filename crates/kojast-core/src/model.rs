//! Test support: what the blocks are checked against. It is the naive index, a sorted map
//! with a search that looks at every entry (`index/map.rs`), and the answers of both in one
//! form. When the product answers from the blocks, the files of the map move below this one.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) use crate::index::Map as Model;
use crate::index::Map;
use crate::{Entry, Query, Row, Stop, Wanted};

/// The part of an answer that depends on the entries.
#[derive(Debug, PartialEq)]
pub struct Reply {
    pub total: usize,
    pub hidden: usize,
    pub rows: Vec<Row>,
}

/// No search is given up.
pub fn go_on() -> Stop {
    Arc::new(|| false)
}

impl Map {
    pub fn entries(&self) -> &BTreeMap<PathBuf, Entry> {
        &self.entries
    }

    pub fn answer(&self, query: &Query) -> Result<Reply, String> {
        let what = Wanted::new(query).map_err(|why| why.to_string())?;
        let found = self.search(&what, &go_on());
        let found = found.map_err(|why| format!("{why:?}"))?;
        Ok(Reply {
            total: found.total,
            hidden: found.hidden,
            rows: found.rows.into_iter().map(crate::index::row).collect(),
        })
    }
}
