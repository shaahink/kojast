//! The tests of the update: a model made by hand, one message, and then what the model
//! holds and what the shell is asked to do. No window, no engine and no thread.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use kojast::{Code, Row, State, View};

use super::update;
use crate::args::Connect;
use crate::engine::link::{self, Start, Whose};
use crate::engine::tests::{list_of, seen_after_losses, seen_of};
use crate::engine::{Asked, Cause, List, News, Next, PROBLEMS_NAMED, Refusal, Tried, Wish};
use crate::format::Steady;
use crate::health::Recovery;
use crate::listing::{By, Listing, Order};
use crate::message::{Act, Effect, Message, Move};
use crate::model::{Last, Model, NOTE_STAYS, Phase, Scroll, Search};
use crate::pace::Attention;
use crate::platform::instance::{Ask, What};
use crate::platform::tray::Told;
use crate::process::Usage;
use crate::query::FIRST_ROWS;
use crate::settings::Place;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn start(root: &str) -> Start {
    Start {
        root: root.into(),
        program: "kojast".into(),
        connect: Connect::Auto,
    }
}

/// A window whose engine for the folder `made up` answers: nothing typed, and no list yet.
fn model() -> Model {
    let search = Search::new("kojast".into(), Connect::Auto, "made up".into());
    let mut model = Model::new(search, None);
    model.search.started = Some(start("made up"));
    (model.engine.phase, model.engine.start) = (Phase::Running, 1);
    model
}

/// The same with a list of `rows` rows, `f00000` and so on, that answers the empty box.
fn with_rows(rows: usize) -> Result<Model, String> {
    let mut model = model();
    let effects = update(
        &mut model,
        Message::News(1, News::List(list_of("", rows, rows)?)),
        Instant::now(),
    );
    assert_eq!(effects, []);
    Ok(model)
}

/// A list of the same made-up rows in another order, arranged by the window.
fn list_in(order: Order, text: &str, rows: usize, total: usize) -> Result<Box<List>, String> {
    let mut list = list_of(text, rows, total)?;
    let sent = (0..rows).filter_map(|at| list.listing.row(at).cloned());
    list.listing = Listing::arranged(sent.collect::<Vec<Row>>(), order);
    (list.order, list.asked.order) = (order, order);
    Ok(list)
}

/// A question for `text` in the usual view and order, which brought no list.
fn tried(text: &str, cause: Cause) -> Tried {
    let asked = Asked {
        text: text.into(),
        view: View::All,
        order: Order::USUAL,
        at: Instant::now(),
    };
    Tried { asked, cause }
}

/// The search that is wished for when `text` is typed at `now`, in the usual view and order.
fn search(text: &str, view: View, order: Order, now: Instant) -> Effect {
    Effect::Ask(Wish::Search(Asked {
        text: text.into(),
        view,
        order,
        at: now,
    }))
}

#[test]
fn an_engine_that_answers_gives_the_window_its_title() {
    let mut model = model();
    model.engine.phase = Phase::Connecting;
    let which = link::Engine {
        root: "made up".into(),
        whose: Whose::Served,
        note: None,
        version: Some("9.8.7".into()),
        protocol: Some(kojast::PROTOCOL),
    };
    let effects = update(
        &mut model,
        Message::News(1, News::Engine(which.clone())),
        Instant::now(),
    );
    assert_eq!(effects, [Effect::Title("Kojast: made up".into())]);
    assert_eq!(model.engine.phase, Phase::Running);
    assert_eq!(model.engine.which, Some(which));
}

#[test]
fn what_the_processes_did_is_worked_out_between_two_statuses() -> TestResult {
    let usage = |busy: u64| Usage {
        private: 1,
        resident: 1,
        peak_private: None,
        peak_resident: None,
        busy: Duration::from_secs(busy),
    };
    let mut model = model();
    model.engine.no_status = Some("No status from the engine".into());
    let now = Instant::now();
    let mut first = seen_of(usage(1))?;
    first.at = now;
    assert_eq!(
        update(&mut model, Message::News(1, News::Status(first)), now),
        []
    );
    assert_eq!(model.engine.no_status, None);
    assert_eq!(model.engine.health.engine_share, None);

    let mut second = seen_of(usage(4))?;
    second.at = now + Duration::from_secs(10);
    second.window = Some(usage(2));
    assert_eq!(
        update(&mut model, Message::News(1, News::Status(second)), now),
        []
    );
    let ten = Duration::from_secs(10);
    assert_eq!(
        model.engine.health.engine_share,
        Some((Duration::from_secs(3), ten))
    );
    assert_eq!(
        model.engine.health.window_share,
        Some((Duration::from_secs(1), ten))
    );
    // The same 9 entries in both: the index grew by none a second.
    assert_eq!(model.engine.health.rate, Some(0));
    assert!(model.engine.seen.is_some());
    Ok(())
}

#[test]
fn a_list_that_a_key_asked_for_is_read_from_its_top() -> TestResult {
    let mut model = with_rows(5)?;
    model.results.picked = Some(3);
    let no_more = News::NoMore("no more".into());
    update(&mut model, Message::News(1, no_more), Instant::now());
    let count = model.results.figures.count();

    model.search.text = "f".into();
    let list = list_of("f", 4, 4)?;
    let (serial, key_at) = (list.serial, list.asked.at);
    model.results.waiting.since = Some(key_at);
    assert_eq!(
        update(
            &mut model,
            Message::News(1, News::List(list)),
            Instant::now()
        ),
        []
    );
    let shown = &model.results;
    assert_eq!((shown.picked, shown.scroll.to_top), (None, true));
    let next = shown.list.as_ref().map(|list| &list.next);
    assert_eq!(
        (&shown.last, next),
        (&Last::Answered, Some(&Next::AsScrolled))
    );
    assert_eq!(shown.figures.count(), count + 1);
    assert_eq!(shown.waiting.first_drawn, Some((serial, key_at)));
    // It answers what is typed, so nothing is waited for.
    assert_eq!(shown.waiting.since, None);
    assert_eq!(shown.words, ["f"]);
    Ok(())
}

#[test]
fn a_renewed_list_keeps_the_picked_row_by_its_path() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(5)?;
    // The list has been drawn, from its top, and timed; then the fourth row was clicked.
    assert_eq!(update(&mut model, Message::RowsInView(Some(4)), now), []);
    assert_eq!(update(&mut model, Message::FrameDrawn, now).len(), 1);
    assert_eq!(update(&mut model, Message::FrameBegan, now).len(), 1);
    assert_eq!(update(&mut model, Message::Picked(3), now), []);
    let count = model.results.figures.count();

    // The same rows the other way round: `f00003` is the second now.
    let backwards = Order {
        by: By::Path,
        descending: true,
    };
    let mut renewed = list_in(backwards, "", 5, 5)?;
    // Of the same search: a list of another one is read from its top.
    (renewed.cause, renewed.asked.order) = (Cause::Renewed, Order::USUAL);
    let renewed = Message::News(1, News::List(renewed));
    assert_eq!(update(&mut model, renewed, now), []);
    assert_eq!(model.results.picked, Some(1));
    assert!(!model.results.scroll.to_top);
    // Only a list that a key asked for is timed.
    assert_eq!(model.results.figures.count(), count);
    assert_eq!(model.results.waiting.first_drawn, None);

    // A list that has lost the row has no row picked.
    let mut shorter = list_of("", 3, 3)?;
    shorter.cause = Cause::Again;
    let shorter = Message::News(1, News::List(shorter));
    assert_eq!(update(&mut model, shorter, now), []);
    assert_eq!(model.results.picked, None);
    Ok(())
}

#[test]
fn a_refused_search_keeps_the_rows_and_the_picked_row() -> TestResult {
    let mut model = with_rows(3)?;
    model.results.picked = Some(1);
    model.search.text = "rep:".into();
    model.results.waiting.since = Some(Instant::now());
    let refusal = Refusal {
        why: "a word with a colon is not built".into(),
        code: None,
    };
    let refused = News::Refused(tried("rep:", Cause::Key), refusal.clone());
    assert_eq!(
        update(&mut model, Message::News(1, refused), Instant::now()),
        []
    );
    let shown = &model.results;
    assert_eq!(shown.list.as_ref().map(|list| list.listing.len()), Some(3));
    assert_eq!((shown.picked, shown.waiting.since), (Some(1), None));
    let Last::Refused(question, why) = &shown.last else {
        return Err("no refusal".into());
    };
    assert_eq!((question.asked.text.as_str(), why), ("rep:", &refusal));
    assert!(shown.refuses("rep:") && !shown.refuses("rep"));

    // Only an answer takes their place, and with it the refusal is gone.
    let answer = News::List(list_of("rep:", 1, 1)?);
    assert_eq!(
        update(&mut model, Message::News(1, answer), Instant::now()),
        []
    );
    assert_eq!(model.results.last, Last::Answered);
    assert_eq!(
        model.results.list.as_ref().map(|list| list.listing.len()),
        Some(1)
    );
    Ok(())
}

