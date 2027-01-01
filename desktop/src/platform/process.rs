//! A process that is not a child of this one: whether it still lives, and its end. It is
//! known by its number and the moment it began. The number alone says nothing: the system
//! gives it to another process once the first has ended.

use std::io;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
pub mod windows_calls;

#[cfg(unix)]
use unix as system;
#[cfg(windows)]
use windows_calls as system;

/// One process, and no other that ever had its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    /// Its number.
    pub id: u32,
    /// When it began, as the system says it: a text to compare and nothing else.
    pub began: String,
}

impl Process {
    /// The process that has this number now, if one does.
    pub fn of(id: u32) -> io::Result<Option<Self>> {
        Ok(system::began(id)?.map(|began| Process { id, began }))
    }

    /// Whether it still runs. If the system does not say, it is taken not to: then it is
    /// left alone.
    pub fn lives(&self) -> bool {
        // Dropped: why the system does not say.
        let now = Process::of(self.id).ok().flatten();
        now.as_ref() == Some(self)
    }

    /// Ends it, if it still runs, and no process that has its number after it.
    pub fn end(&self) -> io::Result<()> {
        system::end(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Child, Command, Stdio};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A program of the system that waits for a line. Only the test that starts it ends it.
    fn waits() -> io::Result<Child> {
        let (program, args): (&str, &[&str]) = if cfg!(windows) {
            ("cmd.exe", &["/d", "/c", "set /p line="])
        } else {
            ("sh", &["-c", "read line"])
        };
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null());
        command.spawn()
    }

    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn a_process_is_ended_by_its_number_and_the_moment_it_began() -> TestResult {
        let started = |child: &Child| -> io::Result<Process> {
            Process::of(child.id())?.ok_or(io::ErrorKind::NotFound.into())
        };
        // One with its number that began at another time is another: it is not ended. So it
        // still takes its line and ends by itself with 0, which one that was ended does not,
        // also if its end has only begun.
        let mut child = waits()?;
        let process = started(&child)?;
        let other = Process {
            began: format!("{}0", process.began),
            ..process.clone()
        };
        assert!(!other.lives());
        other.end()?;
        child.stdin.take().ok_or("no input")?.write_all(b"go\n")?;
        assert!(child.wait()?.success(), "another process was ended");

        let mut child = waits()?;
        let process = started(&child)?;
        assert!(process.lives());
        process.end()?;
        child.wait()?;
        assert!(!process.lives());
        // What has ended is not an error to end.
        process.end()?;
        Ok(())
    }
}
