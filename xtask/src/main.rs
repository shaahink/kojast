//! Developer commands for Kojast, run as `cargo xtask`.

mod bench;
mod check;
mod churn;
mod compare;
mod decisions;
mod fixture;
mod index_dump;
mod os_listing;
mod release;
mod script;
mod shadow;
mod soak;
mod watcher;

use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use compare::{OsListing, Verdict};
use fixture::{Driver, Workspace};
use index_dump::Dump;

const USAGE: &str = "\
usage: cargo xtask check [--quick]
       cargo xtask compare ROOT [--with-deliberate-fault]
       cargo xtask churn --seed N | --seeds N [--ops 200] [--tree 1] [--shadow]
                         [--with-deliberate-fault | --program FILE]
                         [--record DIR --note TEXT]
       cargo xtask shadow ROOT --scratch DIR [--files 20000] [--with-deliberate-fault]
       cargo xtask soak [--seed 1] [--changes 2000000] [--minutes 60]
                        [--with-deliberate-fault | --with-kept-names]
       cargo xtask bench-report [--check]
       cargo xtask bench-compare [--line] OLD NEW
       cargo xtask bench-compare [--line] RUN
       cargo xtask release-notes VERSION

check is the gate: format, lints, tests, compare, churn with seeds 2 to 10 (the tests run
seed 1), and the last two again with the deliberate fault, which must be found: by compare,
and by churn with each of seeds 1 to 3. A second fault in churn, every fiftieth event
ignored, is run with seeds 1 to 9, of which one must find it. Of the changes that churn makes
without a fault, some must fall into the first scan; if too few do, the step is repeated
with twice the folders, three times in all at most, and says so. Then churn in shadow mode with
seeds 1 to 10, and with one of two faults in the blocks, which each of 4 seeds must find. Then each rule of the live
index is broken by itself, and the test that guards it must be red. Last comes
bench-report --check. It goes on after a red step, prints one line per step at the end,
and exits with 0 if all passed and 1 if not. --quick leaves out the faulted steps and
runs churn with seed 2 only, and in shadow mode with seeds 1 to 3. The whole output and
the time of each step are kept in the folder run of the target folder.

compare builds test trees in ROOT, which must be empty or not exist, and compares three
things: what the test driver made, what the system's own tools list, and what
Kojast has in its index. What must be equal is defined in docs/matches.md.
Everything made in ROOT is removed afterwards.

churn does the same for `kojast watch`, on a tree in the temp folder that changes
while it is watched: the seed decides the tree and the changes, the same ones on
every system. It prints the changes if anything goes wrong. --seeds N runs seeds 1 to N.
--tree N has N times as many folders, so the first scan takes longer.
With --shadow the engine holds its index twice, as the map and as the blocks, and
compares every entry of both after every change, and every answer.

shadow does that for ROOT, a real tree, with one scan and one burst: it makes, changes and
removes files, only in a new folder in DIR, which must be in ROOT. After a change it
compares what is near, and everything after the scan and after the burst. It prints
counts, and a path of ROOT only if the map and the blocks differ there.

soak makes a tree of 200,000 entries in the temp folder and scattered changes to it, while a
client asks all the time. After every 100,000 it lets the engine come to rest, compares all
that it sends with a search of its own over what it has made, and prints the engine's private
memory. When the minutes are over it makes no more changes and says how many there were. It
is long: the hosted run `soak` is the place for it.

--with-deliberate-fault  judges a Kojast that drops every hundredth entry, or for
                         churn one that loses new files, or in shadow
                         mode one whose blocks keep the old details of an entry, or
                         for churn with an even seed hide nothing in the view tidy, or for
                         soak one that ignores every fiftieth event
--with-kept-names        judges in soak a Kojast that keeps the names of removed entries
--program FILE           judges this kojast and builds none
--record DIR             keeps the raw bytes of the feed, the changes and the final
                         listing in DIR; TEXT says where and how it was run

bench-report writes the tables in bench/RESULTS.md from the records that
tools/measure.ps1 wrote; with --check it writes nothing and exits with 1 if they are
out of date, or if a record and the lines of index.jsonl do not go together.
bench-compare takes two records, each a file or a run id, or one, and then compares the
two builds measured in it, old and new. A missed target is said and is not red. The last
line names every must that is missed or has no figure; with --line there is only one line,
the same as JSON.
exit codes of bench-compare:
          0  within the limits of bench/targets.toml, and every must is met
          1  a ratio or the stop rule is over its limit, or lacks its figure
          2  the records decide nothing: in use, disturbed, a trial, a failed section,
             too few samples, or taken under different conditions
          3  they could not be read
          4  nothing is red, but a must is missed or has no figure

