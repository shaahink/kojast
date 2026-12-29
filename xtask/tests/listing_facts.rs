//! Fact tests: what the system's own listing tools really print, asserted on their raw
//! output. No code of ours runs here, neither Kojast's nor that of `os_listing.rs`,
//! which relies on these behaviours and names the tests in comments. Run as an ordinary
//! user, on NTFS or ext4.
#![cfg(any(target_os = "linux", windows))]

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

type TestResult = Result<(), Box<dyn Error>>;

/// A new folder, removed when dropped. On Windows in the `\\?\` form.
struct Temp(PathBuf);

impl Temp {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("kojast-listing-{}-{n}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir(&folder)?;
        fs::canonicalize(folder).map(Temp)
    }

    fn at(&self, path: impl AsRef<Path>) -> PathBuf {
        self.0.join(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {:?}: {e}", self.0);
        }
    }
}

/// Takes away the right to list a folder until dropped.
struct Denied(PathBuf);

impl Denied {
    fn new(folder: PathBuf) -> Result<Self, Box<dyn Error>> {
        let denied = Denied(folder); // First, so that half a change is undone as well.
        set_listable(&denied.0, false)?;
        let refused = fs::read_dir(&denied.0).map(drop).map_err(|e| e.kind());
        let expected = Err(std::io::ErrorKind::PermissionDenied);
        assert_eq!(refused, expected, "run this as an ordinary user");
        Ok(denied)
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        if let Err(e) = set_listable(&self.0, true) {
            eprintln!("could not give back access to {:?}: {e}", self.0);
        }
    }
}

fn run(command: &mut Command) -> Result<Output, Box<dyn Error>> {
    let output = command.output()?;
    match output.status.success() {
        true => Ok(output),
        false => Err(format!("{command:?}: {output:?}").into()),
    }
}

#[cfg(target_os = "linux")]
fn set_listable(folder: &Path, listable: bool) -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::Permissions::from_mode(if listable { 0o700 } else { 0o000 });
    Ok(fs::set_permissions(folder, mode)?)
}

