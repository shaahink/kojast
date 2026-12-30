//! Saving the index to one JSON file and loading it back. Simple on purpose; the
//! compact, memory-mapped format comes later.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Index};

/// Raised whenever an older Kojast could misread the file.
const FORMAT: u32 = 1;

#[derive(Deserialize)]
struct Header {
    format: u32,
}

#[derive(Serialize)]
struct ToSave<'a> {
    format: u32,
    index: &'a Index,
}

#[derive(Deserialize)]
struct Saved {
    index: Index,
}

impl Index {
    /// Writes the index to a file of its own and renames that to `file`: a full disk, or a
    /// crash while it is written, leaves the previous index as it was. On Linux the rename
    /// is one step (`a_file_is_replaced_by_a_rename_in_one_step`). On Windows whoever loads
    /// the file at that moment can get an error, but never half an index
    /// (`a_file_replaced_by_a_rename_is_found_whole_or_for_a_moment_not_at_all`), and the
    /// rename can be refused, which is an error here and changes nothing
    /// (`a_file_that_could_not_be_replaced_is_still_there_and_so_is_the_new_one`). Only this user can read it on Unix, because it holds
    /// names from private folders (`a_file_can_be_made_that_only_its_owner_can_read`).
    pub fn save(&self, file: &Path) -> Result<(), Error> {
        let mut unfinished = OsString::from(file);
        unfinished.push(format!(".tmp-{}", std::process::id()));
        let unfinished = PathBuf::from(unfinished);

        let out = create_private(&unfinished).map_err(|e| Error::io("create", &unfinished, e))?;
        let written = self
            .write(out)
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

    fn write(&self, out: File) -> io::Result<()> {
        let mut out = BufWriter::new(out);
        let saved = ToSave {
            format: FORMAT,
            index: self,
        };
        serde_json::to_writer(&mut out, &saved)?;
        out.flush()?;
        out.get_ref().sync_all()
    }

    /// Reads an index written by [`Index::save`]. A damaged, cut-off or
    /// different-format file is an error, never a smaller index.
    pub fn load(file: &Path) -> Result<Self, Error> {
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
}

fn create_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
