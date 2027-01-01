//! What a process uses: its memory, and the processor time it has had. Asked of the system
//! for this window and for the engine it started, by a handle that is kept open, so that
//! one look is one system call on Windows and two small files on Linux.
//!
//! - **Private** is what the process alone holds and no file backs: on Windows the commit
//!   charge (`PrivateUsage`, the "private bytes" of the system's tools), on Linux the
//!   resident anonymous memory plus what of it is swapped (`RssAnon` and `VmSwap`).
//! - **Resident** is what is in physical memory at this moment, shared pages included: the
//!   working set on Windows, `VmRSS` on Linux.

use std::io;
use std::process::Child;
use std::time::Duration;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows_calls;

/// What a process uses at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Bytes the process alone holds.
    pub private: u64,
    /// Bytes in physical memory.
    pub resident: u64,
    /// The most `private` has been. Windows only.
    pub peak_private: Option<u64>,
    /// The most `resident` has been.
    pub peak_resident: Option<u64>,
    /// Processor time since the process began, of all its threads, in the program and in
    /// the system.
    pub busy: Duration,
}

/// A process that can be asked what it uses.
pub struct Probe(Of);

enum Of {
    This,
    #[cfg(windows)]
    Child(std::os::windows::io::OwnedHandle),
    #[cfg(not(windows))]
    Child(u32),
}

impl Probe {
    /// This process.
    pub fn this() -> Self {
        Probe(Of::This)
    }

    /// A child of this process, while it runs and after. The number of a process can be
    /// given to another once it has ended and nobody holds it; whoever calls this holds
    /// the child, and on Windows the probe holds it too.
    pub fn of(child: &Child) -> io::Result<Self> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsHandle;
            Ok(Probe(Of::Child(child.as_handle().try_clone_to_owned()?)))
        }
        #[cfg(not(windows))]
        Ok(Probe(Of::Child(child.id())))
    }

    /// A process that is not a child, by its number, which its caller has just found to be
    /// that of the process it means.
    pub fn by(id: u32) -> io::Result<Self> {
        #[cfg(windows)]
        let id = crate::platform::process::windows_calls::to_ask(id)?;
        Ok(Probe(Of::Child(id)))
    }

    /// What it uses now. An error if the system does not say, as when a child has ended on
    /// Linux, or on a system this is not built for.
    pub fn usage(&self) -> io::Result<Usage> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsHandle;
            match &self.0 {
                Of::This => windows_calls::usage_of_this_process(),
                Of::Child(handle) => windows_calls::usage_of(handle.as_handle()),
            }
        }
        #[cfg(target_os = "linux")]
        match &self.0 {
            Of::This => linux::usage_of("self"),
            Of::Child(id) => linux::usage_of(&id.to_string()),
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let Probe(Of::This | Of::Child(_)) = self;
            Err(io::ErrorKind::Unsupported.into())
        }
    }
}

/// What `/proc/ID/status` says of memory, in bytes: resident, private, and the most that
/// was resident. A line that is missing counts as 0: a kernel thread has none of them.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "read on Linux, tested everywhere")
)]
fn memory_in(status: &str) -> (u64, u64, u64) {
    let bytes = |name: &str| {
        let line = status
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'));
        let kilobytes = line.and_then(|line| line.split_whitespace().next()?.parse::<u64>().ok());
        kilobytes.unwrap_or(0) * 1024
    };
    let private = bytes("RssAnon") + bytes("VmSwap");
    (bytes("VmRSS"), private, bytes("VmHWM"))
}

/// The processor time in `/proc/ID/stat`, in ticks: fields 14 and 15, counted after the
/// name of the program, which stands in brackets and may itself hold spaces and brackets.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "read on Linux, tested everywhere")
)]
fn ticks_in(stat: &str) -> Option<u64> {
    // The name ends at the last bracket; the state after it is field 3.
    let (_, rest) = stat.rsplit_once(')')?;
    let mut fields = rest.split_whitespace().skip(11);
    let in_program: u64 = fields.next()?.parse().ok()?;
    let in_system: u64 = fields.next()?.parse().ok()?;
    Some(in_program + in_system)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn the_memory_lines_of_a_status_file_are_read_in_bytes() {
        let status = "Name:\tkojast\nVmPeak:\t  900000 kB\nVmHWM:\t  350000 kB\n\
                      VmRSS:\t  300000 kB\nRssAnon:\t  280000 kB\nRssFile:\t   20000 kB\n\
                      VmSwap:\t    1000 kB\nThreads:\t12\n";
        assert_eq!(
            memory_in(status),
            (300_000 * 1024, 281_000 * 1024, 350_000 * 1024)
        );
        assert_eq!(memory_in("Name:\tkthreadd\nThreads:\t1\n"), (0, 0, 0));
    }

    #[test]
    fn the_processor_time_is_read_after_a_name_with_spaces_and_brackets() {
        // Field 14 is 700 and field 15 is 50.
        let rest = "S 1 2 3 4 5 6 7 8 9 10 700 50 0 0 20 0 12 0 100 1000 2000";
        assert_eq!(ticks_in(&format!("4242 (kojast) {rest}")), Some(750));
        assert_eq!(ticks_in(&format!("4242 (a) b (c)) {rest}")), Some(750));
        assert_eq!(ticks_in("4242 (kojast) S 1 2"), None);
        assert_eq!(ticks_in(""), None);
    }

    /// The system is asked for real, of this process and of one it starts.
    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn this_process_and_a_child_say_what_they_use() -> TestResult {
        let own = Probe::this().usage()?;
        assert!(own.resident > 1 << 20, "{own:?}");
        assert!(own.private > 0, "{own:?}");
        assert!(
            own.peak_resident
                .is_some_and(|peak| peak >= own.resident / 2)
        );

        // A program of the system that says a line and then waits for one on its input.
        let (program, args): (&str, &[&str]) = if cfg!(windows) {
            ("cmd.exe", &["/d", "/c", "echo ready& set /p line="])
        } else {
            ("sh", &["-c", "echo ready; read line"])
        };
        let mut child = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()?;
        // It is asked once it has said its line: a process that is only just started can
        // still be without memory of its own, and then the system says nothing of it.
        let mut said = String::new();
        let output = child.stdout.take().ok_or("the child has no output")?;
        std::io::BufRead::read_line(&mut std::io::BufReader::new(output), &mut said)?;
        assert_eq!(said.trim_end(), "ready");
        let probe = Probe::of(&child)?;
        let while_running = probe.usage();
        // Its input ends, and so does it.
        drop(child.stdin.take());
        child.wait()?;
        let used = while_running?;
        assert!(used.resident > 0, "{used:?}");
        Ok(())
    }
}
