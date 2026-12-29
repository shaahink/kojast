//! Which matches an answer shows. A view hides matches and counts them; the index
//! always holds everything.

use serde::{Deserialize, Serialize};

/// What a search leaves out of its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    /// Nothing.
    All,
    /// What tools make and keep for themselves.
    Tidy,
}