#[test]
fn what_the_engine_did_not_do_is_kept_for_its_line() -> TestResult {
    let mut model = with_rows(3)?;
    model.results.waiting.since = Some(Instant::now());
    let no_more = News::NoMore("The engine does not send 2,000 rows at once".into());
    assert_eq!(
        update(&mut model, Message::News(1, no_more), Instant::now()),
        []
    );
    let next = model.results.list.as_ref().map(|list| &list.next);
    assert!(matches!(next, Some(Next::NotSent(_))));
    assert!(model.results.waiting.since.is_some());

    let why = "No answer from the engine".to_string();
    let unanswered = News::Unanswered(tried("", Cause::Key), why);
    assert_eq!(
        update(&mut model, Message::News(1, unanswered), Instant::now()),
        []
    );
    let Last::Unanswered(_, why) = &model.results.last else {
        return Err("no line of it".into());
    };
    assert_eq!(why, "No answer from the engine");
    assert_eq!(model.results.waiting.since, None);
    assert!(model.results.list.is_some());
    Ok(())
}

#[test]
fn an_engine_that_ended_leaves_no_rows_and_no_state() -> TestResult {
    let usage = Usage {
        private: 1,
        resident: 1,
        peak_private: None,
        peak_resident: None,
        busy: Duration::ZERO,
    };
    let mut model = with_rows(3)?;
    model.results.picked = Some(2);
    model.results.waiting.since = Some(Instant::now());
    let now = Instant::now();
    assert_eq!(
        update(
            &mut model,
            Message::News(1, News::Status(seen_of(usage)?)),
            now
        ),
        []
    );
    let ended = News::Ended("The engine ended: its output ended.".into());
    assert_eq!(update(&mut model, Message::News(1, ended), now), []);
    let (engine, shown) = (&model.engine, &model.results);
    assert_eq!(
        engine.phase,
        Phase::Ended("The engine ended: its output ended.".into())
    );
    assert!(engine.which.is_none() && engine.seen.is_none());
    assert!(shown.list.is_none() && shown.picked.is_none());
    assert_eq!(shown.waiting.since, None);
    // The page says that rows were lost with it.
    assert!(engine.lost_rows);
    Ok(())
}

#[test]
fn a_list_is_on_the_screen_one_frame_after_the_frame_that_drew_it() -> TestResult {
    let mut model = model();
    let list = list_of("", 2, 2)?;
    let (serial, key_at) = (list.serial, list.asked.at);
    assert_eq!(
        update(&mut model, Message::News(1, News::List(list)), key_at),
        []
    );
    // A frame with nothing new to time asks for nothing.
    assert_eq!(update(&mut model, Message::FrameBegan, key_at), []);

    // The frame that drew it asks for one more.
    let again = update(&mut model, Message::FrameDrawn, key_at);
    assert_eq!(again, [Effect::Redraw]);
    assert_eq!(model.results.waiting.drawn, Some((serial, key_at)));
    assert_eq!(update(&mut model, Message::FrameDrawn, key_at), []);

    // That one says how long the key took to the screen, here and in the file of timings.
    let took = Duration::from_micros(4321);
    let logged = update(&mut model, Message::FrameBegan, key_at + took);
    assert_eq!(logged, [Effect::Log(format!("shown\t{serial}\t4321"))]);
    let last = model.results.figures.last().ok_or("no timing")?;
    assert_eq!(last.to_screen, Some(took));
    assert_eq!(model.results.waiting.drawn, None);
    Ok(())
}

#[test]
fn the_thread_is_told_how_much_is_seen_only_when_that_changes() {
    let mut model = model();
    let now = Instant::now();
    assert_eq!(
        update(&mut model, Message::Attention(Attention::Focused), now),
        []
    );
    let hidden = update(&mut model, Message::Attention(Attention::Hidden), now);
    assert_eq!(hidden, [Effect::Ask(Wish::Attention(Attention::Hidden))]);
    assert_eq!(model.screen.attention, Attention::Hidden);
    assert_eq!(
        update(&mut model, Message::Attention(Attention::Hidden), now),
        []
    );
}

#[test]
fn a_new_text_is_asked_for_once_an_engine_was_wished_for() {
    let now = Instant::now();
    let mut model = model();
    let asked = update(&mut model, Message::TextChanged("rep".into()), now);
    assert_eq!(asked, [search("rep", View::All, Order::USUAL, now)]);
    assert_eq!(model.search.text, "rep");
    assert_eq!(model.results.waiting.since, Some(now));
    // The same text again is no new question.
    assert_eq!(
        update(&mut model, Message::TextChanged("rep".into()), now),
        []
    );

    // Before a folder is named there is nobody to ask.
    model.search.started = None;
    model.results.waiting.since = None;
    assert_eq!(
        update(&mut model, Message::TextChanged("repo".into()), now),
        []
    );
    assert_eq!(model.search.text, "repo");
    assert_eq!(model.results.waiting.since, None);
}

#[test]
fn a_start_ends_the_engine_before_and_asks_for_the_folder_and_its_list() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(3)?;
    model.search.text = "rep".into();
    model.screen.message = Some("usage".into());
    model.results.last = Last::Unanswered(tried("rep", Cause::Key), "No answer".into());
    assert_eq!(
        update(
            &mut model,
            Message::RootChanged("  another folder ".into()),
            now
        ),
        []
    );
    assert_eq!(model.search.root_text, "  another folder ");

    let effects = update(&mut model, Message::Start, now);
    let wished = start("another folder");
    let expected = [
        Effect::StopEngine,
        Effect::Ask(Wish::Start(2, wished.clone())),
        search("rep", View::All, Order::USUAL, now),
    ];
    assert_eq!(effects, expected);
    assert_eq!(model.engine.phase, Phase::Connecting);
    assert_eq!(model.search.started, Some(wished));
    assert!(model.results.list.is_none());
    assert_eq!(model.results.last, Last::Answered);
    assert_eq!(model.screen.message, None);

    // No folder, no engine.
    assert_eq!(
        update(&mut model, Message::RootChanged("   ".into()), now),
        []
    );
    assert_eq!(update(&mut model, Message::Start, now), []);
    Ok(())
}

#[test]
fn the_other_view_is_asked_for() {
    let now = Instant::now();
    let mut model = model();
    let tidy = update(&mut model, Message::ViewToggled, now);
    assert_eq!(tidy, [search("", View::Tidy, Order::USUAL, now)]);
    assert_eq!(model.search.view, View::Tidy);
    // The view that is shown already is no new question.
    assert_eq!(update(&mut model, Message::ViewChosen(View::Tidy), now), []);
    let all = update(&mut model, Message::ViewChosen(View::All), now);
    assert_eq!(all, [search("", View::All, Order::USUAL, now)]);
    let tidy = update(&mut model, Message::ViewToggled, now);
    assert_eq!(tidy, [search("", View::Tidy, Order::USUAL, now)]);
    let all = update(&mut model, Message::ViewToggled, now);
    assert_eq!(all, [search("", View::All, Order::USUAL, now)]);
}

#[test]
fn a_column_chosen_twice_turns_its_order() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(3)?;
    let largest_first = Order {
        by: By::Size,
        descending: true,
    };
    let asked = update(&mut model, Message::ColumnChosen(By::Size), now);
    assert_eq!(asked, [search("", View::All, largest_first, now)]);
    assert_eq!(model.search.order, largest_first);

    // Until its list is there the rows are still by path, so the same click asks nothing new.
    assert_eq!(update(&mut model, Message::ColumnChosen(By::Size), now), []);
    let list = News::List(list_in(largest_first, "", 3, 3)?);
    assert_eq!(update(&mut model, Message::News(1, list), now), []);

    let smallest_first = Order {
        by: By::Size,
        descending: false,
    };
    let asked = update(&mut model, Message::ColumnChosen(By::Size), now);
    assert_eq!(asked, [search("", View::All, smallest_first, now)]);
    assert_eq!(model.search.order, smallest_first);
    Ok(())
}

#[test]
fn a_key_and_a_script_ask_again_and_for_more() {
    let now = Instant::now();
    let mut model = model();
    assert_eq!(
        update(&mut model, Message::Again, now),
        [Effect::Ask(Wish::Again)]
    );
    assert_eq!(
        update(&mut model, Message::MoreWished, now),
        [Effect::Ask(Wish::More)]
    );
}

