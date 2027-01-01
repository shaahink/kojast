//! The tests of the window as a whole: frames of a window that no system shows, with the
//! keys, the clicks and the news that a system and an engine would give it. What the
//! window wishes for reaches no engine: the test holds the thread's ends of the channels.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers};

use super::*;
use crate::engine::link::{Engine, Whose};
use crate::engine::tests::{list_of, of_a_busy_index};
use crate::engine::{Cause, PROBLEMS_NAMED};
use crate::model::{NOTE_STAYS, Phase, Scroll};

use crate::listing::By;
use crate::platform::tray::Told;
use crate::query::FIRST_ROWS;
use crate::settings;
use crate::settings::tests::Folder;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A window that no system shows, and the thread's ends of its two channels.
struct Shown {
    ctx: egui::Context,
    app: App,
    tell: Sender<(u64, News)>,
    wished: Receiver<Wish>,
    /// What the last frame drew.
    shapes: Vec<egui::epaint::ClippedShape>,
    /// What the system says of the window.
    window: egui::ViewportInfo,
    /// What the last frame asked of the window.
    commands: Vec<egui::ViewportCommand>,
    /// What the last frame gave to the clipboard, in this order.
    copied: Vec<String>,
    frames: u32,
    /// After how long the last frame asked for the next one.
    next: Duration,
}

fn shown() -> Shown {
    shown_with(Opened::default())
}

/// The same with these settings.
fn shown_with(settings: Opened) -> Shown {
    shown_by(Args::default(), settings)
}

/// The same with this command line.
fn shown_by(args: Args, settings: Opened) -> Shown {
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, args, None, settings);
    let (tell, news) = channel();
    let (wishes, wished) = channel();
    (app.news, app.wishes) = (news, wishes);
    Shown {
        ctx,
        app,
        tell,
        wished,
        shapes: Vec::new(),
        window: egui::ViewportInfo::default(),
        commands: Vec::new(),
        copied: Vec::new(),
        frames: 0,
        next: Duration::ZERO,
    }
}

fn texts_of(shape: &egui::Shape) -> Vec<&egui::epaint::TextShape> {
    match shape {
        egui::Shape::Text(text) => vec![text],
        egui::Shape::Vec(shapes) => shapes.iter().flat_map(texts_of).collect(),
        _ => Vec::new(),
    }
}

impl Shown {
    /// One frame with these events, a second after the one before. Gives whether another
    /// frame was asked for at once.
    fn frame(&mut self, events: Vec<Event>) -> bool {
        self.frames += 1;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 720.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(f64::from(self.frames)),
            events,
            viewports: std::iter::once((egui::ViewportId::ROOT, self.window.clone())).collect(),
            ..egui::RawInput::default()
        };
        let app = &mut self.app;
        let mut output = self.ctx.run_ui(input, |ui| app.frame(ui));
        // The fonts' texture, which a test gives to no display.
        output.textures_delta.clear();
        self.shapes = std::mem::take(&mut output.shapes);
        let commands = std::mem::take(&mut output.platform_output.commands);
        let copied = commands.into_iter().filter_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text),
            _ => None,
        });
        self.copied = copied.collect();
        let root = output.viewport_output.remove(&egui::ViewportId::ROOT);
        let root = root.map(|root| (root.repaint_delay, root.commands));
        (self.next, self.commands) = root.unwrap_or((Duration::MAX, Vec::new()));
        self.next.is_zero()
    }

    /// Frames with no events, until one asks for no other: the first ones lay out what is
    /// set from the right, and give the keyboard to a field.
    fn settle(&mut self) -> TestResult {
        for _ in 0..10 {
            if !self.frame(Vec::new()) {
                return Ok(());
            }
        }
        Err("ten frames, and each asked for another".into())
    }

    /// Every text that the last frame drew.
    fn drawn(&self) -> String {
        let shapes = self.shapes.iter();
        let texts = shapes.flat_map(|shape| texts_of(&shape.shape));
        let texts: Vec<&str> = texts.map(|text| text.galley.text()).collect();
        texts.join("\n")
    }

    /// The middle of the text `wanted`, as the last frame drew it.
    fn place_of(&self, wanted: &str) -> Result<egui::Pos2, String> {
        let shapes = self.shapes.iter();
        let mut texts = shapes.flat_map(|shape| texts_of(&shape.shape));
        let text = texts.find(|text| text.galley.text() == wanted);
        let text = text.ok_or(format!("{wanted} is not drawn:\n{}", self.drawn()))?;
        Ok(text.visual_bounding_rect().center())
    }

    /// What the window has wished for since this was last asked.
    fn wished(&self) -> Vec<Wish> {
        self.wished.try_iter().collect()
    }

    /// An engine for the folder `made up` answers, with a list of three rows that a key
    /// asked for, as the thread would tell it.
    fn with_rows(&mut self) -> TestResult {
        self.app.send(Message::RootChanged("made up".into()));
        self.app.send(Message::Start);
        let engine = Engine {
            root: "made up".into(),
            whose: Whose::Served,
            note: None,
            version: None,
            protocol: None,
        };
        let of = self.app.model.engine.start;
        self.tell.send((of, News::Engine(engine)))?;
        self.tell.send((of, News::List(list_of("", 3, 3)?)))?;
        Ok(())
    }
}

