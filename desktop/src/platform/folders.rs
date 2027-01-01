//! The folders that the system has for a program's own files, and a file written there.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The folder of this user's settings of Kojast. It need not be there. The error is for a
/// person.
pub fn settings() -> Result<PathBuf, String> {
    settings_by(cfg!(windows), |name| std::env::var_os(name))
}

/// The same from the variables that `of` gives: `%APPDATA%\Kojast` on Windows, elsewhere
/// `$XDG_CONFIG_HOME/kojast`, which is `~/.config/kojast` unless it is set to a whole path.
fn settings_by(is_windows: bool, of: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, String> {
    if is_windows {
        let roaming = of("APPDATA")
            .map(PathBuf::from)
            .filter(|path| path.has_root());
        let roaming = roaming.ok_or("the system names no folder for them (APPDATA)")?;
        return Ok(roaming.join("Kojast"));
    }
    Ok(config_by(of)?.join("kojast"))
}

/// The folder of this user's settings of every program, on Linux.
fn config_by(of: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, String> {
    let whole = |name| of(name).map(PathBuf::from).filter(|path| path.has_root());
    let home = || whole("HOME").map(|home| home.join(Path::new(".config")));
    let config = whole("XDG_CONFIG_HOME").or_else(home);
    config.ok_or_else(|| "the system names no folder for them (HOME)".into())
}

/// The file that has the desktop start Kojast at sign-in, on Linux.
#[cfg(unix)]
pub fn autostart() -> Result<PathBuf, String> {
    let config = config_by(|name| std::env::var_os(name))?;
    Ok(config.join("autostart/kojast.desktop"))
}

/// Writes `file`, whole at every moment: to another beside it, which then takes its place.
/// Its folder is made if it is not there. A link stays one, and the file it leads to is
/// written; one that leads nowhere is an error. On Linux a file keeps its rights.
pub fn write_whole(file: &Path, text: &str) -> io::Result<()> {
    let led_to = file.is_symlink().then(|| std::fs::canonicalize(file));
    let led_to = led_to.transpose().map_err(|e| {
        let why = format!("it is a link, and what it leads to is not to be had: {e}");
        io::Error::new(e.kind(), why)
    })?;
    let file = led_to.as_deref().unwrap_or(file);
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut beside = file.as_os_str().to_owned();
    beside.push(format!(".{}.new", std::process::id()));
    let written = empty_like(file, Path::new(&beside)).and_then(|mut new| {
        new.write_all(text.as_bytes())?;
        new.sync_all()
    });
    let moved = written.and_then(|()| std::fs::rename(&beside, file));
    if moved.is_err() {
        // Dropped: the error that it cannot be removed either. The first one is told.
        drop(std::fs::remove_file(&beside));
    }
    moved
}

/// Makes the file `beside`, with the rights of `file` on Linux, if there is one. It is given
/// them while it is empty: nobody reads the text who could not read the old one.
fn empty_like(file: &Path, beside: &Path) -> io::Result<File> {
    let new = File::create(beside)?;
    #[cfg(unix)]
    if let Ok(old) = std::fs::metadata(file) {
        new.set_permissions(old.permissions())?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::Folder;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A second name of the same file shows it: what is written in place is seen by both.
    #[test]
    fn a_file_is_replaced_and_not_written_in_place() -> TestResult {
        let folder = Folder::new("replaced")?;
        let (file, other) = (folder.0.join("one"), folder.0.join("other"));
        std::fs::write(&file, "before")?;
        std::fs::hard_link(&file, &other)?;
        // By a link to it as well.
        #[cfg(unix)]
        let file = {
            let link = folder.0.join("link");
            std::os::unix::fs::symlink("one", &link)?;
            link
        };
        write_whole(&file, "after")?;
        assert_eq!(std::fs::read_to_string(&file)?, "after");
        assert_eq!(std::fs::read_to_string(&other)?, "before");
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn a_new_file_has_the_rights_of_the_old_one_before_it_has_a_text() -> TestResult {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("rights")?;
        let (file, beside) = (folder.0.join("one"), folder.0.join("new"));
        std::fs::write(&file, "before")?;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600))?;
        let made = empty_like(&file, &beside)?.metadata()?;
        assert_eq!((made.len(), made.permissions().mode() & 0o777), (0, 0o600));
        Ok(())
    }

    /// A folder stands where the file is to be, so the new file cannot take the place.
    #[test]
    fn a_write_that_fails_leaves_no_new_file_behind() -> TestResult {
        let folder = Folder::new("left-behind")?;
        let file = folder.0.join("settings.json");
        std::fs::create_dir(&file)?;
        assert!(write_whole(&file, "after").is_err());
        assert_eq!(std::fs::read_dir(&folder.0)?.count(), 1);
        Ok(())
    }

    #[test]
    fn the_settings_are_in_the_users_own_folder() {
        let by = |is_windows, all: &[(&str, &str)]| {
            settings_by(is_windows, |name| {
                let found = all.iter().find(|(one, _)| *one == name);
                found.map(|(_, value)| value.into())
            })
        };
        let roaming = by(true, &[("APPDATA", "/made up")]);
        assert_eq!(roaming, Ok(Path::new("/made up").join("Kojast")));
        assert!(by(true, &[]).is_err());

        let home = ("HOME", "/made up");
        let in_home = Path::new("/made up/.config/kojast");
        assert_eq!(by(false, &[home]), Ok(in_home.into()));
        // A path that is not whole is as if it were not set.
        assert_eq!(
            by(false, &[home, ("XDG_CONFIG_HOME", "config")]),
            Ok(in_home.into())
        );
        let own = by(false, &[home, ("XDG_CONFIG_HOME", "/config")]);
        assert_eq!(own, Ok("/config/kojast".into()));
        assert!(by(false, &[]).is_err());
    }
}
