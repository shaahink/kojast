//! One status: the question, and what is told of its answer.

use std::time::Instant;

use super::link::{Connected, Lost, Start};
use super::worker::{Session, Worker};
use super::{News, Refusal, Seen};
use crate::pace::Attention;
use crate::process::Probe;

impl<C: FnMut(&Start) -> Result<Connected, String>> Worker<C> {
    /// Asks for the status and tells it. The error is that the engine is gone.
    pub(super) fn status(
        &self,
        engine: &mut Session,
        problems: usize,
        attention: Attention,
        own: &Probe,
    ) -> Result<(), String> {
        let asked = Instant::now();
        let answer = match engine.link.status(problems) {
            Ok(answer) => answer,
            Err(Lost::Ended(why)) => return Err(why),
            Err(Lost::NotNow(why) | Lost::Refused(Refusal { why, .. })) => {
                engine.next_status = Instant::now() + (self.tempo.status_every)(None, attention);
                self.tell(News::Unanswered(format!(
                    "No status from the engine: {why}"
                )));
                return Ok(());
            }
        };
        let (report, at) = (answer.holds, answer.came);
        let state = report.trust().state;
        if let Some(clock) = &mut engine.clock {
            clock.saw(&state, asked, at);
        }
        engine.marker = Some((report.events(), report.entries(), state));
        engine.next_status = at + (self.tempo.status_every)(Some(&state), attention);
        engine.state = Some(state);
        self.tell(News::Status(Box::new(Seen {
            report,
            problems,
            at,
            engine: engine.link.usage(),
            // Dropped: why the system does not say. Then it is shown as unknown.
            window: own.usage().ok(),
            scanned: engine.clock.and_then(|clock| clock.scanned()),
        })));
        Ok(())
    }
}
