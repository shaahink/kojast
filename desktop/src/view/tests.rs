//! The tests of the views: a model made by hand is drawn into no window, and every text
//! that was drawn is read, and every message the views gave back. No window, no engine and
//! no thread.

use std::path::Path;
use std::time::{Duration, Instant};

use super::{look, top};
use crate::args::Connect;
use crate::engine::link::{Engine, Start, Whose};
use crate::engine::tests::{list_from, list_of, seen_from, seen_of};
use crate::engine::{Asked, Cause, News, Refusal, Tried, Wish};
use crate::format::{self, Steady};
use crate::listing::By;
use crate::message::{Effect, Message};
use crate::model::{Model, Phase, Search};
use crate::process::Usage;
use crate::script::picture;
use crate::update::update;
use kojast::{Code, View};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A window whose engine for the folder `made up` answers: nothing typed, and no list yet.
fn model() -> Model {
    let search = Search::new("kojast".into(), Connect::Auto, "made up".into());
    let mut model = Model::new(search, None);
    model.search.started = Some(Start {
        root: "made up".into(),
        program: "kojast".into(),
        connect: Connect::Auto,
    });
    model.engine.phase = Phase::Running;
    model
}

/// What the engine's thread tells, given to the update as the shell would.
fn told(model: &mut Model, news: News) {
    let of = model.engine.start;
    update(model, Message::News(of, news), Instant::now());
}

/// Draws the model twice, on a screen high enough for all of the panel: what is laid out
/// from the right has its room only in the second frame. Gives every text of the second
/// frame, and the messages the views gave back in it.
fn drawn(ctx: &egui::Context, model: &Model) -> (String, Vec<Message>) {
    fn texts_of(shape: &egui::Shape) -> Vec<String> {
        match shape {
            egui::Shape::Text(text) => vec![text.galley.text().to_string()],
            egui::Shape::Vec(shapes) => shapes.iter().flat_map(texts_of).collect(),
            _ => Vec::new(),
        }
    }
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 3000.0));
    let (mut texts, mut messages) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..egui::RawInput::default()
        };
        messages.clear();
        let mut output = ctx.run_ui(input, |ui| super::draw(model, ui, &mut messages));
        // The fonts' texture, which a test gives to no display.
        output.textures_delta.clear();
        let shapes = output.shapes.iter();
        texts = shapes.flat_map(|shape| texts_of(&shape.shape)).collect();
    }
    (texts.join("\n"), messages)
}

/// A window with the panel open and a row picked, whose engine, status and list name the
/// machine and carry the figures `usage` and `took`.
fn with_figures(usage: Usage, took: [Duration; 4]) -> Result<Model, String> {
    let mut model = model();
    let engine = Engine {
        root: "made-up-root".into(),
        whose: Whose::Own {
            program: "made-up-program".into(),
            process: 424_242,
            stays: false,
        },
        note: None,
        version: None,
        protocol: None,
    };
    let mut list = list_of("", 3, 3)?;
    (list.timing.waited, list.timing.read, list.timing.round_trip) = (took[0], took[1], took[2]);
    told(&mut model, News::Engine(engine));
    told(&mut model, News::Status(seen_of(usage)?));
    told(&mut model, News::List(list));
    model.results.figures.shown_after(took[3]);
    (model.screen.is_panel_open, model.results.picked) = (true, Some(0));
    Ok(model)
}

/// The step `steady` of a script: what a run measures and what names the machine is one
/// word, in the bars, the list and the panel, and the rest is drawn as it is.
#[test]
fn steady_draws_a_fixed_word_for_what_changes() -> TestResult {
    let ctx = egui::Context::default();
    let usage = Usage {
        private: 31 << 20,
        resident: 47 << 20,
        peak_private: Some(59 << 20),
        peak_resident: None,
        busy: Duration::from_millis(1234),
    };
    let took = [5311, 6421, 7531, 8641].map(Duration::from_millis);
    let mut model = with_figures(usage, took)?;
    // A note stays for a time, so whether a picture has it differs from run to run.
    let note = Some(("a made-up note".to_string(), Instant::now()));

    let mut changing: Vec<String> = took.into_iter().map(format::span).collect();
    changing.extend([usage.private, usage.resident, 59 << 20].map(format::size));
    changing.extend(["made-up-root", "made-up-program", "424242"].map(String::from));
    // The recorded picture of the panel is not to be recorded again for each version.
    changing.push(format!("window {}", crate::VERSION));
    let local = format::when(1000, &format::local());
    let utc = format::when(1000, &chrono::Utc);

    // The path of the picked row, with the root as the list names it.
    let whole = std::path::Path::new("made up").join("f00000");
    changing.push(whole.to_string_lossy().into_owned());

    let (as_it_is, _) = drawn(&ctx, &model);
    model.screen.note = note;
    assert!(drawn(&ctx, &model).0.contains("a made-up note"));
    for figure in changing.iter().chain([&local]) {
        assert!(
            as_it_is.contains(figure),
            "{figure} is not drawn:\n{as_it_is}"
        );
    }
    assert!(!as_it_is.contains(Steady::WORD), "{as_it_is}");

    update(&mut model, Message::Steady, Instant::now());
    assert!(!drawn(&ctx, &model).0.contains("a made-up note"));
    model.screen.note = None;
    let (steady, _) = drawn(&ctx, &model);
    for figure in &changing {
        assert!(
            !steady.contains(figure),
            "{figure} is still drawn:\n{steady}"
        );
    }
    assert!(steady.contains(&utc), "{steady}");
    // What does not change is drawn as before: a name, a count, the engine's state.
    for text in ["f00000", "3 entries", "9 entries", "Live"] {
        assert!(
            as_it_is.contains(text) && steady.contains(text),
            "{text}:\n{steady}"
        );
    }
    // The path of the picked row is the fixed word and what is below the root.
    let picked = std::path::Path::new(Steady::WORD).join("f00000");
    assert!(steady.contains(&*picked.to_string_lossy()), "{steady}");
    Ok(())
}

