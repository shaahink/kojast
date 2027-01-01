//! Starting a thread that nobody waits for: for the engine, its listers, the pool that
//! searches, what serves other programs, and the client.

use std::any::Any;
use std::thread;

use crate::Error;

/// Starts a thread that ends by itself.
pub fn start(work: impl FnOnce() + Send + 'static) -> Result<(), Error> {
    let started = thread::Builder::new().spawn(work);
    started.map(drop).map_err(|e| Error::Worker(e.to_string()))
}

/// What a panic carried, which is text unless somebody made it otherwise.
pub fn panic_text(why: &(dyn Any + Send)) -> &str {
    let text = why.downcast_ref::<String>().map(String::as_str);
    let text = text.or_else(|| why.downcast_ref::<&str>().copied());
    text.unwrap_or("no reason given")
}
