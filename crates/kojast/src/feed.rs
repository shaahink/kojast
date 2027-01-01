//! The change feed: the one part of live updates that differs by system. Each
//! system has a file with the same two types, and only one is compiled.
//!
//! - `Feed::open(root)` gives the feed, a [`Reader`] for a thread of its own, and a `Place`
//!   for whichever thread asks about the root; `Reader::next` waits for the next batch of raw bytes, exactly as the system gave
//!   them.
//! - `Feed::watch` and `Feed::forget` start and stop watching one folder, not what is
//!   below it. When `watch` returns, no change to that folder is missed any more. The
//!   reader must be running by then, because on Windows nothing is captured before its
//!   first read, and `watch` waits for that. A feed that covers the whole root at once
//!   has nothing else to do in either.
//! - `Feed::next_events` takes one record off a batch and says it as events, with
//!   paths relative to the root. It is called just before those events are applied,
//!   because what a record means can depend on the events before it. It is called for
//!   an empty batch too: on Windows that is how the system says that changes were lost,
//!   on Linux how the reader says that something was mounted or unmounted. It is given what
//!   `Live::is_settled` says.
//! - `Feed::look_again` gives the events that no record brings. It is called when no listing is
//!   awaited, before a state is shown that would say so.
//! - `Feed::hold` opens the root for a moment, if it is still the same folder, to look or watch
//!   below it through that. If `ROOT_CAN_BE_AWAY`, only that tells a name that is not there from a
//!   root that was not there.
//! - `Place::look` says what the system does not report about the root itself. It
//!   is called before each answer. An error for which `is_gone` is true means that the root
//!   is gone or is another folder; any other says nothing about it.
//! - `is_spelled_so` tells whether a path names what is there exactly, and not only in
//!   another case or by another name the system accepts.
//!
//! What `live.rs` needs from any feed: every change below a watched folder comes out
//! at least once, in order; too many or doubtful events are harmless, because each is
//! only a reason to look at the disk; and a gap is always said, as `Event::Lost`.

#[cfg(target_os = "linux")]
#[path = "feed/linux.rs"]
mod system;
#[cfg(windows)]
#[path = "feed/windows.rs"]
mod system;
#[cfg(not(any(target_os = "linux", windows)))]
#[path = "feed/none.rs"]
mod system;

#[cfg(test)]
pub use system::Place;
pub use system::{Feed, Held, ROOT_CAN_BE_AWAY, is_spelled_so};
