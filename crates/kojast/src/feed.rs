//! The change feed: the one part of live updates that differs by system. Each
//! system has a file with the same two types, and only one is compiled.
//!
//! - `Feed::open(root)` starts receiving changes. When it returns, no change to a
//!   watched folder is missed any more.
//! - `Feed::reader()` gives a [`Reader`] for a thread of its own; `Reader::next`
//!   waits for the next batch of raw bytes, exactly as the system gave them.
//! - `Feed::next_events` takes one record off a batch and says it as events, with
//!   paths relative to the root. It is called just before those events are applied,
//!   because what a record means can depend on the events before it.
//! - `Feed::watch` and `Feed::forget` start and stop watching one folder, not what is
//!   below it. A feed that covers the whole root at once does nothing in either.
//!
//! What `live.rs` needs from any feed: every change below a watched folder comes out
//! at least once, in order; too many or doubtful events are harmless, because each is
//! only a reason to look at the disk; and a gap is always said, as `Event::Lost`.

#[cfg(target_os = "linux")]
#[path = "feed/linux.rs"]
mod system;
#[cfg(not(target_os = "linux"))]
#[path = "feed/none.rs"]
mod system;

pub use system::{Feed, Reader};
