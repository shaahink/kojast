//! Saving the index to one JSON file and loading it back. Simple on purpose; the
//! compact, memory-mapped format comes later.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use kojast_core::exact_path;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Error, Index, Problem, Row};

/// Everything known about one root at one moment: what a walk gives and the file holds.
#[derive(Serialize, Deserialize)]
pub struct SavedIndex {
    /// The folder that was indexed, as an absolute path.
    #[serde(with = "exact_path")]
    pub root: PathBuf,
    /// When the walk started, in seconds since 1970 UTC. Later changes may be missing.
    pub taken_at: i64,
    /// Folders that could not be listed, sorted. Each is also an entry (except
    /// the root), and nothing below it is.
    pub refused: Vec<Problem>,
    /// Names that were listed but whose details could not be read, sorted.
    /// They are not in `entries`.
    pub failed: Vec<Problem>,
    /// Every entry. A list of rows in JSON, because its keys must be Unicode.
    #[serde(serialize_with = "write_rows", deserialize_with = "read_rows")]
    pub entries: Index,
}

fn write_rows<S: Serializer>(entries: &Index, out: S) -> Result<S::Ok, S::Error> {
    out.collect_seq(entries.rows())
}

fn read_rows<'de, D: Deserializer<'de>>(input: D) -> Result<Index, D::Error> {
    Index::from_rows(Vec::<Row>::deserialize(input)?).map_err(D::Error::custom)
}

/// Raised whenever an older Kojast could misread the file.
const FORMAT: u32 = 1;

#[derive(Deserialize)]
struct Header {
    format: u32,
}

#[derive(Serialize)]
struct ToSave<'a> {
    format: u32,
    index: &'a SavedIndex,
}

#[derive(Deserialize)]
struct Saved {
    index: SavedIndex,
}

/// Writes the index to a file of its own and renames that to `file`: a full disk, or a
/// crash while it is written, leaves the previous index as it was. On Linux the rename
/// is one step (`a_file_is_replaced_by_a_rename_in_one_step`). On Windows whoever loads
/// the file at that moment can get an error, but never half an index
/// (`a_file_replaced_by_a_rename_is_found_whole_or_for_a_moment_not_at_all`), and the
/// rename can be refused, which is an error here and changes nothing
/// (`a_file_that_could_not_be_replaced_is_still_there_and_so_is_the_new_one`). Only this
/// user can read it on Unix, because it holds names from private folders
/// (`a_file_can_be_made_that_only_its_owner_can_read`).
pub fn save(index: &SavedIndex, file: &Path) -> Result<(), Error> {
    let mut unfinished = OsString::from(file);
    unfinished.push(format!(".tmp-{}", std::process::id()));
    let unfinished = PathBuf::from(unfinished);

    let out = create_private(&unfinished).map_err(|e| Error::io("create", &unfinished, e))?;
    let written = write(index, out)
        .and_then(|()| fs::rename(&unfinished, file))
        .map_err(|e| Error::io("write", file, e));
    written.map_err(|error| match fs::remove_file(&unfinished) {
        Ok(()) => error,
        Err(e) => Error::Format {
            path: file.to_path_buf(),
            why: format!("{error}; {unfinished:?} was left behind: {e}"),
        },
    })
}

fn write(index: &SavedIndex, out: File) -> io::Result<()> {
    let mut out = BufWriter::new(out);
    let saved = ToSave {
        format: FORMAT,
        index,
    };
    serde_json::to_writer(&mut out, &saved)?;
    out.flush()?;
    out.get_ref().sync_all()
}

/// Reads an index written by [`save`]. A damaged, cut-off or
/// different-format file is an error, never a smaller index.
pub fn load(file: &Path) -> Result<SavedIndex, Error> {
    let malformed = |why: String| Error::Format {
        path: file.to_path_buf(),
        why,
    };
    let text = fs::read(file).map_err(|e| Error::io("read", file, e))?;
    let header: Header = serde_json::from_slice(&text).map_err(|e| malformed(e.to_string()))?;
    if header.format != FORMAT {
        let found = header.format;
        return Err(malformed(format!(
            "format {found}, but this program reads {FORMAT}; index again"
        )));
    }
    let saved: Saved = serde_json::from_slice(&text).map_err(|e| malformed(e.to_string()))?;
    Ok(saved.index)
}

fn create_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