release-notes prints what CHANGELOG.md has under the heading of VERSION, such as 0.1.0, and
prints nothing and exits with 3 if there is no such heading or nothing stands under it. A
heading is the version alone, or the version, a comma and a date such as 2026-12-31.

exit codes of compare, churn, shadow and soak:
          0  the index matches the disk, and in shadow mode the map and the blocks agree
          1  product fault: the index does not match the disk
          2  test or platform surprise: the driver and the system's tools disagree
          3  the comparison could not be made
          4  in shadow mode the map and the blocks differ; the engine has said where
          5  the index never came to rest, so nothing was compared
";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

enum Command {
    Check {
        quick: bool,
    },
    Compare {
        root: PathBuf,
        with_fault: bool,
    },
    /// From the seed in the options to this one.
    Churn(churn::Options, u64),
    Shadow(shadow::Options),
    Soak(soak::Options),
    BenchReport {
        check: bool,
    },
    BenchCompare {
        first: String,
        second: Option<String>,
        only_line: bool,
    },
    ReleaseNotes {
        version: String,
    },
}

fn main() -> ExitCode {
    let command = match parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(why) => {
            eprintln!("xtask: {why}\n{USAGE}");
            return ExitCode::from(3);
        }
    };
    let (what, outcome) = match command {
        Command::Check { quick } => return ExitCode::from(u8::from(!check::run(quick))),
        Command::Compare { root, with_fault } => {
            ("all fixtures".to_string(), compare_in(&root, with_fault))
        }
        Command::BenchReport { check } => {
            return bench_exit(bench::report(check).map(|is_good| u8::from(!is_good)));
        }
        Command::BenchCompare {
            first,
            second,
            only_line,
        } => {
            return bench_exit(bench::compare(&first, second.as_deref(), only_line));
        }
        Command::ReleaseNotes { version } => {
            return bench_exit(release::print_notes(&version).map(|()| 0));
        }
        Command::Churn(options, last) if last == options.seed => {
            (format!("churn seed {last}"), churn::run(&options))
        }
        Command::Churn(options, last) => (
            format!("churn seeds {} to {last}", options.seed),
            churn::run_all(options, last),
        ),
        Command::Shadow(options) => ("shadow mode".to_string(), shadow::run(&options)),
        Command::Soak(options) => (format!("soak seed {}", options.seed), soak::run(&options)),
    };
    match outcome {
        Ok(verdict) => {
            let (said, code) = match verdict {
                Verdict::Match => ("MATCH", 0),
                Verdict::ProductFault => ("PRODUCT FAULT", 1),
                Verdict::NeverQuiet => ("NEVER CAME TO REST", check::NEVER_QUIET),
                Verdict::Differs => ("THE MAP AND THE BLOCKS DIFFER", 4),
                Verdict::Surprise => ("TEST OR PLATFORM SURPRISE", 2),
            };
            println!("{what}: {said}, exit code {code}");
            ExitCode::from(code)
        }
        Err(e) => {
            eprintln!("xtask: COULD NOT COMPARE: {e}");
            ExitCode::from(3)
        }
    }
}

fn bench_exit(outcome: Result<u8>) -> ExitCode {
    match outcome {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::from(3)
        }
    }
}

