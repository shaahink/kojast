//! The tests of `says.rs`.

use super::*;
use crate::args::Connect;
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

/// Another text is named before whatever else is another; without one, the view and the order.
#[test]
fn rows_are_named_by_what_of_their_search_is_earlier() {
    let mut sought = Search::new("kojast".into(), Connect::Auto, String::new());
    sought.text = "rep".into();
    let by_size = Order {
        by: By::Size,
        descending: true,
    };
    let of = |text: &str, view, order| {
        let asked = Asked {
            text: text.into(),
            view,
            order,
            at: std::time::Instant::now(),
        };
        whose(&asked, &sought)
    };
    assert_eq!(of("rep", View::All, Order::USUAL), None);
    assert_eq!(
        of("re", View::Tidy, by_size).as_deref(),
        Some("Rows of the earlier text \"re\"")
    );
    assert_eq!(
        of("rep", View::Tidy, by_size).as_deref(),
        Some("Rows of the earlier view, Tidy, and order")
    );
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
