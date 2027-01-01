//! One status: the question, written by hand, and what is told of its answer.

use std::time::Instant;

use super::answers::{self, Report, Said};
use super::link::{Connected, Lost, Start};
use super::worker::{Session, Worker};
use super::{News, Seen};
use crate::pace::Attention;
use crate::process::Probe;

/// The question for the status, with so many paths of each list of problems; 0 for all.
/// Written by hand: the library has a form for a search only.
fn status_line(problems: usize) -> String {
    match problems {
        1 => r#"{"problems":1,"status":true}"#.to_string(),
        most => format!(r#"{{"problems":{most},"status":true}}"#),
    }
}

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
        let answer = match engine.link.ask(&status_line(problems)) {
            Ok(answer) => answer,
            Err(Lost::Ended(why)) => return Err(why),
            Err(Lost::NotNow(why)) => {
                engine.next_status = Instant::now() + (self.tempo.status_every)(None, attention);
                self.tell(News::Unanswered(format!(
                    "No status from the engine: {why}"
                )));
                return Ok(());
            }
        };
        let at = Instant::now();
        let report = match answers::read::<Report>(&answer) {
            Ok(Said::Answer(report)) => report,
            Ok(Said::Refused(refusal)) => {
                let news = format!("The engine gave no status: {}", refusal.why);
                engine.next_status = at + (self.tempo.status_every)(None, attention);
                self.tell(News::Unanswered(news));
                return Ok(());
            }
            Err(why) => return Err(format!("The engine's status was not understood: {why}")),
        };
        let state = report.trust.state.clone();
        if let Some(clock) = &mut engine.clock {
            clock.saw(&state, asked, at);
        }
        engine.marker = Some((report.events, report.entries, state.clone()));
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