fn parse(mut args: impl Iterator<Item = OsString>) -> std::result::Result<Command, String> {
    let command = args.next().ok_or("no command given")?;
    if command == "check" {
        return match (args.next(), args.next()) {
            (None, _) => Ok(Command::Check { quick: false }),
            (Some(only), None) if only == "--quick" => Ok(Command::Check { quick: true }),
            _ => Err("check takes nothing but --quick".into()),
        };
    }
    if command == "bench-report" || command == "bench-compare" {
        let words: Option<Vec<String>> = args.map(|arg| arg.into_string().ok()).collect();
        let words = words.ok_or("a name that is not Unicode")?;
        let mut words: Vec<&str> = words.iter().map(String::as_str).collect();
        let only_line = command == "bench-compare" && words.first() == Some(&"--line");
        words.drain(..usize::from(only_line));
        return match (command == "bench-report", words.as_slice()) {
            (true, []) => Ok(Command::BenchReport { check: false }),
            (true, ["--check"]) => Ok(Command::BenchReport { check: true }),
            (false, [first, rest @ ..]) if rest.len() < 2 => Ok(Command::BenchCompare {
                first: first.to_string(),
                second: rest.first().map(ToString::to_string),
                only_line,
            }),
            _ => Err("bench-report takes --check, bench-compare one or two records".into()),
        };
    }
    if command == "release-notes" {
        return match (args.next().map(OsString::into_string), args.next()) {
            (Some(Ok(version)), None) => Ok(Command::ReleaseNotes { version }),
            _ => Err("release-notes takes one version, such as 0.1.0".into()),
        };
    }
    if command == "shadow" {
        return parse_shadow(args);
    }
    if command == "soak" {
        return parse_soak(args);
    }
    let (mut root, mut with_fault, mut shadow) = (None, false, None);
    let (mut seed, mut ops, mut record, mut note) = (None, None, None, None);
    let (mut program, mut tree) = (None, None);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg:?} needs a value"));
        let mut number = || {
            let value = value()?;
            let number = value.to_str().and_then(|text| text.parse::<u64>().ok());
            number.ok_or(format!("{value:?} is not a number"))
        };
        match arg.to_str() {
            Some("--with-deliberate-fault") => with_fault = true,
            Some("--shadow") => shadow = Some(shadow::Totals::default()),
            Some("--seed") => {
                let only = number()?;
                seed = Some((only, only));
            }
            Some("--seeds") => seed = Some((1, number()?.max(1))),
            Some("--ops") => {
                ops = Some(usize::try_from(number()?).map_err(|_| "too many changes")?)
            }
            Some("--tree") => {
                let times = usize::try_from(number()?).map_err(|_| "too large a tree")?;
                tree = Some(times.max(1));
            }
            Some("--program") => program = Some(PathBuf::from(value()?)),
            Some("--record") => record = Some(PathBuf::from(value()?)),
            Some("--note") => note = Some(value()?.to_string_lossy().into_owned()),
            _ if arg.as_encoded_bytes().starts_with(b"-") || root.is_some() => {
                return Err(format!("unexpected argument {arg:?}"));
            }
            _ => root = Some(PathBuf::from(arg)),
        }
    }
    match (command.to_str(), root, seed) {
        (Some("compare"), Some(root), None)
            if ops.is_none()
                && tree.is_none()
                && record.is_none()
                && shadow.is_none()
                && program.is_none() =>
        {
            Ok(Command::Compare { root, with_fault })
        }
        (Some("compare"), ..) => Err("compare takes a ROOT and --with-deliberate-fault".into()),
        (Some("churn"), None, Some((seed, last)))
            if record.is_some() == note.is_some()
                && (record.is_none() || seed == last)
                && !(with_fault && program.is_some()) =>
        {
            let options = churn::Options {
                seed,
                ops: ops.unwrap_or(200),
                tree: tree.unwrap_or(1),
                with_fault,
                program,
                shadow,
                record: record.zip(note),
            };
            Ok(Command::Churn(options, last))
        }
        (Some("churn"), ..) => Err(
            "churn needs --seed N or --seeds N, --record with --note and for one seed, \
                 and not both --program and --with-deliberate-fault"
                .into(),
        ),
        _ => Err(format!("unknown command {command:?}")),
    }
}

fn parse_shadow(mut args: impl Iterator<Item = OsString>) -> std::result::Result<Command, String> {
    let (mut root, mut scratch, mut files, mut with_fault) = (None, None, 20_000, false);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg:?} needs a value"));
        match arg.to_str() {
            Some("--with-deliberate-fault") => with_fault = true,
            Some("--scratch") => scratch = Some(PathBuf::from(value()?)),
            Some("--files") => {
                let value = value()?;
                let number = value.to_str().and_then(|text| text.parse().ok());
                files = number.ok_or(format!("{value:?} is not a number"))?;
            }
            _ if arg.as_encoded_bytes().starts_with(b"-") || root.is_some() => {
                return Err(format!("unexpected argument {arg:?}"));
            }
            _ => root = Some(PathBuf::from(arg)),
        }
    }
    let (root, scratch) = root
        .zip(scratch)
        .ok_or("shadow needs ROOT and --scratch DIR")?;
    Ok(Command::Shadow(shadow::Options {
        root,
        scratch,
        files,
        with_fault,
    }))
}

