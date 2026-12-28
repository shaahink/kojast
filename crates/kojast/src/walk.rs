//! Stub: finds nothing.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;

use crate::{Error, Index, unix_seconds};

/// Stub.
pub fn walk(root: &Path) -> Result<Index, Error> {
    Ok(Index {
        root: root.to_path_buf(),
        taken_at: unix_seconds(SystemTime::now())?,
        refused: Vec::new(),
        failed: Vec::new(),
        entries: BTreeMap::new(),
    })
}
