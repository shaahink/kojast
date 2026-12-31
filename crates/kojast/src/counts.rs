//! Only with the feature `counts`, for `cargo xtask soak`, and never in the product: how much
//! memory the program itself holds. What the system says of a process also has what its allocator
//! keeps after it was given back, so only the two together tell who holds what.
#![allow(
    unsafe_code,
    reason = "an allocator can only be stood in for by the unsafe trait of the standard library"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use crate::Error;
use crate::snapshot::Latest;

const _: () = assert!(
    option_env!("KOJAST_ALLOW_COUNTS").is_some(),
    "this feature is for `cargo xtask soak` only; see crates/kojast/Cargo.toml"
);

/// The allocator of the system, with every piece counted.
struct Counting;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Bytes asked for and not given back.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Pieces not given back.
static PIECES: AtomicU64 = AtomicU64::new(0);
/// Bytes asked for in all, and how often.
static ASKED: AtomicU64 = AtomicU64::new(0);
static CALLS: AtomicU64 = AtomicU64::new(0);

fn asked(piece: *mut u8, size: usize) -> *mut u8 {
    if !piece.is_null() {
        HELD.fetch_add(size as u64, Relaxed);
        ASKED.fetch_add(size as u64, Relaxed);
        PIECES.fetch_add(1, Relaxed);
        CALLS.fetch_add(1, Relaxed);
    }
    piece
}

fn given_back(size: usize) {
    HELD.fetch_sub(size as u64, Relaxed);
    PIECES.fetch_sub(1, Relaxed);
}

// SAFETY: each call goes on to the allocator of the system as it came, and what that gives is
// given back unchanged, so this keeps the contract as that does. The counting beside it neither
// allocates nor panics.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller has promised us what `System` wants: a size that is not 0.
        asked(unsafe { System.alloc(layout) }, layout.size())
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as for `alloc`.
        asked(unsafe { System.alloc_zeroed(layout) }, layout.size())
    }

    unsafe fn dealloc(&self, piece: *mut u8, layout: Layout) {
        given_back(layout.size());
        // SAFETY: the caller has the piece from us with this layout, so it is one of `System`.
        unsafe { System.dealloc(piece, layout) }
    }

    unsafe fn realloc(&self, piece: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: as for `dealloc`, and the caller has promised that the new size is not 0 and
        // not too large.
        let new = asked(unsafe { System.realloc(piece, layout, size) }, size);
        if !new.is_null() {
            given_back(layout.size());
        }
        new
    }
}

/// What the heap of the process has given out, and what it has committed for that.
#[cfg(windows)]
fn heap() -> (usize, usize) {
    use std::ffi::c_void;

    /// `HEAP_SUMMARY` of `heapapi.h`.
    #[repr(C)]
    #[derive(Default)]
    struct Summary {
        size: u32,
        given_out: usize,
        committed: usize,
        reserved: usize,
        most: usize,
    }
    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        safe fn GetProcessHeap() -> *mut c_void;
        fn HeapSummary(heap: *mut c_void, flags: u32, summary: *mut Summary) -> i32;
    }
    let mut summary = Summary {
        size: size_of::<Summary>() as u32,
        ..Summary::default()
    };
    // SAFETY: the heap of the process lives as long as it does and is locked by the call, as no
    // flag says otherwise. `summary` has the layout that is asked for, with its size in the first
    // field, and outlives the call.
    match unsafe { HeapSummary(GetProcessHeap(), 0, &raw mut summary) } {
        0 => (0, 0),
        _ => (summary.given_out, summary.committed),
    }
}

#[cfg(not(windows))]
fn heap() -> (usize, usize) {
    (0, 0)
}

/// Writes the counts twice a second, as one line of JSON, to a file in the temp folder that has
/// the number of this process in its name, until the engine ends. `beat` goes up each time, so
/// that whoever reads it sees that it is not an old one.
pub(crate) fn report(latest: Arc<Latest>) -> Result<(), Error> {
    let name = format!("kojast-counts-{}.json", std::process::id());
    let file = std::env::temp_dir().join(name);
    let new = file.with_extension("new");
    crate::threads::start(move || {
        let mut beat = 0_u64;
        while let Some(reading) = latest.read() {
            let (blocks, index) = reading.snapshot.index.held();
            drop(reading); // Or the engine would have to copy what it changes meanwhile.
            beat += 1;
            let [held, pieces, asked, calls] =
                [&HELD, &PIECES, &ASKED, &CALLS].map(|count| count.load(Relaxed));
            let (given, committed) = heap();
            let line = format!(
                r#"{{"beat":{beat},"held":{held},"pieces":{pieces},"asked":{asked},"calls":{calls},"blocks":{blocks},"index":{index},"given":{given},"committed":{committed}}}"#
            );
            // While somebody reads the file it cannot be replaced, and the next beat is near.
            // Dropped: if it never can be, the reader misses the beat and says so.
            let _ = std::fs::write(&new, line).and_then(|()| std::fs::rename(&new, &file));
            std::thread::sleep(Duration::from_millis(500));
        }
    })
}
