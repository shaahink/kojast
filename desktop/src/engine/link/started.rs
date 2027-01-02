//! The record of the engines that Kojast started: one JSON file beside the settings. By it
//! another window knows such an engine as Kojast's own, which it may end, and leaves every
//! other alone. An engine is in it from its start on, so for a moment it can name two of one
//! folder, of which only one can serve.

use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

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

/// The engines that Kojast started for `root` and that still run.
pub fn living(file: &Path, root: &Path) -> Vec<Process> {
    let name = named(root);
    let all = all_living(file).into_iter();
    all.filter(|(root, _)| *root == name)
        .map(|(_, process)| process)
        .collect()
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

/// How long a window waits for another that holds the record.
const TO_HOLD: Duration = Duration::from_secs(5);

/// The record, held by this window until this is dropped: another one waits to change it. It
/// is a lock on a file beside the record. The system lets go of that when the process ends,
/// however it ends, so the file that stays there stops nobody.
pub struct Held<'a> {
    file: &'a Path,
    _lock: File,
}

/// Holds the record. Not for longer than it takes to start a process and to write a file:
/// nobody waits for an answer of an engine meanwhile.
pub fn hold(file: &Path) -> io::Result<Held<'_>> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut beside = file.as_os_str().to_owned();
    beside.push(".lock");
    let lock = File::create(beside)?;
    let until = Instant::now() + TO_HOLD;
    while let Err(held) = lock.try_lock() {
        match held {
            TryLockError::Error(e) => return Err(e),
            TryLockError::WouldBlock if Instant::now() >= until => {
                let why = "another window holds the record of engines";
                return Err(io::Error::new(io::ErrorKind::TimedOut, why));
            }
            TryLockError::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    Ok(Held { file, _lock: lock })
}

impl Held<'_> {
    /// Changes the record, and leaves out the engines that have ended.
    fn change(&self, change: impl FnOnce(&mut Vec<Record>)) -> io::Result<()> {
        let mut all = read(self.file);
        all.retain(|one| one.process().lives());
        change(&mut all);
        folders::write_whole(self.file, &serde_json::to_string_pretty(&all)?)
    }

    /// Takes the engines that have ended out of the record, and no other.
    pub fn forget_ended(&self) -> io::Result<()> {
        self.change(|_| {})
    }

    /// Takes note of the engine with the number `id`, which was just started for `root`, or
    /// notes it anew with what it has said of itself since.
    pub fn note(
        &self,
        root: &Path,
        id: u32,
        version: Option<String>,
        protocol: u32,
    ) -> io::Result<()> {
        let process = Process::of(id)?.ok_or(io::ErrorKind::NotFound)?;
        let root = named(root);
        self.change(|all| {
            all.retain(|one| one.process != id);
            all.push(Record {
                root,
                process: process.id,
                began: process.began,
                version,
                protocol,
            });
        })
    }
}

/// Holds the record for one [`Held::note`].
pub fn note(
    file: &Path,
    root: &Path,
    id: u32,
    version: Option<String>,
    protocol: u32,
) -> io::Result<()> {
    hold(file)?.note(root, id, version, protocol)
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
        assert_eq!(living(&file, &root), []);
        let this = std::process::id();
        note(&file, &root, this, Some("9.8.7".into()), kojast::PROTOCOL)?;
        let found = living(&file, &root);
        assert_eq!(found.first(), Process::of(this)?.as_ref());
        // The same folder by another name, and another folder.
        assert_eq!(living(&file, &root.join("..").join("root")), found);
        assert_eq!(living(&file, &folder.0), []);

        // A record of this process with another beginning, and a file that is broken.
        let text = std::fs::read_to_string(&file)?;
        let mut all: Vec<Record> = serde_json::from_str(&text)?;
        all[0].began.push('0');
        std::fs::write(&file, serde_json::to_string(&all)?)?;
        assert_eq!(living(&file, &root), []);
        std::fs::write(&file, "[{")?;
        assert_eq!(living(&file, &root), []);
        Ok(())
    }
}
