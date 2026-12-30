//! Shadow mode, for `cargo xtask` only: the engine holds the map and the compact index, makes
//! every change to both and asks both every question. What is compared, and what that cannot
//! see, is in `index/shadow.rs` of `kojast-core`. Answers come from the map. The first difference
//! ends the engine with an error that names the path.
//!
//! The environment says how much is compared after a change: `KOJAST_SHADOW` is `everything`,
//! as it is without it, or `near`, for a large tree.

use kojast_core::live::Live;
use kojast_core::{Compared, Index, Shadow};

use crate::Error;

const _: () = assert!(
    option_env!("KOJAST_ALLOW_SHADOW_MODE").is_some(),
    "this feature makes Kojast slow, for its checks; see crates/kojast/Cargo.toml"
);

/// The request that has all entries compared at once. It is answered with what has been
/// compared since the engine began.
pub const COMPARE: &str = "shadow";

pub fn live() -> Result<Live, Error> {
    let how = std::env::var_os("KOJAST_SHADOW");
    let compared = match how.as_ref().map(|how| how.to_str()) {
        None | Some(Some("everything")) => Compared::Everything,
        Some(Some("near")) => Compared::Near,
        Some(_) => return Err(Error::Unsupported("KOJAST_SHADOW is everything or near")),
    };
    eprintln!("kojast: SHADOW MODE: compared after each change: {compared:?}");
    Ok(Live::over(Index::in_shadow(compared)))
}

/// An error if there has been a difference. To be asked before an answer is sent, and after
/// all else that can change the index.
pub fn agreed(live: &Live) -> Result<(), Error> {
    match live.index().shadow().and_then(Shadow::difference) {
        Some(difference) => Err(Error::Differs(difference.to_string())),
        None => Ok(()),
    }
}

/// The answer to [`COMPARE`]; nothing useful if there is a difference.
pub fn compare(live: &Live) -> Vec<u8> {
    let shadow = live.index().shadow();
    let entries = shadow.and_then(Shadow::compare_everything).unwrap_or(0);
    let counts = shadow.map(Shadow::counts).unwrap_or_default(); // Dropped: it is always there.
    let line = format!(
        "{{\"entries\":{entries},\"changes\":{},\"compared\":{},\"looks\":{},\"answers\":{},\"packed\":{},\"amid\":{}}}\n",
        counts.changes, counts.entries, counts.looks, counts.answers, counts.packed, counts.amid
    );
    line.into_bytes()
}
