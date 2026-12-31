//! Starting a thread that nobody waits for: for the engine, its listers, the pool that
//! searches, what serves other programs, and the client.

use std::thread;

use crate::Error;

/// Starts a thread that ends by itself.
pub fn start(work: impl FnOnce() + Send + 'static) -> Result<(), Error> {
    let started = thread::Builder::new().spawn(work);
    started.map(drop).map_err(|e| Error::Worker(e.to_string()))
}
