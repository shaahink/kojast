//! What the window works out from a run of answers, because the engine does not say it:
//! how long the first scan took, how fast it goes, and when events were lost and the index
//! was right again. No input or output; the moments are given.
//!
//! All three are as exact as the answers are close together, and say how exact that is.

use std::time::{Duration, Instant};

use crate::engine::answers::State;

/// How long the first scan took: no less than one and no more than the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scanned {
    /// Until the last question whose answer still said `scanning` was sent.
    pub at_least: Duration,
    /// Until the first answer that said otherwise was there.
    pub at_most: Duration,
}

impl Scanned {
    /// The middle of the two, and how far either is from it.
    pub fn middle(&self) -> (Duration, Duration) {
        let apart = self.at_most.saturating_sub(self.at_least) / 2;
        (self.at_least + apart, apart)
    }
}

/// Follows the answers of an engine from its first line on, to tell how long its first
/// scan took.
#[derive(Clone, Copy, Debug)]
pub struct ScanClock {
    began: Instant,
    last_scanning: Option<Instant>,
    scanned: Option<Scanned>,
}

impl ScanClock {
    /// For an engine whose first line came at `began`: it writes that line when no change
    /// can be missed any more and before it lists the first folder.
    pub fn new(began: Instant) -> Self {
        ScanClock {
            began,
            last_scanning: None,
            scanned: None,
        }
    }

    /// Takes note of an answer that was asked for at `asked`, was there at `answered` and
    /// said `state`.
    pub fn saw(&mut self, state: &State, asked: Instant, answered: Instant) {
        if self.scanned.is_some() {
            return;
        }
        if *state == State::Scanning {
            self.last_scanning = Some(asked);
            return;
        }
        let since = |moment: Instant| moment.saturating_duration_since(self.began);
        self.scanned = Some(Scanned {
            at_least: self.last_scanning.map_or(Duration::ZERO, since),
            at_most: since(answered),
        });
    }

    /// How long the scan took, once an answer has said that it is over.
    pub fn scanned(&self) -> Option<Scanned> {
        self.scanned
    }
}

/// How many entries a second the index grows by, from two answers to `status`.
pub fn rate(before: (u64, Instant), now: (u64, Instant)) -> Option<u64> {
    let entries = now.0.checked_sub(before.0)?;
    let seconds = now.1.checked_duration_since(before.1)?.as_secs_f64();
    (seconds > 0.0).then(|| (entries as f64 / seconds).round() as u64)
}

/// The last time the index was right again after the feed had lost events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recovery {
    /// From the answer that first showed the loss to the first that said `live` again.
    pub took: Duration,
}

/// Follows the count of lost events through the answers to `status`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Losses {
    seen: Option<u64>,
    /// How many of them happened before the window looked.
    pub before: u64,
    recovering_since: Option<Instant>,
    last: Option<Recovery>,
}

impl Losses {
    /// Takes note of an answer to `status` that came at `at`.
    pub fn saw(&mut self, lost: u64, state: &State, at: Instant) {
        match self.seen {
            None => self.before = lost,
            Some(seen) if lost > seen && self.recovering_since.is_none() => {
                self.recovering_since = Some(at);
            }
            Some(_) => {}
        }
        self.seen = Some(lost);
        let waits = matches!(state, State::Scanning | State::Behind);
        if !waits && let Some(since) = self.recovering_since.take() {
            self.last = Some(Recovery {
                took: at.saturating_duration_since(since),
            });
        }
    }

    /// Since when the index is catching up after a loss, if it is.
    pub fn recovering_since(&self) -> Option<Instant> {
        self.recovering_since
    }

    /// The last time it caught up while the window looked.
    pub fn last(&self) -> Option<Recovery> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn the_scan_ended_between_the_last_answer_that_said_so_and_the_first_that_did_not() {
        let began = Instant::now();
        let at = |after: u64| began + ms(after);
        let mut clock = ScanClock::new(began);
        assert_eq!(clock.scanned(), None);
        clock.saw(&State::Scanning, at(10), at(11));
        clock.saw(&State::Scanning, at(260), at(262));
        assert_eq!(clock.scanned(), None);
        clock.saw(&State::Live, at(510), at(513));
        let scanned = Scanned {
            at_least: ms(260),
            at_most: ms(513),
        };
        assert_eq!(clock.scanned(), Some(scanned));
        // What comes later changes nothing, not even a new scan after a loss of events.
        clock.saw(&State::Behind, at(900), at(901));
        clock.saw(&State::Scanning, at(950), at(951));
        clock.saw(&State::Live, at(990), at(991));
        assert_eq!(clock.scanned(), Some(scanned));
        assert_eq!(
            scanned.middle(),
            (
                ms(386) + Duration::from_micros(500),
                ms(126) + Duration::from_micros(500)
            )
        );
    }

    /// A small folder is scanned before anything can be asked.
    #[test]
    fn a_scan_that_was_over_at_the_first_answer_took_at_most_until_then() {
        let began = Instant::now();
        let mut clock = ScanClock::new(began);
        clock.saw(&State::Behind, began + ms(3), began + ms(4));
        let scanned = Scanned {
            at_least: ms(0),
            at_most: ms(4),
        };
        assert_eq!(clock.scanned(), Some(scanned));
    }

    #[test]
    fn the_rate_is_entries_a_second_between_two_answers() {
        let then = Instant::now();
        assert_eq!(rate((1000, then), (4000, then + ms(500))), Some(6000));
        assert_eq!(rate((4000, then), (4000, then + ms(500))), Some(0));
        // Entries went, or no time passed: no rate.
        assert_eq!(rate((4000, then), (1000, then + ms(500))), None);
        assert_eq!(rate((1000, then), (4000, then)), None);
    }

    #[test]
    fn a_loss_is_timed_from_the_answer_that_showed_it_to_the_first_that_is_live() {
        let start = Instant::now();
        let at = |after: u64| start + ms(after);
        let mut losses = Losses::default();
        losses.saw(0, &State::Live, at(0));
        assert_eq!((losses.recovering_since(), losses.last()), (None, None));
        losses.saw(1, &State::Behind, at(2000));
        assert_eq!(losses.recovering_since(), Some(at(2000)));
        losses.saw(1, &State::Behind, at(2500));
        // Lost again before it had caught up: still the same catching up.
        losses.saw(2, &State::Behind, at(3000));
        assert_eq!(
            (losses.recovering_since(), losses.last()),
            (Some(at(2000)), None)
        );
        losses.saw(2, &State::Live, at(9000));
        assert_eq!(losses.recovering_since(), None);
        assert_eq!(losses.last(), Some(Recovery { took: ms(7000) }));
        assert_eq!(losses.before, 0);
    }

    /// An engine that was running before has lost what it has lost; when is not known.
    #[test]
    fn losses_from_before_the_window_looked_are_counted_and_not_timed() {
        let start = Instant::now();
        let mut losses = Losses::default();
        losses.saw(3, &State::Live, start);
        assert_eq!(losses.before, 3);
        assert_eq!((losses.recovering_since(), losses.last()), (None, None));
        // Degraded is not behind: nothing waits, and no better state will come.
        losses.saw(4, &State::Behind, start + ms(100));
        losses.saw(4, &State::Degraded, start + ms(400));
        assert_eq!(losses.last(), Some(Recovery { took: ms(300) }));
    }
}