/// A key pressed and let go.
fn key(key: Key) -> Vec<Event> {
    let event = |pressed| Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    vec![event(true), event(false)]
}

/// A click of the first button at `pos`.
fn click(pos: egui::Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    vec![Event::PointerMoved(pos), button(true), button(false)]
}

/// The views draw before the update runs: what a click did is on the screen one frame
/// later, and that frame is asked for.
#[test]
fn a_click_is_seen_in_the_frame_after_it() -> TestResult {
    let mut shown = shown();
    shown.settle()?;
    let only_in_the_panel = "No search was asked by a key yet.";
    assert!(!shown.drawn().contains(only_in_the_panel));

    let index = shown.place_of("Index")?;
    let asks_again = shown.frame(click(index));
    assert!(asks_again, "no frame was asked for after the click");
    assert!(shown.app.model.screen.is_panel_open);
    assert!(!shown.drawn().contains(only_in_the_panel));
    assert!(shown.wished().contains(&Wish::Problems(PROBLEMS_NAMED)));

    shown.frame(Vec::new());
    assert!(shown.drawn().contains(only_in_the_panel));
    Ok(())
}

/// What a frame owes the update: the news, that it began and was drawn, what the list
/// drew, the keys, and what was typed.
#[test]
fn a_frame_tells_the_update_the_news_the_keys_and_what_was_drawn() -> TestResult {
    let mut shown = shown();
    shown.with_rows()?;
    let asks_again = shown.frame(Vec::new());
    assert_eq!(shown.app.model.engine.phase, Phase::Running);
    assert!(shown.drawn().contains("f00000"), "{}", shown.drawn());

    // The list was drawn for the first time: the next frame is asked for, and says that
    // its rows were on the screen.
    let to_screen = |shown: &Shown| {
        let last = shown.app.model.results.figures.last();
        last.and_then(|timing| timing.to_screen)
    };
    assert!(asks_again && to_screen(&shown).is_none());
    shown.frame(Vec::new());
    assert!(to_screen(&shown).is_some());

    // The list said what it drew: its wish to begin at the top is over.
    let results = &shown.app.model.results;
    assert_eq!(results.scroll, Scroll::default());
    assert_eq!(results.in_view, Some((1, Some(2))));

    // With no row picked a step picks the first; two more go two rows down.
    shown.frame(key(Key::ArrowDown));
    assert_eq!(shown.app.model.results.picked, Some(0));
    let down_twice = [key(Key::ArrowDown), key(Key::ArrowDown)].concat();
    shown.frame(down_twice);
    assert_eq!(shown.app.model.results.picked, Some(2));

    // A list that no key asked for: only the list's own message asks for the frame after.
    shown.settle()?;
    let mut renewed = list_of("", 3, 3)?;
    (renewed.serial, renewed.cause) = (2, Cause::Renewed);
    let of = shown.app.model.engine.start;
    shown.tell.send((of, News::List(renewed)))?;
    assert!(
        shown.frame(Vec::new()),
        "the views spoke and no frame was asked for"
    );
    // Every frame that egui is asked for at once it follows with one more of its own.
    shown.frame(Vec::new());
    assert!(!shown.frame(Vec::new()), "a quiet frame asked for another");

    // The keyboard is the search box's, and what is typed is asked for as of this frame.
    shown.wished();
    let before = Instant::now();
    shown.frame(vec![Event::Text("r".into())]);
    assert_eq!(shown.app.model.search.text, "r");
    let searches = |wish: &Wish| matches!(wish, Wish::Search(asked) if asked.text == "r" && asked.at >= before);
    assert!(shown.wished().iter().any(searches));
    Ok(())
}

