//! Developer commands for Kojast, run as `cargo xtask`.

mod compare;
mod decisions;
mod fixture;
mod index_dump;
mod os_listing;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use compare::Verdict;
use fixture::{Driver, Workspace};

const USAGE: &str = "\
usage: cargo xtask compare ROOT [--with-deliberate-fault]

Builds test trees in ROOT, which must be empty or not exist, and compares three
things: what the test driver made, what the system's own tools list, and what
Kojast has in its index. What must be equal is defined in docs/matches.md.
Everything made in ROOT is removed afterwards.

--with-deliberate-fault  judges a Kojast that drops every hundredth entry

exit code 0  the index matches the disk
          1  product fault: the index does not match the disk
          2  test or platform surprise: the driver and the system's tools disagree
          3  the comparison could not be made
";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let (root, with_fault) = match parse() {
        Ok(command) => command,
        Err(why) => {
            eprintln!("xtask: {why}\n{USAGE}");
            return ExitCode::from(3);
        }
    };
    match compare_in(&root, with_fault) {
        Ok(verdict) => {
            let (said, code) = match verdict {
                Verdict::Match => ("MATCH", 0),
                Verdict::ProductFault => ("PRODUCT FAULT", 1),
                Verdict::Surprise => ("TEST OR PLATFORM SURPRISE", 2),
            };
            println!("all fixtures: {said}, exit code {code}");
            ExitCode::from(code)
        }
        Err(e) => {
            eprintln!("xtask: COULD NOT COMPARE: {e}");
            ExitCode::from(3)
        }
    }
}

fn parse() -> std::result::Result<(PathBuf, bool), String> {
    let mut args = std::env::args_os().skip(1);
    match args.next() {
        Some(command) if command == "compare" => {}
        other => return Err(format!("unknown command {other:?}")),
    }
    let (mut root, mut with_fault) = (None, false);
    for arg in args {
        if arg == "--with-deliberate-fault" {
            with_fault = true;
        } else if arg.as_encoded_bytes().starts_with(b"-") || root.is_some() {
            return Err(format!("unexpected argument {arg:?}"));
        } else {
            root = Some(PathBuf::from(arg));
        }
    }
    Ok((root.ok_or("compare needs a ROOT")?, with_fault))
}

/// Compares every fixture once. A red result is never retried.
fn compare_in(root: &Path, with_fault: bool) -> Result<Verdict> {
    let kojast = index_dump::build(with_fault)?;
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
/// (`docs/matches.md`, "Who is compared with whom").
fn judge(name: &str, kojast: &Path, driver: &Driver, index_files: &Path) -> Result<Verdict> {
    // As a user types it, not in the form that spares Kojast the odd names.
    #[cfg(windows)]
    let root = plain(driver.root())?;
    #[cfg(not(windows))]
    let root = driver.root();
    let dump = index_dump::take(kojast, root.as_ref(), &index_files.join(name))?;
    let os = os_listing::list(driver.root())?;
    let report = compare::compare(&driver.tree, &os, &dump.listing);

    println!("fixture {name}");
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
        "  index says: {}, {} failed entries",
        dump.status, dump.failed
    );
    println!("{report}");
    Ok(report.verdict())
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
