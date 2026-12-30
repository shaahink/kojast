//! Reading what a `kojast watch` answers, for every test file that starts one.

use std::error::Error;
use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

/// How long an answer may take, and anything else that is certain to come.
pub const LIMIT: Duration = Duration::from_secs(30);

/// The lines of a `kojast watch`, read with a limit, so that a lost answer ends the test
/// that waits for it and not the whole run.
pub struct Answers(Receiver<std::io::Result<String>>);

impl Answers {
    pub fn of(out: impl Read + Send + 'static) -> Self {
        let (send, answers) = channel();
        std::thread::spawn(move || {
            let mut lines = BufReader::new(out).lines();
            while lines.next().is_some_and(|line| send.send(line).is_ok()) {}
        });
        Answers(answers)
    }

    /// `None` if it has ended.
    pub fn next(&self) -> Result<Option<String>, Box<dyn Error>> {
        self.within(LIMIT)
    }

    pub fn within(&self, limit: Duration) -> Result<Option<String>, Box<dyn Error>> {
        match self.0.recv_timeout(limit) {
            Ok(line) => Ok(Some(line?)),
            Err(RecvTimeoutError::Disconnected) => Ok(None),
            Err(RecvTimeoutError::Timeout) => Err(format!("no answer in {limit:?}").into()),
        }
    }

    pub fn json(&self) -> Result<serde_json::Value, Box<dyn Error>> {
        Ok(serde_json::from_str(&self.next()?.ok_or("it ended")?)?)
    }
}

/// Nothing is ever said here, so no limit is too short.
#[test]
fn an_answer_that_does_not_come_is_an_error() -> Result<(), Box<dyn Error>> {
    let (silent, out) = std::io::pipe()?;
    let (send, ended) = channel();
    std::thread::spawn(move || {
        let answer = Answers::of(silent).within(Duration::from_millis(1));
        send.send(answer.map_err(|e| e.to_string()))
    });
    let answer = ended.recv_timeout(LIMIT);
    drop(out);
    let answer = answer.map_err(|_| "it waits without a limit")?;
    assert!(answer.is_err(), "{answer:?}");
    Ok(())
}
