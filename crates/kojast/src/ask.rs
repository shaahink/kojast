//! STUB: only the interface, so that the tests compile and fail.
#![allow(dead_code, unused_variables, missing_docs)]
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::serve::system::{Client, User};

#[derive(Debug)]
pub enum NotAnswered {
    NoEngine {
        asked: Option<PathBuf>,
        served: Vec<PathBuf>,
    },
    WhichRoot(Vec<PathBuf>),
    Failed(String),
}

impl std::fmt::Display for NotAnswered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for NotAnswered {}

pub fn ask(
    folder: &Path,
    root: Option<&Path>,
    request: &str,
    give_up: Duration,
) -> Result<Vec<u8>, NotAnswered> {
    Err(NotAnswered::Failed("not built".into()))
}

pub(crate) fn reach(
    folder: &Path,
    root: Option<&Path>,
    user: &User,
    until: Instant,
) -> Result<BufReader<Client>, NotAnswered> {
    Err(NotAnswered::Failed("not built".into()))
}

pub(crate) fn exchange(
    folder: &Path,
    root: Option<&Path>,
    request: &str,
    user: &User,
    until: Instant,
) -> Result<Vec<u8>, NotAnswered> {
    Err(NotAnswered::Failed("not built".into()))
}