/// The key for copying goes by the selection of the frame it is pressed in, also when
/// another key of the same frame makes that selection or ends it: what is copied last is
/// what the person sees selected, and the note says what was copied.
#[test]
fn ctrl_c_goes_by_the_selection_of_its_own_frame() -> TestResult {
    let mut shown = shown();
    shown.with_rows()?;
    shown.frame(Vec::new());
    shown.frame(vec![Event::Text("r".into())]);
    shown.frame(key(Key::ArrowDown));
    assert_eq!(shown.app.model.results.picked, Some(0));
    shown.settle()?;

    let select_all = Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    shown.frame(vec![select_all, Event::Copy]);
    assert_eq!(shown.copied, ["r"]);
    assert_eq!(shown.app.model.screen.note, None);

    // The step to the right ends the selection: the key is the list's again.
    let row = Path::new("made up").join("f00000");
    shown.frame([key(Key::ArrowRight), vec![Event::Copy]].concat());
    assert_eq!(shown.copied, [row.to_string_lossy()]);
    let note = shown.app.model.screen.note.as_ref();
    assert!(note.is_some_and(|(said, _)| said.starts_with("Copied ")));
    Ok(())
}

/// While a folder is being typed, the keys are that field's: Enter there starts an engine.
#[test]
fn enter_in_the_field_of_a_folder_starts_an_engine_for_it() -> TestResult {
    let mut shown = shown();
    shown.settle()?;
    shown.frame(vec![Event::Text("made up".into())]);
    assert_eq!(shown.app.model.search.root_text, "made up");
    assert_eq!(shown.app.model.engine.phase, Phase::Asking);

    shown.frame(key(Key::Enter));
    assert_eq!(shown.app.model.engine.phase, Phase::Connecting);
    let starts =
        |wish: &Wish| matches!(wish, Wish::Start(_, start) if start.root.ends_with("made up"));
    assert!(shown.wished().iter().any(starts));
    Ok(())
}

/// A note is taken away when its time is over, though nobody touches the window. The frame
/// of the key asks for another at once, for which egui forgets what is asked for later: so
/// every frame asks for the one that ends the note, and it is the last request that stays.
#[test]
fn a_note_has_the_frame_that_ends_it() -> TestResult {
    let mut shown = shown();
    shown.with_rows()?;
    shown.frame(key(Key::ArrowDown));
    shown.settle()?;
    assert!(shown.next > Duration::from_secs(60), "{:?}", shown.next);

    shown.frame(vec![Event::Copy]);
    shown.settle()?;
    assert!(shown.app.model.screen.note.is_some());
    let after = NOTE_STAYS + Duration::from_millis(50);
    assert!(shown.next <= after, "{:?}", shown.next);

    // With its time over, nothing more is asked for.
    let long_ago = Instant::now().checked_sub(after);
    let long_ago = long_ago.ok_or("this machine has run for under three seconds")?;
    shown.app.model.screen.note = Some(("Copied".into(), long_ago));
    shown.settle()?;
    assert!(shown.next > Duration::from_secs(60), "{:?}", shown.next);
    Ok(())
}