/// Tomorrow's engine refuses `c:\co` and `ext:` on the way to a good question: the list
/// must not flicker away at each key.
#[test]
fn a_refused_search_keeps_the_last_list_and_names_it_as_the_earlier_texts() -> TestResult {
    let ctx = egui::Context::default();
    let mut model = model();
    model.search.text = "rep".into();
    told(&mut model, News::List(list_of("rep", 3, 3)?));
    update(&mut model, Message::Picked(1), Instant::now());

    model.search.text = "rep:".into();
    let refusal = Refusal {
        why: "a word with a colon is not built".into(),
        code: None,
    };
    let refused = News::Refused(tried(&model, "rep:", Cause::Key), refusal);
    told(&mut model, refused);
    let list = model.results.list.as_deref().ok_or("the list is gone")?;
    assert_eq!((list.asked.text.as_str(), list.listing.len()), ("rep", 3));
    assert_eq!(model.results.picked, Some(1));
    let earlier = "Rows of the earlier text \"rep\" \u{b7} 3 names match \u{b7} by path";
    assert_eq!(top::list_line(&model, list), earlier);
    // And the rows are drawn under that line.
    let (texts, _) = drawn(&ctx, &model);
    assert!(
        texts.contains(earlier) && texts.contains("f00001"),
        "{texts}"
    );

    // Only an answer takes their place, and with it the refusal is gone.
    told(&mut model, News::List(list_of("rep:", 1, 1)?));
    let list = model.results.list.as_deref().ok_or("no list")?;
    assert_eq!((list.asked.text.as_str(), list.listing.len()), ("rep:", 1));
    assert_eq!(
        top::list_line(&model, list),
        "1 name matches \u{b7} by path"
    );
    Ok(())
}

/// A view that gave a message back in every frame would have the window drawn without
/// end: the list says what it drew when that is news, and is silent when the update has
/// heard it.
#[test]
fn the_list_says_what_it_drew_once_and_no_view_speaks_in_a_quiet_frame() -> TestResult {
    let ctx = egui::Context::default();
    let mut model = model();
    told(&mut model, News::List(list_of("", 3, 3)?));
    let (_, messages) = drawn(&ctx, &model);
    let rows = |message: &Message| matches!(message, Message::RowsInView(Some(2)));
    assert!(messages.iter().any(rows), "{messages:?}");

    for message in messages {
        update(&mut model, message, Instant::now());
    }
    let (_, messages) = drawn(&ctx, &model);
    assert!(messages.is_empty(), "{messages:?}");

    // Another list is said again, though its last row is the same.
    let mut renewed = list_of("", 3, 3)?;
    (renewed.serial, renewed.cause) = (2, Cause::Renewed);
    told(&mut model, News::List(renewed));
    let (_, messages) = drawn(&ctx, &model);
    assert!(messages.iter().any(rows), "{messages:?}");
    Ok(())
}

/// The size of the window's pictures, in pixels and in points.
const SIZE: [usize; 2] = [1180, 720];

/// The two recorded pictures of the list. Its bottom bar shows the whole path of the picked
/// row, which `picked_line` in `status_bar.rs` joins with the separator of the system it is
/// built for: so this one state has a picture for each separator, each compared where that
/// separator is the system's. The other five are the same pixels on every system.
const LISTS: [&str; 2] = ["2-list-backslash.png", "2-list-slash.png"];

/// The picture of the list on this system.
const LIST: &str = LISTS[(std::path::MAIN_SEPARATOR == '/') as usize];

/// When the pictures' index was taken and every entry of it last changed, in seconds.
const TAKEN_AT: i64 = 1_772_600_760;

/// The made-up tree of the pictures, as an engine lists it by path: each entry with its
/// kind and its size. Names that nobody has.
const TREE: [(&str, &str, u64); 16] = [
    ("atlas", "folder", 0),
    ("atlas/.git", "folder", 0),
    ("atlas/.git/config", "file", 120),
    ("atlas/readme.md", "file", 1200),
    ("atlas/src", "folder", 0),
    ("atlas/src/main.rs", "file", 5000),
    ("atlas/src/report.rs", "file", 900),
    ("music", "folder", 0),
    ("music/evening report.flac", "file", 3_000_000),
    ("reports", "folder", 0),
    ("reports/annual report 2025.txt", "file", 2048),
    ("reports/annual report 2026.txt", "file", 4096),
    ("reports/figures.csv", "file", 70_000),
    ("reports/notes on the report.md", "file", 300),
    ("web", "folder", 0),
    ("web/package.json", "file", 400),
];

