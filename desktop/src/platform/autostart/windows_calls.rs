//! One value in the user's own part of the registry, under the key whose values the shell
//! starts at sign-in. Each call is behind a safe function.
#![allow(unsafe_code, reason = "the registry has no safe wrapper")]

use std::io;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

use super::BACKGROUND;

/// Where the shell looks at sign-in.
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The name of Kojast's value there.
const NAME: &str = "Kojast";

pub fn is_on() -> io::Result<bool> {
    has(NAME)
}

pub fn add(program: &Path) -> io::Result<()> {
    write(NAME, &line(program)?)
}

pub fn remove() -> io::Result<()> {
    delete(NAME)
}

/// The command line that is stored. A path of Windows holds no quote.
fn line(program: &Path) -> io::Result<String> {
    let path = program.to_str();
    let path =
        path.ok_or_else(|| io::Error::other("the path of this program is not plain text"))?;
    Ok(format!("\"{path}\" {BACKGROUND}"))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn write(name: &str, line: &str) -> io::Result<()> {
    let (key, name, line) = (wide(KEY), wide(name), wide(line));
    let bytes = size_of_val(line.as_slice()) as u32;
    // SAFETY: the three texts are live, end with 0, and the last is as long as the number
    // says. The system copies them.
    done(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            line.as_ptr().cast(),
            bytes,
        )
    })
}

/// Whether the value is there.
fn has(name: &str) -> io::Result<bool> {
    let (key, name) = (wide(KEY), wide(name));
    // SAFETY: both texts are live and end with 0. With no place for the value and its length
    // the call says only whether it is there.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    match found {
        ERROR_FILE_NOT_FOUND => Ok(false),
        found => done(found).map(|()| true),
    }
}

fn delete(name: &str) -> io::Result<()> {
    let (key, name) = (wide(KEY), wide(name));
    // SAFETY: both texts are live and end with 0.
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) } {
        // That there is none is what was wished for.
        ERROR_FILE_NOT_FOUND => Ok(()),
        ended => done(ended),
    }
}

fn done(code: WIN32_ERROR) -> io::Result<()> {
    match code {
        ERROR_SUCCESS => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// The text of a value.
    fn read(name: &str) -> io::Result<String> {
        let (key, name) = (wide(KEY), wide(name));
        let mut text = vec![0_u16; 1024];
        let mut bytes = size_of_val(text.as_slice()) as u32;
        // SAFETY: the texts are live and end with 0, and the place is as long as `bytes` says.
        done(unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                text.as_mut_ptr().cast(),
                &mut bytes,
            )
        })?;
        let text = String::from_utf16_lossy(&text[..bytes as usize / 2]);
        Ok(text.trim_end_matches('\0').into())
    }

    /// Writes to the registry, so it does nothing unless `KOJAST_HOSTED` is set, as
    /// `desktop.yml` does on a machine that nobody uses. The name is the test's own.
    #[test]
    fn on_a_hosted_machine_a_value_is_written_read_and_removed() -> TestResult {
        if std::env::var_os("KOJAST_HOSTED").is_none() {
            return Ok(());
        }
        let name = format!("Kojast test {}", std::process::id());
        assert!(!has(&name)?);
        let stored = line(Path::new(r"C:\made up\kojast-desktop.exe"))?;
        write(&name, &stored)?;
        let (is_there, read_back) = (has(&name), read(&name));
        delete(&name)?;
        assert!(is_there?);
        assert_eq!(
            read_back?,
            r#""C:\made up\kojast-desktop.exe" --background"#
        );
        assert!(!has(&name)?);
        // That there is none is what was wished for.
        delete(&name)?;
        Ok(())
    }
}
