//! A folder tree as the system's own tools list it. No Kojast code is involved.
//!
//! A tool that fails, or prints something not understood, is an error and never a
//! shorter listing. The tests named in comments are in `tests/listing_facts.rs` and
//! assert what the tools print; those in `fixture.rs` check all of this together.

#[cfg(not(windows))]
pub use find::list;
#[cfg(windows)]
pub use windows::list;

/// Linux: `find`, which gives everything in one run.
#[cfg(not(windows))]
mod find {
    use std::ffi::{OsStr, OsString};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::path::Path;
    use std::process::{Command, Output};

    use crate::Result;
    use crate::compare::{Kind, Listing, OsListing, Row};
    use crate::decisions::{check_file_system, whole_second};

    /// Lists everything below `root`, a full path as `canonicalize` gives it. `find`
    /// does not enter links (`find_lists_a_link_and_does_not_enter_it`) and prints names
    /// as they are (`find_prints_every_byte_of_a_name_with_printf_p`).
    pub fn list(root: &Path) -> Result<OsListing> {
        check_file_system(&file_system(root)?, root)?;
        let output = Command::new("find")
            .arg(root)
            .args(["-mindepth", "1", "-printf", r"%y %s %T@ %P\0"])
            // In any other locale the messages use other words and quotes
            // (`find_escapes_odd_names_in_its_messages`).
            .env("LC_ALL", "C")
            .output()?;
        let unlisted = unlisted(root, &output)?;
        let mut rows = Vec::new();
        let mut rest = output.stdout.as_slice();
        while !rest.is_empty() {
            let end = rest.iter().position(|b| *b == 0);
            let end = end.ok_or("the output of find is cut off")?;
            let text = &rest[..end];
            let row = record(text);
            let shown = String::from_utf8_lossy(text);
            rows.push(row.ok_or_else(|| format!("find printed {shown:?}"))?);
            rest = &rest[end + 1..];
        }
        Ok(OsListing {
            listing: Listing { rows, unlisted },
            conflicts: Vec::new(),
        })
    }

    /// As `stat_calls_ext4_by_the_name_of_ext2_and_ext3`.
    fn file_system(root: &Path) -> Result<String> {
        let output = Command::new("stat")
            .args(["-f", "-c", "%T", "--"])
            .arg(root)
            .output()?;
        if !output.status.success() {
            return Err(format!("stat failed: {output:?}").into());
        }
        Ok(String::from_utf8(output.stdout)?.trim_end().to_string())
    }

    /// One record: kind, size, time and path, with a space between. The letters for
    /// other kinds: `find_calls_a_pipe_p_and_a_socket_s`; b and c are from its manual.
    fn record(text: &[u8]) -> Option<Row> {
        let mut fields = text.splitn(4, |b| *b == b' ');
        let kind = match fields.next()? {
            b"f" => Kind::File,
            b"d" => Kind::Folder,
            b"l" => Kind::Link,
            b"p" | b"s" | b"b" | b"c" => Kind::Other,
            _ => return None,
        };
        let size = std::str::from_utf8(fields.next()?).ok()?.parse().ok()?;
        let modified = seconds(std::str::from_utf8(fields.next()?).ok()?)?;
        Some(Row {
            path: OsStr::from_bytes(fields.next()?).to_os_string(),
            kind,
            size: Some(size),
            modified: Some(modified),
        })
    }

    /// Not a decimal number, though it looks like one: `find` prints the second,
    /// already rounded down, and then the part of a second after it. One and a half
    /// seconds before 1970 is second -2 plus a half, printed `-2.5000000000`
    /// (`find_prints_the_second_rounded_down_and_then_the_part_after_it`).
    fn seconds(text: &str) -> Option<i128> {
        let (second, part) = text.split_once('.')?;
        let per_second = 10_i128.checked_pow(u32::try_from(part.len()).ok()?)?;
        let second = second.parse::<i128>().ok()?.checked_mul(per_second)?;
        let part: u64 = part.parse().ok()?;
        Some(whole_second(second + i128::from(part), per_second))
    }