#[test]
fn a_step_down_with_no_row_picked_picks_the_first() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(5)?;
    // The row it went to is brought into view, until the table has drawn.
    let to = |model: &mut Model, to: Move| {
        assert_eq!(update(model, Message::Move(to), now), []);
        let went = (model.results.picked, model.results.scroll.bring);
        assert_eq!(update(model, Message::RowsInView(None), now), []);
        assert_eq!(model.results.scroll, Scroll::default());
        went
    };
    assert_eq!(to(&mut model, Move::By(1)), (Some(0), Some(0)));
    assert_eq!(to(&mut model, Move::By(2)), (Some(2), Some(2)));
    // The list ends where it ends.
    assert_eq!(to(&mut model, Move::By(100)), (Some(4), Some(4)));
    assert_eq!(to(&mut model, Move::By(-1)), (Some(3), Some(3)));
    assert_eq!(to(&mut model, Move::By(-100)), (Some(0), Some(0)));
    assert_eq!(to(&mut model, Move::Last), (Some(4), Some(4)));
    assert_eq!(to(&mut model, Move::First), (Some(0), Some(0)));
    // No step, nothing to bring into view.
    assert_eq!(to(&mut model, Move::By(0)), (Some(0), None));

    // A step up with no row picked picks the first too; without rows there is none to pick.
    model.results.picked = None;
    assert_eq!(to(&mut model, Move::By(-1)), (Some(0), Some(0)));
    let mut empty = with_rows(0)?;
    assert_eq!(to(&mut empty, Move::By(1)), (None, None));
    assert_eq!(to(&mut self::model(), Move::Last), (None, None));
    Ok(())
}

#[test]
fn a_click_picks_its_row() -> TestResult {
    let mut model = with_rows(5)?;
    assert_eq!(update(&mut model, Message::Picked(3), Instant::now()), []);
    assert_eq!(model.results.picked, Some(3));
    Ok(())
}

#[test]
fn a_row_is_opened_by_the_shell_and_what_is_copied_is_said() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(5)?;
    // With no row picked a key does nothing.
    assert_eq!(update(&mut model, Message::Act(Act::Reveal, None), now), []);

    model.results.picked = Some(1);
    let path = Path::new("made up").join("f00001");
    let opened = update(&mut model, Message::Act(Act::Open, None), now);
    assert_eq!(opened, [Effect::Open(path.clone())]);
    let revealed = update(&mut model, Message::Act(Act::Reveal, None), now);
    assert_eq!(revealed, [Effect::Reveal(path.clone())]);
    assert_eq!(model.screen.note, None);

    let whole = path.to_string_lossy().into_owned();
    let copied = update(&mut model, Message::Act(Act::CopyPath, None), now);
    assert_eq!(copied, [Effect::Copy(whole.clone())]);
    assert_eq!(model.screen.note, Some((format!("Copied {whole}"), now)));

    // From the menu of a row, which is then the picked one.
    let copied = update(&mut model, Message::Act(Act::CopyName, Some(4)), now);
    assert_eq!(copied.first(), Some(&Effect::Copy("f00004".into())));
    assert_eq!(model.results.picked, Some(4));
    assert_eq!(model.screen.note, Some(("Copied f00004".to_string(), now)));
    let copied = update(&mut model, Message::Act(Act::CopyFolder, Some(0)), now);
    assert_eq!(copied.first(), Some(&Effect::Copy("made up".into())));

    // A row that is not there is not acted on.
    assert_eq!(
        update(&mut model, Message::Act(Act::CopyPath, Some(99)), now),
        []
    );
    Ok(())
}

#[test]
fn more_rows_are_wished_once_for_a_list() -> TestResult {
    let now = Instant::now();
    let mut model = model();
    let list = News::List(list_of("", FIRST_ROWS, 5000)?);
    assert_eq!(update(&mut model, Message::News(1, list), now), []);
    // Far from the end of what is loaded, nothing is asked.
    assert_eq!(update(&mut model, Message::RowsInView(Some(10)), now), []);
    assert_eq!(update(&mut model, Message::RowsInView(None), now), []);

    let last = Some(FIRST_ROWS - 1);
    let wished = update(&mut model, Message::RowsInView(last), now);
    assert_eq!(wished, [Effect::Ask(Wish::More)]);
    assert_eq!(update(&mut model, Message::RowsInView(last), now), []);

    // Not at all once the engine has said that it sends no more, and not of a list that
    // is whole.
    let no_more = News::NoMore("no more".into());
    assert_eq!(update(&mut model, Message::News(1, no_more), now), []);
    assert_eq!(update(&mut model, Message::RowsInView(last), now), []);
    let mut whole = with_rows(3)?;
    assert_eq!(update(&mut whole, Message::RowsInView(Some(2)), now), []);
    Ok(())
}

#[test]
fn the_line_between_name_and_folder_is_kept() {
    let mut model = model();
    assert_eq!(
        update(&mut model, Message::NameShare(0.25), Instant::now()),
        []
    );
    assert_eq!(model.screen.name_share, 0.25);
}

/// What the thread is asked when the window is put away.
const FIRST_PAGE: Effect = Effect::Ask(Wish::FirstPage);

/// A window that the icon beside the clock brings back.
fn with_tray(mut model: Model) -> Model {
    let there = Message::Tray(Told::IsThere);
    assert_eq!(update(&mut model, there, Instant::now()), []);
    model
}

#[test]
fn a_close_with_the_tray_hides_and_cancels() {
    let now = Instant::now();
    let mut model = with_tray(model());
    // The usual on Windows; on Linux the person chooses it.
    assert_eq!(update(&mut model, Message::StaysInTray(true), now), []);
    let closed = update(&mut model, Message::CloseWished, now);
    assert_eq!(closed, [Effect::KeepOpen, Effect::Hide, FIRST_PAGE]);
    // Quit is not turned into putting away.
    update(&mut model, Message::Tray(Told::Quit), now);
    assert_eq!(update(&mut model, Message::CloseWished, now), []);
}

#[test]
fn a_close_without_it_ends() {
    let now = Instant::now();
    assert_eq!(update(&mut model(), Message::CloseWished, now), []);
    // Nor with it, if the person wants it so, or if the icon has gone.
    let mut model = with_tray(model());
    assert_eq!(update(&mut model, Message::StaysInTray(false), now), []);
    assert_eq!(update(&mut model, Message::CloseWished, now), []);
    let mut model = with_tray(self::model());
    update(
        &mut model,
        Message::Tray(Told::NotThere("made up".into())),
        now,
    );
    assert_eq!(update(&mut model, Message::CloseWished, now), []);
    let said = model.screen.note.map(|(said, _)| said);
    assert!(said.is_some_and(|said| said.contains("made up")));
}

#[test]
fn hiding_lets_go_of_rows_beyond_the_first_page() -> TestResult {
    let now = Instant::now();
    let mut model = with_tray(with_rows(5 * FIRST_ROWS)?);
    model.results.picked = Some(FIRST_ROWS);
    assert_eq!(
        update(&mut model, Message::PutAway, now),
        [Effect::Hide, FIRST_PAGE]
    );
    let held = model.results.list.as_ref().map(|list| list.listing.len());
    assert_eq!((held, model.results.picked), (Some(FIRST_ROWS), None));
    Ok(())
}

#[test]
fn showing_selects_the_text_and_asks_again() {
    let now = Instant::now();
    let mut model = with_tray(model());
    update(&mut model, Message::TextChanged("rep".into()), now);
    let effects = update(&mut model, Message::Tray(Told::Show), now);
    let again = search("rep", View::All, Order::USUAL, now);
    assert_eq!(effects, [Effect::Show, again]);
    assert!(model.screen.presence.selects_text);
    // Once: what is typed after it stays.
    assert_eq!(update(&mut model, Message::TextSelected, now), []);
    assert!(!model.screen.presence.selects_text);
}

#[test]
fn the_key_from_anywhere_shows_the_window_and_puts_away_the_one_in_front() {
    let now = Instant::now();
    let mut model = with_tray(model());
    let mut press = |attention| {
        update(&mut model, Message::Attention(attention), now);
        let effects = update(&mut model, Message::Tray(Told::Toggle), now);
        effects.into_iter().next()
    };
    assert_eq!(press(Attention::Focused), Some(Effect::Hide));
    assert_eq!(press(Attention::Hidden), Some(Effect::Show));
    // One that lies behind another is brought to the front.
    assert_eq!(press(Attention::Background), Some(Effect::Show));
}