/// What was chosen is there at the next start, and the window where it was. Both windows
/// have a file of the test's own. Neither starts an engine: what the first wishes for
/// reaches nobody, and the second looks for the folder that the first has kept, which is not
/// there.
#[test]
fn a_second_start_shows_the_window_as_it_was_left() -> TestResult {
    let folder = Folder::new("second-start")?;
    let file = folder.0.join("settings.json");
    let args = || Args {
        settings: Some(file.clone()),
        ..Args::default()
    };
    let mut first = shown_with(settings::of(&args()));
    let at = |x, y| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(900.0, 500.0));
    first.window.outer_rect = Some(at(40.0, 20.0));
    first.window.inner_rect = Some(at(40.0, 20.0));
    first.window.native_pixels_per_point = Some(1.5);
    first.with_rows()?;
    first.app.send(Message::ViewToggled);
    first.app.send(Message::ColumnChosen(By::Size));
    first.app.send(Message::NameShare(0.25));
    first.app.send(Message::PanelToggled);
    // Written by the frame that shows it, and what came after it at the end.
    first.frame(Vec::new());
    let written = settings::of(&args()).kept;
    assert!(written.is_tidy && written.is_panel_open);
    first.app.send(Message::NameShare(0.375));
    egui_cpu::App::on_exit(&mut first.app, &first.ctx);

    let mut second = shown_with(settings::of(&args()));
    // Made by the system wherever it likes, and brought back to the same pixels.
    second.window.outer_rect = Some(at(0.0, 0.0));
    second.window.inner_rect = Some(at(0.0, 0.0));
    second.frame(Vec::new());
    let moved = egui::ViewportCommand::OuterPosition(egui::pos2(60.0, 30.0));
    assert!(second.commands.contains(&moved), "{:?}", second.commands);
    let place = |shown: &Shown| shown.app.model.settings.kept.place;
    assert_eq!(place(&second), place(&first));
    second.frame(Vec::new());
    assert!(!second.commands.contains(&moved), "moved twice");
    let (was, is) = (&first.app.model, &second.app.model);
    let chosen = |search: &Search| (search.view, search.order, search.connect);
    assert_eq!(chosen(&is.search), chosen(&was.search));
    let whole = std::path::absolute("made up")?;
    assert_eq!(is.search.root_text, whole.to_string_lossy());
    assert_eq!(is.screen.name_share, 0.375);
    assert!(is.screen.is_panel_open);
    assert_eq!(is.engine.phase, Phase::Connecting);
    Ok(())
}

/// The window has come back: the whole text of the box is selected, so that the next letter
/// takes its place, and only the first one does.
#[test]
fn a_window_that_comes_back_has_its_text_selected() -> TestResult {
    let mut shown = shown();
    shown.with_rows()?;
    shown.settle()?;
    shown.frame(vec![Event::Text("old".into())]);
    shown.settle()?;
    shown.app.send(Message::Tray(Told::Show));
    shown.settle()?;
    assert!(shown.app.model.screen.box_selects);
    shown.frame(vec![Event::Text("n".into())]);
    shown.frame(vec![Event::Text("ew".into())]);
    assert_eq!(shown.app.model.search.text, "new");
    Ok(())
}

/// As if the act of this frame had taken three seconds, which is longer than a note stays:
/// a look at a file in a folder of a machine that is gone can take as long.
fn a_frame_that_began_three_seconds_ago(app: &mut App) -> TestResult {
    let ago = Instant::now().checked_sub(Duration::from_secs(3));
    app.frame_began = ago.ok_or("this machine has run for under three seconds")?;
    Ok(())
}

/// Enter on a row that cannot be opened says so, and the note stays its time from when
/// that is known, not from the beginning of the frame that tried.
#[test]
fn what_could_not_be_opened_is_said_from_when_that_is_known() -> TestResult {
    let mut shown = shown();
    a_frame_that_began_three_seconds_ago(&mut shown.app)?;
    let gone = Path::new("a made-up folder that is not there").join("made-up.txt");
    shown.app.carry_out(Effect::Open(gone));
    shown.frame(Vec::new());
    shown.frame(Vec::new());
    assert!(shown.drawn().contains("Not opened: "), "{}", shown.drawn());
    Ok(())
}

