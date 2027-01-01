//! The Windows calls that the standard library does not have, each behind a safe
//! function. Beside `serve/windows_calls.rs` this is the only file in Kojast with `unsafe`
//! in it, and it holds nothing else: what the bytes and paths mean is worked out in
//! `windows.rs`, in safe code.
//!
//! It uses nothing from the rest of Kojast, because `tests/windows_facts.rs` includes
//! it to ask the real system the same way the product does.
//!
//! Folders are opened by the standard library, which also closes them on every path.
#![allow(
    unsafe_code,
    reason = "ReadDirectoryChangesW and the path of an open file have no safe wrapper"
)]

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::mpsc::Sender;

use windows_sys::Win32::Foundation::{
    ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_IO_PENDING, ERROR_NOT_SUPPORTED,
    ERROR_NOTIFY_ENUM_DIR,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_CASE_SENSITIVE_INFO, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY, FILE_NAME_NORMALIZED,
    FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SECURITY, FILE_NOTIFY_CHANGE_SIZE,
    FileCaseSensitiveInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
    GetFinalPathNameByHandleW, ReadDirectoryChangesW, VOLUME_NAME_DOS,
};
use windows_sys::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};

/// What to report: everything that can change an entry or whether a folder can be
/// listed. Not the time of last access, which reading a folder changes.
const WHAT: u32 = FILE_NOTIFY_CHANGE_FILE_NAME
    | FILE_NOTIFY_CHANGE_DIR_NAME
    | FILE_NOTIFY_CHANGE_ATTRIBUTES
    | FILE_NOTIFY_CHANGE_SIZE
    | FILE_NOTIFY_CHANGE_LAST_WRITE
    | FILE_NOTIFY_CHANGE_SECURITY;

/// A folder whose changes can be read, with those of everything below it.
///
/// The handle is private and used for nothing but [`Changes::read`], which takes
/// `&mut self`: so there is never more than one operation on it.
pub struct Changes(File);

/// What the system writes to while a read is pending.
struct Request {
    state: OVERLAPPED,
    /// Numbers of 32 bits, because the buffer must be aligned to them.
    buffer: Vec<u32>,
}

impl Changes {
    /// Others may still read, change, rename and delete the folder. Nothing is
    /// captured before the first read has been issued.
    pub fn of(folder: &Path) -> io::Result<Self> {
        let folder = OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED)
            .open(folder)?;
        Ok(Changes(folder))
    }

    /// Waits for changes and returns their records, `room` bytes at the most, exactly
    /// as the system wrote them. No bytes at all means that changes were lost
    /// (`an_overflow_is_a_read_without_bytes_and_the_feed_recovers`).
    ///
    /// `issued` is told when the system has accepted the read, before the wait. That
    /// is why the read is an overlapped one: a plain one cannot say so.
    pub fn read(
        &mut self,
        room: u32,
        issued: Option<Sender<io::Result<()>>>,
    ) -> io::Result<Vec<u8>> {
        let folder = self.0.as_raw_handle();
        let mut request = Box::new(Request {
            state: OVERLAPPED::default(),
            buffer: vec![0; room.div_ceil(4) as usize],
        });
        let state = &raw mut request.state;
        let buffer = request.buffer.as_mut_ptr();
        // SAFETY: `folder` is an open folder handle with the right to list and made for
        // overlapped use, and stays open: `self` is borrowed until this returns.
        // `buffer` is aligned to 32 bits and has at least `room` bytes. `state` is a
        // zeroed OVERLAPPED, so there is no event in it, and the handle has no other
        // operation. The system writes to both until the read has ended. Both are on
        // the heap, are not touched before that, and are freed only after it: see the
        // wait below. The count is not asked for and there is no routine to call, so
        // both may be null.
        let accepted = unsafe {
            ReadDirectoryChangesW(
                folder,
                buffer.cast(),
                room,
                1,
                WHAT,
                ptr::null_mut(),
                state,
                None,
            )
        };
        if accepted == 0 {
            let error = io::Error::last_os_error();
            // Dropped: nothing. This constant fits.
            if error.raw_os_error() != i32::try_from(ERROR_IO_PENDING).ok() {
                return Err(error); // It never began.
            }
        }
        if let Some(issued) = issued {
            let _ = issued.send(Ok(())); // Dropped: whoever does not listen need not know.
        }
        let mut length = 0;
        // SAFETY: `folder` is still open, as above, and `state` belongs to the one read
        // issued on it just now. `length` is a local that outlives the call. With 1 as
        // the last argument it waits, so on success the read has ended and the system
        // is done with `state` and `buffer`.
        let ended = unsafe { GetOverlappedResult(folder, state, &raw mut length, 1) };
        if ended == 0 {
            let error = io::Error::last_os_error();
            // A failure can mean that the wait failed and not the read, which may then
            // still write. So this memory is never freed. It happens once per folder:
            // the caller gives up. Not so after this one, which only a read ends with.
            // Dropped: nothing. This constant fits.
            if error.raw_os_error() != i32::try_from(ERROR_NOTIFY_ENUM_DIR).ok() {
                std::mem::forget(request);
            }
            return Err(error);
        }
        let bytes = request.buffer.iter().flat_map(|part| part.to_ne_bytes());
        Ok(bytes.take(length as usize).collect())
    }
}

/// Opens whatever `path` names to ask about it, not to read it. A link is opened
/// itself and not followed. Nobody else is hindered, except that Windows does not
/// rename a folder while something below it is open
/// (`a_folder_cannot_be_renamed_while_something_below_it_is_open`).
pub fn open_to_ask(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

/// What tells `file` from any other on its drive, whatever its names are.
pub fn id_of(file: &File) -> io::Result<u64> {
    let mut about = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: `file` is open until this returns, and `about` is a local that outlives the call,
    // of the type that the call writes.
    let accepted = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &raw mut about) };
    match accepted {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(u64::from(about.nFileIndexHigh) << 32 | u64::from(about.nFileIndexLow)),
    }
}

