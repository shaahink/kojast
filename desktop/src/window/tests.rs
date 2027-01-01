//! The tests of the window as a whole: a window that no system shows is drawn into no
//! window, and every text it drew is read.

use std::time::{Duration, Instant};

use super::*;
use crate::engine::answers::Refusal;
use crate::engine::link::{Engine, Whose};
use crate::engine::tests::{list_of, seen_of};
use crate::format::Steady;
use crate::process::Usage;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A window that no system shows: what it holds, its thread, and no folder.
fn window() -> (egui::Context, Window) {
    let ctx = egui::Context::default();
    let window = Window::new(&ctx, Args::default(), None);
    (ctx, window)
}

/// Every text that a frame of the window draws, on a screen high enough for all of the
/// panel.
fn drawn(ctx: &egui::Context, window: &mut Window) -> String {
    fn texts_of(shape: &egui::Shape) -> Vec<String> {
        match shape {
            egui::Shape::Text(text) => vec![text.galley.text().to_string()],
            egui::Shape::Vec(shapes) => shapes.iter().flat_map(texts_of).collect(),
            _ => Vec::new(),
        }
    }
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 3000.0));
    let mut texts = Vec::new();
    // Twice: what is laid out from the right has its room only in the second frame.
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| window.draw(ui, false));
        // The fonts' texture, which a test gives to no display.
        output.textures_delta.clear();
        let shapes = output.shapes.iter();
        texts = shapes.flat_map(|shape| texts_of(&shape.shape)).collect();
    }
    texts.join("\n")
}

/// The step `steady` of a script: what a run measures and what names the machine is one
/// word, in the bars, the list and the panel, and the rest is drawn as it is.
#[test]
fn steady_draws_a_fixed_word_for_what_changes() -> TestResult {
    let (ctx, mut window) = window();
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
    window.send(Message::News(News::Engine(engine)));
    window.send(Message::News(News::Status(seen_of(usage)?)));
    window.send(Message::News(News::List(list)));
    let model = &mut window.model;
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

    let as_it_is = drawn(&ctx, &mut window);
    window.model.screen.note = note.clone();
    assert!(drawn(&ctx, &mut window).contains("a made-up note"));
    for figure in changing.iter().chain([&local]) {
        assert!(
            as_it_is.contains(figure),
            "{figure} is not drawn:\n{as_it_is}"
        );
    }
    assert!(!as_it_is.contains(Steady::WORD), "{as_it_is}");

    window.send(Message::Steady);
    assert!(!drawn(&ctx, &mut window).contains("a made-up note"));
    window.model.screen.note = None;
    let steady = drawn(&ctx, &mut window);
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

/// The pointer is over another row in each run, and that row is drawn in another colour:
/// a steady script sees only the pointer it moves itself.
#[test]
fn a_steady_script_keeps_the_pointer_of_the_system_out() {
    let ctx = egui::Context::default();
    let hands = Arc::new(Mutex::new(Hands::default()));
    ctx.add_plugin(Pressed {
        hands: Arc::clone(&hands),
        has_left: false,
    });
    let frame = |of_the_system: egui::Pos2| {
        let input = egui::RawInput {
            events: vec![egui::Event::PointerMoved(of_the_system)],
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |_| {});
        output.textures_delta.clear();
        ctx.input(|input| input.pointer.latest_pos())
    };
    let (here, there) = (egui::pos2(30.0, 40.0), egui::pos2(50.0, 60.0));
    assert_eq!(frame(here), Some(here));

    // Where it was is forgotten, and where it goes is not told.
    hands.lock().is_alone = true;
    assert_eq!(frame(there), None);
    assert_eq!(frame(here), None);

    // The script's own pointer is the only one.
    let of_the_script = egui::pos2(7.0, 8.0);
    let moved = egui::Event::PointerMoved(of_the_script);
    hands.lock().pressed.push(moved);
    assert_eq!(frame(there), Some(of_the_script));
    assert_eq!(frame(here), Some(of_the_script));
}

/// Tomorrow's engine refuses `c:\co` and `ext:` on the way to a good question: the list
/// must not flicker away at each key.
#[test]
fn a_refused_search_keeps_the_last_list_and_names_it_as_the_earlier_texts() -> TestResult {
    let (_ctx, mut window) = window();
    window.model.search.text = "rep".into();
    window.send(Message::News(News::List(list_of("rep", 3, 3)?)));
    window.send(Message::Picked(1));

    window.model.search.text = "rep:".into();
    let refusal = Refusal {
        why: "a word with a colon is not built".into(),
        code: None,
    };
    let refused = News::Refused {
        text: "rep:".into(),
        refusal,
    };
    window.send(Message::News(refused));
    let list = window.model.results.list.as_deref();
    let list = list.ok_or("the list is gone")?;
    assert_eq!((list.asked.text.as_str(), list.listing.len()), ("rep", 3));
    assert_eq!(window.model.results.picked, Some(1));
    assert_eq!(
        bars::list_line(&window, list),
        "Rows of the earlier text \"rep\" \u{b7} 3 names match \u{b7} by path"
    );

    // Only an answer takes their place, and with it the refusal is gone.
    window.send(Message::News(News::List(list_of("rep:", 1, 1)?)));
    let list = window.model.results.list.as_deref().ok_or("no list")?;
    assert_eq!((list.asked.text.as_str(), list.listing.len()), ("rep:", 1));
    assert_eq!(
        bars::list_line(&window, list),
        "1 name matches \u{b7} by path"
    );
    Ok(())
}

/// As if the act of this frame had taken three seconds, which is longer than a note stays:
/// a look at a file in a folder of a machine that is gone can take as long.
fn a_frame_that_began_three_seconds_ago(window: &mut Window) -> TestResult {
    let ago = Instant::now().checked_sub(Duration::from_secs(3));
    window.frame_began = ago.ok_or("this machine has run for under three seconds")?;
    Ok(())
}

/// Enter on a row that cannot be opened says so, and the note stays its time from when
/// that is known, not from the beginning of the frame that tried.
#[test]
fn what_could_not_be_opened_is_said_from_when_that_is_known() -> TestResult {
    let (ctx, mut window) = window();
    a_frame_that_began_three_seconds_ago(&mut window)?;
    let gone = Path::new("a made-up folder that is not there").join("made-up.txt");
    window.carry_out(Effect::Open(gone));
    assert!(drawn(&ctx, &mut window).contains("Not opened: "));
    Ok(())
}

/// The same of a picture: the note of what became of it counts from after the writing.
#[test]
fn what_became_of_a_picture_is_said_from_when_that_is_known() -> TestResult {
    let (ctx, mut window) = window();
    a_frame_that_began_three_seconds_ago(&mut window)?;
    let file = Path::new("a made-up folder that is not there").join("made-up.png");
    let image = Arc::new(egui::ColorImage::filled([2, 2], egui::Color32::BLACK));
    window.script.pictures.0.send((file, image))?;
    window.write_pictures();
    assert!(drawn(&ctx, &mut window).contains("No picture "));
    Ok(())
}
