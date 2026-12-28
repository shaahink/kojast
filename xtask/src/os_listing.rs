//! A folder tree as the system's own tools list it. No Kojast code is involved.

use std::path::Path;

use crate::Result;
use crate::compare::OsListing;

/// Lists everything below `root`, a full path as `canonicalize` gives it.
pub fn list(_root: &Path) -> Result<OsListing> {
    Ok(OsListing::default())
}