fn parse_soak(mut args: impl Iterator<Item = OsString>) -> std::result::Result<Command, String> {
    let (mut seed, mut changes, mut minutes, mut fault) = (1, 2_000_000, 60, None);
    while let Some(arg) = args.next() {
        let number = |value: Option<OsString>| {
            let number = value.and_then(|value| value.to_str()?.parse::<u32>().ok());
            number.ok_or(format!("{arg:?} needs a number"))
        };
        match arg.to_str() {
            Some("--with-deliberate-fault") => fault = Some(index_dump::IGNORES_EVENTS),
            Some("--with-kept-names") => fault = Some(index_dump::BLOCKS_KEEP_REMOVED),
            Some("--seed") => seed = number(args.next())?,
            Some("--changes") => changes = number(args.next())?,
            Some("--minutes") => minutes = number(args.next())?,
            _ => return Err(format!("unexpected argument {arg:?}")),
        }
    }
    if changes == 0 || minutes == 0 {
        return Err("a soak without a change would say nothing".into());
    }
    Ok(Command::Soak(soak::Options {
        seed: seed.into(),
        changes: changes as usize,
        minutes: minutes.into(),
        fault,
    }))
}

/// Compares every fixture once. A red result is never retried.
fn compare_in(root: &Path, with_fault: bool) -> Result<Verdict> {
    let kojast = index_dump::build(match with_fault {
        true => &[index_dump::DROPS_ENTRIES],
        false => &[],
    })?;
    let mut workspace = Workspace::new(root)?;
    let compared = compare_fixtures(&kojast, &mut workspace);
    let removed = workspace.remove();
    match (compared, removed) {
        (Ok(verdict), Ok(())) => Ok(verdict),
        (Err(e), Ok(())) | (Ok(_), Err(e)) => Err(e),
        (Err(e), Err(also)) => Err(format!("{e}; and then: {also}").into()),
    }
}

fn compare_fixtures(kojast: &Path, workspace: &mut Workspace) -> Result<Verdict> {
    let index_files = workspace.folder("index-files")?;
    let outside = workspace.folder("outside")?;

    let driver = fixture::awkward(workspace.folder("awkward")?, &outside)?;
    let awkward = judge("awkward", kojast, &driver, &index_files)?;
    let driver = fixture::link_loop(workspace.folder("link-loop")?)?;
    let link_loop = judge("link-loop", kojast, &driver, &index_files)?;
    Ok(awkward.max(link_loop))
}

/// Compares one tree and prints the outcome. The index is taken before the OS tool
/// runs, because asking a file for its size can refresh a stale folder listing
/// (`docs/matches.md`, "Who is compared with whom";
/// `the_listing_of_an_open_file_is_old_until_the_file_is_asked`).
fn judge(name: &str, kojast: &Path, driver: &Driver, index_files: &Path) -> Result<Verdict> {
    let dump = index_dump::take(kojast, &as_typed(driver.root())?, &index_files.join(name))?;
    println!("fixture {name}");
    Ok(judge_dump(driver, &dump)?.0)
}

/// Compares an index dump with the tree as it is now, and prints the outcome. Also
/// returns what the OS tool listed.
fn judge_dump(driver: &Driver, dump: &Dump) -> Result<(Verdict, OsListing)> {
    let os = os_listing::list(driver.root())?;
    let report = compare::compare(&driver.tree, &os, &dump.listing);
    let line = |who: &str, entries: usize, unlisted: usize| {
        println!("  {who}: {entries} entries, {unlisted} unlisted folders");
    };
    // The driver also knows what is below the folders that cannot be listed.
    line(
        "driver ",
        driver.tree.entries.len(),
        driver.tree.unlisted.len(),
    );
    line("OS tool", os.listing.rows.len(), os.listing.unlisted.len());
    line(
        "index  ",
        dump.listing.rows.len(),
        dump.listing.unlisted.len(),
    );
    println!(
        "  index says: {} {:?}, {} failed entries",
        dump.status, dump.reasons, dump.failed
    );
    println!("{report}");
    Ok((report.verdict(), os))
}

/// A root as a user types it, not in the form that spares Kojast the odd names.
#[cfg(windows)]
fn as_typed(root: &Path) -> Result<PathBuf> {
    plain(root)
}

#[cfg(not(windows))]
fn as_typed(root: &Path) -> Result<PathBuf> {
    Ok(root.to_path_buf())
}

/// `path` without the `\\?\` that `canonicalize` puts in front, for programs that
/// do not accept it. Only a path on a drive can lose it and still mean the same.
#[cfg(windows)]
fn plain(path: &Path) -> Result<PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let units: Vec<u16> = path.as_os_str().encode_wide().collect();
    let prefix: Vec<u16> = r"\\?\".encode_utf16().collect();
    match units.strip_prefix(prefix.as_slice()) {
        Some(rest) if rest.get(1) == Some(&u16::from(b':')) => {
            Ok(std::ffi::OsString::from_wide(rest).into())
        }
        _ => Err(format!("{path:?} is not a full path on a drive").into()),
    }
}