/// S-1-1-0 is "Everyone" in any language; RD is the right to list a folder.
#[cfg(windows)]
fn set_listable(folder: &Path, listable: bool) -> TestResult {
    let change = match listable {
        true => ["/remove:d", "*S-1-1-0"],
        false => ["/deny", "*S-1-1-0:(RD)"],
    };
    let folder = folder.to_str().ok_or("an odd path")?;
    let folder = folder.trim_start_matches(r"\\?\");
    run(Command::new("icacls").arg(folder).args(change)).map(drop)
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::symlink;
    use std::time::{Duration, UNIX_EPOCH};

    /// `find` below `root`, with each entry printed as `format`.
    fn find(root: &Path, format: &str) -> std::io::Result<Output> {
        let mut find = Command::new("find");
        find.arg(root).args(["-mindepth", "1", "-printf", format]);
        find.env("LC_ALL", "C").output()
    }

    fn sorted(output: &Output) -> Vec<String> {
        let text = String::from_utf8_lossy(&output.stdout);
        let mut lines: Vec<String> = text.split_terminator('\0').map(String::from).collect();
        lines.sort();
        lines
    }

    /// F6 of `docs/matches.md`. The size of a link is the length of its target.
    #[test]
    fn find_lists_a_link_and_does_not_enter_it() -> TestResult {
        let temp = Temp::new()?;
        fs::create_dir(temp.at("to"))?;
        fs::write(temp.at("to/inside"), "x")?;
        for (target, link) in [("to", "link"), (".", "loop"), ("missing", "dangling")] {
            symlink(target, temp.at(link))?;
        }
        let output =
            run(Command::new("find")
                .arg(&temp.0)
                .args(["-mindepth", "1", "-printf", r"%y %P\0"]))?;
        let expected = ["d to", "f to/inside", "l dangling", "l link", "l loop"];
        assert_eq!(sorted(&output), expected);
        let sizes = run(Command::new("find")
            .arg(temp.at("link"))
            .args(["-printf", "%s"]))?;
        assert_eq!(sizes.stdout, b"2");
        Ok(())
    }

    #[test]
    fn find_calls_a_pipe_p_and_a_socket_s() -> TestResult {
        let temp = Temp::new()?;
        run(Command::new("mkfifo").arg(temp.at("pipe")))?;
        drop(std::os::unix::net::UnixListener::bind(temp.at("socket"))?);
        let output = find(&temp.0, r"%y %P\0")?;
        assert_eq!(sorted(&output), ["p pipe", "s socket"]);
        Ok(())
    }

    /// F7 of `docs/matches.md`. The folder itself is still listed, and the rest too.
    #[test]
    fn find_names_a_folder_it_cannot_list_and_only_then_exits_with_1() -> TestResult {
        let temp = Temp::new()?;
        fs::create_dir(temp.at("shut"))?;
        fs::write(temp.at("shut/hidden"), "x")?;
        fs::write(temp.at("x"), "x")?;
        let before = find(&temp.0, r"%y %P\0")?;
        assert_eq!(
            (before.status.code(), &before.stderr[..]),
            (Some(0), &b""[..])
        );
        let _denied = Denied::new(temp.at("shut"))?;
        let output = find(&temp.0, r"%y %P\0")?;
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(sorted(&output), ["d shut", "f x"]);
        let said = String::from_utf8(output.stderr)?;
        let folder = temp.at("shut");
        let expected = format!("find: '{}': Permission denied\n", folder.display());
        assert_eq!(said, expected);
        Ok(())
    }

    /// With `LC_ALL=C`: as in C, and other bytes in octal. Nothing of the name is lost.
    #[test]
    fn find_escapes_odd_names_in_its_messages() -> TestResult {
        let temp = Temp::new()?;
        let name = b"\xd8\xb3 it's\n\t\\ \"\xff\x01";
        fs::create_dir(temp.at(OsStr::from_bytes(name)))?;
        let _denied = Denied::new(temp.at(OsStr::from_bytes(name)))?;
        let said = String::from_utf8(find(&temp.0, "")?.stderr)?;
        let shown = r#"\330\263 it\'s\n\t\\ "\377\001"#;
        let expected = format!("find: '{}/{shown}': Permission denied\n", temp.0.display());
        assert_eq!(said, expected);
        Ok(())
    }

    #[test]
    fn find_prints_every_byte_of_a_name_with_printf_p() -> TestResult {
        let temp = Temp::new()?;
        let names: [&[u8]; 5] = [
            b"two\nlines",
            b"back\\slash",
            b"odd\xff",
            b"it's",
            b" a  b ",
        ];
        for name in names {
            fs::write(temp.at(OsStr::from_bytes(name)), "")?;
        }
        let output = find(&temp.0, r"%P\0")?;
        let mut found: Vec<&[u8]> = output.stdout.split(|b| *b == 0).collect();
        assert_eq!(found.pop(), Some(&b""[..]));
        found.sort_unstable();
        let mut expected = names.to_vec();
        expected.sort_unstable();
        assert_eq!(found, expected);
        Ok(())
    }

    /// So a time before 1970 is not the decimal number it looks like.
    #[test]
    fn find_prints_the_second_rounded_down_and_then_the_part_after_it() -> TestResult {
        let temp = Temp::new()?;
        let file = fs::File::create_new(temp.at("f"))?;
        for (time, shown) in [
            (UNIX_EPOCH - Duration::from_millis(1500), "-2.5000000000"),
            (UNIX_EPOCH - Duration::from_millis(250), "-1.7500000000"),
            (
                UNIX_EPOCH + Duration::from_nanos(1_700_000_000_999_999_999),
                "1700000000.9999999990",
            ),
            (UNIX_EPOCH, "0.0000000000"),
        ] {
            file.set_modified(time)?;
            let output = find(&temp.0, "%T@")?;
            assert_eq!(String::from_utf8(output.stdout)?, shown);
        }
        Ok(())
    }

    /// Against what the kernel says about the mount that the temp folder is on.
    #[test]
    fn stat_calls_ext4_by_the_name_of_ext2_and_ext3() -> TestResult {
        let temp = Temp::new()?;
        let mounts = fs::read_to_string("/proc/self/mountinfo")?;
        let mut on = ("", "");
        for mount in mounts.lines() {
            let place = mount.split(' ').nth(4).ok_or("no place")?;
            let (_, after) = mount.split_once(" - ").ok_or("no file system")?;
            let file_system = after.split(' ').next().ok_or("no file system")?;
            if temp.0.starts_with(place) && place.len() >= on.0.len() {
                on = (place, file_system);
            }
        }
        assert_eq!(on.1, "ext4", "mount a volume there: -v /tmp/kojast");
        let output = run(Command::new("stat")
            .args(["-f", "-c", "%T", "--"])
            .arg(&temp.0))?;
        assert_eq!(output.stdout, b"ext2/ext3\n");
        let output = run(Command::new("stat").args(["-f", "-c", "%T", "/proc"]))?;
        assert_ne!(output.stdout, b"ext2/ext3\n");
        Ok(())
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::ffi::{OsStr, OsString};
    use std::io::Write;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::process::CommandExt;

    /// `dir /s /b` with one more option, as `os_listing.rs` runs it.
    fn dir(root: &Path, option: &str) -> std::io::Result<Output> {
        let mut dir = Command::new("cmd");
        dir.raw_arg(format!(
            r#"/u /d /s /c "dir /s /b {option} "%KOJAST_ROOT%"""#
        ));
        dir.env("KOJAST_ROOT", root).env_remove("DIRCMD").output()
    }

    /// The lines of a `dir` that found something and complained about nothing,
    /// without `root` and in order.
    fn lines(root: &Path, output: &Output) -> Result<Vec<OsString>, Box<dyn Error>> {
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        let units: Vec<u16> = output
            .stdout
            .chunks(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        let mut lines = Vec::new();
        for line in units.split_inclusive(|unit| *unit == 10) {
            let line = line.strip_suffix(&[13, 10]).ok_or("no line end")?;
            let line = PathBuf::from(OsString::from_wide(line));
            lines.push(line.strip_prefix(root)?.as_os_str().to_os_string());
        }
        lines.sort();
        Ok(lines)
    }

    /// Runs PowerShell with the folder in `$R`.
    fn dot_net(root: &Path, script: &str) -> Result<String, Box<dyn Error>> {
        let script = format!("$ErrorActionPreference = 'Stop'; $R = $env:KOJAST_ROOT; {script}");
        let mut pwsh = Command::new("pwsh");
        pwsh.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        let output = run(pwsh.env("KOJAST_ROOT", root))?;
        Ok(String::from_utf8(output.stdout)?
            .trim_end()
            .replace("\r\n", "\n"))
    }

    fn junction(target: &Path, link: &Path) -> TestResult {
        let plain = |path: &Path| path.to_string_lossy().replace(r"\\?\", "");
        let mut mklink = Command::new("cmd");
        mklink.args(["/d", "/c", "mklink", "/J"]);
        run(mklink.arg(plain(link)).arg(plain(target))).map(drop)
    }

    /// F6 of `docs/matches.md`.
    #[test]
    fn dir_enters_links_and_dir_al_lists_them_all() -> TestResult {
        let temp = Temp::new()?;
        for folder in ["to", "gone"] {
            fs::create_dir(temp.at(folder))?;
        }
        fs::write(temp.at(r"to\inside"), "x")?;
        junction(&temp.at("to"), &temp.at("link"))?;
        junction(&temp.at("gone"), &temp.at("dangling"))?;
        fs::remove_dir(temp.at("gone"))?;
        let all = lines(&temp.0, &dir(&temp.0, "/a")?)?;
        let expected = ["dangling", "link", r"link\inside", "to", r"to\inside"];
        assert_eq!(all, expected);
        let links = lines(&temp.0, &dir(&temp.0, "/al")?)?;
        assert_eq!(links, ["dangling", "link"]);
        Ok(())
    }

    /// F6 as well: a loop ends by itself, without a complaint.
    #[test]
    fn dir_walks_a_loop_until_the_path_is_too_long() -> TestResult {
        let temp = Temp::new()?;
        fs::write(temp.at("file"), "x")?;
        junction(&temp.0, &temp.at("loop"))?;
        let all = lines(&temp.0, &dir(&temp.0, "/a")?)?;
        assert!(all.contains(&r"loop\loop\loop\file".into()));
        assert_eq!(all.len() % 2, 0, "each round has the file and the loop");
        let links = lines(&temp.0, &dir(&temp.0, "/al")?)?;
        assert_eq!(links.len(), all.len() / 2);
        Ok(())
    }

    /// F7 of `docs/matches.md`, the first half.
    #[test]
    fn dir_is_silent_about_a_folder_it_cannot_list() -> TestResult {
        let temp = Temp::new()?;
        fs::create_dir(temp.at("shut"))?;
        fs::write(temp.at(r"shut\hidden"), "x")?;
        fs::write(temp.at("x"), "x")?;
        let _denied = Denied::new(temp.at("shut"))?;
        // `lines` checks that there is no complaint.
        assert_eq!(lines(&temp.0, &dir(&temp.0, "/a")?)?, ["shut", "x"]);
        Ok(())
    }

    /// F7, the second half.
    #[test]
    fn dot_net_throws_for_a_folder_it_cannot_list() -> TestResult {
        let temp = Temp::new()?;
        fs::create_dir(temp.at("shut"))?;
        fs::create_dir(temp.at("open"))?;
        let _denied = Denied::new(temp.at("shut"))?;
        let script = r#"foreach ($name in 'open', 'shut') {
            try { [IO.DirectoryInfo]::new("$R\$name").GetFileSystemInfos().Count }
            catch [UnauthorizedAccessException] { 'refused' } }"#;
        assert_eq!(dot_net(&temp.0, script)?, "0\nrefused");
        Ok(())
    }

    /// The same for a folder without links, one that is refused and one that is not
    /// there. So it proves nothing by itself. An empty folder is a success.
    #[test]
    fn dir_that_finds_nothing_exits_with_1_and_prints_nothing() -> TestResult {
        let temp = Temp::new()?;
        for folder in ["empty", "shut", "no links"] {
            fs::create_dir(temp.at(folder))?;
        }
        fs::write(temp.at(r"no links\x"), "x")?;
        let _denied = Denied::new(temp.at("shut"))?;
        for (folder, option, code) in [
            ("empty", "/a", 0),
            ("empty", "/al", 1),
            ("no links", "/al", 1),
            ("shut", "/a", 1),
            ("missing", "/a", 1),
        ] {
            let output = dir(&temp.at(folder), option)?;
            assert!(output.stdout.is_empty(), "{folder}");
            assert_eq!(output.stderr.is_empty(), code == 0, "{folder}");
            assert_eq!(output.status.code(), Some(code), "{folder} {option}");
        }
        Ok(())
    }

    /// F8 of `docs/matches.md`, the first half. Without `/u` the name is spoiled.
    #[test]
    fn dir_prints_every_unit_of_a_name_only_with_u() -> TestResult {
        let temp = Temp::new()?;
        let odd = OsString::from_wide(&[0xD800, 0x6c, 0x6f, 0x6e, 0x65]);
        let names = [OsString::from("سلام"), odd.clone()];
        for name in &names {
            fs::write(temp.at(name), "x")?;
        }
        assert_eq!(lines(&temp.0, &dir(&temp.0, "/a")?)?, names);
        let mut plain = Command::new("cmd");
        plain.raw_arg(r#"/d /s /c "dir /b /a "%KOJAST_ROOT%"""#);
        let output = run(plain.env("KOJAST_ROOT", &temp.0))?;
        let text = String::from_utf8_lossy(&output.stdout);
        let line = text.lines().find(|line| line.ends_with("lone"));
        let line = OsStr::new(line.ok_or("not listed at all")?);
        assert!(!line.encode_wide().eq(odd.encode_wide()), "{line:?}");
        Ok(())
    }

    /// F8, the second half, for a root in the `\\?\` form.
    #[test]
    fn dir_and_dot_net_list_paths_longer_than_260_units() -> TestResult {
        let temp = Temp::new()?;
        let folder = ["n".repeat(200).as_str(); 4].join(r"\");
        fs::create_dir_all(temp.at(&folder))?;
        let file = format!(r"{folder}\file");
        fs::write(temp.at(&file), "12345")?;
        let all = lines(&temp.0, &dir(&temp.0, "/a")?)?;
        assert_eq!(all.len(), 5);
        assert_eq!(all.last(), Some(&OsString::from(&file)));
        let script = r#"$at = $R
            while ($true) {
                $found = [IO.DirectoryInfo]::new($at).GetFileSystemInfos()[0]
                $at = "$at\$($found.Name)"
                if ($found -is [IO.FileInfo]) { break }
            }
            $at.Substring($R.Length + 1); [IO.FileInfo]::new($at).Length"#;
        assert_eq!(dot_net(&temp.0, script)?, format!("{file}\n5"));
        Ok(())
    }

    /// The names are right in both cases, so nothing shows that something is missing.
    #[test]
    fn dir_sees_into_a_folder_named_with_a_dot_only_in_the_long_form() -> TestResult {
        let temp = Temp::new()?;
        fs::create_dir(temp.at("trail."))?;
        fs::write(temp.at("trail.").join("inside"), "x")?;
        let long = lines(&temp.0, &dir(&temp.0, "/a")?)?;
        assert_eq!(long, ["trail.", r"trail.\inside"]);
        let short = PathBuf::from(temp.0.to_string_lossy().replace(r"\\?\", ""));
        assert_eq!(lines(&short, &dir(&short, "/a")?)?, ["trail."]);
        Ok(())
    }

    /// Also hidden and system files; `dir` has `/a` for that.
    #[test]
    fn dir_and_dot_net_list_hidden_and_system_files() -> TestResult {
        let temp = Temp::new()?;
        fs::write(temp.at("secret"), "x")?;
        let secret = temp.at("secret").to_string_lossy().replace(r"\\?\", "");
        run(Command::new("attrib").args(["+h", "+s", &secret]))?;
        let listed = lines(&temp.0, &dir(&temp.0, "/a")?);
        let by_dot_net = dot_net(
            &temp.0,
            "[IO.DirectoryInfo]::new($R).GetFileSystemInfos().Name",
        );
        let without_a = dir(&temp.0, "")?;
        run(Command::new("attrib").args(["-h", "-s", &secret]))?;
        assert_eq!(listed?, ["secret"]);
        assert_eq!(by_dot_net?, "secret");
        assert!(without_a.stdout.is_empty());
        Ok(())
    }

    /// Of every link, also one that leads nowhere; and what is listed as a folder is
    /// asked for by its path with `FileInfo`, which works for folders too.
    #[test]
    fn dot_net_tells_links_from_folders_and_gives_their_target() -> TestResult {
        let temp = Temp::new()?;
        for folder in ["to", "gone"] {
            fs::create_dir(temp.at(folder))?;
        }
        junction(&temp.at("to"), &temp.at("link"))?;
        junction(&temp.at("gone"), &temp.at("dangling"))?;
        fs::remove_dir(temp.at("gone"))?;
        let script = r#"foreach ($name in 'dangling', 'link', 'to', 'missing') {
            $item = [IO.FileInfo]::new("$R\$name")
            if ([int]$item.Attributes -eq -1) { "$name missing"; continue }
            $link = $item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)
            $folder = $item.Attributes.HasFlag([IO.FileAttributes]::Directory)
            "$name $link $folder $($null -ne $item.LinkTarget)" }"#;
        let expected = "dangling True True True\nlink True True True\n\
                        to False True False\nmissing missing";
        assert_eq!(dot_net(&temp.0, script)?, expected);
        Ok(())
    }

    /// Where the listing of the folder is old: a file held open, and one that was
    /// written through its other name.
    #[test]
    fn dot_net_gives_the_size_a_file_has_now_when_asked_by_path() -> TestResult {
        let temp = Temp::new()?;
        fs::write(temp.at("a"), "x")?;
        fs::hard_link(temp.at("a"), temp.at("b"))?;
        fs::write(temp.at("a"), "12345")?;
        let mut open = fs::File::create_new(temp.at("open"))?;
        open.write_all(b"123")?;
        let script = r#"[IO.DirectoryInfo]::new($R).GetFileSystemInfos().ForEach('Length') -join ' '
            ('a', 'b', 'open' | % { [IO.FileInfo]::new("$R\$_").Length }) -join ' '"#;
        assert_eq!(dot_net(&temp.0, script)?, "5 1 0\n5 5 3");
        drop(open);
        Ok(())
    }

    #[test]
    fn dot_net_takes_a_dot_at_the_end_literally_only_in_the_long_form() -> TestResult {
        let temp = Temp::new()?;
        fs::create_dir(temp.at("trail."))?;
        fs::write(temp.at("dot."), "12345")?;
        let script = r#"$S = $R.Substring(4)
            foreach ($root in $R, $S) {
                [IO.FileInfo]::new("$root\dot.").Exists
                [IO.DirectoryInfo]::new("$root\trail.").Exists }"#;
        assert_eq!(dot_net(&temp.0, script)?, "True\nTrue\nFalse\nFalse");
        Ok(())
    }

    /// So `list.ps1` copies the units as they are.
    #[test]
    fn dot_net_encoders_replace_a_unit_that_stands_alone() -> TestResult {
        let temp = Temp::new()?;
        fs::write(temp.at(OsString::from_wide(&[0xD800, 0x61])), "x")?;
        let script = r#"$name = [IO.DirectoryInfo]::new($R).GetFileSystemInfos()[0].Name
            '{0:X}' -f [int]$name[0]
            [BitConverter]::ToString([Text.Encoding]::Unicode.GetBytes($name))
            $bytes = [byte[]]::new(4)
            [Buffer]::BlockCopy($name.ToCharArray(), 0, $bytes, 0, 4)
            [BitConverter]::ToString($bytes)"#;
        assert_eq!(dot_net(&temp.0, script)?, "D800\nFD-FF-61-00\n00-D8-61-00");
        Ok(())
    }
}