/// What every answer of the pictures' engine begins with: a live index that is whole, or
/// one that could not list a folder.
fn trust(is_whole: bool) -> String {
    let (status, reasons, refused) = match is_whole {
        true => ("complete", "", r#"{"count":0,"first":[]}"#.to_string()),
        false => (
            "partial",
            r#""denied""#,
            r#"{"count":1,"first":[{"path":"atlas/sealed","error":"a made-up refusal"}]}"#
                .to_string(),
        ),
    };
    format!(
        r#""status":"{status}","state":"live","reasons":[{reasons}],"pending":0,"unwatched_folders":{{"count":0,"first":[]}},"refused_folders":{refused},"failed_entries":{{"count":0,"first":[]}}"#
    )
}

/// The engine's answer to a search of the tree in `view`: the entries that `keeps` keeps,
/// and how many the view hides.
fn found(keeps: impl Fn(&str) -> bool, view: View, hidden: usize, is_whole: bool) -> String {
    let rows = TREE.iter().filter(|(path, _, _)| keeps(path));
    let rows: Vec<String> = rows
        .map(|(path, kind, size)| {
            let size = match *kind {
                "file" => size.to_string(),
                _ => "null".to_string(),
            };
            format!(r#"{{"path":"{path}","kind":"{kind}","size":{size},"modified":{TAKEN_AT}}}"#)
        })
        .collect();
    let view = match view {
        View::Tidy => "tidy",
        _ => "all",
    };
    format!(
        r#"{{{},"root":"made up","taken_at":{TAKEN_AT},"age_seconds":0,"total":{},"truncated":false,"limit":200,"view":"{view}","hidden":{hidden},"results":[{}]}}"#,
        trust(is_whole),
        rows.len(),
        rows.join(",")
    )
}

/// The name of a path: what the engine matches.
fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A window with an engine of its own for the folder `made up`, whose status has come,
/// drawn steady.
fn with_an_engine(is_whole: bool) -> Result<Model, String> {
    let mut model = model();
    let engine = Engine {
        root: "made up".into(),
        whose: Whose::Own {
            program: "kojast".into(),
            process: 1,
            stays: false,
        },
        note: None,
        version: Some(crate::VERSION.into()),
        protocol: Some(kojast::PROTOCOL),
    };
    told(&mut model, News::Engine(engine));
    let status = format!(
        r#"{{{},"entries":16,"marker":null,"events":3,"lost":0}}"#,
        trust(is_whole)
    );
    told(
        &mut model,
        News::Status(seen_from(&status, Usage::default())?),
    );
    update(&mut model, Message::Steady, Instant::now());
    Ok(model)
}

/// The six designed states of the window, each with the name of its picture: without a
/// folder, with a list, with no match, with the panel about an index that is not whole,
/// with the help, and in the tidy view. Each is reached as a person reaches it: by what
/// the engine tells and by messages.
fn states() -> Result<Vec<(&'static str, Model)>, String> {
    let now = Instant::now();
    let search = Search::new("kojast".into(), Connect::Auto, String::new());
    let mut no_folder = Model::new(search, None);
    update(&mut no_folder, Message::Steady, now);

    let mut list = with_an_engine(true)?;
    update(&mut list, Message::TextChanged("report".into()), now);
    let names_report = |path: &str| name_of(path).contains("report");
    let reports = found(names_report, View::All, 0, true);
    told(&mut list, News::List(list_from("report", &reports)?));
    update(&mut list, Message::Picked(2), now);

    let mut no_match = with_an_engine(true)?;
    update(
        &mut no_match,
        Message::TextChanged("no such name".into()),
        now,
    );
    let none = found(|_| false, View::All, 0, true);
    told(&mut no_match, News::List(list_from("no such name", &none)?));

    let mut panel = with_an_engine(false)?;
    let all_of_a_part = found(|_| true, View::All, 0, false);
    told(&mut panel, News::List(list_from("", &all_of_a_part)?));
    update(&mut panel, Message::PanelToggled, now);

    let mut help = with_an_engine(true)?;
    let all = found(|_| true, View::All, 0, true);
    told(&mut help, News::List(list_from("", &all)?));
    update(&mut help, Message::HelpToggled, now);

    let mut tidy = with_an_engine(true)?;
    update(&mut tidy, Message::ViewChosen(View::Tidy), now);
    let kept = found(|path| !path.contains(".git"), View::Tidy, 2, true);
    let mut kept = list_from("", &kept)?;
    kept.asked.view = View::Tidy;
    told(&mut tidy, News::List(kept));

    Ok(vec![
        ("1-no-folder.png", no_folder),
        (LIST, list),
        ("3-no-match.png", no_match),
        ("4-panel.png", panel),
        ("5-help.png", help),
        ("6-tidy.png", tidy),
    ])
}

/// Draws the model into a plain buffer, with no window: three frames a second apart, so
/// that what is laid out from the right has its room, the search box has the keyboard, and
/// the page of help has faded in. The pixels of the last frame, four bytes each.
fn picture_of(model: &Model) -> Vec<u8> {
    let ctx = egui::Context::default();
    look::set(&ctx);
    let [width, height] = SIZE;
    let screen =
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width as f32, height as f32));
    let mut renderer = egui_cpu::Renderer::new(egui_cpu::ColorFieldOrder::Rgba);
    let mut pixels = vec![[0u8; 4]; width * height];
    for frame in 1..=3 {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(f64::from(frame)),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| super::draw(model, ui, &mut Vec::new()));
        let mut buffer = egui_cpu::BufferMutRef::new(&mut pixels, width as u32, height as u32);
        let unknown = egui_cpu::BufferState::Unknown;
        renderer.render(&mut buffer, unknown, &ctx, &mut output);
    }
    pixels.into_iter().flatten().collect()
}

/// The pixels of a recorded picture, if it has the size of the window's pictures.
fn recorded(file: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file)?));
    let mut reader = decoder.read_info()?;
    let size = reader
        .output_buffer_size()
        .ok_or("a picture too large to read")?;
    let mut pixels = vec![0; size];
    let info = reader.next_frame(&mut pixels)?;
    let is_ours = (info.width as usize, info.height as usize) == (SIZE[0], SIZE[1]);
    let is_ours = is_ours && info.color_type == png::ColorType::Rgba;
    pixels.truncate(info.buffer_size());
    is_ours
        .then_some(pixels)
        .ok_or("not a picture of the window".into())
}

/// Where two pictures of the window differ, if they do.
fn difference(one: &[u8], two: &[u8]) -> Option<String> {
    let pairs = one.chunks(4).zip(two.chunks(4)).enumerate();
    let places: Vec<(usize, usize)> = pairs
        .filter(|(_, (a, b))| a != b)
        .map(|(at, _)| (at % SIZE[0], at / SIZE[0]))
        .collect();
    let (across, down) = *places.first()?;
    let lowest = places.last().map_or(down, |(_, down)| *down);
    Some(format!(
        "pixels that differ: {}; the first at {across} across and {down} down, the last {lowest} down",
        places.len()
    ))
}

/// Each designed state of the window is drawn as its recorded picture in `tests/pictures`,
/// pixel by pixel. No window, no engine and no thread.
///
/// A picture that was changed on purpose is recorded again by running this test with
/// `KOJAST_RECORD_PICTURES` set to the folder for what is drawn (`tests/pictures`, or
/// another to look first), on a system of each separator for the picture of the list, and
/// is looked at before it is committed.
#[test]
fn each_designed_state_draws_its_recorded_picture() -> TestResult {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures");
    let into = std::env::var_os("KOJAST_RECORD_PICTURES");
    let mut differing = Vec::new();
    // With the picture of the list for the other separator, which is held and not drawn here.
    let mut drawn = LISTS.map(String::from).to_vec();
    for (name, model) in states()? {
        let pixels = picture_of(&model);
        drawn.push(name.to_string());
        if let Some(into) = &into {
            std::fs::create_dir_all(into)?;
            let image = egui::ColorImage::from_rgba_premultiplied(SIZE, &pixels);
            picture::write(&Path::new(into).join(name), &image)?;
        } else if let Some(how) = difference(&recorded(&folder.join(name))?, &pixels) {
            differing.push(format!("{name}: {how}"));
        }
    }
    assert!(differing.is_empty(), "{}", differing.join("\n"));

    // The folder holds these pictures and no other: one that no state draws is compared
    // with nothing.
    let mut held = Vec::new();
    for entry in std::fs::read_dir(&folder)? {
        held.push(entry?.file_name().to_string_lossy().into_owned());
    }
    held.sort();
    drawn.sort();
    drawn.dedup();
    assert_eq!(held, drawn);
    Ok(())
}

