//! The way between an engine and its clients, one file per system in `serve/`: a folder of
//! the user's own, a file that one engine holds, and a pipe or a socket. `serve.rs` and
//! `client/reach.rs` are its two users.

#[cfg(target_os = "linux")]
#[path = "serve/linux.rs"]
pub(crate) mod system;
#[cfg(windows)]
#[path = "serve/windows.rs"]
pub(crate) mod system;
#[cfg(not(any(target_os = "linux", windows)))]
#[path = "serve/none.rs"]
pub(crate) mod system;
#[cfg(windows)]
#[path = "serve/windows_calls.rs"]
mod windows_calls;