/// The same of a picture: the note of what became of it counts from after the writing.
#[test]
fn what_became_of_a_picture_is_said_from_when_that_is_known() -> TestResult {
    let mut shown = shown();
    let script = Player::new(&shown.ctx, Vec::new());
    let file = Path::new("a made-up folder that is not there").join("made-up.png");
    let image = Arc::new(egui::ColorImage::filled([2, 2], egui::Color32::BLACK));
    script.came((file, image));
    shown.app.script = Some(script);
    a_frame_that_began_three_seconds_ago(&mut shown.app)?;
    let app = &mut shown.app;
    let mut output = shown.ctx.run_ui(egui::RawInput::default(), |ui| {
        let keys = app.hear(ui);
        assert!(keys.is_empty());
    });
    output.textures_delta.clear();
    shown.frame(Vec::new());
    shown.frame(Vec::new());
    assert!(shown.drawn().contains("No picture "), "{}", shown.drawn());
    Ok(())
}

/// The toolkit's own zoom (Ctrl and plus) makes every point larger, and the system's word
/// of where the window is comes in such points: what is kept is without it.
#[test]
fn where_the_window_is_is_kept_without_the_zoom() {
    let mut shown = shown();
    shown.ctx.set_zoom_factor(1.5);
    let zoomed = egui::Rect::from_min_size(egui::pos2(200.0, 100.0), egui::vec2(600.0, 400.0));
    (shown.window.outer_rect, shown.window.inner_rect) = (Some(zoomed), Some(zoomed));
    shown.frame(Vec::new());
    shown.frame(Vec::new());
    let place = shown.app.model.settings.kept.place;
    let kept = place.map(|place| (place.at, place.size));
    assert_eq!(kept, Some((Some((300.0, 150.0)), (900.0, 600.0))));
}

/// Started with `--background`, and the shell takes no icon.
#[test]
fn a_window_started_away_is_shown_when_there_is_no_icon() {
    let args = Args {
        background: true,
        root: Some("a made-up folder that is not there".into()),
        ..Args::default()
    };
    let mut shown = shown_by(args, Opened::default());
    // All that Windows says of a hidden window.
    shown.window.focused = Some(false);
    shown.frame(Vec::new());
    assert_eq!(shown.app.model.screen.attention, Attention::Hidden);
    shown
        .app
        .send(Message::Tray(Told::NotThere("made up".into())));
    shown.frame(Vec::new());
    let shows = egui::ViewportCommand::Visible(true);
    assert!(shown.commands.contains(&shows), "{:?}", shown.commands);
    assert_eq!(shown.app.model.screen.attention, Attention::Background);
}

/// What the second reader of chunk 2 ran: the rows that were loaded come back to a window
/// that is away, with the first change of the index.
#[test]
fn a_window_that_is_away_holds_the_first_page_though_the_index_changes() -> TestResult {
    let mut shown = shown();
    (shown.app.wishes, shown.app.news) = of_a_busy_index(50 * FIRST_ROWS)?;
    shown.app.send(Message::RootChanged("made up".into()));
    shown.app.send(Message::Start);
    shown.app.send(Message::Tray(Told::IsThere));
    let held = |shown: &Shown| {
        let list = shown.app.model.results.list.as_ref();
        list.map_or(0, |list| list.listing.len())
    };
    let began = Instant::now();
    let mut more = false;
    while held(&shown) <= FIRST_ROWS {
        assert!(began.elapsed() < Duration::from_secs(20), "no more rows");
        if held(&shown) == FIRST_ROWS && !more {
            more = true;
            shown.app.send(Message::MoreWished);
        }
        shown.frame(Vec::new());
    }
    shown.app.send(Message::Escape);
    shown.window.focused = Some(false);
    let events = |shown: &Shown| {
        let seen = shown.app.model.engine.seen.as_ref();
        seen.map_or(0, |seen| seen.report.events())
    };
    let before = events(&shown);
    while events(&shown) < before + 20 {
        assert!(began.elapsed() < Duration::from_secs(40), "no status");
        shown.frame(Vec::new());
        assert_eq!(held(&shown), FIRST_ROWS);
    }
    Ok(())
}

