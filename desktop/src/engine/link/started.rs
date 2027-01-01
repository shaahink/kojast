//! The record of the engines that Kojast started and that stay when their window ends: one
//! JSON file beside the settings. By it a later window knows such an engine as Kojast's
//! own, which it may end, and leaves every other alone.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::platform::folders;
use crate::platform::process::Process;

/// One engine that Kojast started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The folder it serves, as the disk names it.
    root: String,
    /// The number of its process.
    process: u32,
    /// When that process began: [`Process::began`].
    began: String,
    /// The version of its program, if it says it.
    version: Option<String>,
    /// The version of the protocol it speaks.
    protocol: u32,
}

/// The name of a folder in the record: one name, however it was typed.
fn named(root: &Path) -> String {
    let whole = std::fs::canonicalize(root);
    let whole = whole.unwrap_or_else(|_| root.to_path_buf());
    whole.to_string_lossy().into_owned()
}

impl Record {
    /// The process it names.
    fn process(&self) -> Process {
        Process {
            id: self.process,
            began: self.began.clone(),
        }
    }

    /// Whether `now`, the process that has the recorded number at this moment, is the one
    /// that Kojast started: it began when that one did.
    fn is_of(&self, now: Option<&Process>) -> bool {
        now == Some(&self.process())
    }
}

/// What the file holds. A file that is not there or cannot be understood names no engine:
/// then none is Kojast's own, and none is ended.
fn read(file: &Path) -> Vec<Record> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// The engine that Kojast started for `root` and that still runs.
pub fn living(file: &Path, root: &Path) -> Option<Process> {
    let name = named(root);
    let all = all_living(file).into_iter();
    all.filter(|(root, _)| *root == name)
        .map(|(_, process)| process)
        .next()
}

/// Every engine that Kojast started and that still runs, with its folder.
pub fn all_living(file: &Path) -> Vec<(String, Process)> {
    let lives = |one: &Record| {
        // Dropped: why the system does not say. Then it is not taken for Kojast's own.
        let now = Process::of(one.process).ok().flatten();
        one.is_of(now.as_ref())
    };
    let all = read(file).into_iter().filter(lives);
    all.map(|one| (one.root.clone(), one.process())).collect()
}

/// Takes note of the engine with the number `id`, which was just started for `root`.
/// Engines that have ended are left out.
pub fn note(
    file: &Path,
    root: &Path,
    id: u32,
    version: Option<String>,
    protocol: u32,
) -> io::Result<()> {
    let process = Process::of(id)?.ok_or(io::ErrorKind::NotFound)?;
    let root = named(root);
    let mut all = read(file);
    all.retain(|one| one.root != root && one.process().lives());
    all.push(Record {
        root,
        process: process.id,
        began: process.began,
        version,
        protocol,
    });
    folders::write_whole(file, &serde_json::to_string_pretty(&all)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::Folder;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn a_record_whose_process_started_at_another_time_is_not_ours() {
        let process = Process {
            id: 42,
            began: "one moment".into(),
        };
        let record = Record {
            root: "made up".into(),
            process: 42,
            began: "one moment".into(),
            version: None,
            protocol: kojast::PROTOCOL,
        };
        assert!(record.is_of(Some(&process)));
        let another = Process {
            began: "another moment".into(),
            ..process.clone()
        };
        assert!(!record.is_of(Some(&another)));
        assert!(!record.is_of(None));
    }

    /// This process stands in for an engine: it lives, and the system says when it began.
    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn what_was_started_is_found_again_by_its_folder() -> TestResult {
        let folder = Folder::new("record")?;
        let (file, root) = (folder.0.join("engines.json"), folder.0.join("root"));
        std::fs::create_dir(&root)?;
        assert_eq!(living(&file, &root), None);
        let this = std::process::id();
        note(&file, &root, this, Some("9.8.7".into()), kojast::PROTOCOL)?;
        let found = living(&file, &root).ok_or("it is not found")?;
        assert_eq!(Some(&found), Process::of(this)?.as_ref());
        // The same folder by another name, and another folder.
        assert_eq!(living(&file, &root.join("..").join("root")), Some(found));
        assert_eq!(living(&file, &folder.0), None);

        // A record of this process with another beginning, and a file that is broken.
        let text = std::fs::read_to_string(&file)?;
        let mut all: Vec<Record> = serde_json::from_str(&text)?;
        all[0].began.push('0');
        std::fs::write(&file, serde_json::to_string(&all)?)?;
        assert_eq!(living(&file, &root), None);
        std::fs::write(&file, "[{")?;
        assert_eq!(living(&file, &root), None);
        Ok(())
    }
}
