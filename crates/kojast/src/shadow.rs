//! Shadow mode, for `cargo xtask` only: the engine holds the map and the compact index, makes
//! every change to both and asks both every question. What is compared, and what that cannot
//! see, is in `index/shadow.rs` of `kojast-core`. The first difference ends the engine with an
//! error that names the path.
//!
//! Answers come from a snapshot of the blocks, as in the product. The owner asks the map and
//! the blocks the same question as well, when its turn comes, of the index as it is then, with
//! one thread if the answer was searched for by one (K142); the client does not wait for that.
//! So the search is compared, and neither the rows that were sent nor `Index::snapshot`.
//!
//! A change is compared before a snapshot has it, but with `near` only what is near it. And a
//! step of packing made when nothing waits is published before anybody asks whether it agreed;
//! the engine ends right after that.
//!
//! The environment says how much is compared after a change: `KOJAST_SHADOW` is `everything`,
//! as it is without it, or `near`, for a large tree.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use kojast_core::live::Live;
use kojast_core::{Caller, Compared, Index, Roots, Shadow, Stop, Wanted};

use crate::engine::Root;
use crate::pool::Pool;
use crate::protocol::Request;
use crate::{Error, Query};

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

/// Asks both, of `root`, what `line` searches for, the blocks by one thread or by `searchers`,
/// or gives `reply` what has been compared if it is [`COMPARE`].
pub fn ask_both(
    live: &Live,
    root: &Root,
    line: &str,
    searchers: Option<&Pool>,
    reply: &Sender<Vec<u8>>,
) {
    if line == COMPARE {
        let _ = reply.send(compare(live)); // Dropped: who asked may have left.
    } else if let Ok(Request::Search(request)) = Request::read(line) {
        let query = Query::from(&request);
        let go_on: Stop = Arc::new(|| false);
        let asked = |wanted| match searchers {
            Some(searchers) => live.index().search(&wanted, searchers, &go_on).is_ok(),
            None => live.index().search(&wanted, &Caller, &go_on).is_ok(),
        };
        // Dropped: a difference is kept by the index, and all else the client is told.
        let _ = Wanted::new(&query)
            .map(|wanted| wanted.within(&Roots::new(&root.shown, Some(&root.disk))))
            .map(asked);
    }
}

/// An error if there has been a difference. To be asked after all that can change the index,
/// and after a question to both.
pub fn agreed(live: &Live) -> Result<(), Error> {
    match live.index().shadow().and_then(Shadow::difference) {
        Some(difference) => Err(Error::Differs(difference.to_string())),
        None => Ok(()),
    }
}

/// The answer to [`COMPARE`]; nothing useful if there is a difference.
fn compare(live: &Live) -> Vec<u8> {
    let shadow = live.index().shadow();
    let entries = shadow.and_then(Shadow::compare_everything).unwrap_or(0);
    let counts = shadow.map(Shadow::counts).unwrap_or_default(); // Dropped: it is always there.
    let line = format!(
        "{{\"entries\":{entries},\"changes\":{},\"compared\":{},\"looks\":{},\"answers\":{},\"by_one\":{},\"packed\":{},\"amid\":{}}}\n",
        counts.changes,
        counts.entries,
        counts.looks,
        counts.answers,
        counts.by_one,
        counts.packed,
        counts.amid
    );
    line.into_bytes()
}