/// A question for `text` in the view and the order that are chosen, which brought no list.
fn tried(model: &Model, text: &str, cause: Cause) -> Tried {
    let (view, order) = (model.search.view, model.search.order);
    let asked = Asked {
        text: text.into(),
        view,
        order,
        at: Instant::now(),
    };
    Tried { asked, cause }
}

/// The engine does not answer a question for what is in the search box.
fn leave_unanswered(model: &mut Model, cause: Cause) {
    let question = tried(model, &model.search.text, cause);
    told(model, News::Unanswered(question, NOT_IN_TIME.into()));
}

/// The engine refuses `text`, as the thread tells it.
fn refuse(model: &mut Model, text: &str, code: Option<Code>) {
    refuse_for(model, text, Cause::Key, code);
}

/// The same of a question that was asked for this cause.
fn refuse_for(model: &mut Model, text: &str, cause: Cause, code: Option<Code>) {
    let refusal = Refusal {
        why: "a made-up refusal".into(),
        code,
    };
    let question = tried(model, text, cause);
    told(model, News::Refused(question, refusal));
}

/// A window with the first `rows` of `total` rows of "rep" by path, in the view of everything.
fn with_rep(rows: usize, total: usize) -> Result<Model, String> {
    let mut model = model();
    model.search.text = "rep".into();
    told(&mut model, News::List(list_of("rep", rows, total)?));
    Ok(model)
}

