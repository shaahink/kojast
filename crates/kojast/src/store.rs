//! Stub: saves nothing.

use std::path::Path;

use crate::{Error, Index, walk};

impl Index {
    /// Stub.
    pub fn save(&self, _file: &Path) -> Result<(), Error> {
        Ok(())
    }

    /// Stub.
    pub fn load(file: &Path) -> Result<Self, Error> {
        walk(file)
    }
}