/// A file that did open puts the window away, as the update's own test has it. Here no
/// file is opened: a program of this machine would come up.
#[test]
fn a_file_that_did_not_open_keeps_the_window_and_says_why() {
    let mut shown = shown();
    shown.app.send(Message::Tray(Told::IsThere));
    assert!(shown.app.model.settings.kept.leaves_after_opening);
    let gone = Path::new("a made-up folder that is not there").join("made-up.txt");
    shown.app.carry_out(Effect::Open(gone));
    shown.frame(Vec::new());
    let hides = egui::ViewportCommand::Visible(false);
    assert!(!shown.commands.contains(&hides), "{:?}", shown.commands);
    assert!(!shown.app.model.screen.presence.is_away);
    let note = shown.app.model.screen.note.as_ref();
    assert!(note.is_some_and(|(said, _)| said.starts_with("Not opened: ")));
}

/// The cross of the window, as the system hands it over, where the icon is there.
#[test]
fn closing_with_the_icon_there_hides_the_window_and_does_not_end_it() {
    use egui::ViewportCommand::{CancelClose, Visible};
    let mut shown = shown();
    shown.app.send(Message::Tray(Told::IsThere));
    shown.app.send(Message::StaysInTray(true));
    shown.window.events = vec![egui::ViewportEvent::Close];
    shown.frame(Vec::new());
    for command in [CancelClose, Visible(false)] {
        assert!(shown.commands.contains(&command), "{:?}", shown.commands);
    }
    // With the switch off it ends, as without an icon.
    shown.app.send(Message::Tray(Told::Show));
    shown.app.send(Message::StaysInTray(false));
    shown.frame(Vec::new());
    assert!(!shown.commands.contains(&CancelClose));
}

#[test]
fn a_key_that_another_program_holds_is_said_in_a_line_of_the_window() {
    let mut shown = shown();
    let line = "The key from anywhere (Ctrl+Alt+Space) is not to be had: made up";
    shown.frame(Vec::new());
    assert!(!shown.drawn().contains(line));
    shown.app.send(Message::Tray(Told::NoKey("made up".into())));
    shown.frame(Vec::new());
    assert!(shown.drawn().contains(line), "{}", shown.drawn());
}

/// A window whose settings are in `file`, as it starts.
fn with_settings_in(file: &Path) -> Shown {
    shown_with(settings::of(&Args {
        settings: Some(file.to_owned()),
        ..Args::default()
    }))
}

/// The fields that the file of the settings holds now.
fn fields_of(file: &Path) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(file)?)?)
}

/// The next frame, with the second over in which the file is left alone.
fn frame_a_second_later(shown: &mut Shown) {
    shown.app.model.settings.not_before = None;
    shown.frame(Vec::new());
}