/// The line above the rows, and the hover of the refusal's line.
fn said_of_the_rows(model: &Model) -> Result<(String, &'static str), &'static str> {
    let list = model.results.list.as_deref().ok_or("no list")?;
    Ok((top::list_line(model, list), top::hover(model, list)))
}

/// As after a refusal: also once the engine answers a status again, and until a list comes.
#[test]
fn rows_after_a_search_without_an_answer_are_named_as_the_earlier_texts() -> TestResult {
    let mut model = with_rep(200, 1000)?;
    model.search.text = "repo".into();
    // While the answer is on its way the line stays as it is.
    let (line, _) = said_of_the_rows(&model)?;
    assert!(!line.contains("earlier"), "{line}");

    let usage = Usage {
        private: 1,
        resident: 1,
        peak_private: None,
        peak_resident: None,
        busy: Duration::ZERO,
    };
    let unanswered = News::Unanswered(tried(&model, "repo", Cause::Key), NOT_IN_TIME.into());
    for news in [unanswered, News::Status(seen_of(usage)?)] {
        told(&mut model, news);
        let (line, _) = said_of_the_rows(&model)?;
        assert_eq!(
            line,
            "Rows of the earlier text \"rep\" \u{b7} 1,000 names match \u{b7} the first 200 \
             are loaded, and scrolling brings no more \u{b7} by path"
        );
    }
    told(&mut model, News::List(list_of("repo", 3, 3)?));
    let (line, _) = said_of_the_rows(&model)?;
    assert_eq!(line, "3 names match \u{b7} by path");
    Ok(())
}

/// An answer over the engine's bound: the rows before it stay, and the line says what to do.
#[test]
fn an_answer_that_is_too_large_leaves_the_rows_and_advises_a_longer_text() -> TestResult {
    let mut model = with_rep(200, 1000)?;
    model.search.text = "r".into();
    refuse(&mut model, "r", Some(Code::TooLarge));
    let (texts, _) = drawn(&egui::Context::default(), &model);
    for part in [
        "a made-up refusal",
        "a longer text matches fewer names",
        "f00001",
    ] {
        assert!(texts.contains(part), "{part}:\n{texts}");
    }
    assert!(
        said_of_the_rows(&model)?
            .0
            .starts_with("Rows of the earlier text")
    );
    Ok(())
}

/// No row comes by scrolling the rows that stay, so none is promised.
#[test]
fn rows_that_stay_after_a_refusal_promise_no_more_of_them() -> TestResult {
    let mut model = with_rep(200, 1000)?;
    let (line, _) = said_of_the_rows(&model)?;
    assert!(line.contains("more as you scroll"), "{line}");

    model.search.text = "rep:".into();
    refuse(&mut model, "rep:", None);
    let (line, hover) = said_of_the_rows(&model)?;
    assert_eq!(
        line,
        "Rows of the earlier text \"rep\" \u{b7} 1,000 names match \u{b7} the first 200 are \
         loaded, and scrolling brings no more \u{b7} by path"
    );
    for part in ["of the search before it", "not renewed"] {
        assert!(hover.contains(part), "{hover}");
    }
    Ok(())
}

/// More rows are wished for once for a list: when the engine refused them, scrolling brings
/// none.
#[test]
fn rows_whose_next_ones_were_refused_promise_no_more_of_them() -> TestResult {
    let mut model = with_rep(200, 1000)?;
    update(&mut model, Message::RowsInView(Some(190)), Instant::now());
    refuse_for(&mut model, "rep", Cause::More, Some(Code::Busy));
    let (line, _) = said_of_the_rows(&model)?;
    assert_eq!(
        line,
        "1,000 names match \u{b7} the first 200 are loaded, and scrolling brings no more \
         \u{b7} by path"
    );
    Ok(())
}

/// The text is the same: what is earlier is the order.
#[test]
fn rows_of_an_earlier_order_are_not_called_those_of_an_earlier_text() -> TestResult {
    let mut model = with_rep(3, 3)?;
    update(&mut model, Message::ColumnChosen(By::Name), Instant::now());
    refuse(&mut model, "rep", Some(Code::Busy));
    let (line, _) = said_of_the_rows(&model)?;
    assert_eq!(
        line,
        "Rows in the earlier order \u{b7} 3 names match \u{b7} by path"
    );
    Ok(())
}

/// The text is the same: what is earlier is the view.
#[test]
fn rows_of_an_earlier_view_are_not_called_those_of_an_earlier_text() -> TestResult {
    let mut model = with_rep(3, 3)?;
    update(&mut model, Message::ViewChosen(View::Tidy), Instant::now());
    refuse(&mut model, "rep", Some(Code::Busy));
    let (line, _) = said_of_the_rows(&model)?;
    assert_eq!(
        line,
        "Rows of the earlier view, All \u{b7} 3 names match \u{b7} by path"
    );
    Ok(())
}

/// The same search asked again and refused: its rows are older, and of no other search.
#[test]
fn rows_of_the_same_search_are_not_called_those_of_another() -> TestResult {
    let mut model = with_rep(200, 1000)?;
    refuse(&mut model, "rep", Some(Code::Busy));
    let (line, hover) = said_of_the_rows(&model)?;
    assert_eq!(
        line,
        "1,000 names match \u{b7} the first 200 are loaded, more as you scroll \u{b7} by path"
    );
    assert!(
        hover.contains("of this search") && !hover.contains("before it"),
        "{hover}"
    );
    Ok(())
}

/// The engine refuses a sign outside quotes and takes it as a letter inside them
/// (`docs/matches.md`, "What a search matches").
#[test]
fn the_help_says_that_signs_are_refused_and_are_letters_in_quotes() {
    let mut model = model();
    update(&mut model, Message::HelpToggled, Instant::now());
    let (texts, _) = drawn(&egui::Context::default(), &model);
    let help = texts.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(!help.contains("searched for as plain letters"), "{help}");
    for part in ["the engine refuses", "In quotes", "plain letters: \"a|b\""] {
        assert!(help.contains(part), "{part} is not in: {help}");
    }
}

/// The window says nothing of its own about a sign, with a list on the screen or without.
#[test]
fn a_refused_sign_is_never_said_to_be_taken_as_a_letter() -> TestResult {
    for mut model in [model(), with_rep(3, 3)?] {
        for text in ["*.cs", "a|b", "!test", "ext:rs", "src/main"] {
            model.search.text = text.into();
            refuse(&mut model, text, None);
            let (texts, _) = drawn(&egui::Context::default(), &model);
            assert!(texts.contains("a made-up refusal"), "{text}:\n{texts}");
            for false_words in ["looked for as", "no name holds"] {
                assert!(!texts.contains(false_words), "{text}:\n{texts}");
            }
        }
    }
    Ok(())
}

/// The texts that are drawn of the model down to the first row: the two bars, and the page
/// in place of a list if there is none.
fn texts_of(model: &Model) -> String {
    let (texts, _) = drawn(&egui::Context::default(), model);
    texts.split("\nf00000").next().unwrap_or_default().into()
}

/// The engine answers a status, as it does soon after a search that took its whole time.
fn answer_a_status(model: &mut Model) -> TestResult {
    told(model, News::Status(seen_of(Usage::default())?));
    Ok(())
}

/// Whether more rows are asked for when the last of 200 loaded rows comes into view.
fn asks_as_scrolled(model: &mut Model) -> bool {
    let asked = update(model, Message::RowsInView(Some(199)), Instant::now());
    asked == [Effect::Ask(Wish::More)]
}

/// The first 200 of 1,000 rows of `text`, as the second list of a window.
fn second_list(text: &str, cause: Cause) -> Result<News, String> {
    let mut list = list_of(text, 200, 1000)?;
    (list.serial, list.cause) = (2, cause);
    Ok(News::List(list))
}

/// A window with 200 of 1,000 rows of "rep", whose engine does not send the next ones.
fn with_no_more_rows() -> Result<Model, String> {
    let mut model = with_rep(200, 1000)?;
    assert!(asks_as_scrolled(&mut model));
    let why = "The engine does not send 2,000 rows at once: a made-up refusal.";
    told(&mut model, News::NoMore(why.into()));
    let texts = texts_of(&model);
    assert!(texts.contains("No more rows"), "{texts}");
    assert!(texts.contains(SENDS_NO_MORE), "{texts}");
    Ok(model)
}

/// Another folder is chosen, at `now`.
fn begin_another_folder(model: &mut Model, now: Instant) {
    update(model, Message::RootChanged("another folder".into()), now);
    update(model, Message::Start, now);
}

/// That nothing is said of a list before this one, whose next rows are had by scrolling.
fn has_more_rows(model: &mut Model) {
    let texts = texts_of(model);
    let is_said = texts.contains("No more rows");
    let asks = asks_as_scrolled(model);
    assert_eq!(
        (is_said, asks),
        (false, true),
        "(\"No more rows\" of an earlier list is drawn, scrolling asks for more):\n{texts}"
    );
}

const SENDS_NO_MORE: &str = "the engine sends no more at once";
const UNANSWERED: &str = "A question went without an answer";
const NOT_IN_TIME: &str = "No answer from the engine: it took too long";

/// Issue 226, 1: that a search got no answer is said until it has one, and not for the
/// moment until the next status. Nothing is on its way, so nothing is waited for.
#[test]
fn a_first_search_without_an_answer_is_still_said_after_a_status() -> TestResult {
    let mut model = model();
    let typed = Message::TextChanged("rep".into());
    update(&mut model, typed, Instant::now());
    leave_unanswered(&mut model, Cause::Key);
    let texts = texts_of(&model);
    assert!(texts.contains(UNANSWERED), "{texts}");

    answer_a_status(&mut model)?;
    let texts = texts_of(&model);
    let waits = texts.contains("Waiting for the first answer");
    assert_eq!(
        (texts.contains(UNANSWERED), waits),
        (true, false),
        "(the search without an answer is said, an answer is waited for):\n{texts}"
    );
    Ok(())
}

/// Issue 226, 1: the same of the next rows of a list. The line above the rows promises more
/// of them only if scrolling asks for them.
#[test]
fn next_rows_without_an_answer_are_still_said_after_a_status() -> TestResult {
    let mut model = with_rep(200, 1000)?;
    assert!(asks_as_scrolled(&mut model));
    leave_unanswered(&mut model, Cause::More);
    let texts = texts_of(&model);
    assert!(texts.contains(UNANSWERED), "{texts}");

    answer_a_status(&mut model)?;
    let texts = texts_of(&model);
    let promises = texts.contains("more as you scroll");
    let is_false = promises && !asks_as_scrolled(&mut model);
    assert_eq!(
        (texts.contains(UNANSWERED), is_false),
        (true, false),
        "(the question without an answer is said, more rows are promised and not asked \
         for):\n{texts}"
    );
    Ok(())
}

/// Issue 226, 2: the first list of another folder is asked for by the start, not by a key.
#[test]
fn that_there_are_no_more_rows_is_not_said_of_another_folder() -> TestResult {
    let mut model = with_no_more_rows()?;
    begin_another_folder(&mut model, Instant::now());
    told(&mut model, second_list("rep", Cause::Again)?);
    has_more_rows(&mut model);
    Ok(())
}

/// Issue 226, 2: a text that the engine was too busy for is answered when the index changes.
#[test]
fn that_there_are_no_more_rows_is_not_said_of_another_text() -> TestResult {
    let mut model = with_no_more_rows()?;
    let typed = Message::TextChanged("repo".into());
    update(&mut model, typed, Instant::now());
    refuse(&mut model, "repo", Some(Code::Busy));
    told(&mut model, second_list("repo", Cause::Renewed)?);
    has_more_rows(&mut model);
    Ok(())
}

/// Issue 226, its first comment: a list that a key asked for in the folder before comes after
/// another folder was chosen. It is dropped, and so cannot take the line away.
#[test]
fn a_late_list_does_not_leave_the_line_of_the_folder_before() -> TestResult {
    let mut model = with_no_more_rows()?;
    let before = model.engine.start;
    let now = Instant::now();
    update(&mut model, Message::TextChanged("repo".into()), now);
    begin_another_folder(&mut model, now);
    let late = second_list("repo", Cause::Key)?;
    update(&mut model, Message::News(before, late), now);
    assert!(model.results.list.is_none(), "rows of the folder before");

    told(&mut model, second_list("repo", Cause::Again)?);
    has_more_rows(&mut model);
    Ok(())
}

/// Five seconds ago: what was asked then is long on its way, and no test has to wait.
fn long_ago() -> Result<Instant, &'static str> {
    let then = Instant::now().checked_sub(Duration::from_secs(5));
    then.ok_or("the system started less than five seconds ago")
}