    /// The folders `find` says it could not list. Any other complaint is an error.
    fn unlisted(root: &Path, output: &Output) -> Result<Vec<OsString>> {
        let mut folders = Vec::new();
        for line in output.stderr.split_inclusive(|b| *b == b'\n') {
            let folder = refused(line).and_then(|path| {
                let below = path.strip_prefix(root.as_os_str().as_bytes())?;
                match below {
                    [] => Some(Vec::new()),
                    [b'/', below @ ..] => Some(below.to_vec()),
                    _ => None,
                }
            });
            let shown = String::from_utf8_lossy(line);
            let folder = folder.ok_or_else(|| format!("find failed: {shown}"))?;
            folders.push(OsString::from_vec(folder));
        }
        // `find_names_a_folder_it_cannot_list_and_only_then_exits_with_1`
        if output.status.code() != Some(i32::from(!folders.is_empty())) {
            let status = output.status;
            return Err(format!("find: {status}, with {} refused folders", folders.len()).into());
        }
        Ok(folders)
    }

    /// The path in `find: '/a/b\n\303\251': Permission denied`, with `find`'s
    /// escapes undone.
    fn refused(line: &[u8]) -> Option<Vec<u8>> {
        let quoted = line.strip_prefix(b"find: '")?;
        let mut rest = quoted.strip_suffix(b"': Permission denied\n")?;
        let mut path = Vec::new();
        while let [first, after @ ..] = rest {
            rest = after;
            if *first != b'\\' {
                path.push(*first);
                continue;
            }
            let [escape, after @ ..] = rest else {
                return None;
            };
            rest = after;
            path.push(match escape {
                b'a' => 0x07,
                b'b' => 0x08,
                b't' => b'\t',
                b'n' => b'\n',
                b'v' => 0x0b,
                b'f' => 0x0c,
                b'r' => b'\r',
                b'\\' | b'\'' => *escape,
                b'0'..=b'3' => {
                    let (two, after) = rest.split_at_checked(2)?;
                    rest = after;
                    let digits = [*escape, two[0], two[1]];
                    u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 8).ok()?
                }
                _ => return None,
            });
        }
        Some(path)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn messages_and_times_are_read_exactly() {
            let line = br"find: '/r/\330\263 it\'s\n\\\377': Permission denied";
            let line = [line.as_slice(), b"\n"].concat();
            let path = b"/r/\xd8\xb3 it's\n\\\xff".to_vec();
            assert_eq!(refused(&line), Some(path));
            assert_eq!(refused(b"find: '/r/x': Input/output error\n"), None);
            assert_eq!(refused(b"find: '/r/\\q': Permission denied\n"), None);
            // As printed for 1.5 and 0.25 seconds before 1970.
            assert_eq!(seconds("-2.5000000000"), Some(-2));
            assert_eq!(seconds("-1.7500000000"), Some(-1));
            assert_eq!(seconds("1700000000.9999999990"), Some(1_700_000_000));
            assert_eq!(seconds("7"), None);
        }

        #[test]
        fn a_folder_that_is_not_on_ext4_is_refused() {
            assert!(check_file_system("ext2/ext3", Path::new("/r")).is_ok());
            assert!(check_file_system("overlayfs", Path::new("/r")).is_err());
        }
    }
}

