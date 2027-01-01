//! The sentences of the window that count something or say how far something holds: what
//! a list shows of what matches, in which order and by whom, what a state means, and why
//! an index is partial. Text out of numbers; no input or output.

use crate::engine::answers::{Code, Refusal, State, Trust};
use crate::format::{count, plain};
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
    let lists_all = shown.text.trim().is_empty();
    let mut text = match (shown.total, lists_all) {
        (0, true) => "No entries".to_string(),
        (0, false) => "No name matches".to_string(),
        (1, true) => "1 entry".to_string(),
        (1, false) => "1 name matches".to_string(),
        (total, true) => format!("{} entries", count(total)),
        (total, false) => format!("{} names match", count(total)),
    };
    if (shown.held as u64) < shown.total {
        text += &format!(" · the first {} are loaded", count(shown.held as u64));
        text += match shown.more {
            More::AllHeld => "",
            More::AsScrolled => ", more as you scroll",
            More::WindowFull => ", and this window loads no more: narrow the search",
            More::EngineRefuses => ", and the engine sends no more at once",
        };
    }
    if shown.hidden > 0 {
        let hidden = count(shown.hidden);
        text += &match (shown.total, shown.hidden) {
            (0, 1) => " · 1 is hidden by the tidy view".to_string(),
            (0, _) => format!(" · {hidden} are hidden by the tidy view"),
            (_, 1) => " · 1 more is hidden by the tidy view".to_string(),
            (_, _) => format!(" · {hidden} more are hidden by the tidy view"),
        };
    }
    text
}

/// The order of the rows, and who gave it to them: the engine, or the window over every
/// match.
pub fn order(shown: &Shown) -> String {
    let says = shown.order.says();
    match shown.order.of_engine() {
        Some(_) => says.to_string(),
        None => format!(
            "{says}, arranged by this window over all {}",
            count(shown.total)
        ),
    }
}

/// Why the rows are not in the order that was chosen, if they are not.
pub fn not_arranged(shown: &Shown) -> Option<String> {
    (shown.order != shown.chosen).then(|| {
        format!(
            "Not {}: {} match, and this window arranges at most {} by itself. The engine \
             orders by path and by size only, so the list is {}.",
            shown.chosen.says(),
            count(shown.total),
            count(MOST_ROWS as u64),
            shown.order.says()
        )
    })
}

/// Whose rows a list holds while the engine has refused what is in the search box: those
/// of the text before it, which stay until an answer takes their place.
pub fn earlier(text: &str) -> String {
    match text.trim() {
        "" => "Rows of the empty search box, from before".to_string(),
        text => format!("Rows of the earlier text \"{}\"", plain(text)),
    }
}

/// The engine's refusal of the search for `text`, in one line: its own words, and what the
/// window knows of their kind from the engine's code. `asked` is how many times the
/// question was asked.
pub fn refused(text: &str, refusal: &Refusal, asked: usize) -> String {
    let (text, why) = (plain(text), plain(&refusal.why));
    match refusal.code {
        Some(Code::Busy) => format!(
            "The engine was busy with other large answers and did not answer \"{text}\", \
             asked {asked} times: {why}."
        ),
        Some(Code::TooLarge) => format!(
            "The engine did not answer \"{text}\": {why}. The answer would have been larger \
             than an engine sends at once; a longer text matches fewer names."
        ),
        None => format!("The engine did not answer \"{text}\": {why}."),
    }
}

/// A state in a word or two, and what it means for an answer.
pub fn state(state: &State) -> (String, &'static str) {
    let (word, meaning) = match state {
        State::Scanning => (
            "First scan",
            "The engine is reading the folders for the first time: not everything is in \
             the index yet, and an answer can miss what it has not reached.",
        ),
        State::Behind => (
            "Catching up",
            "Changes on the disk, or folders to be listed again, wait to be applied: an \
             answer can be older than the disk.",
        ),
        State::Degraded => (
            "Degraded",
            "Some folders cannot be watched, so changes in them are not seen. Nothing else \
             waits.",
        ),
        State::Live => (
            "Live",
            "Every change the system has reported is in the index, and nothing waits.",
        ),
        State::Saved => (
            "Saved",
            "The index was loaded from a file and is followed by nobody: it is as the disk \
             was when the file was made.",
        ),
        State::Other(word) => {
            return (
                word.clone(),
                "This window does not know this state; the engine is newer than it.",
            );
        }
    };
    (word.to_string(), meaning)
}

