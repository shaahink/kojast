//! The tests of the views: a model made by hand is drawn into no window, and every text
//! that was drawn is read, and every message the views gave back. No window, no engine and
//! no thread.

use std::time::{Duration, Instant};

use super::top;
use crate::args::Connect;
use crate::engine::answers::Refusal;
use crate::engine::link::{Engine, Start, Whose};
use crate::engine::tests::{list_of, seen_of};
use crate::engine::{Cause, News};
use crate::format::{self, Steady};
use crate::message::Message;
use crate::model::{Model, Phase, Search};
use crate::process::Usage;
use crate::update::update;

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
    update(model, Message::News(news), Instant::now());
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

/// The step `steady` of a script: what a run measures and what names the machine is one
/// word, in the bars, the list and the panel, and the rest is drawn as it is.
#[test]
fn steady_draws_a_fixed_word_for_what_changes() -> TestResult {
    let ctx = egui::Context::default();
    let mut model = model();
    let usage = Usage {
        private: 31 << 20,
        resident: 47 << 20,
        peak_private: Some(59 << 20),
        peak_resident: None,
        busy: Duration::from_millis(1234),
    };
    let took = [5311, 6421, 7531, 8641].map(Duration::from_millis);
    let engine = Engine {
        root: "made-up-root".into(),
        whose: Whose::Own {
            program: "made-up-program".into(),
            process: 424_242,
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
    // A note stays for a time, so whether a picture has it differs from run to run.
    let note = Some(("a made-up note".to_string(), Instant::now()));

    let mut changing: Vec<String> = took.into_iter().map(format::span).collect();
    changing.extend([usage.private, usage.resident, 59 << 20].map(format::size));
    changing.extend(["made-up-root", "made-up-program", "424242"].map(String::from));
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
    let refused = News::Refused {
        text: "rep:".into(),
        refusal,
    };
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