/// Windows: `dir` for the paths, `dir /al` for the links, and .NET for the rest. Hidden
/// files are in all of them (`dir_and_dot_net_list_hidden_and_system_files`), and so are
/// long paths (`dir_and_dot_net_list_paths_longer_than_260_units`).
#[cfg(windows)]
mod windows {
    use std::collections::{BTreeMap, BTreeSet};
    use std::ffi::{OsStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    use crate::Result;
    use crate::compare::{Kind, Listing, OsListing, Row};
    use crate::decisions::{is_below_a_link, whole_second};

    const TICKS_PER_SECOND: i128 = 10_000_000;

    /// Lists everything below `root`, a full path as `canonicalize` gives it.
    pub fn list(root: &Path) -> Result<OsListing> {
        // First .NET, because it fails if there is no such folder; `dir` only says
        // that it found nothing (`dir_that_finds_nothing_exits_with_1_and_prints_nothing`),
        // and nothing at all about a folder below it that it cannot list
        // (`dir_is_silent_about_a_folder_it_cannot_list`).
        let details = dot_net(root)?;
        let paths = dir(root, "/a")?;
        let links = dir(root, "/al")?;
        Ok(combine(details, &paths, &links))
    }

    /// One listing from the three. They must agree on every path and every link, once
    /// what `dir` finds behind links is left out (`dir_enters_links_and_dir_al_lists_them_all`,
    /// `dir_walks_a_loop_until_the_path_is_too_long`).
    fn combine(details: Listing, paths: &[OsString], links: &[OsString]) -> OsListing {
        let links: BTreeSet<&OsStr> = links.iter().map(OsString::as_os_str).collect();
        let in_tree = |path: &&OsStr| !is_below_a_link(path, &links);
        let paths: Vec<&OsStr> = paths.iter().map(OsString::as_os_str).collect();
        let paths: Vec<&OsStr> = paths.into_iter().filter(in_tree).collect();

        let mut conflicts = Vec::new();
        let by_path: BTreeMap<&OsStr, &Row> = details
            .rows
            .iter()
            .map(|row| (row.path.as_os_str(), row))
            .collect();
        // One row for each line of `dir`, so that a path it lists twice stays two.
        let mut rows = Vec::new();
        for path in &paths {
            match by_path.get(path) {
                Some(row) => rows.push((*row).clone()),
                None => conflicts.push(format!("only dir lists {path:?}")),
            }
        }
        let listed: BTreeSet<&OsStr> = paths.into_iter().collect();
        for (path, row) in &by_path {
            if !listed.contains(path) {
                conflicts.push(format!("only .NET lists {path:?}"));
            }
            if (row.kind == Kind::Link) != links.contains(path) {
                conflicts.push(format!("dir /al and .NET differ on {path:?}"));
            }
        }
        OsListing {
            listing: Listing {
                rows,
                unlisted: details.unlisted,
            },
            conflicts,
        }
    }

    /// Runs `dir /s /b` with one more option. The root goes in as `\\?\C:\...`:
    /// without that, `dir` says nothing about what is in a folder named "trail."
    /// (`dir_sees_into_a_folder_named_with_a_dot_only_in_the_long_form`).
    fn dir(root: &Path, option: &str) -> Result<Vec<OsString>> {
        let output = Command::new("cmd")
            // /u keeps every 16-bit unit of a name
            // (`dir_prints_every_unit_of_a_name_only_with_u`); /d ignores the user's AutoRun.
            .raw_arg(format!(
                r#"/u /d /s /c "dir /s /b {option} "%KOJAST_ROOT%"""#
            ))
            // As a variable, which spares quoting it for cmd.
            .env("KOJAST_ROOT", root)
            .env_remove("DIRCMD")
            .output()?;
        // Exit code 1 with no output is "File Not Found", the answer for a tree without
        // links, but also for a folder that is refused or missing
        // (`dir_that_finds_nothing_exits_with_1_and_prints_nothing`). If it hides a
        // failure, `combine` finds the lines missing.
        let nothing_found = output.status.code() == Some(1) && output.stdout.is_empty();
        if !nothing_found && !(output.status.success() && output.stderr.is_empty()) {
            let (status, said) = (output.status, units(&output.stderr)?);
            let said = String::from_utf16_lossy(&said);
            return Err(format!("dir {option}: {status}: {said}").into());
        }

        let mut prefix: Vec<u16> = root.as_os_str().encode_wide().collect();
        prefix.push(u16::from(b'\\'));
        let end = [u16::from(b'\r'), u16::from(b'\n')];
        let output = units(&output.stdout)?;
        let mut rest = output.as_slice();
        let mut paths = Vec::new();
        while !rest.is_empty() {
            let at = rest.windows(2).position(|two| two == end);
            let at = at.ok_or("the output of dir is cut off")?;
            let line = &rest[..at];
            let path = line.strip_prefix(prefix.as_slice());
            let shown = String::from_utf16_lossy(line);
            let path = path.ok_or_else(|| format!("dir printed {shown:?}"))?;
            paths.push(OsString::from_wide(path));
            rest = &rest[at + 2..];
        }
        Ok(paths)
    }

    /// Runs `list.ps1`, which says what it prints.
    fn dot_net(root: &Path) -> Result<Listing> {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/list.ps1");
        let output = Command::new("pwsh")
            .args(["-NoProfile", "-NonInteractive"])
            .args(["-ExecutionPolicy", "Bypass", "-File"])
            .arg(script)
            .arg(root)
            .output()
            .map_err(|e| format!("cannot run pwsh (PowerShell 7): {e}"))?;
        if !output.status.success() || !output.stderr.is_empty() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(format!("list.ps1: {}: {said}", output.status).into());
        }
        let output = units(&output.stdout)?;
        let mut rest = output.as_slice();
        let mut listing = Listing::default();
        while !rest.is_empty() {
            let end = rest.iter().position(|unit| *unit == 0);
            let end = end.ok_or("the output of list.ps1 is cut off")?;
            let shown = String::from_utf16_lossy(&rest[..end]);
            record(&rest[..end], &mut listing)
                .ok_or_else(|| format!("list.ps1 printed {shown:?}"))?;
            rest = &rest[end + 1..];
        }
        Ok(listing)
    }

