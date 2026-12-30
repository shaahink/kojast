//! The sentences of the window that count something or say how far something holds: what
//! a list shows of what matches, in which order and by whom, what a state means, and why
//! an index is partial. Text out of numbers; no input or output.

use crate::answers::{State, Trust};
use crate::format::count;
use crate::listing::Order;
use crate::query::MOST_ROWS;

/// Whether the list on the screen can grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    /// Every match is held.
    AllHeld,
    /// More rows are asked for when the end of the list comes into view.
    AsScrolled,
    /// The window holds as many as it ever does.
    WindowFull,
    /// The engine does not send more at once.
    EngineRefuses,
}

/// What is on the screen of one answer.
#[derive(Clone, Copy, Debug)]
pub struct Shown<'a> {
    /// The text that was searched for.
    pub text: &'a str,
    /// How many match and are not hidden.
    pub total: u64,
    /// How many rows the window holds.
    pub held: usize,
    /// How many more match and are hidden by the view.
    pub hidden: u64,
    /// The order the rows are in.
    pub order: Order,
    /// The order that was chosen.
    pub chosen: Order,
    /// Whether the list can grow.
    pub more: More,
}

/// How many match, how many of them are in the list, and how many the view hides.
pub fn counts(shown: &Shown) -> String {
    let _ = (shown, count(0));
    String::new()
}

/// The order of the rows, and who gave it to them: the engine, or the window over every
/// match. If the order chosen could not be given, why not.
pub fn order(shown: &Shown) -> String {
    let _ = (shown, MOST_ROWS);
    String::new()
}

/// A state in a word or two, and what it means for an answer.
pub fn state(state: &State) -> (String, &'static str) {
    let _ = state;
    (String::new(), "")
}

/// One of the engine's reasons for `partial`, as a sentence with its count.
pub fn reason(word: &str, trust: &Trust) -> String {
    let _ = (word, trust);
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answers::Completeness;
    use crate::listing::By;
    use kojast::Problems;

    fn shown(text: &str, total: u64, held: usize, hidden: u64, more: More) -> Shown<'_> {
        Shown {
            text,
            total,
            held,
            hidden,
            order: Order::USUAL,
            chosen: Order::USUAL,
            more,
        }
    }

    #[test]
    fn a_list_says_how_many_match_and_how_many_of_them_it_holds() {
        for (shown, text) in [
            (shown("report", 1, 1, 0, More::AllHeld), "1 name matches"),
            (shown("report", 12, 12, 0, More::AllHeld), "12 names match"),
            (shown("zq", 0, 0, 0, More::AllHeld), "No name matches"),
            (
                shown("e", 3412, 200, 0, More::AsScrolled),
                "3,412 names match · the first 200 are loaded, more as you scroll",
            ),
            (
                shown("e", 3_000_000, 100_000, 0, More::WindowFull),
                "3,000,000 names match · the first 100,000 are loaded, and this window loads \
                 no more: narrow the search",
            ),
            (
                shown("e", 50_000, 2000, 0, More::EngineRefuses),
                "50,000 names match · the first 2,000 are loaded, and the engine sends no \
                 more at once",
            ),
        ] {
            assert_eq!(counts(&shown), text);
        }
    }

    /// Without a text everything is listed, and nothing "matches".
    #[test]
    fn an_empty_search_lists_entries() {
        assert_eq!(
            counts(&shown("", 2_771_034, 200, 0, More::AsScrolled)),
            "2,771,034 entries · the first 200 are loaded, more as you scroll"
        );
        assert_eq!(counts(&shown("  ", 1, 1, 0, More::AllHeld)), "1 entry");
        assert_eq!(counts(&shown("", 0, 0, 0, More::AllHeld)), "No entries");
    }

    #[test]
    fn what_the_view_hides_is_counted_beside_what_is_shown() {
        assert_eq!(
            counts(&shown("e", 3412, 200, 120, More::AsScrolled)),
            "3,412 names match · the first 200 are loaded, more as you scroll · 120 more are \
             hidden by the tidy view"
        );
        assert_eq!(
            counts(&shown("e", 0, 0, 5, More::AllHeld)),
            "No name matches · 5 are hidden by the tidy view"
        );
        assert_eq!(
            counts(&shown("e", 2, 2, 1, More::AllHeld)),
            "2 names match · 1 more is hidden by the tidy view"
        );
    }

    #[test]
    fn an_order_says_who_gave_it() {
        let by = |by, descending| Order { by, descending };
        let with = |order: Order, chosen: Order, total, held| Shown {
            order,
            chosen,
            ..shown("e", total, held, 0, More::AllHeld)
        };
        let usual = Order::USUAL;
        assert_eq!(order(&with(usual, usual, 3412, 200)), "by path");
        let largest = by(By::Size, true);
        assert_eq!(order(&with(largest, largest, 3412, 200)), "largest first");
        let newest = by(By::Modified, true);
        assert_eq!(
            order(&with(newest, newest, 3412, 3412)),
            "newest first, arranged by this window over all 3,412"
        );
        // The order chosen could not be given.
        assert_eq!(
            order(&with(usual, newest, 812_344, 200)),
            "by path: 812,344 are more than this window arranges newest first (at most \
             100,000), and the engine orders by path and by size only"
        );
    }

    #[test]
    fn each_state_has_its_word_and_its_meaning() {
        for (state_of, title, part) in [
            (State::Scanning, "First scan", "not everything is in the index yet"),
            (State::Behind, "Catching up", "wait to be applied"),
            (State::Degraded, "Degraded", "cannot be watched"),
            (State::Live, "Live", "Every change the system has reported is in the index"),
            (State::Saved, "Saved", "followed by nobody"),
            (State::Other("asleep".into()), "asleep", "does not know this state"),
        ] {
            let (word, meaning) = state(&state_of);
            assert_eq!(word, title);
            assert!(meaning.contains(part), "{meaning}");
        }
    }

    #[test]
    fn each_reason_is_a_sentence_with_its_count() {
        let problems = |count| Problems {
            count,
            first: Vec::new(),
        };
        let trust = Trust {
            completeness: Completeness::Partial,
            state: State::Scanning,
            reasons: Vec::new(),
            pending: Some(1208),
            unwatched: Some(problems(3)),
            refused: problems(105),
            failed: problems(1),
        };
        for (word, text) in [
            ("scanning", "The first scan is not over: 1,208 folders and batches of events wait."),
            ("behind", "The index is behind: 1,208 folders and batches of events wait."),
            ("degraded", "3 folders cannot be watched; changes in them are not seen."),
            ("denied", "105 folders may not be listed; what is in them is not in the index."),
            ("failed", "1 entry could not be read."),
            ("tired", "tired (a reason this window does not know)."),
        ] {
            assert_eq!(reason(word, &trust), text);
        }
    }
}
