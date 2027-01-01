//! The tests of `listing.rs`.

use std::path::PathBuf;

use super::*;
use serde_json::json;

fn path(text: &str) -> PathBuf {
    text.replace('/', std::path::MAIN_SEPARATOR_STR).into()
}

/// As an engine writes it: only the library makes a row out of its parts. One that could not
/// be read would be missing from every order below.
fn row(text: &str, size: Option<u64>, modified: i64) -> Option<Row> {
    let kind = if size.is_some() { "file" } else { "folder" };
    let row = json!({ "path": path(text), "kind": kind, "size": size, "modified": modified });
    serde_json::from_value(row).ok()
}

/// In the order of their paths, as the engine sends them.
fn rows() -> Vec<Row> {
    let rows = [
        row("a", None, 50),
        row("a/Zeta.txt", Some(10), 30),
        row("a/alpha.txt", Some(300), 10),
        row("b", None, 20),
        row("b/Alpha.txt", Some(10), 30),
        row("b/beta.txt", Some(0), 40),
    ];
    rows.into_iter().flatten().collect()
}

fn shown(listing: &Listing) -> Vec<String> {
    let rows = (0..listing.len()).filter_map(|at| listing.row(at));
    rows.map(|row| row.path.to_string_lossy().replace('\\', "/"))
        .collect()
}

fn order(by: By, descending: bool) -> Order {
    Order { by, descending }
}

#[test]
fn rows_as_sent_keep_their_order() {
    let listing = Listing::as_sent(rows());
    assert_eq!(listing.len(), 6);
    assert_eq!(
        shown(&listing),
        [
            "a",
            "a/Zeta.txt",
            "a/alpha.txt",
            "b",
            "b/Alpha.txt",
            "b/beta.txt"
        ]
    );
    assert!(listing.row(6).is_none());
}

#[test]
fn by_name_ignores_case_and_equal_names_stay_in_path_order() {
    let listing = Listing::arranged(rows(), order(By::Name, false));
    assert_eq!(
        shown(&listing),
        [
            "a",
            "a/alpha.txt",
            "b/Alpha.txt",
            "b",
            "b/beta.txt",
            "a/Zeta.txt"
        ]
    );
    let listing = Listing::arranged(rows(), order(By::Name, true));
    assert_eq!(
        shown(&listing),
        [
            "a/Zeta.txt",
            "b/beta.txt",
            "b",
            "a/alpha.txt",
            "b/Alpha.txt",
            "a"
        ]
    );
}

#[test]
fn by_time_the_newest_or_the_oldest_is_first() {
    let listing = Listing::arranged(rows(), order(By::Modified, true));
    assert_eq!(
        shown(&listing),
        [
            "a",
            "b/beta.txt",
            "a/Zeta.txt",
            "b/Alpha.txt",
            "b",
            "a/alpha.txt"
        ]
    );
    let listing = Listing::arranged(rows(), order(By::Modified, false));
    assert_eq!(
        shown(&listing),
        [
            "a/alpha.txt",
            "b",
            "a/Zeta.txt",
            "b/Alpha.txt",
            "b/beta.txt",
            "a"
        ]
    );
}

#[test]
fn by_size_what_has_no_size_is_last_in_both_directions() {
    let listing = Listing::arranged(rows(), order(By::Size, false));
    assert_eq!(
        shown(&listing),
        [
            "b/beta.txt",
            "a/Zeta.txt",
            "b/Alpha.txt",
            "a/alpha.txt",
            "a",
            "b"
        ]
    );
    let listing = Listing::arranged(rows(), order(By::Size, true));
    assert_eq!(
        shown(&listing),
        [
            "a/alpha.txt",
            "a/Zeta.txt",
            "b/Alpha.txt",
            "b/beta.txt",
            "a",
            "b"
        ]
    );
}

#[test]
fn by_path_backwards_is_the_engines_order_turned_round() {
    let listing = Listing::arranged(rows(), order(By::Path, true));
    assert_eq!(
        shown(&listing),
        [
            "b/beta.txt",
            "b/Alpha.txt",
            "b",
            "a/alpha.txt",
            "a/Zeta.txt",
            "a"
        ]
    );
}

#[test]
fn a_row_is_found_again_by_its_path() {
    let listing = Listing::arranged(rows(), order(By::Name, false));
    assert_eq!(listing.place_of(&path("b/Alpha.txt")), Some(2));
    assert_eq!(listing.place_of(&path("gone")), None);
    let listing = Listing::as_sent(rows());
    assert_eq!(listing.place_of(&path("b/Alpha.txt")), Some(4));
}

#[test]
fn the_engine_has_two_orders_and_the_window_the_rest() {
    assert_eq!(order(By::Path, false).of_engine(), Some(Sort::Path));
    assert_eq!(order(By::Size, true).of_engine(), Some(Sort::Size));
    for own in [
        order(By::Path, true),
        order(By::Size, false),
        order(By::Name, false),
        order(By::Name, true),
        order(By::Modified, false),
        order(By::Modified, true),
    ] {
        assert_eq!(own.of_engine(), None, "{own:?}");
    }
}

#[test]
fn a_column_chosen_again_turns_and_a_new_one_starts_where_one_looks_first() {
    let usual = Order::USUAL;
    assert_eq!(usual.chosen(By::Path), order(By::Path, true));
    assert_eq!(usual.chosen(By::Path).chosen(By::Path), usual);
    assert_eq!(usual.chosen(By::Name), order(By::Name, false));
    assert_eq!(usual.chosen(By::Size), order(By::Size, true));
    assert_eq!(usual.chosen(By::Modified), order(By::Modified, true));
    assert_eq!(
        order(By::Size, true).chosen(By::Size),
        order(By::Size, false)
    );
}

/// The rule that keeps a cut answer from being shown in an order it was not cut by.
#[test]
fn the_window_arranges_only_what_it_holds_all_of() {
    let by_name = order(By::Name, false);
    // The engine's own orders are shown as they come, cut or not.
    assert_eq!(settle(Order::USUAL, 200, 3_000_000), Step::Show);
    assert_eq!(settle(order(By::Size, true), 200, 3_000_000), Step::Show);
    // Every match is held.
    assert_eq!(settle(by_name, 150, 150), Step::Show);
    assert_eq!(settle(by_name, 0, 0), Step::Show);
    // More match than came, and the window can hold them all.
    assert_eq!(settle(by_name, 200, 5000), Step::AskAll);
    assert_eq!(settle(by_name, 200, MOST_ROWS as u64), Step::AskAll);
    // It cannot.
    assert_eq!(settle(by_name, 200, MOST_ROWS as u64 + 1), Step::TooMany);
    assert_eq!(settle(by_name, MOST_ROWS, 3_000_000), Step::TooMany);
}

#[test]
fn each_order_has_its_words() {
    assert_eq!(Order::USUAL.says(), "by path");
    assert_eq!(order(By::Path, true).says(), "by path, backwards");
    assert_eq!(order(By::Size, true).says(), "largest first");
    assert_eq!(order(By::Size, false).says(), "smallest first");
    assert_eq!(order(By::Name, false).says(), "by name");
    assert_eq!(order(By::Name, true).says(), "by name, backwards");
    assert_eq!(order(By::Modified, true).says(), "newest first");
    assert_eq!(order(By::Modified, false).says(), "oldest first");
}
