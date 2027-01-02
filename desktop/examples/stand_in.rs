//! An engine for the tests of whose engine it is (`src/engine/link/tests.rs`): the library's
//! own, started as the window starts `kojast`, in a process that a test may end. It takes the
//! same words, `watch --root DIR --serve`, and differs in three things:
//!
//! - It serves in the folder `s` beside DIR, and not where the engines of this user are.
//! - While there is a file `waits` beside DIR it does not serve yet.
//! - It ends by itself after [`LIFE`], so that a test that is cut short leaves none behind.

use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long it lives at the most: longer than any test that starts one.
const LIFE: Duration = Duration::from_secs(120);

fn main() -> Result<(), Box<dyn Error>> {
    let began = Instant::now();
    std::thread::spawn(|| {
        std::thread::sleep(LIFE);
        std::process::exit(3);
    });
    let root = std::env::args_os().nth(3).ok_or("no folder is named")?;
    let root = PathBuf::from(root);
    let above = root.parent().ok_or("nothing is above the folder")?;
    while above.join("waits").try_exists()? && began.elapsed() < LIFE {
        std::thread::sleep(Duration::from_millis(10));
    }
    let service = kojast::Service {
        folder: above.join("s"),
        bounds: kojast::Bounds::default(),
        or_else: String::new(),
    };
    let (input, output) = (Box::new(std::io::empty()), std::io::sink());
    let errors = std::io::stderr();
    Ok(kojast::watch_and_serve(
        &root,
        None,
        Some(input),
        output,
        &service,
        errors,
    )?)
}