/// A name without the way to it means another folder at the next start, and another text
/// than the whole path by which a second start names the same folder.
#[test]
fn a_folder_is_made_whole_where_it_is_taken() -> TestResult {
    let now = Instant::now();
    let here = std::path::absolute("/made up/work")?;
    let mut model = Model::new(
        Search::new("kojast".into(), Connect::Auto, ".".into()),
        None,
    );
    model.search.here.clone_from(&here);
    let taken = update(&mut model, Message::Start, now);
    let whole = Start {
        root: here.clone(),
        ..start("")
    };
    assert!(
        taken.contains(&Effect::Ask(Wish::Start(1, whole))),
        "{taken:?}"
    );
    update(&mut model, Message::Ending, now);
    assert_eq!(model.settings.kept.root, here.to_string_lossy());

    // The same command in the same folder, a second time.
    let ask = |root: PathBuf| {
        let what = What::Show;
        Message::Tray(Told::Asked(Ask {
            what,
            root: Some(root),
        }))
    };
    assert!(!starts(&update(&mut model, ask(here.clone()), now)));
    assert!(starts(&update(&mut model, ask(here.join("below")), now)));
    Ok(())
}

#[test]
fn what_another_start_was_asked_for_is_done_here() {
    let now = Instant::now();
    let ask = |what, root: Option<&str>| {
        let root = root.map(PathBuf::from);
        Message::Tray(Told::Asked(Ask { what, root }))
    };
    let mut model = with_tray(model());
    let shown = update(&mut model, ask(What::Show, None), now);
    assert_eq!(
        shown,
        [Effect::Show, search("", View::All, Order::USUAL, now)]
    );
    update(&mut model, Message::TextSelected, now);
    let searched = update(&mut model, ask(What::Search("rep".into()), None), now);
    assert_eq!(
        searched,
        [Effect::Show, search("rep", View::All, Order::USUAL, now)]
    );
    // In front, as the window of these tests is.
    assert_eq!(
        update(&mut model, ask(What::Toggle, None), now),
        [Effect::Hide, FIRST_PAGE]
    );

    // The folder that is searched is not started again, and another is.
    assert!(!starts(&update(
        &mut model,
        ask(What::Show, Some("made up")),
        now
    )));
    assert!(starts(&update(
        &mut model,
        ask(What::Show, Some("other")),
        now
    )));
    assert_eq!(model.search.root_text, "other");

    let quit = update(&mut model, ask(What::Quit, None), now);
    assert_eq!(quit, [Effect::EndEngine, Effect::Close]);
}

#[test]
fn the_start_at_sign_in_is_switched_in_the_panel_and_in_the_menu() {
    let now = Instant::now();
    let mut model = with_tray(model());
    let wished = update(&mut model, Message::AtSignIn(true), now);
    assert_eq!(wished, [Effect::AtSignIn(true)]);
    // What counts is what the system has, not what was wished.
    assert_eq!(model.settings.at_sign_in, None);
    assert_eq!(update(&mut model, Message::IsAtSignIn(true), now), []);
    assert_eq!(model.settings.at_sign_in, Some(true));
    let chosen = update(&mut model, Message::Tray(Told::AtSignIn), now);
    assert_eq!(chosen, [Effect::AtSignIn(false)]);
}

/// As on Windows, which says of a hidden window only that it has not the keyboard.
#[test]
fn a_window_that_is_away_is_hidden_whatever_the_system_says() {
    let now = Instant::now();
    let mut model = with_tray(model());
    update(&mut model, Message::Escape, now);
    let behind = || Message::Attention(Attention::Background);
    let told = update(&mut model, behind(), now);
    assert_eq!(told, [Effect::Ask(Wish::Attention(Attention::Hidden))]);
    assert_eq!(update(&mut model, behind(), now), []);
    let shown = update(&mut model, Message::Tray(Told::Toggle), now);
    assert_eq!(shown.first(), Some(&Effect::Show));
    let told = update(&mut model, behind(), now);
    assert_eq!(told, [Effect::Ask(Wish::Attention(Attention::Background))]);

    // The key from anywhere brings it back also in the frame that put it away, when it had
    // the keyboard a moment ago.
    let mut model = with_tray(self::model());
    update(&mut model, Message::Escape, now);
    assert_eq!(model.screen.attention, Attention::Focused);
    let shown = update(&mut model, Message::Tray(Told::Toggle), now);
    assert_eq!(shown.first(), Some(&Effect::Show));
}

#[test]
fn a_list_that_was_on_its_way_when_the_window_was_put_away_is_cut() -> TestResult {
    let now = Instant::now();
    let mut model = with_tray(model());
    update(&mut model, Message::PutAway, now);
    let list = || list_of("", 5 * FIRST_ROWS, 5 * FIRST_ROWS);
    let held = |model: &Model| model.results.list.as_ref().map(|list| list.listing.len());
    update(&mut model, Message::News(1, News::List(list()?)), now);
    assert_eq!(held(&model), Some(FIRST_ROWS));
    update(&mut model, Message::Tray(Told::Show), now);
    update(&mut model, Message::News(1, News::List(list()?)), now);
    assert_eq!(held(&model), Some(5 * FIRST_ROWS));
    Ok(())
}

#[test]
fn a_window_that_was_never_shown_is_shown_if_nothing_else_would_bring_it_back() {
    let now = Instant::now();
    for told in [
        || Told::NotThere("made up".into()),
        // No icon is tried, and no other start would reach it.
        || Told::Alone,
    ] {
        let mut model = model();
        let quiet = update(&mut model, Message::Tray(told()), now);
        assert!(!quiet.contains(&Effect::Show), "{quiet:?}");
        // As the shell starts it with `--background`.
        model.screen.presence.is_away = true;
        update(&mut model, Message::Attention(Attention::Background), now);
        let effects = update(&mut model, Message::Tray(told()), now);
        assert!(effects.contains(&Effect::Show), "{effects:?}");
    }
}

#[test]
fn a_key_that_is_not_to_be_had_is_said_in_the_window_and_by_the_icon() {
    let now = Instant::now();
    let mut model = with_tray(model());
    let told = Message::Tray(Told::NoKey("made up".into()));
    assert_eq!(update(&mut model, told, now), []);
    assert_eq!(model.screen.presence.no_key, Some("made up".to_string()));
    let said = update(&mut model, Message::FrameDrawn, now);
    let is_said = matches!(said.as_slice(), [Effect::TraySays(line)] if line.contains("key"));
    assert!(is_said, "{said:?}");
}

#[test]
fn escape_closes_a_page_first_and_otherwise_puts_the_window_away() {
    let now = Instant::now();
    let mut model = with_tray(model());
    update(&mut model, Message::HelpToggled, now);
    update(&mut model, Message::PanelToggled, now);
    assert_eq!(update(&mut model, Message::Escape, now), []);
    assert!(!model.screen.is_help_open);
    assert_eq!(
        update(&mut model, Message::Escape, now),
        [Effect::Hide, FIRST_PAGE]
    );
    // The panel lies beside the list and not over it: it is there when the window is.
    assert!(model.screen.is_panel_open);
    // Where nothing would bring a hidden window back it is made small.
    let put_away = update(&mut self::model(), Message::Escape, now);
    assert_eq!(put_away, [Effect::Minimize]);
}

/// Where Escape can only make the window small (no icon, or Wayland), the system brings it
/// back without a word to the window, and nothing would ask for the rows again.
#[test]
fn a_window_that_is_only_made_small_lets_go_of_nothing() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(5 * FIRST_ROWS)?;
    model.results.picked = Some(FIRST_ROWS);
    assert_eq!(
        update(&mut model, Message::PutAway, now),
        [Effect::Minimize]
    );
    assert!(!model.screen.presence.is_away);
    let held = model.results.list.as_ref().map(|list| list.listing.len());
    assert_eq!(held, Some(5 * FIRST_ROWS));
    assert_eq!(model.results.picked, Some(FIRST_ROWS));
    // Nor of one that comes while it is small.
    let more = list_of("", 6 * FIRST_ROWS, 6 * FIRST_ROWS)?;
    update(&mut model, Message::News(1, News::List(more)), now);
    let held = model.results.list.as_ref().map(|list| list.listing.len());
    assert_eq!(held, Some(6 * FIRST_ROWS));
    Ok(())
}

#[test]
fn escape_with_text_in_the_box_puts_the_window_away_in_one_press() {
    let now = Instant::now();
    let mut model = with_tray(model());
    update(&mut model, Message::TextChanged("rep".into()), now);
    assert_eq!(
        update(&mut model, Message::Escape, now),
        [Effect::Hide, FIRST_PAGE]
    );
    assert_eq!(model.search.text, "rep");
}

#[test]
fn enter_with_no_row_picked_opens_the_first() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(5)?;
    let first = Path::new("made up").join("f00000");
    let opened = update(&mut model, Message::Act(Act::Open, None), now);
    assert_eq!(opened, [Effect::Open(first)]);
    assert_eq!(model.results.picked, Some(0));
    // Only to open: nothing else is done to a row that nobody picked.
    model.results.picked = None;
    assert_eq!(update(&mut model, Message::Act(Act::Reveal, None), now), []);
    assert_eq!(update(&mut model, Message::CopyPressed, now), []);
    Ok(())
}

