//! A file in the folder of what the desktop starts at sign-in, as freedesktop.org has it.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use super::BACKGROUND;
use crate::platform::folders;

/// The file. Its name is Kojast's own, so that another program's is never touched.
fn file() -> io::Result<PathBuf> {
    folders::autostart().map_err(io::Error::other)
}

pub fn is_on() -> io::Result<bool> {
    file()?.try_exists()
}

pub fn add(program: &Path) -> io::Result<()> {
    let line = line(program)?;
    folders::write_whole(&file()?, &entry(&line))
}

pub fn remove() -> io::Result<()> {
    remove_at(&file()?)
}

fn remove_at(file: &Path) -> io::Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn entry(line: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName=Kojast\nExec={line}\n")
}

/// The command line in the form that such a file asks for: the path in double quotes, with
/// a backslash before what has a meaning inside them, and the backslashes doubled once more
/// because the whole is a text of the file. A `%` is written twice.
fn line(program: &Path) -> io::Result<String> {
    let path = program
        .to_str()
        .filter(|path| !path.contains(char::is_control));
    let path =
        path.ok_or_else(|| io::Error::other("the path of this program is not plain text"))?;
    let mut quoted = String::new();
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '\\' => quoted.push_str(r"\\\\"),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    Ok(format!("\"{quoted}\" {BACKGROUND}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::Folder;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn the_line_takes_a_path_with_a_space_and_other_signs() -> TestResult {
        let plain = line(Path::new("/made up/kojast-desktop"))?;
        assert_eq!(plain, r#""/made up/kojast-desktop" --background"#);
        let odd = line(Path::new(r#"/a$b/100%/c"d\e"#))?;
        assert_eq!(odd, r#""/a\\$b/100%%/c\\"d\\\\e" --background"#);
        assert!(line(Path::new("/two\nlines")).is_err());
        Ok(())
    }

    #[test]
    fn the_file_is_written_and_removed() -> TestResult {
        let folder = Folder::new("autostart")?;
        let file = folder.0.join("autostart/kojast.desktop");
        folders::write_whole(&file, &entry(&line(Path::new("/made up/kojast"))?))?;
        let text = std::fs::read_to_string(&file)?;
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("\nExec=\"/made up/kojast\" --background\n"));
        remove_at(&file)?;
        assert!(!file.try_exists()?);
        // That there is none is what was wished for.
        remove_at(&file)?;
        Ok(())
    }
}
