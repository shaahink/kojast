//! The deliberate faults in the rules of `live.rs`, one cargo feature each, all off. The
//! gate builds each and checks that the test for that rule finds it (`cargo xtask check`,
//! the step "rules, faulted"). The last four are in the blocks: shadow mode has to find two
//! (the step "shadow, faulted"), churn the third ("churn, faulted"), and the soak the fourth. They are
//! explained in `Cargo.toml`.

/// Rule 3: a folder is watched only when its listing is applied.
pub const WATCHED_LAST: bool = cfg!(feature = "deliberate-fault-watches-after-listing");

/// Rule 4: a listing wins over later events.
pub(crate) const LISTING_WINS: bool = cfg!(feature = "deliberate-fault-listing-wins-over-events");

/// Rule 5: a name that may now be another folder is not read again.
pub(crate) const NOT_READ_AGAIN: bool = cfg!(feature = "deliberate-fault-new-folder-is-not-read");

/// Rule 5: a listing that is void counts.
pub(crate) const VOID_COUNTS: bool = cfg!(feature = "deliberate-fault-void-listing-counts");

/// Rule 6: a folder that was touched is not listed again.
pub(crate) const TOUCH_IS_NOTHING: bool =
    cfg!(feature = "deliberate-fault-touched-folder-is-not-listed");

/// Rules 4 and 6: what was refused below a folder that was touched stays refused.
pub(crate) const REFUSAL_BELOW_STANDS: bool =
    cfg!(feature = "deliberate-fault-refusal-below-stands");

/// Rule 6, on Linux: a folder in the place of another is taken for the same.
pub const ALWAYS_THE_SAME: bool = cfg!(feature = "deliberate-fault-every-folder-is-the-same");

/// Rule 4: an error that says nothing about a folder counts as a refusal.
pub(crate) const PASSING_IS_REFUSAL: bool =
    cfg!(feature = "deliberate-fault-passing-error-is-a-refusal");

/// The blocks go on with the old details of an entry that has changed.
pub(crate) const BLOCKS_KEEP_DETAILS: bool =
    cfg!(feature = "deliberate-fault-blocks-keep-old-details");

/// The view `tidy` of the blocks hides nothing. Entries are right, and answers are not.
pub(crate) const BLOCKS_HIDE_NOTHING: bool = cfg!(feature = "deliberate-fault-blocks-hide-nothing");

/// After the first scan the blocks lose each new entry that is no folder and has such a name:
/// one in eight. It hangs on the name alone, so that what is lost once is lost each time.
pub(crate) fn blocks_drop(name: &[u8]) -> bool {
    let sum: u32 = name.iter().map(|byte| u32::from(*byte)).sum();
    BLOCKS_DROP_NEW && sum.is_multiple_of(8)
}

/// See [`blocks_drop`].
pub(crate) const BLOCKS_DROP_NEW: bool = cfg!(feature = "deliberate-fault-blocks-drop-new-files");

/// The names of removed entries stay for ever. Every entry is right, and so is every answer.
const BLOCKS_KEEP_REMOVED: bool = cfg!(feature = "deliberate-fault-blocks-keep-removed-names");

/// What [`BLOCKS_KEEP_REMOVED`] keeps.
static REMOVED: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

/// Called with the name of what is removed.
pub(crate) fn blocks_remove(name: impl FnOnce() -> Vec<u8>) {
    if BLOCKS_KEEP_REMOVED && let Ok(mut removed) = REMOVED.lock() {
        removed.push(name());
    }
}

/// Features of the crate that calls it, each with whether that crate was built with it. The
/// name stands once, so it cannot be given the state of another.
#[macro_export]
macro_rules! features {
    ($($name:literal,)*) => { &[$(($name, cfg!(feature = $name)),)*] };
}

/// Every feature of this crate, and whether it was built with it: the faults, shadow mode and the
/// counts.
/// A program names those that are on beside its version, also when only this crate has them.
pub const FEATURES: &[(&str, bool)] = features![
    "deliberate-fault-watches-after-listing",
    "deliberate-fault-listing-wins-over-events",
    "deliberate-fault-new-folder-is-not-read",
    "deliberate-fault-void-listing-counts",
    "deliberate-fault-touched-folder-is-not-listed",
    "deliberate-fault-refusal-below-stands",
    "deliberate-fault-every-folder-is-the-same",
    "deliberate-fault-passing-error-is-a-refusal",
    "deliberate-fault-blocks-keep-old-details",
    "deliberate-fault-blocks-hide-nothing",
    "deliberate-fault-blocks-drop-new-files",
    "deliberate-fault-blocks-keep-removed-names",
    "shadow-mode",
    "counts",
];

/// Whether any of the faults is on. A program built this way says so each time it runs.
pub const ANY: bool = WATCHED_LAST
    || LISTING_WINS
    || NOT_READ_AGAIN
    || VOID_COUNTS
    || TOUCH_IS_NOTHING
    || REFUSAL_BELOW_STANDS
    || ALWAYS_THE_SAME
    || PASSING_IS_REFUSAL
    || BLOCKS_KEEP_DETAILS
    || BLOCKS_HIDE_NOTHING
    || BLOCKS_DROP_NEW
    || BLOCKS_KEEP_REMOVED;

const _: () = assert!(
    !ANY || option_env!("KOJAST_ALLOW_DELIBERATE_FAULT").is_some(),
    "this feature breaks Kojast on purpose; see crates/kojast-core/Cargo.toml"
);