#[test]
fn enter_opens_nothing_while_the_list_is_of_an_earlier_text() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(5)?;
    update(&mut model, Message::TextChanged("rep".into()), now);
    assert_eq!(update(&mut model, Message::Act(Act::Open, None), now), []);
    assert_eq!(model.results.picked, None);
    Ok(())
}

#[test]
fn a_file_that_opened_puts_the_window_away() {
    let now = Instant::now();
    let mut model = with_tray(model());
    assert_eq!(
        update(&mut model, Message::Opened, now),
        [Effect::Hide, FIRST_PAGE]
    );
    assert_eq!(
        update(&mut model, Message::LeavesAfterOpening(false), now),
        []
    );
    assert_eq!(update(&mut model, Message::Opened, now), []);
}

#[test]
fn an_engine_that_ended_while_hidden_is_started_again() {
    let now = Instant::now();
    let mut model = with_tray(answering(OWN()));
    update(&mut model, Message::Escape, now);
    update(&mut model, Message::Attention(Attention::Background), now);
    update(
        &mut model,
        Message::News(1, News::Ended("made up".into())),
        now,
    );
    // The icon says so.
    let says = |effects: Vec<Effect>| match effects.as_slice() {
        [Effect::TraySays(line)] => line.clone(),
        _ => format!("{effects:?}"),
    };
    let said = says(update(&mut model, Message::FrameDrawn, now));
    assert_eq!(said, "Kojast: The engine ended and is started again");
    // Once.
    assert_eq!(update(&mut model, Message::FrameDrawn, now), []);
    let due = now + Duration::from_secs(1);
    assert!(starts(&update(&mut model, Message::FrameBegan, due)));
}

#[test]
fn the_icon_says_that_quit_leaves_an_engine_that_is_not_kojasts() {
    let mut model = with_tray(answering(Whose::Served));
    let said = update(&mut model, Message::FrameDrawn, Instant::now());
    let line = "Kojast: Waiting for the engine · Quit leaves this engine running";
    assert_eq!(said, [Effect::TraySays(line.into())]);
}

#[test]
fn the_open_panel_has_more_of_the_problems_named() {
    let now = Instant::now();
    let mut model = model();
    let opened = update(&mut model, Message::PanelToggled, now);
    assert_eq!(opened, [Effect::Ask(Wish::Problems(PROBLEMS_NAMED))]);
    assert!(model.screen.is_panel_open);

    let all = update(&mut model, Message::AllProblemsWished, now);
    assert_eq!(all, [Effect::Ask(Wish::Problems(0))]);
    assert!(model.engine.names_all_problems);

    // Closed, the status names one of each, and the next opening begins again.
    let closed = update(&mut model, Message::PanelToggled, now);
    assert_eq!(closed, [Effect::Ask(Wish::Problems(1))]);
    assert!(!model.screen.is_panel_open && !model.engine.names_all_problems);
}

#[test]
fn the_help_is_opened_and_closed() {
    let now = Instant::now();
    let mut model = model();
    assert_eq!(update(&mut model, Message::HelpClosed, now), []);
    assert!(!model.screen.is_help_open);
    assert_eq!(update(&mut model, Message::HelpToggled, now), []);
    assert!(model.screen.is_help_open);
    assert_eq!(update(&mut model, Message::HelpClosed, now), []);
    assert!(!model.screen.is_help_open);
}

#[test]
fn what_was_done_outside_is_said_for_a_while() {
    let now = Instant::now();
    let mut model = model();
    let said = update(&mut model, Message::Said("Not opened: made up".into()), now);
    assert_eq!(said, []);
    // The frame that leaves it out is a little after its time.
    let ends = now + NOTE_STAYS + Duration::from_millis(50);
    assert_eq!(model.changes_at(), Some(ends));
    assert_eq!(
        model.screen.note,
        Some(("Not opened: made up".to_string(), now))
    );
}

#[test]
fn a_script_has_its_pictures_its_fixed_word_and_its_end() {
    let now = Instant::now();
    let mut model = model();
    let file = PathBuf::from("a picture.png");
    let wished = update(&mut model, Message::PictureWished(file.clone()), now);
    assert_eq!(wished, [Effect::Picture(file)]);
    assert_eq!(update(&mut model, Message::Steady, now), []);
    assert_eq!(model.screen.steady, Steady(true));
    let quit = update(&mut model, Message::Quit, now);
    assert_eq!(quit, [Effect::EndEngine, Effect::Close]);
}

/// A status of the made-up engine that came at `at`.
fn status(lost: u64, state: State, at: Instant) -> Result<Message, String> {
    let mut seen = seen_after_losses(lost, state)?;
    seen.at = at;
    Ok(Message::News(1, News::Status(seen)))
}

#[test]
fn a_list_of_an_earlier_text_does_not_end_the_waiting() -> TestResult {
    let now = Instant::now();
    let mut model = model();
    let typed = |text: &str| Message::TextChanged(text.into());
    assert_eq!(update(&mut model, typed("re"), now).len(), 1);
    assert_eq!(update(&mut model, typed("rep"), now).len(), 1);

    // The answer to the first of the two comes while the second is asked.
    let earlier = News::List(list_of("re", 3, 3)?);
    assert_eq!(update(&mut model, Message::News(1, earlier), now), []);
    assert!(model.results.list.is_some());
    assert_eq!(model.results.waiting.since, Some(now));

    let answer = News::List(list_of("rep", 1, 1)?);
    assert_eq!(update(&mut model, Message::News(1, answer), now), []);
    assert_eq!(model.results.waiting.since, None);
    Ok(())
}

#[test]
fn a_list_takes_away_the_line_of_a_question_without_an_answer() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(3)?;
    let why = "No answer from the engine".to_string();
    let unanswered = News::Unanswered(tried("", Cause::Key), why);
    assert_eq!(update(&mut model, Message::News(1, unanswered), now), []);
    assert!(matches!(model.results.last, Last::Unanswered(..)));

    let renewed = News::List(list_of("", 3, 3)?);
    assert_eq!(update(&mut model, Message::News(1, renewed), now), []);
    assert_eq!(model.results.last, Last::Answered);
    Ok(())
}

#[test]
fn a_loss_of_events_is_followed_from_status_to_status() -> TestResult {
    let now = Instant::now();
    let after = |seconds: u64| now + Duration::from_secs(seconds);
    let mut model = model();
    // Two were lost before the window looked.
    assert_eq!(update(&mut model, status(2, State::Live, now)?, now), []);
    let losses = model.engine.health.losses;
    assert_eq!((losses.before, losses.recovering_since()), (2, None));

    let behind = status(3, State::Behind, after(1))?;
    assert_eq!(update(&mut model, behind, now), []);
    let losses = model.engine.health.losses;
    assert_eq!(losses.recovering_since(), Some(after(1)));

    let live = status(3, State::Live, after(4))?;
    assert_eq!(update(&mut model, live, now), []);
    let took = Duration::from_secs(3);
    let losses = model.engine.health.losses;
    assert_eq!(losses.last(), Some(Recovery { took }));
    assert_eq!((losses.before, losses.recovering_since()), (2, None));
    Ok(())
}

#[test]
fn more_rows_are_wished_forty_rows_before_the_last_one_loaded() -> TestResult {
    let now = Instant::now();
    let mut model = model();
    let list = News::List(list_of("", FIRST_ROWS, 5000)?);
    assert_eq!(update(&mut model, Message::News(1, list), now), []);
    let in_view = |before_the_end: usize| Message::RowsInView(Some(FIRST_ROWS - before_the_end));
    assert_eq!(update(&mut model, in_view(41), now), []);
    let next = model.results.list.as_ref().map(|list| &list.next);
    assert_eq!(next, Some(&Next::AsScrolled));
    assert_eq!(
        update(&mut model, in_view(40), now),
        [Effect::Ask(Wish::More)]
    );
    Ok(())
}

/// A window whose engine has answered `status` twice, with losses, and has told which it
/// is.
fn with_an_engine_that_was_heard() -> Result<Model, String> {
    let now = Instant::now();
    let mut model = with_rows(3)?;
    let which = link::Engine {
        root: "made up".into(),
        whose: Whose::Served,
        note: None,
        version: None,
        protocol: None,
    };
    update(&mut model, Message::News(1, News::Engine(which)), now);
    update(&mut model, status(2, State::Live, now)?, now);
    let behind = status(3, State::Behind, now + Duration::from_secs(1))?;
    update(&mut model, behind, now);
    Ok(model)
}

#[test]
fn a_start_forgets_which_engine_answered_before_and_its_status() -> TestResult {
    let mut model = with_an_engine_that_was_heard()?;
    assert!(model.engine.which.is_some() && model.engine.seen.is_some());
    assert_eq!(update(&mut model, Message::Start, Instant::now()).len(), 3);
    assert_eq!(model.engine.which, None);
    assert!(model.engine.seen.is_none());
    Ok(())
}