/// As in the headers of Windows.
const FILE_CS_FLAG_CASE_SENSITIVE_DIR: u32 = 1;

/// Whether names in `folder` that differ only in case are two names. A file system that does not
/// know the question has none such.
pub fn heeds_case(folder: &File) -> io::Result<bool> {
    let mut about = FILE_CASE_SENSITIVE_INFO::default();
    let size = u32::try_from(size_of_val(&about)).map_err(io::Error::other)?;
    // SAFETY: `folder` is open until this returns, and `about` is a local that outlives the call,
    // of the type that this question is answered with and of the size that is given.
    let accepted = unsafe {
        GetFileInformationByHandleEx(
            folder.as_raw_handle(),
            FileCaseSensitiveInfo,
            (&raw mut about).cast(),
            size,
        )
    };
    if accepted != 0 {
        return Ok(about.Flags & FILE_CS_FLAG_CASE_SENSITIVE_DIR != 0);
    }
    no_case_if_unknown(io::Error::last_os_error())
}

/// What an error of that question means. By itself, as no handle at hand gives any.
pub fn no_case_if_unknown(error: io::Error) -> io::Result<bool> {
    let unknown = [
        ERROR_INVALID_PARAMETER,
        ERROR_NOT_SUPPORTED,
        ERROR_INVALID_FUNCTION,
    ];
    // Dropped: nothing. These constants fit.
    let is_unknown = |code: u32| error.raw_os_error() == i32::try_from(code).ok();
    match unknown.into_iter().any(is_unknown) {
        true => Ok(false),
        false => Err(error),
    }
}

/// The full path that `file` has now, in the `\\?\` form and spelled as on the disk.
pub fn path_of(file: &File) -> io::Result<PathBuf> {
    let mut buffer = vec![0_u16; 512];
    loop {
        let room = u32::try_from(buffer.len()).map_err(io::Error::other)?;
        // SAFETY: the handle is open for as long as `file` is borrowed, and `buffer`
        // is a live and exclusive buffer of `room` 16-bit units.
        let length = unsafe {
            GetFinalPathNameByHandleW(
                file.as_raw_handle(),
                buffer.as_mut_ptr(),
                room,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        } as usize;
        match length {
            0 => return Err(io::Error::last_os_error()),
            // Without the final zero if it fitted, else with it: what is needed.
            _ if length < buffer.len() => {
                return Ok(OsString::from_wide(&buffer[..length]).into());
            }
            _ => buffer.resize(length + 1, 0),
        }
    }
}

/// Takes the short name of `path` away, and has not done with that until what this returns is
/// closed. `fsutil` does the same and closes at once. Only tests need it.
#[cfg(test)]
pub fn begin_to_strip(path: &Path) -> io::Result<File> {
    let file = to_rename_by().open(path)?;
    strip_by(&file)?;
    Ok(file)
}

/// How a file is opened for the two below.
#[cfg(test)]
pub fn to_rename_by() -> OpenOptions {
    use windows_sys::Win32::Foundation::GENERIC_WRITE;
    use windows_sys::Win32::Storage::FileSystem::DELETE;
    let mut options = OpenOptions::new();
    options
        .write(true)
        .access_mode(GENERIC_WRITE | DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    options
}

/// Takes the short name of `file` away.
#[cfg(test)]
pub fn strip_by(file: &File) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::SetFileShortNameW;
    let none = [0_u16];
    // SAFETY: `file` is open until this returns. `none` is a text that ends with a zero, and a
    // local that outlives the call, which only reads it.
    let accepted = unsafe { SetFileShortNameW(file.as_raw_handle(), none.as_ptr()) };
    match accepted {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// Renames `file` to the full path `to`, as no function of the standard library does by a handle.
#[cfg(test)]
pub fn rename_by(file: &File, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::FileRenameInfo;
    /// `FILE_RENAME_INFO` with room for a name.
    #[repr(C)]
    struct Rename {
        replace: u32,
        folder: *mut std::ffi::c_void,
        length: u32,
        name: [u16; 512],
    }
    let mut rename = Rename {
        replace: 0,
        folder: ptr::null_mut(),
        length: 0,
        name: [0; 512],
    };
    let units: Vec<u16> = to.as_os_str().encode_wide().collect();
    let room = rename.name.get_mut(..units.len());
    room.ok_or_else(|| io::Error::other("too long a name"))?
        .copy_from_slice(&units);
    rename.length = u32::try_from(2 * units.len()).map_err(io::Error::other)?;
    set_by(file, FileRenameInfo, &rename)
}

/// Deletes `file`, which goes when it is closed.
#[cfg(test)]
pub fn delete_by(file: &File) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{FILE_DISPOSITION_INFO, FileDispositionInfo};
    let mut delete = FILE_DISPOSITION_INFO::default();
    delete.DeleteFile = !delete.DeleteFile;
    set_by(file, FileDispositionInfo, &delete)
}

/// `to` is what the system takes for `what`.
#[cfg(test)]
fn set_by<T>(file: &File, what: i32, to: &T) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::SetFileInformationByHandle;
    let size = u32::try_from(size_of_val(to)).map_err(io::Error::other)?;
    // SAFETY: `file` is open until this returns, and `to` outlives the call, which only reads it
    // and no more of it than `size`.
    let accepted = unsafe {
        SetFileInformationByHandle(file.as_raw_handle(), what, ptr::from_ref(to).cast(), size)
    };
    match accepted {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}