/// Issue 226, 3: the refusal of `a:` comes when `ab` is in the box already, and `ab` is still
/// on its way.
#[test]
fn a_refusal_of_an_earlier_search_does_not_end_the_waiting_for_this_one() -> TestResult {
    let waits = "The engine has not answered for";
    let (mut model, then) = (with_rep(3, 3)?, long_ago()?);
    for text in ["a:", "ab"] {
        update(&mut model, Message::TextChanged(text.into()), then);
    }
    let texts = texts_of(&model);
    assert!(texts.contains(waits), "{texts}");

    refuse(&mut model, "a:", None);
    let texts = texts_of(&model);
    assert!(
        texts.contains(waits),
        "that \"ab\" has no answer yet is not said:\n{texts}"
    );
    Ok(())
}

/// Issue 226, 4: while an engine starts there is no list, so nothing is said of one.
#[test]
fn nothing_is_said_of_a_list_while_an_engine_starts() -> TestResult {
    let mut model = with_rep(3, 3)?;
    begin_another_folder(&mut model, long_ago()?);
    assert!(model.results.list.is_none(), "rows of the folder before");
    let texts = texts_of(&model);
    assert!(
        !texts.contains("The list below"),
        "a list is spoken of, and there is none:\n{texts}"
    );
    Ok(())
}

/// Issue 226, 3: the same of an earlier search that went without an answer. The other way
/// round nothing is waited for: it is the search in the box that got none.
#[test]
fn an_earlier_search_without_an_answer_does_not_end_the_waiting_for_this_one() -> TestResult {
    let waits = "The engine has not answered for";
    let (mut model, then) = (with_rep(3, 3)?, long_ago()?);
    for text in ["a", "ab"] {
        update(&mut model, Message::TextChanged(text.into()), then);
    }
    let earlier = tried(&model, "a", Cause::Key);
    told(&mut model, News::Unanswered(earlier, NOT_IN_TIME.into()));
    let texts = texts_of(&model);
    assert!(
        texts.contains(waits) && !texts.contains(UNANSWERED),
        "that \"ab\" is still waited for is not said:\n{texts}"
    );

    leave_unanswered(&mut model, Cause::Key);
    let texts = texts_of(&model);
    assert!(
        !texts.contains(waits) && texts.contains(UNANSWERED),
        "{texts}"
    );
    Ok(())
}

/// A late refusal of the same text in the view before is one of an earlier search too.
#[test]
fn a_refusal_in_the_view_before_does_not_end_the_waiting() -> TestResult {
    let (mut model, then) = (with_rep(3, 3)?, long_ago()?);
    let in_all = tried(&model, "rep", Cause::Renewed);
    update(&mut model, Message::ViewChosen(View::Tidy), then);
    let refusal = Refusal {
        why: "a made-up refusal".into(),
        code: Some(Code::Busy),
    };
    told(&mut model, News::Refused(in_all, refusal));
    let texts = texts_of(&model);
    assert!(
        texts.contains("The engine has not answered for") && !texts.contains("made-up"),
        "{texts}"
    );
    Ok(())
}

/// A status that failed and a search that did are two lines, and a status that is answered
/// takes away only its own.
#[test]
fn a_status_without_an_answer_is_not_taken_for_a_search_without_one() -> TestResult {
    let no_status = "No status from the engine: it took too long";
    let mut model = with_rep(3, 3)?;
    told(&mut model, News::NoStatus(no_status.into()));
    let texts = texts_of(&model);
    assert!(
        texts.contains(no_status) && !texts.contains(UNANSWERED),
        "{texts}"
    );

    leave_unanswered(&mut model, Cause::Renewed);
    answer_a_status(&mut model)?;
    let texts = texts_of(&model);
    assert!(
        !texts.contains(no_status) && texts.contains(UNANSWERED),
        "{texts}"
    );
    Ok(())
}

/// That the engine sends no more rows holds also when the same list is made again, as it is
/// each time the index changes: the question would be refused each time.
#[test]
fn that_there_are_no_more_rows_is_still_said_of_the_same_list_renewed() -> TestResult {
    let mut model = with_no_more_rows()?;
    told(&mut model, second_list("rep", Cause::Renewed)?);
    assert!(texts_of(&model).contains("No more rows"));
    assert!(!asks_as_scrolled(&mut model));
    Ok(())
}

/// Has a question for what is in the search box, asked for this cause, bring no list.
type Fail = fn(&mut Model, Cause);