#[test]
fn a_start_forgets_what_was_worked_out_of_the_engine_before() -> TestResult {
    let mut model = with_an_engine_that_was_heard()?;
    let health = &model.engine.health;
    assert!(health.before.is_some() && health.rate.is_some());
    assert!(health.engine_share.is_some() && health.window_share.is_some());
    assert!(health.losses.before == 2 && health.losses.recovering_since().is_some());
    assert_eq!(update(&mut model, Message::Start, Instant::now()).len(), 3);
    let health = &model.engine.health;
    assert!(health.before.is_none() && health.rate.is_none());
    assert!(health.engine_share.is_none() && health.window_share.is_none());
    assert!(health.losses.before == 0 && health.losses.recovering_since().is_none());
    Ok(())
}

/// An engine that refused what is typed and then ended: the engine that is started after
/// it does not begin under the refusal of the one before.
#[test]
fn a_start_after_an_engine_that_refused_and_ended_has_no_refusal() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(3)?;
    assert_eq!(
        update(&mut model, Message::TextChanged("rep:".into()), now).len(),
        1
    );
    let refusal = Refusal {
        why: "a word with a colon is not built".into(),
        code: None,
    };
    let refused = News::Refused(tried("rep:", Cause::Key), refusal);
    assert_eq!(update(&mut model, Message::News(1, refused), now), []);
    let ended = News::Ended("The engine ended: its output ended.".into());
    assert_eq!(update(&mut model, Message::News(1, ended), now), []);
    assert!(matches!(model.results.last, Last::Refused(..)));

    assert_eq!(update(&mut model, Message::Start, now).len(), 3);
    assert_eq!(model.engine.phase, Phase::Connecting);
    assert_eq!(model.results.last, Last::Answered);
    Ok(())
}

/// The key for copying copies what is selected in the search box, which the box does
/// itself; with nothing selected there, the path of the row that is picked.
#[test]
fn the_key_for_copying_is_the_search_boxs_while_something_is_selected_there() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(3)?;
    model.results.picked = Some(1);
    let copied = update(&mut model, Message::CopyPressed, now);
    let path = Path::new("made up").join("f00001");
    let copy = Effect::Copy(path.to_string_lossy().into_owned());
    assert_eq!(copied.first(), Some(&copy));

    assert_eq!(update(&mut model, Message::BoxSelects(true), now), []);
    assert!(model.screen.box_selects);
    assert_eq!(update(&mut model, Message::CopyPressed, now), []);

    assert_eq!(update(&mut model, Message::BoxSelects(false), now), []);
    assert_eq!(
        update(&mut model, Message::CopyPressed, now).first(),
        Some(&copy)
    );
    Ok(())
}

/// What the table said it drew is kept, so that it says so once.
#[test]
fn what_the_table_drew_is_kept_with_the_number_of_its_list() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows(3)?;
    assert_eq!(model.results.in_view, None);
    assert_eq!(update(&mut model, Message::RowsInView(Some(2)), now), []);
    assert_eq!(model.results.in_view, Some((1, Some(2))));

    // With no list there is nothing to keep.
    let ended = News::Ended("The engine ended: its output ended.".into());
    assert_eq!(update(&mut model, Message::News(1, ended), now), []);
    assert_eq!(update(&mut model, Message::RowsInView(None), now), []);
    assert_eq!(model.results.in_view, None);
    Ok(())
}

/// The shell wrote what the settings are now, and no line about them comes or goes.
fn is_written(model: &mut Model, now: Instant) {
    let written = Message::Written(Ok(Box::new(model.settings.kept.clone())));
    assert_eq!(update(model, written, now), []);
}

/// What is chosen goes to the file after the frame that shows it: once a second at most,
/// however often it changes, and at the end whatever the time.
#[test]
fn what_is_chosen_is_kept_once_a_second_and_at_the_end() {
    let now = Instant::now();
    let mut model = model();
    // A window without a file keeps nothing: that of a script, or one beside a broken file.
    assert_eq!(update(&mut model, Message::FrameDrawn, now), []);
    model.settings.has_file = true;
    model.search.root_text = "half a na".into();

    let kept = |effects: Vec<Effect>| match effects.as_slice() {
        [Effect::Keep { kept, .. }] => Some((kept.root.clone(), kept.is_tidy, kept.name_share)),
        _ => None,
    };
    let first = kept(update(&mut model, Message::FrameDrawn, now));
    is_written(&mut model, now);
    assert_eq!(first, Some(("made up".to_string(), false, 0.5)));
    assert_eq!(update(&mut model, Message::FrameDrawn, now), []);
    assert_eq!(model.changes_at(), None);

    update(&mut model, Message::NameShare(0.25), now);
    let soon = now + Duration::from_millis(999);
    assert_eq!(update(&mut model, Message::FrameDrawn, soon), []);
    let later = now + Duration::from_secs(1);
    assert_eq!(model.changes_at(), Some(later));
    let second = kept(update(&mut model, Message::FrameDrawn, later));
    is_written(&mut model, later);
    assert_eq!(second, Some(("made up".to_string(), false, 0.25)));

    update(&mut model, Message::ViewToggled, later);
    let last = kept(update(&mut model, Message::Ending, later));
    is_written(&mut model, later);
    assert_eq!(last, Some(("made up".to_string(), true, 0.25)));
    assert_eq!(update(&mut model, Message::Ending, later), []);
}

#[test]
fn where_the_window_is_is_kept_and_a_file_that_cannot_be_written_is_said() {
    let now = Instant::now();
    let mut model = model();
    model.settings.has_file = true;
    let place = Place {
        at: Some((10.0, 20.0)),
        size: (900.0, 500.0),
        scale: 1.0,
        is_maximized: false,
    };
    assert_eq!(update(&mut model, Message::Placed(place), now), []);
    let effects = update(&mut model, Message::FrameDrawn, now);
    assert!(matches!(effects.as_slice(), [Effect::Keep { kept, before }]
        if kept.place == Some(place) && before.place.is_none()));

    let failed = || Message::Written(Err("made up".into()));
    assert_eq!(update(&mut model, failed(), now), [Effect::Redraw]);
    let said = model.settings.wrong.clone().unwrap_or_default();
    assert_eq!(said, "The settings could not be written: made up.");
    // Tried again by a frame a second later, for which the window does not wake by itself.
    assert_eq!(model.changes_at(), None);
    assert_eq!(update(&mut model, Message::FrameDrawn, now), []);
    let later = now + Duration::from_secs(1);
    assert_eq!(update(&mut model, Message::FrameDrawn, later), effects);
    assert_eq!(update(&mut model, failed(), later), []);
    // And at the end. Once it is written, the line goes.
    assert_eq!(update(&mut model, Message::Ending, later), effects);
    let written = Message::Written(Ok(Box::new(model.settings.kept.clone())));
    assert_eq!(update(&mut model, written, later), [Effect::Redraw]);
    assert_eq!(model.settings.wrong, None);
    assert_eq!(update(&mut model, Message::Ending, later), []);
}

/// On Windows a hidden window that is moved, or made to fill the screen, is seen for a
/// moment: one that starts away would be, at every sign-in.
#[test]
fn a_window_goes_back_to_its_place_when_it_is_first_shown_and_not_while_away() {
    let now = Instant::now();
    let place = Place {
        at: Some((40.0, 20.0)),
        size: (900.0, 500.0),
        scale: 1.5,
        is_maximized: true,
    };
    let elsewhere = Place {
        at: Some((0.0, 0.0)),
        ..place
    };
    let mut model = with_tray(model());
    // As the shell starts it with `--background`.
    let presence = &mut model.screen.presence;
    (presence.is_away, presence.goes_to) = (true, Some(place));
    model.settings.kept.place = Some(place);
    for _ in 0..2 {
        assert_eq!(update(&mut model, Message::FrameBegan, now), []);
        // Where the system has put it meanwhile is no place to keep.
        assert_eq!(update(&mut model, Message::Placed(elsewhere), now), []);
        assert_eq!(model.settings.kept.place, Some(place));
    }
    let shown = update(&mut model, Message::Tray(Told::Show), now);
    assert_eq!(shown.first(), Some(&Effect::Show));
    let back = update(&mut model, Message::FrameBegan, now);
    assert_eq!(back, [Effect::BackTo(place)]);
    // Once; from then on the place that the system says is kept.
    assert_eq!(update(&mut model, Message::FrameBegan, now), []);
    update(&mut model, Message::Placed(elsewhere), now);
    assert_eq!(model.settings.kept.place, Some(elsewhere));

    // One that starts on the screen goes back in its first frame.
    let mut model = self::model();
    model.screen.presence.goes_to = Some(place);
    let back = update(&mut model, Message::FrameBegan, now);
    assert_eq!(back, [Effect::BackTo(place)]);
}