/// The key from anywhere can be changed in the file only, and Kojast runs all day.
#[test]
fn a_change_made_by_hand_while_kojast_runs_is_still_there_after_the_next_write() -> TestResult {
    let folder = Folder::new("by-hand")?;
    let file = folder.0.join("settings.json");
    std::fs::write(&file, r#"{"key_from_anywhere": "Ctrl+Alt+Space"}"#)?;
    let mut shown = with_settings_in(&file);
    std::fs::write(&file, r#"{"key_from_anywhere": "Ctrl+Alt+K"}"#)?;
    // After the first write, and after one that follows it.
    for leaves in [false, true] {
        shown.app.send(Message::LeavesAfterOpening(leaves));
        frame_a_second_later(&mut shown);
        let now = fields_of(&file)?;
        assert_eq!(now["leaves_after_opening"], leaves, "it was not written");
        assert_eq!(now["key_from_anywhere"], "Ctrl+Alt+K", "the change is lost");
    }
    Ok(())
}

/// Somebody is in the middle of a change by hand, or made a slip in it.
#[test]
fn a_file_broken_by_hand_while_kojast_runs_is_left_as_it_is_and_said() -> TestResult {
    let folder = Folder::new("broken-by-hand")?;
    let file = folder.0.join("settings.json");
    std::fs::write(&file, "{}")?;
    let mut shown = with_settings_in(&file);
    let broken = r#"{"key_from_anywhere": "Ctrl+Alt+K","#;
    std::fs::write(&file, broken)?;
    shown.app.send(Message::LeavesAfterOpening(false));
    frame_a_second_later(&mut shown);
    assert_eq!(std::fs::read_to_string(&file)?, broken, "written over");
    shown.frame(Vec::new());
    let drawn = shown.drawn();
    assert!(
        drawn.contains("The settings could not be written"),
        "{drawn}"
    );

    // Put right by hand, it gets what was chosen meanwhile.
    std::fs::write(&file, r#"{"key_from_anywhere": "Ctrl+Alt+K"}"#)?;
    frame_a_second_later(&mut shown);
    let now = fields_of(&file)?;
    assert_eq!(now["key_from_anywhere"], "Ctrl+Alt+K");
    assert_eq!(now["leaves_after_opening"], false);
    assert_eq!(shown.app.model.settings.wrong, None);
    Ok(())
}

/// A field of a later version, or one whose name has a slip of the pen.
#[test]
fn a_field_the_window_does_not_know_is_still_there_after_a_write() -> TestResult {
    let folder = Folder::new("unknown-field")?;
    let file = folder.0.join("settings.json");
    std::fs::write(&file, r#"{"a later one": [1, {"two": null}]}"#)?;
    let mut shown = with_settings_in(&file);
    shown.app.send(Message::LeavesAfterOpening(false));
    shown.frame(Vec::new());
    let now = fields_of(&file)?;
    assert_eq!(now["leaves_after_opening"], false, "it was not written");
    assert_eq!(now["a later one"], serde_json::json!([1, {"two": null}]));
    Ok(())
}

/// As people have it who keep their settings in one place.
#[test]
#[cfg(unix)]
fn a_settings_file_that_is_a_link_stays_one_and_its_target_keeps_its_rights() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("link")?;
    let (file, target) = (folder.0.join("settings.json"), folder.0.join("kept.json"));
    std::fs::write(&target, "{}")?;
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600))?;
    std::os::unix::fs::symlink("kept.json", &file)?;
    let mut shown = with_settings_in(&file);
    shown.app.send(Message::LeavesAfterOpening(false));
    shown.frame(Vec::new());
    assert!(file.is_symlink(), "the link is a plain file now");
    assert_eq!(fields_of(&target)?["leaves_after_opening"], false);
    let rights = std::fs::metadata(&target)?.permissions().mode() & 0o777;
    assert_eq!(rights, 0o600, "{rights:o}");
    Ok(())
}

/// The place it leads to may be away for a while.
#[test]
#[cfg(unix)]
fn a_link_that_leads_nowhere_stays_and_is_said() -> TestResult {
    let folder = Folder::new("link-nowhere")?;
    let file = folder.0.join("settings.json");
    std::os::unix::fs::symlink("away/kept.json", &file)?;
    let mut shown = with_settings_in(&file);
    shown.app.send(Message::LeavesAfterOpening(false));
    shown.frame(Vec::new());
    assert!(file.is_symlink(), "the link is a plain file now");
    assert!(shown.app.model.settings.wrong.is_some());
    Ok(())
}

/// A window whose settings could not be written once: where their folder is to be stands a
/// file, which is taken away again.
fn after_a_failed_write(folder: &Folder) -> Result<(Shown, PathBuf), Box<dyn std::error::Error>> {
    let place = folder.0.join("Kojast");
    let file = place.join("settings.json");
    let mut shown = with_settings_in(&file);
    std::fs::write(&place, "")?;
    shown.app.send(Message::LeavesAfterOpening(false));
    shown.frame(Vec::new());
    let wrong = shown.app.model.settings.wrong.clone().unwrap_or_default();
    assert!(wrong.contains("could not be written"), "{wrong}");
    std::fs::remove_file(&place)?;
    Ok((shown, file))
}

#[test]
fn the_line_that_the_settings_were_not_written_goes_after_a_write_that_succeeds() -> TestResult {
    let folder = Folder::new("line-goes")?;
    let (mut shown, file) = after_a_failed_write(&folder)?;
    shown.app.send(Message::NameShare(0.25));
    frame_a_second_later(&mut shown);
    assert_eq!(fields_of(&file)?["name_share"], 0.25, "it was not written");
    shown.frame(Vec::new());
    let drawn = shown.drawn();
    assert!(!drawn.contains("could not be written"), "{drawn}");
    Ok(())
}

#[test]
fn a_change_whose_write_failed_is_tried_again_by_a_later_frame() -> TestResult {
    let folder = Folder::new("again")?;
    let (mut shown, file) = after_a_failed_write(&folder)?;
    frame_a_second_later(&mut shown);
    assert!(file.exists(), "it was not tried again");
    assert_eq!(fields_of(&file)?["leaves_after_opening"], false);
    Ok(())
}

#[test]
fn a_change_whose_write_failed_is_tried_again_at_the_end() -> TestResult {
    let folder = Folder::new("again-at-the-end")?;
    let (mut shown, file) = after_a_failed_write(&folder)?;
    egui_cpu::App::on_exit(&mut shown.app, &shown.ctx);
    assert!(file.exists(), "it was not tried again");
    assert_eq!(fields_of(&file)?["leaves_after_opening"], false);
    Ok(())
}

/// Nothing is owed to the file any more, so nothing would ever be written that ends the line.
#[test]
fn the_line_goes_when_the_change_that_was_not_written_is_taken_back() -> TestResult {
    let folder = Folder::new("taken-back")?;
    let (mut shown, _) = after_a_failed_write(&folder)?;
    shown.app.send(Message::LeavesAfterOpening(true));
    shown.frame(Vec::new());
    shown.frame(Vec::new());
    let drawn = shown.drawn();
    assert!(!drawn.contains("could not be written"), "{drawn}");
    Ok(())
}

/// That line is about a file which the window never writes, whatever is due.
#[test]
fn the_line_about_a_file_that_was_broken_at_the_start_stays() -> TestResult {
    let folder = Folder::new("broken-at-the-start")?;
    let file = folder.0.join("settings.json");
    std::fs::write(&file, "{")?;
    let mut shown = with_settings_in(&file);
    for leaves in [false, true] {
        shown.app.send(Message::LeavesAfterOpening(leaves));
        shown.frame(Vec::new());
    }
    shown.frame(Vec::new());
    assert!(
        shown.drawn().contains("are not understood"),
        "{}",
        shown.drawn()
    );
    Ok(())
}

/// The shell hands on the number that came with the news, and not the one of the start that
/// holds: a late list of the folder before is not drawn, and the new folder's is.
#[test]
fn a_late_list_of_the_folder_before_is_not_drawn() -> TestResult {
    let mut shown = shown();
    shown.with_rows()?;
    shown.frame(Vec::new());
    assert!(shown.drawn().contains("f00000"), "{}", shown.drawn());
    let before = shown.app.model.engine.start;
    shown
        .app
        .send(Message::RootChanged("another folder".into()));
    shown.app.send(Message::Start);

    shown.tell.send((before, News::List(list_of("", 3, 3)?)))?;
    shown.frame(Vec::new());
    assert!(shown.app.model.results.list.is_none());
    assert!(shown.app.model.results.waiting.since.is_some());
    assert!(!shown.drawn().contains("f00000"), "{}", shown.drawn());

    let now = shown.app.model.engine.start;
    shown.tell.send((now, News::List(list_of("", 3, 3)?)))?;
    shown.frame(Vec::new());
    assert!(shown.app.model.results.list.is_some());
    Ok(())
}