/// Each way in which a question for what is in the search box brings no list, with what is
/// then drawn of it.
fn failures() -> [(Fail, &'static str); 2] {
    fn refused(model: &mut Model, cause: Cause) {
        let text = model.search.text.clone();
        refuse_for(model, &text, cause, None);
    }
    [
        (refused, "a made-up refusal"),
        (leave_unanswered, UNANSWERED),
    ]
}

/// That the engine sends no more rows of a list holds also when the list could not be made
/// again: both are said, and the question that was refused is not asked once more.
#[test]
fn that_there_are_no_more_rows_is_still_said_when_the_same_list_cannot_be_renewed() -> TestResult {
    for cause in [Cause::Renewed, Cause::Again] {
        for (fail, line) in failures() {
            let mut model = with_no_more_rows()?;
            fail(&mut model, cause);
            let texts = texts_of(&model);
            let said = ["No more rows: ", SENDS_NO_MORE, line].map(|part| texts.contains(part));
            let asks = asks_as_scrolled(&mut model);
            assert_eq!(
                (said, asks),
                ([true; 3], false),
                "{cause:?}: (\"No more rows\", the line above the rows and the failure are said, \
                 scrolling asks for more):\n{texts}"
            );
        }
    }
    Ok(())
}

/// With no list: what is said of the first search is not said of the text that took its place
/// in the box, which is on its way.
#[test]
fn a_text_on_its_way_is_not_said_to_have_no_answer() -> TestResult {
    let (none, waits) = ("No answer to this search", "Waiting for the first answer");
    for (fail, _) in failures() {
        let mut model = model();
        update(
            &mut model,
            Message::TextChanged("rep".into()),
            Instant::now(),
        );
        fail(&mut model, Cause::Key);
        let texts = texts_of(&model);
        assert!(texts.contains(none) && !texts.contains(waits), "{texts}");

        update(&mut model, Message::TextChanged("repo".into()), long_ago()?);
        let texts = texts_of(&model);
        assert_eq!(
            (texts.contains(none), texts.contains(waits)),
            (false, true),
            "(\"repo\" is said to have no answer, its answer is waited for):\n{texts}"
        );
    }
    Ok(())
}

/// The first search of a window is most often that of the empty box.
#[test]
fn the_page_of_an_empty_search_without_an_answer_says_so() {
    for (fail, _) in failures() {
        let mut model = model();
        fail(&mut model, Cause::Again);
        let texts = texts_of(&model);
        let names_nothing = texts.lines().any(|line| line.trim() == "Searched for:");
        assert!(
            !names_nothing,
            "what was searched for is left out:\n{texts}"
        );
        assert!(texts.contains("the empty search box"), "{texts}");
    }
}

/// F5 brought nothing, so the rows are older than they could be. That is said until a list
/// comes: neither the wish for more rows nor that there are none takes it away.
#[test]
fn that_f5_brought_nothing_is_said_until_a_list_comes() -> TestResult {
    for (fail, line) in failures() {
        let mut model = with_rep(200, 1000)?;
        fail(&mut model, Cause::Again);
        assert!(asks_as_scrolled(&mut model));
        let texts = texts_of(&model);
        assert!(
            texts.contains(line) && texts.contains("more as you scroll"),
            "more rows are wished for, and the line of the failed F5 is gone:\n{texts}"
        );
        told(&mut model, News::NoMore("made up".into()));
        let texts = texts_of(&model);
        assert!(
            texts.contains(line) && texts.contains("No more rows"),
            "{texts}"
        );
        told(&mut model, second_list("rep", Cause::Again)?);
        assert!(!texts_of(&model).contains(line));
    }
    Ok(())
}

/// Whatever failed, and in whatever order: more rows are promised if scrolling asks for them,
/// and only then.
#[test]
fn more_rows_are_promised_only_where_scrolling_asks_for_them() -> TestResult {
    let causes = [Cause::More, Cause::Again, Cause::Renewed, Cause::Key];
    for first in causes {
        for second in causes {
            for (fail, _) in failures() {
                let mut model = with_rep(200, 1000)?;
                assert!(asks_as_scrolled(&mut model));
                for cause in [first, second] {
                    fail(&mut model, cause);
                }
                let promises = texts_of(&model).contains("more as you scroll");
                let asks = asks_as_scrolled(&mut model);
                assert_eq!(promises, asks, "{first:?}, then {second:?}");
            }
        }
    }
    Ok(())
}

/// A list of the same search, whatever asked for it, is a new list: its next rows are asked
/// for like those of the one before, and what failed before it is said no more.
#[test]
fn more_rows_are_asked_for_again_of_each_list_of_a_search() -> TestResult {
    for cause in [Cause::More, Cause::Again, Cause::Renewed] {
        for (fail, line) in failures() {
            let mut model = with_rep(200, 1000)?;
            assert!(asks_as_scrolled(&mut model));
            told(&mut model, second_list("rep", cause)?);
            assert!(asks_as_scrolled(&mut model), "{cause:?}");

            fail(&mut model, Cause::More);
            assert!(!asks_as_scrolled(&mut model), "{cause:?}");
            let News::List(mut list) = second_list("rep", cause)? else {
                return Err("no list".into());
            };
            list.serial = 3;
            told(&mut model, News::List(list));
            let texts = texts_of(&model);
            assert!(!texts.contains(line), "{cause:?}:\n{texts}");
            assert!(asks_as_scrolled(&mut model), "{cause:?}");
        }
    }
    Ok(())
}

/// A status that fails while a search is on its way says nothing of the search.
#[test]
fn a_status_without_an_answer_does_not_end_the_waiting() -> TestResult {
    let mut model = with_rep(3, 3)?;
    update(&mut model, Message::TextChanged("repo".into()), long_ago()?);
    told(&mut model, News::NoStatus("made up".into()));
    let texts = texts_of(&model);
    assert!(texts.contains("The engine has not answered for"), "{texts}");
    Ok(())
}

/// A late refusal of the same text in the order before is one of an earlier search too.
#[test]
fn a_refusal_in_the_order_before_does_not_end_the_waiting() -> TestResult {
    let (mut model, then) = (with_rep(3, 3)?, long_ago()?);
    let by_path = tried(&model, "rep", Cause::Renewed);
    update(&mut model, Message::ColumnChosen(By::Name), then);
    let refusal = Refusal {
        why: "a made-up refusal".into(),
        code: Some(Code::Busy),
    };
    told(&mut model, News::Refused(by_path, refusal));
    let texts = texts_of(&model);
    assert!(
        texts.contains("The engine has not answered for") && !texts.contains("made-up"),
        "{texts}"
    );
    Ok(())
}

/// That an engine gave no status is not said of the engine of another folder.
#[test]
fn a_failed_status_is_not_said_of_another_folder() -> TestResult {
    let mut model = with_rep(3, 3)?;
    told(&mut model, News::NoStatus("a made-up silence".into()));
    assert!(texts_of(&model).contains("a made-up silence"));
    begin_another_folder(&mut model, Instant::now());
    assert!(!texts_of(&model).contains("a made-up silence"));
    Ok(())
}

/// `--connect own` promises less where Kojast has an engine already, and the window says so
/// above the list and, with what follows from it, in the panel. Not to who chose otherwise.
#[test]
fn that_the_engine_was_not_started_by_this_window_is_said_where_one_was_wanted() -> TestResult {
    let drawn_with = |connect: Connect, whose: Whose| -> Result<String, String> {
        let mut model = with_an_engine(true)?;
        model.search.started = Some(Start {
            root: "made up".into(),
            program: "kojast".into(),
            connect,
        });
        model.engine.which.as_mut().ok_or("no engine")?.whose = whose;
        model.screen.is_panel_open = true;
        Ok(drawn(&egui::Context::default(), &model).0)
    };
    let earlier = || Whose::Earlier { process: 42 };
    let own = Whose::Own {
        program: "kojast".into(),
        process: 42,
        stays: false,
    };
    let line = "another window of Kojast started";
    let said = drawn_with(Connect::Own, earlier())?;
    assert_eq!(said.matches(line).count(), 2, "{said}");
    assert!(said.contains("not scanned anew"), "{said}");
    for (connect, whose) in [(Connect::Auto, earlier()), (Connect::Own, own)] {
        let said = drawn_with(connect, whose)?;
        assert!(!said.contains(line), "{said}");
    }
    Ok(())
}

/// While the engine is not there the page says whose is waited for.
#[test]
fn the_page_says_that_another_windows_engine_is_waited_for() {
    let mut model = model();
    model.engine.phase = Phase::Connecting;
    let (finds, waits) = ("Finding or starting the engine for", "that another window");
    let said = drawn(&egui::Context::default(), &model).0;
    assert!(said.contains(finds) && !said.contains(waits), "{said}");
    told(&mut model, News::Waits(true));
    let said = drawn(&egui::Context::default(), &model).0;
    assert!(said.contains(waits) && !said.contains(finds), "{said}");
    told(&mut model, News::Waits(false));
    let said = drawn(&egui::Context::default(), &model).0;
    assert!(said.contains(finds) && !said.contains(waits), "{said}");
}

/// A window with the panel open, whose engine is `whose` and says of its first scan what
/// `scan` adds to its status, in `state`.
fn with_a_scan(whose: Whose, state: &str, scan: &str) -> Result<Model, String> {
    let mut model = model();
    let engine = Engine {
        root: "made up".into(),
        whose,
        note: None,
        version: None,
        protocol: None,
    };
    told(&mut model, News::Engine(engine));
    let trust = trust(true).replace("\"live\"", &format!("\"{state}\""));
    let status = format!(r#"{{{trust},"entries":16,"marker":null,"events":3,"lost":0{scan}}}"#);
    let seen = seen_from(&status, Usage::default())?;
    told(&mut model, News::Status(seen));
    model.screen.is_panel_open = true;
    Ok(model)
}

/// What the panel says beside "First scan took".
fn first_scan_took(model: &Model) -> Result<String, &'static str> {
    let said = texts_of(model);
    let mut lines = said.lines().skip_while(|line| *line != "First scan took");
    Ok(lines.nth(1).ok_or("the panel has no such line")?.into())
}

/// Issue 214. Whoever started the engine: each says itself how long its first scan took.
#[test]
fn the_time_of_the_first_scan_is_the_engines_own_figure() -> TestResult {
    let own = Whose::Own {
        program: "kojast".into(),
        process: 42,
        stays: true,
    };
    for whose in [own, Whose::Earlier { process: 42 }, Whose::Served] {
        let model = with_a_scan(whose.clone(), "live", r#","scan_ms":4321"#)?;
        assert_eq!(first_scan_took(&model)?, "4.32 s", "{whose:?}");
    }
    Ok(())
}

/// While the scan runs the engine gives no time for it, and one from before it had the figure
/// gives none at all. Then the panel has none either.
#[test]
fn no_time_of_the_first_scan_is_shown_that_the_engine_does_not_give() -> TestResult {
    let own = || Whose::Own {
        program: "kojast".into(),
        process: 42,
        stays: true,
    };
    let runs = first_scan_took(&with_a_scan(own(), "scanning", "")?)?;
    assert_eq!(runs, "not over");
    for state in ["behind", "degraded", "live", "saved"] {
        let said = first_scan_took(&with_a_scan(own(), state, "")?)?;
        assert_eq!(said, "the engine does not say it", "{state}");
    }
    Ok(())
}

/// What is drawn while the pointer rests on the value beside `name`.
fn drawn_on_hover(model: &Model, name: &str) -> Result<String, &'static str> {
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let (mut pointer, mut texts) = (None, Vec::new());
    for frame in 1..=6 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1180.0, 3000.0),
            )),
            time: Some(f64::from(frame)),
            events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| super::draw(model, ui, &mut Vec::new()));
        output.textures_delta.clear();
        texts.clear();
        for shape in &output.shapes {
            if let egui::Shape::Text(text) = &shape.shape {
                if text.galley.text() == name {
                    // Its value begins after the name's own room.
                    let at = text.visual_bounding_rect().left_center();
                    pointer = Some(at + egui::vec2(146.0, 0.0));
                }
                texts.push(text.galley.text().to_string());
            }
        }
    }
    pointer.ok_or("the name is not drawn")?;
    Ok(texts.join("\n"))
}

/// The figure is the engine's, so the hover does not explain a count of the window's.
#[test]
fn the_hover_says_that_the_time_of_the_first_scan_is_from_the_engine() -> TestResult {
    let model = with_a_scan(Whose::Served, "live", r#","scan_ms":4321"#)?;
    let said = drawn_on_hover(&model, "First scan took")?;
    assert!(
        !said.contains("Measured by this window, of its own"),
        "{said}"
    );
    assert!(said.contains("in the engine's answer to status"), "{said}");
    Ok(())
}