/// The engine that answers, and whose it is.
fn answering(whose: Whose) -> Model {
    let mut model = model();
    let engine = link::Engine {
        root: "made up".into(),
        whose,
        note: None,
        version: None,
        protocol: Some(kojast::PROTOCOL),
    };
    update(
        &mut model,
        Message::News(1, News::Engine(engine)),
        Instant::now(),
    );
    model
}

/// Whether the effects wish for an engine.
fn starts(effects: &[Effect]) -> bool {
    let is_start = |effect: &Effect| matches!(effect, Effect::Ask(Wish::Start(..)));
    effects.iter().any(is_start)
}

const OWN: fn() -> Whose = || Whose::Own {
    program: "kojast".into(),
    process: 42,
    stays: true,
};

#[test]
fn an_engine_that_ended_is_started_again_after_a_growing_pause() {
    let mut now = Instant::now();
    let mut model = answering(OWN());
    let ended = |of| Message::News(of, News::Ended("made up".into()));
    for seconds in [1, 2, 4, 8, 16] {
        model.engine.phase = Phase::Running;
        let of = model.engine.start;
        assert_eq!(update(&mut model, ended(of), now), []);
        assert_eq!(model.engine.phase, Phase::Ended("made up".into()));
        let due = now + Duration::from_secs(seconds);
        assert_eq!(model.changes_at(), Some(due));
        let early = due - Duration::from_millis(1);
        assert!(!starts(&update(&mut model, Message::FrameBegan, early)));
        assert!(starts(&update(&mut model, Message::FrameBegan, due)));
        assert_eq!(model.engine.phase, Phase::Connecting);
        // Once.
        assert!(!starts(&update(&mut model, Message::FrameBegan, due)));
        now = due;
    }
    // Long after the last of them it begins again with the shortest pause.
    now += Duration::from_secs(600);
    model.engine.phase = Phase::Running;
    let of = model.engine.start;
    update(&mut model, ended(of), now);
    assert_eq!(model.changes_at(), Some(now + Duration::from_secs(1)));
}

/// An engine that cannot even be started again counts like one that ended.
#[test]
fn after_five_starts_in_ten_minutes_it_stops_and_says_so() {
    let mut now = Instant::now();
    let mut model = answering(OWN());
    update(
        &mut model,
        Message::News(1, News::Ended("made up".into())),
        now,
    );
    let mut count = 0;
    while let Some(due) = model.changes_at() {
        now = due;
        count += usize::from(starts(&update(&mut model, Message::FrameBegan, now)));
        let none = News::NoEngine("its last words".into());
        let of = model.engine.start;
        update(&mut model, Message::News(of, none), now);
    }
    assert_eq!(count, 5);
    assert!(model.engine.restarts.are_over());
    assert_eq!(model.engine.phase, Phase::Ended("its last words".into()));
    // By hand it is started, and then counted from the beginning.
    assert!(starts(&update(&mut model, Message::EngineAgain, now)));
    assert!(!model.engine.restarts.are_over());
}

/// A folder that is none, or a program that is not there: asked for by hand, it is said and
/// not tried again and again.
#[test]
fn an_engine_that_never_answered_is_not_started_again_by_itself() {
    let now = Instant::now();
    let mut model = model();
    update(
        &mut model,
        Message::News(1, News::NoEngine("made up".into())),
        now,
    );
    assert_eq!(model.engine.phase, Phase::Ended("made up".into()));
    assert_eq!(model.changes_at(), None);
    // Nor is one that the window was told only to find.
    let mut model = answering(Whose::Served);
    model.search.connect = Connect::Running;
    update(
        &mut model,
        Message::News(1, News::Ended("made up".into())),
        now,
    );
    assert_eq!(model.changes_at(), None);
}

#[test]
fn the_end_of_an_engine_that_was_replaced_is_no_news() {
    let now = Instant::now();
    let mut model = answering(OWN());
    let effects = update(&mut model, Message::EngineAgain, now);
    assert_eq!(effects.first(), Some(&Effect::StopEngine));
    assert!(starts(&effects));
    update(
        &mut model,
        Message::News(1, News::Ended("made up".into())),
        now,
    );
    assert_eq!(model.engine.phase, Phase::Connecting);
    assert_eq!(model.changes_at(), None);
}

#[test]
fn quit_ends_the_engine_this_window_started() {
    let now = Instant::now();
    let ends = [Effect::EndEngine, Effect::Close];
    let mut model = answering(OWN());
    assert_eq!(update(&mut model, Message::Quit, now), ends);
    // Its end is not a reason to start it again.
    update(
        &mut model,
        Message::News(1, News::Ended("made up".into())),
        now,
    );
    assert_eq!(model.changes_at(), None);
    // One that is on its way is ended as well.
    assert_eq!(update(&mut self::model(), Message::Quit, now), ends);
}

#[test]
fn quit_ends_an_engine_an_earlier_window_started() {
    let mut model = answering(Whose::Earlier { process: 42 });
    assert_eq!(
        update(&mut model, Message::Quit, Instant::now()),
        [Effect::EndEngine, Effect::Close]
    );
}

#[test]
fn quit_leaves_an_engine_kojast_did_not_start() {
    let mut model = answering(Whose::Served);
    assert_eq!(
        update(&mut model, Message::Quit, Instant::now()),
        [Effect::Close]
    );
}

#[test]
fn the_folders_that_engines_serve_are_kept_for_the_first_page() {
    let mut model = model();
    let roots = News::Roots(vec!["made up".into()]);
    assert_eq!(
        update(&mut model, Message::News(1, roots), Instant::now()),
        []
    );
    assert_eq!(
        model.engine.served,
        ["made up"].map(std::path::PathBuf::from)
    );
}

/// A window whose box held `rep`, with 200 of its 1,000 rows, and then `next`, which the
/// engine refuses.
fn with_rows_that_stay(next: &str, code: Option<Code>) -> Result<Model, String> {
    let now = Instant::now();
    let mut model = model();
    update(&mut model, Message::TextChanged("rep".into()), now);
    let rows = News::List(list_of("rep", FIRST_ROWS, 1000)?);
    update(&mut model, Message::News(1, rows), now);
    update(&mut model, Message::TextChanged(next.into()), now);
    let refusal = Refusal {
        why: "a made-up refusal".into(),
        code,
    };
    let refused = News::Refused(tried(next, Cause::Key), refusal);
    update(&mut model, Message::News(1, refused), now);
    Ok(model)
}

/// The rows that stay after a refusal are of another search than the box holds: more rows
/// wished for would be rows of the refused one.
#[test]
fn rows_that_stay_after_a_refusal_are_scrolled_without_a_question() -> TestResult {
    let now = Instant::now();
    for (next, code) in [("rep:", None), ("repo", Some(Code::Busy))] {
        let mut model = with_rows_that_stay(next, code)?;
        for last in [190, FIRST_ROWS - 1] {
            let asked = update(&mut model, Message::RowsInView(Some(last)), now);
            assert_eq!(asked, [], "{next}, row {last}");
        }
    }
    Ok(())
}

/// Once the box again holds a search that is answered, its rows are scrolled as ever.
#[test]
fn an_answer_after_a_refusal_is_scrolled_as_before() -> TestResult {
    let now = Instant::now();
    let mut model = with_rows_that_stay("rep:", None)?;
    update(&mut model, Message::TextChanged("rep".into()), now);
    let mut answer = list_of("rep", FIRST_ROWS, 1000)?;
    answer.serial = 2;
    update(&mut model, Message::News(1, News::List(answer)), now);
    assert_eq!(
        update(&mut model, Message::RowsInView(Some(190)), now),
        [Effect::Ask(Wish::More)]
    );
    Ok(())
}

/// A window with rows of the folder `made up`, in which another folder was just begun.
fn with_another_folder_begun(now: Instant) -> Result<Model, String> {
    let mut model = with_rows(3)?;
    let named = Message::RootChanged("another folder".into());
    assert_eq!(update(&mut model, named, now), []);
    assert_eq!(update(&mut model, Message::Start, now).len(), 3);
    Ok(model)
}

/// News of the start before, which comes after another folder was begun, changes nothing:
/// there is no engine and no row yet, and the list is waited for as before.
fn is_dropped(news: News) -> TestResult {
    let now = Instant::now();
    let mut model = with_another_folder_begun(now)?;
    assert_eq!(update(&mut model, Message::News(1, news), now), []);
    let (engine, shown) = (&model.engine, &model.results);
    assert_eq!((&engine.phase, &engine.which), (&Phase::Connecting, &None));
    assert!(engine.seen.is_none() && engine.health.before.is_none());
    assert!(shown.list.is_none(), "rows of the folder before");
    assert_eq!((&shown.last, &engine.no_status), (&Last::Answered, &None));
    assert_eq!(shown.waiting.since, Some(now));
    assert_eq!(model.changes_at(), None);
    Ok(())
}