    /// Adds one record of `list.ps1` to the listing.
    fn record(text: &[u16], listing: &mut Listing) -> Option<()> {
        let mut fields = text.splitn(4, |unit| *unit == u16::from(b'\t'));
        let mut next = || fields.next();
        let kind = String::from_utf16(next()?).ok()?;
        let size = String::from_utf16(next()?).ok()?.parse().ok()?;
        let ticks = String::from_utf16(next()?).ok()?.parse().ok()?;
        let path = OsString::from_wide(next()?);
        let kind = match kind.as_str() {
            "f" => Kind::File,
            "d" => Kind::Folder,
            "l" => Kind::Link,
            "u" => {
                listing.unlisted.push(path);
                return Some(());
            }
            _ => return None,
        };
        listing.rows.push(Row {
            path,
            kind,
            size: Some(size),
            modified: Some(whole_second(ticks, TICKS_PER_SECOND)),
        });
        Some(())
    }

    fn units(bytes: &[u8]) -> Result<Vec<u16>> {
        if bytes.len() % 2 != 0 {
            return Err("half a 16-bit unit at the end of the output".into());
        }
        let pairs = bytes.as_chunks().0.iter();
        Ok(pairs.map(|pair| u16::from_le_bytes(*pair)).collect())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn dir_and_dot_net_contradicting_each_other_is_a_conflict() {
            let row = |path: &str, kind| Row {
                path: path.into(),
                kind,
                size: Some(0),
                modified: Some(0),
            };
            let details = Listing {
                rows: vec![row("a", Kind::File), row("link", Kind::Link)],
                unlisted: Vec::new(),
            };
            let paths = |paths: &[&str]| paths.iter().map(OsString::from).collect::<Vec<_>>();
            let conflicts = |dir: &[&str], links: &[&str]| {
                let combined = combine(details.clone(), &paths(dir), &paths(links));
                combined.conflicts.len()
            };
            assert_eq!(conflicts(&["a", "link", r"link\x"], &["link"]), 0);
            assert_eq!(conflicts(&["a", "b", "link"], &["link"]), 1);
            assert_eq!(conflicts(&["link"], &["link"]), 1);
            assert_eq!(conflicts(&["a", "link"], &[]), 1);
        }
    }
}
