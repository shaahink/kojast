//! The timings of the questions the window has asked: the last one, and the spread of the
//! last few hundred. No input or output; the times are taken where the work is done.

use std::collections::VecDeque;
use std::time::Duration;

/// How many questions are remembered. Their memory is fixed: 200 times 80 bytes.
pub const REMEMBERED: usize = 200;

/// What one question took, step by step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// From the frame that read the key until the question was sent: the window's own
    /// queue, and an answer before it that was still on its way.
    pub waited: Duration,
    /// From sending the question until the whole answer was there: the engine's search,
    /// its writing of the answer, and the way through the pipe.
    pub round_trip: Duration,
    /// Reading the answer into rows, and arranging them if the order is the window's.
    pub read: Duration,
    /// The length of the answer.
    pub bytes: usize,
    /// The rows it held.
    pub rows: usize,
    /// From the frame that read the key until the frame with the rows was given to the
    /// display. `None` until that has happened, and for a question no key asked.
    pub to_screen: Option<Duration>,
}

/// The fastest, the middle and the slowest of some times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spread {
    /// The shortest.
    pub fastest: Duration,
    /// The one in the middle; of an even number, the later of the two.
    pub median: Duration,
    /// The longest.
    pub slowest: Duration,
}

/// The spread of `times`, or `None` if there are none.
pub fn spread(times: impl IntoIterator<Item = Duration>) -> Option<Spread> {
    let mut times: Vec<Duration> = times.into_iter().collect();
    times.sort_unstable();
    Some(Spread {
        fastest: *times.first()?,
        median: *times.get(times.len() / 2)?,
        slowest: *times.last()?,
    })
}

/// The last questions that a key asked.
#[derive(Debug, Default)]
pub struct Figures {
    asked: VecDeque<Timing>,
}

impl Figures {
    /// Remembers one more, and forgets the oldest beyond [`REMEMBERED`].
    pub fn add(&mut self, timing: Timing) {
        if self.asked.len() == REMEMBERED {
            self.asked.pop_front();
        }
        self.asked.push_back(timing);
    }

    /// The last one.
    pub fn last(&self) -> Option<&Timing> {
        self.asked.back()
    }

    /// Notes when the rows of the last one reached the display.
    pub fn shown_after(&mut self, to_screen: Duration) {
        if let Some(last) = self.asked.back_mut() {
            last.to_screen = Some(to_screen);
        }
    }

    /// How many are remembered.
    pub fn count(&self) -> usize {
        self.asked.len()
    }

    /// The spread of the round trips.
    pub fn round_trips(&self) -> Option<Spread> {
        spread(self.asked.iter().map(|timing| timing.round_trip))
    }

    /// The spread of the times to the screen, of those that have one.
    pub fn to_screen(&self) -> Option<Spread> {
        spread(self.asked.iter().filter_map(|timing| timing.to_screen))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn timing(round_trip: u64) -> Timing {
        Timing {
            waited: ms(0),
            round_trip: ms(round_trip),
            read: ms(0),
            bytes: 0,
            rows: 0,
            to_screen: None,
        }
    }

    #[test]
    fn the_spread_of_some_times() {
        assert_eq!(spread([]), None);
        let one = Spread {
            fastest: ms(4),
            median: ms(4),
            slowest: ms(4),
        };
        assert_eq!(spread([ms(4)]), Some(one));
        let odd = spread([ms(9), ms(1), ms(5)]);
        assert_eq!(
            odd.map(|s| (s.fastest, s.median, s.slowest)),
            Some((ms(1), ms(5), ms(9)))
        );
        let even = spread([ms(9), ms(1), ms(5), ms(7)]);
        assert_eq!(even.map(|s| s.median), Some(ms(7)));
    }

    #[test]
    fn the_oldest_is_forgotten_beyond_the_number_remembered() {
        let mut figures = Figures::default();
        assert_eq!((figures.count(), figures.round_trips()), (0, None));
        for round_trip in 0..REMEMBERED as u64 + 50 {
            figures.add(timing(round_trip));
        }
        assert_eq!(figures.count(), REMEMBERED);
        assert_eq!(figures.last().map(|last| last.round_trip), Some(ms(249)));
        let spread = figures.round_trips();
        assert_eq!(
            spread.map(|s| (s.fastest, s.slowest)),
            Some((ms(50), ms(249)))
        );
    }

    #[test]
    fn the_time_to_the_screen_is_noted_on_the_last_question_only() {
        let mut figures = Figures::default();
        // Nothing to note it on.
        figures.shown_after(ms(3));
        assert_eq!(figures.to_screen(), None);
        figures.add(timing(1));
        figures.add(timing(2));
        figures.shown_after(ms(12));
        assert_eq!(figures.last().and_then(|last| last.to_screen), Some(ms(12)));
        figures.add(timing(3));
        figures.shown_after(ms(8));
        // The first never reached the screen: a newer answer overtook it.
        let spread = figures.to_screen();
        assert_eq!(
            spread.map(|s| (s.fastest, s.median, s.slowest)),
            Some((ms(8), ms(12), ms(12)))
        );
    }
}