/// The engine for the folder `root`, which somebody else started.
fn served(root: &str) -> link::Engine {
    link::Engine {
        root: root.into(),
        whose: Whose::Served,
        note: None,
        version: None,
        protocol: None,
    }
}

#[test]
fn a_list_of_the_folder_before_is_dropped() -> TestResult {
    is_dropped(News::List(list_of("", 3, 3)?))
}

#[test]
fn a_status_of_the_folder_before_is_dropped() -> TestResult {
    is_dropped(News::Status(seen_after_losses(2, State::Live)?))
}

#[test]
fn a_refusal_of_the_folder_before_is_dropped() -> TestResult {
    let refusal = Refusal {
        why: "made up".into(),
        code: None,
    };
    is_dropped(News::Refused(tried("", Cause::Key), refusal))
}

#[test]
fn that_the_folder_before_has_no_more_rows_is_dropped() -> TestResult {
    is_dropped(News::NoMore("made up".into()))
}

#[test]
fn a_question_unanswered_in_the_folder_before_is_dropped() -> TestResult {
    is_dropped(News::Unanswered(tried("", Cause::Key), "made up".into()))
}

#[test]
fn a_status_that_failed_in_the_folder_before_is_dropped() -> TestResult {
    is_dropped(News::NoStatus("made up".into()))
}

#[test]
fn that_the_folder_before_had_no_engine_is_dropped() -> TestResult {
    is_dropped(News::NoEngine("made up".into()))
}

/// The engine of the folder before was found only after another folder was begun: it gives
/// the window no title, and its end, which comes after it, plans no start.
#[test]
fn an_engine_of_the_folder_before_and_its_end_are_dropped() -> TestResult {
    is_dropped(News::Engine(served("made up")))?;
    is_dropped(News::Ended("made up".into()))?;

    let now = Instant::now();
    let mut model = with_another_folder_begun(now)?;
    for news in [
        News::Engine(served("made up")),
        News::Ended("made up".into()),
    ] {
        update(&mut model, Message::News(1, news), now);
    }
    assert_eq!(model.engine.phase, Phase::Connecting);
    assert_eq!(model.changes_at(), None);
    Ok(())
}

/// The news of the start that holds is taken, also after news of the one before it.
#[test]
fn news_of_the_folder_begun_last_is_taken() -> TestResult {
    let now = Instant::now();
    let mut model = with_another_folder_begun(now)?;
    update(
        &mut model,
        Message::News(1, News::List(list_of("", 3, 3)?)),
        now,
    );
    let engine = Message::News(2, News::Engine(served("another folder")));
    let title = Effect::Title("Kojast: another folder".into());
    assert_eq!(update(&mut model, engine, now), [title]);
    let status = News::Status(seen_after_losses(0, State::Live)?);
    assert_eq!(update(&mut model, Message::News(2, status), now), []);
    let list = News::List(list_of("", 2, 2)?);
    assert_eq!(update(&mut model, Message::News(2, list), now), []);
    let list = model.results.list.as_ref();
    assert_eq!(list.map(|list| list.listing.len()), Some(2));
    assert_eq!(model.results.waiting.since, None);
    assert!(model.engine.seen.is_some());

    let ended = News::Ended("made up".into());
    assert_eq!(update(&mut model, Message::News(2, ended), now), []);
    assert_eq!(model.engine.phase, Phase::Ended("made up".into()));
    Ok(())
}

/// Which folders are served is asked of the system and not of an engine: it holds whichever
/// start it was told at.
#[test]
fn the_folders_served_are_taken_from_any_start() -> TestResult {
    let now = Instant::now();
    let mut model = with_another_folder_begun(now)?;
    let roots = News::Roots(vec!["made up".into()]);
    assert_eq!(update(&mut model, Message::News(1, roots), now), []);
    assert_eq!(model.engine.served, [PathBuf::from("made up")]);
    Ok(())
}

/// A start of the same folder again, by hand or by itself, has a number of its own too.
#[test]
fn every_start_has_another_number() {
    let now = Instant::now();
    let number = |effects: Vec<Effect>| {
        effects.iter().find_map(|effect| match effect {
            Effect::Ask(Wish::Start(number, _)) => Some(*number),
            _ => None,
        })
    };
    let mut model = model();
    let by_hand = update(&mut model, Message::EngineAgain, now);
    assert_eq!(number(by_hand), Some(2));
    model.engine.restarts.due = Some(now);
    let by_itself = update(&mut model, Message::FrameBegan, now);
    assert_eq!(number(by_itself), Some(3));
    assert_eq!(model.engine.start, 3);
}

/// A third folder is begun before the engine of the first has answered: what it still says is
/// dropped like the news of the second.
#[test]
fn news_from_two_starts_back_is_dropped() -> TestResult {
    let now = Instant::now();
    let mut model = with_another_folder_begun(now)?;
    update(&mut model, Message::Start, now);
    assert_eq!(model.engine.start, 3);
    for of in [1, 2] {
        let list = News::List(list_of("", 3, 3)?);
        assert_eq!(update(&mut model, Message::News(of, list), now), []);
        assert!(model.results.list.is_none(), "a list of start {of}");
        assert_eq!(model.results.waiting.since, Some(now));
    }
    Ok(())
}

/// Issue 202: a list of another search than the one on the screen is shown from its top,
/// whatever asked for it: a search that the engine was too busy for is answered when the
/// index changes, or by F5. A list of the same search keeps the place.
#[test]
fn a_list_of_another_search_is_read_from_its_top_whatever_asked_for_it() -> TestResult {
    let now = Instant::now();
    for cause in [Cause::Renewed, Cause::Again] {
        for (next, is_another) in [("rep", false), ("repo", true)] {
            let mut model = model();
            update(&mut model, Message::TextChanged("rep".into()), now);
            let rows = News::List(list_of("rep", FIRST_ROWS, 1000)?);
            update(&mut model, Message::News(1, rows), now);
            // The list was drawn from its top, and a row further down was picked since.
            update(&mut model, Message::RowsInView(Some(20)), now);
            update(&mut model, Message::Picked(50), now);

            update(&mut model, Message::TextChanged(next.into()), now);
            let mut list = list_of(next, FIRST_ROWS, 1000)?;
            (list.serial, list.cause) = (2, cause);
            update(&mut model, Message::News(1, News::List(list)), now);
            let (to_top, picked) = (model.results.scroll.to_top, model.results.picked);
            let wanted = if is_another { None } else { Some(50) };
            assert_eq!(
                (to_top, picked),
                (is_another, wanted),
                "\"{next}\" after \"rep\", {cause:?}: (shown from its top, the picked row)"
            );
        }
    }
    Ok(())
}

/// The same text in another view or another order is another search.
#[test]
fn a_list_in_another_view_or_order_is_read_from_its_top() -> TestResult {
    let now = Instant::now();
    let by_size = Order {
        by: By::Size,
        descending: true,
    };
    for (view, order) in [(View::Tidy, Order::USUAL), (View::All, by_size)] {
        let mut model = with_rows(5)?;
        update(&mut model, Message::RowsInView(Some(4)), now);
        update(&mut model, Message::Picked(3), now);
        let mut list = list_of("", 5, 5)?;
        (list.cause, list.asked.view, list.asked.order) = (Cause::Renewed, view, order);
        update(&mut model, Message::News(1, News::List(list)), now);
        let shown = &model.results;
        assert_eq!((shown.picked, shown.scroll.to_top), (None, true));
    }
    Ok(())
}

/// The page says it until the thread says otherwise, or there is another start, which is a
/// look of its own.
#[test]
fn that_another_windows_engine_is_waited_for_is_kept_until_the_next_start() {
    let mut model = model();
    update(&mut model, Message::EngineAgain, Instant::now());
    let of = model.engine.start;
    update(
        &mut model,
        Message::News(of - 1, News::Waits(true)),
        Instant::now(),
    );
    assert!(!model.engine.is_anothers, "of the start before");
    update(
        &mut model,
        Message::News(of, News::Waits(true)),
        Instant::now(),
    );
    assert!(model.engine.is_anothers);
    assert_eq!(model.engine.phase, Phase::Connecting);
    let own = News::Waits(false);
    update(&mut model, Message::News(of, own), Instant::now());
    assert!(!model.engine.is_anothers, "this window has started its own");
    update(
        &mut model,
        Message::News(of, News::Waits(true)),
        Instant::now(),
    );
    update(&mut model, Message::EngineAgain, Instant::now());
    assert!(!model.engine.is_anothers);
}