/// One of the engine's reasons for `partial`, as a sentence with its count.
pub fn reason(word: &str, trust: &Trust) -> String {
    let some = |number: u64, one: &str, many: &str| match number {
        1 => format!("1 {one}"),
        number => format!("{} {many}", count(number)),
    };
    let waiting = || match trust.pending {
        Some(1) => "1 folder or batch of events waits".to_string(),
        Some(pending) => format!("{} folders and batches of events wait", count(pending)),
        None => "nothing is known of what waits".to_string(),
    };
    let unwatched = trust.unwatched.as_ref().map_or(0, |list| list.count) as u64;
    match word {
        "scanning" => format!(
            "The first scan is not over, so names are still missing: {}.",
            waiting()
        ),
        "behind" => format!("The index is behind the disk: {}.", waiting()),
        "degraded" => format!(
            "{} cannot be watched; changes in them are not seen.",
            some(unwatched, "folder", "folders")
        ),
        "denied" => format!(
            "{} may not be listed; what is in them is not in the index.",
            some(trust.refused.count as u64, "folder", "folders")
        ),
        "failed" => format!(
            "{} could not be read.",
            some(trust.failed.count as u64, "entry", "entries")
        ),
        other => format!("{other} (a reason this window does not know)."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::answers::Completeness;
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
        // The order chosen could not be given: the line stays short, and a line of its
        // own says why.
        let short = with(usual, newest, 812_344, 200);
        assert_eq!(order(&short), "by path");
        assert_eq!(
            not_arranged(&short).as_deref(),
            Some(
                "Not newest first: 812,344 match, and this window arranges at most 100,000 \
                 by itself. The engine orders by path and by size only, so the list is by \
                 path."
            )
        );
        assert_eq!(not_arranged(&with(newest, newest, 3412, 3412)), None);
        assert_eq!(not_arranged(&with(usual, usual, 812_344, 200)), None);
    }

    #[test]
    fn a_refusal_is_said_in_the_engines_words_with_what_its_code_means() {
        let refusal = |why: &str, code| Refusal {
            why: why.into(),
            code,
        };
        assert_eq!(
            refused("c:\\co", &refusal("below a folder is not built", None), 1),
            "The engine did not answer \"c:\\co\": below a folder is not built."
        );
        let busy = refused("e", &refusal("others came first", Some(Code::Busy)), 4);
        assert_eq!(
            busy,
            "The engine was busy with other large answers and did not answer \"e\", asked 4 \
             times: others came first."
        );
        let large = refused("e", &refusal("over the bound", Some(Code::TooLarge)), 1);
        assert!(
            large.starts_with("The engine did not answer \"e\": over the bound. The answer"),
            "{large}"
        );
        assert_eq!(earlier("rep"), "Rows of the earlier text \"rep\"");
        assert_eq!(earlier(" "), "Rows of the empty search box, from before");
    }

    #[test]
    fn each_state_has_its_word_and_its_meaning() {
        for (state_of, title, part) in [
            (
                State::Scanning,
                "First scan",
                "not everything is in the index yet",
            ),
            (State::Behind, "Catching up", "wait to be applied"),
            (State::Degraded, "Degraded", "cannot be watched"),
            (
                State::Live,
                "Live",
                "Every change the system has reported is in the index",
            ),
            (State::Saved, "Saved", "followed by nobody"),
            (
                State::Other("asleep".into()),
                "asleep",
                "does not know this state",
            ),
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
            (
                "scanning",
                "The first scan is not over, so names are still missing: 1,208 folders and \
                 batches of events wait.",
            ),
            (
                "behind",
                "The index is behind the disk: 1,208 folders and batches of events wait.",
            ),
            (
                "degraded",
                "3 folders cannot be watched; changes in them are not seen.",
            ),
            (
                "denied",
                "105 folders may not be listed; what is in them is not in the index.",
            ),
            ("failed", "1 entry could not be read."),
            ("tired", "tired (a reason this window does not know)."),
        ] {
            assert_eq!(reason(word, &trust), text);
        }
    }
}
