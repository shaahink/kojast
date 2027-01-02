//! What the window works out from a run of answers, because the engine does not say it:
//! how fast the first scan goes, and when events were lost and the index was right again.
//! No input or output; the moments are given.
//!
//! Both are as exact as the answers are close together, and say how exact that is.

use std::time::{Duration, Instant};

use kojast::State;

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
