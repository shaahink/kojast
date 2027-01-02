//! The tests of the thread: a worker on a thread of its own, with an engine that is a
//! thread too, made up or the library's own.

use super::link::{Answer, Asks, Connected, Lost, Whose};
use super::worker::Tempo;
use super::*;
use crate::args::Connect;
use crate::listing::By;
use crate::pace::{self, Change};
use crate::query::{FIRST_ROWS, MOST_ROWS};
use kojast::{Client, Question, Reply, State, Status};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::Duration;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// How long a test waits for a piece of news before it fails, naming itself.
const LIMIT: Duration = Duration::from_secs(20);

/// Asks as fast as a test wants its answers, and renews whenever something changed.
const FAST: Tempo = Tempo {
    status_every: |_, _| Duration::from_millis(20),
    renews: |change, _, _, _| change != Change::None,
};

/// Never asks by itself within the length of a test, after the first status.
const SLOW: Tempo = Tempo {
    status_every: |_, _| Duration::from_secs(3600),
    renews: |_, _, _, _| false,
};

fn start() -> Start {
    Start {
        root: "made up".into(),
        program: "kojast".into(),
        connect: Connect::Own,
    }
}

fn asked(text: &str, order: Order) -> Asked {
    Asked {
        text: text.into(),
        view: View::All,
        order,
        at: Instant::now(),
    }
}

/// A thread with a worker on it, to send wishes to and take news from.
struct Window {
    wishes: Sender<Wish>,
    news: Receiver<(u64, News)>,
    name: &'static str,
}

impl Window {
    /// `wishes` are there before the worker looks for the first time.
    fn open(
        name: &'static str,
        tempo: Tempo,
        wishes: Vec<Wish>,
        mut connect: impl FnMut(&Start) -> Result<Connected, String> + Send + 'static,
    ) -> Result<Self, std::io::Error> {
        Self::open_that_waits(name, tempo, wishes, move |start, _| connect(start))
    }

    /// The same, where `connect` can say that it waits for an engine on its way.
    fn open_that_waits(
        name: &'static str,
        tempo: Tempo,
        wishes: Vec<Wish>,
        connect: impl FnMut(&Start, &dyn Fn(bool)) -> Result<Connected, String> + Send + 'static,
    ) -> Result<Self, std::io::Error> {
        Self::open_with(name, tempo, wishes, Stopper::default(), connect)
    }

    /// The same with a stopper that the test holds too.
    fn open_with(
        name: &'static str,
        tempo: Tempo,
        wishes: Vec<Wish>,
        stopper: Stopper,
        connect: impl FnMut(&Start, &dyn Fn(bool)) -> Result<Connected, String> + Send + 'static,
    ) -> Result<Self, std::io::Error> {
        let connect = std::cell::RefCell::new(connect);
        let (wish, taken) = channel();
        let (tell, news) = channel();
        for first in wishes {
            // Dropped: nothing. The other end is held below.
            drop(wish.send(first));
        }
        let worker = Worker {
            wishes: taken,
            news: tell,
            wake: Box::new(|| {}),
            connect: move |start: &Start, waits: &dyn Fn(bool)| connect.borrow_mut()(start, waits),
            roots: Box::new(|| vec!["made up".into()]),
            stopper,
            tempo,
            log: Arc::default(),
            number: 0,
        };
        thread::Builder::new().spawn(move || worker.run())?;
        Ok(Window {
            wishes: wish,
            news,
            name,
        })
    }

    fn wish(&self, wish: Wish) -> TestResult {
        Ok(self.wishes.send(wish).map_err(|_| "the worker has ended")?)
    }

    /// The first piece of news that `pick` takes, passing over the others.
    fn next<T>(&self, mut pick: impl FnMut(News) -> Option<T>) -> Result<T, String> {
        self.next_of(|_, news| pick(news))
    }

    /// The same, where `pick` is given the number of the start as well.
    fn next_of<T>(&self, mut pick: impl FnMut(u64, News) -> Option<T>) -> Result<T, String> {
        let until = Instant::now() + LIMIT;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let news = self.news.recv_timeout(left);
            let (of, news) =
                news.map_err(|e| format!("{}: no such news in {LIMIT:?}: {e}", self.name))?;
            if let Some(found) = pick(of, news) {
                return Ok(found);
            }
        }
    }

    fn list(&self) -> Result<Box<List>, String> {
        self.next(|news| match news {
            News::List(list) => Some(list),
            _ => None,
        })
    }

    fn status(&self) -> Result<Box<Seen>, String> {
        self.next(|news| match news {
            News::Status(seen) => Some(seen),
            _ => None,
        })
    }
}

/// That another window's engine is waited for is told while it is, with the number of the
/// start: the window can say so, and drop it if it wants another folder by then.
#[test]
fn a_wait_for_an_engine_on_its_way_is_told_before_its_end() -> TestResult {
    let (go_on, waits) = channel::<()>();
    let start = Start {
        root: "made up".into(),
        program: "kojast".into(),
        connect: Connect::Auto,
    };
    let wishes = vec![Wish::Start(7, start)];
    let window = Window::open_that_waits("waits", SLOW, wishes, move |_, says| {
        says(true);
        // Dropped: the error that the test has ended.
        _ = waits.recv();
        Err("none".into())
    })?;
    let told = window.next_of(|of, news| matches!(news, News::Waits(true)).then_some(of))?;
    assert_eq!(told, 7);
    go_on.send(())?;
    window.next(|news| matches!(news, News::NoEngine(_)).then_some(()))?;
    Ok(())
}

/// A way to an engine that takes as long to let go of as the test wants.
struct Lingers {
    goes: Sender<()>,
    until: Receiver<()>,
}

impl Asks for Lingers {
    fn search(&mut self, _: &Question) -> Result<Answer<Reply>, Lost> {
        Err(Lost::NotNow("made up".into()))
    }

    fn status(&mut self, _: usize) -> Result<Answer<Report>, Lost> {
        Err(Lost::NotNow("made up".into()))
    }

    fn usage(&self) -> Option<Usage> {
        None
    }
}

impl Drop for Lingers {
    fn drop(&mut self) {
        // Dropped, both: the errors that the test has ended.
        _ = self.goes.send(());
        _ = self.until.recv();
    }
}

/// A third folder is chosen while the engine of the first is let go of for the second. The
/// window does not wait for that (issue 228, point 2), so its stop comes before the look for
/// the second begins: that look is called off nevertheless.
#[test]
fn a_look_is_called_off_also_before_the_engine_before_has_ended() -> TestResult {
    let (goes, is_let_go) = channel();
    let (go_on, until) = channel();
    let (tells, told) = channel();
    let stopper = Stopper::default();
    let (asked, mut first) = (stopper.clone(), Some(Lingers { goes, until }));
    let (lines, _) = channel();
    let wishes = vec![Wish::Start(1, start())];
    let window = Window::open_with("lingers", SLOW, wishes, stopper.clone(), move |_, _| {
        let mut connected = fake(|_| None, lines.clone())?;
        match first.take() {
            Some(lingers) => connected.link = Box::new(lingers),
            // Dropped: the error that the test has ended.
            None => _ = tells.send(asked.is_called_off()),
        }
        Ok(connected)
    })?;
    window.next(|news| matches!(news, News::Engine(_)).then_some(()))?;
    // As the window does it before each start.
    stopper.stop();
    window.wish(Wish::Start(2, start()))?;
    is_let_go.recv_timeout(LIMIT)?;
    stopper.stop();
    go_on.send(())?;
    assert!(told.recv_timeout(LIMIT)?, "the second is still looked for");
    Ok(())
}

const NONE: &str = r#"{"count":0,"first":[]}"#;

/// The head that every answer of a live, complete engine has.
fn trust() -> String {
    format!(
        r#""status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{NONE}"#
    )
}

fn status_line(events: u64) -> String {
    format!(
        r#"{{{},"refused_folders":{NONE},"failed_entries":{NONE},"entries":9,"marker":null,"events":{events},"lost":0}}"#,
        trust()
    )
}

/// An answer with `rows` made-up rows of `total`, by path: `f00000` and so on, each
/// older and smaller than the one before.
fn found_line(rows: usize, total: usize, limit: usize) -> String {
    let row = |at: usize| {
        let (size, modified) = (rows - at, 1000 - at as i64);
        format!(r#"{{"path":"f{at:05}","kind":"file","size":{size},"modified":{modified}}}"#)
    };
    let results: Vec<String> = (0..rows).map(row).collect();
    format!(
        r#"{{{},"root":"made up","taken_at":9,"age_seconds":0,"refused_folders":{NONE},"failed_entries":{NONE},"total":{total},"truncated":{},"limit":{limit},"view":"all","hidden":0,"results":[{}]}}"#,
        trust(),
        rows < total,
        results.join(",")
    )
}

/// The limit of a search line.
fn limit_of(line: &str) -> usize {
    let value: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
    value["limit"].as_u64().unwrap_or(0) as usize
}

/// What an engine that is made up answers to a line.
type Replies = Box<dyn FnMut(&str) -> Option<String> + Send>;

/// An engine that is made up: it answers each question with what `reply` makes of its line,
/// and ends when that is `None`. Every line it was asked goes to `lines`. What it answers is
/// read as the library reads it, and what cannot be read is no answer.
struct Fake {
    reply: Replies,
    lines: Sender<String>,
}

impl Fake {
    fn answer<T: DeserializeOwned>(&mut self, question: &Value) -> Result<Answer<T>, Lost> {
        let line = question.to_string();
        // Dropped: nothing. A test that does not read them has let go.
        drop(self.lines.send(line.clone()));
        let ended = || Lost::Ended("The engine ended: its output ended.".into());
        let answer = (self.reply)(&line).ok_or_else(ended)?;
        let came = Instant::now();
        let not_now = |e: serde_json::Error| Lost::NotNow(e.to_string());
        let said: Value = serde_json::from_str(&answer).map_err(not_now)?;
        if let Some(why) = said["error"].as_str() {
            let code = match said["code"].as_str() {
                Some("too_large") => Some(Code::TooLarge),
                Some("busy") => Some(Code::Busy),
                Some("unsupported") => Some(Code::Unsupported),
                _ => None,
            };
            let why = why.into();
            return Err(Lost::Refused(Refusal { why, code }));
        }
        let holds = serde_json::from_str(&answer).map_err(not_now)?;
        let bytes = answer.len();
        Ok(Answer { holds, bytes, came })
    }
}

impl Asks for Fake {
    fn search(&mut self, question: &Question) -> Result<Answer<Reply>, Lost> {
        let asked = question.query();
        self.answer(&json!({
            "search": asked.text, "limit": asked.limit, "view": asked.view,
            "sort": asked.sort, "problems": asked.problems,
        }))
    }

    fn status(&mut self, problems: usize) -> Result<Answer<Report>, Lost> {
        self.answer(&json!({"status": true, "problems": problems}))
    }

    fn usage(&self) -> Option<Usage> {
        None
    }
}

fn fake(
    reply: impl FnMut(&str) -> Option<String> + Send + 'static,
    lines: Sender<String>,
) -> Result<Connected, String> {
    let reply = Box::new(reply);
    Ok(Connected {
        link: Box::new(Fake { reply, lines }),
        engine: Engine {
            root: "made up".into(),
            whose: Whose::Served,
            note: None,
            version: None,
            protocol: None,
        },
    })
}

/// Answers `status`, and a search with as many rows as its limit allows of `total`.
fn plain(total: usize) -> impl FnMut(&str) -> Option<String> + Send + 'static {
    move |line| {
        Some(match line.contains("\"search\"") {
            true => found_line(limit_of(line).min(total), total, limit_of(line)),
            false => status_line(0),
        })
    }
}

/// The head of an answer made during the first scan.
fn scanning() -> String {
    format!(
        r#""status":"partial","state":"scanning","reasons":["scanning"],"pending":7,"unwatched_folders":{NONE}"#
    )
}

/// A folder of its own for one test, removed when the test is over.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> std::io::Result<Self> {
        let path =
            std::env::temp_dir().join(format!("kojast-desktop-{name}-{}", std::process::id()));
        // Dropped: the error that there is none, left over from a run before.
        drop(std::fs::remove_dir_all(&path));
        std::fs::create_dir_all(&path)?;
        // The library serves only in a folder that nobody else can enter.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(Folder(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Dropped: the error. A folder that stays is in the system's place for such.
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// The library's engine, asked over its channel as the window asks every engine.
#[test]
fn a_real_engine_answers_the_windows_questions() -> TestResult {
    let folder = Folder::new("real")?;
    let (root, service) = (folder.0.join("root"), folder.0.join("s"));
    for file in [
        "alpha.txt",
        "Beta Report.txt",
        "sub/gamma report.rs",
        "node_modules/delta.js",
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        std::fs::write(path, file)?;
    }
    let wishes = vec![Wish::Start(
        1,
        Start {
            root: root.clone(),
            ..start()
        },
    )];
    let window = Window::open("real", FAST, wishes, move |start| {
        serves(&start.root, &service, kojast::Bounds::default())
    })?;
    let engine = window.next(|news| match news {
        News::Engine(engine) => Some(engine),
        _ => None,
    })?;
    assert_eq!(engine.root, std::path::absolute(&root)?);
    // The library is built from the same sources as the window, and says so.
    assert_eq!(engine.version.as_deref(), Some(crate::VERSION));
    assert_eq!(engine.protocol, Some(kojast::PROTOCOL));
    // The six entries are there once the engine is live.
    let seen = window.next(|news| match news {
        News::Status(seen) if seen.report.trust().state == State::Live => Some(seen),
        _ => None,
    })?;
    assert_eq!(seen.report.entries(), 6);
    assert_eq!(seen.report.version(), Some(crate::VERSION));
    assert_eq!(seen.report.protocol(), Some(kojast::PROTOCOL));
    assert_eq!(seen.report.trust().status, Status::Complete);
    assert!(seen.report.scan_ms().is_some());
    assert!(seen.window.is_some_and(|usage| usage.resident > 0));
    the_searches_are_answered(&window, &root)
}

/// The second half of the test above: four searches of the real engine's tree.
fn the_searches_are_answered(window: &Window, root: &Path) -> TestResult {
    let names = |list: &List| -> Vec<String> {
        let rows = (0..list.listing.len()).filter_map(|at| list.listing.row(at));
        rows.map(|row| crate::format::parts(&row.path).0).collect()
    };
    // Words in any order and any case; the rows by path.
    window.wish(Wish::Search(asked("REPORT", Order::USUAL)))?;
    let list = window.next(|news| match news {
        News::List(list) if list.asked.text == "REPORT" => Some(list),
        _ => None,
    })?;
    assert_eq!(names(&list), ["Beta Report.txt", "gamma report.rs"]);
    assert_eq!((list.total, list.hidden, list.order), (2, 0, Order::USUAL));
    assert_eq!(list.source.taken.root, std::path::absolute(root)?);
    assert_eq!(list.source.state, State::Live);

    // A phrase.
    window.wish(Wish::Search(asked("\"a rep\"", Order::USUAL)))?;
    let list = window.next(|news| match news {
        News::List(list) if list.asked.text == "\"a rep\"" => Some(list),
        _ => None,
    })?;
    assert_eq!(names(&list), ["Beta Report.txt", "gamma report.rs"]);

    // The tidy view hides the folder of packages and what is in it, and counts both.
    let tidy = Asked {
        view: View::Tidy,
        ..asked(
            "",
            Order {
                by: By::Name,
                descending: true,
            },
        )
    };
    window.wish(Wish::Search(tidy))?;
    let list = window.next(|news| match news {
        News::List(list) if list.asked.view == View::Tidy => Some(list),
        _ => None,
    })?;
    assert_eq!((list.total, list.hidden), (4, 2));
    assert_eq!(
        names(&list),
        ["sub", "gamma report.rs", "Beta Report.txt", "alpha.txt"]
    );

    // By size it is the engine that orders.
    window.wish(Wish::Search(asked(
        "a",
        Order {
            by: By::Size,
            descending: true,
        },
    )))?;
    let list = window.next(|news| match news {
        News::List(list) if list.asked.text == "a" => Some(list),
        _ => None,
    })?;
    assert_eq!(
        names(&list),
        [
            "delta.js",
            "gamma report.rs",
            "Beta Report.txt",
            "alpha.txt"
        ]
    );
    Ok(())
}

#[test]
fn of_several_searches_only_the_newest_is_asked() -> TestResult {
    let (lines, asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("r", Order::USUAL)),
        Wish::Search(asked("re", Order::USUAL)),
        Wish::Search(asked("rep", Order::USUAL)),
    ];
    let mut lines = Some(lines);
    let window = Window::open("newest", SLOW, wishes, move |_| {
        fake(plain(3), lines.take().ok_or("started twice")?)
    })?;
    let list = window.list()?;
    assert_eq!(
        (list.asked.text.as_str(), list.cause),
        ("rep", Cause::Again)
    );
    assert_eq!(
        (list.listing.len(), list.total, list.limit),
        (3, 3, FIRST_ROWS)
    );
    let searches: Vec<String> = asked_lines
        .try_iter()
        .filter(|line| line.contains("search"))
        .collect();
    assert_eq!(
        searches,
        [r#"{"limit":200,"problems":1,"search":"rep","sort":"path","view":"all"}"#]
    );
    Ok(())
}

/// All that is told of an engine carries the number that its start was wished for with, and
/// so does that there was none.
#[test]
fn news_carries_the_number_of_the_start_it_is_of() -> TestResult {
    let (lines, _asked_lines) = channel();
    let mut started = 0;
    let wishes = vec![
        Wish::Start(7, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open("numbered", SLOW, wishes, move |_| {
        started += 1;
        match started {
            3 => Err("made up".into()),
            _ => fake(plain(3), lines.clone()),
        }
    })?;
    // The engine, its status and its list, in this order.
    let told = |window: &Window| -> Result<Vec<u64>, String> {
        (0..3).map(|_| window.next_of(|of, _| Some(of))).collect()
    };
    assert_eq!(told(&window)?, [7, 7, 7]);
    window.wish(Wish::Start(8, start()))?;
    assert_eq!(told(&window)?, [8, 8, 8]);
    window.wish(Wish::Start(9, start()))?;
    let none = window.next_of(|of, news| matches!(news, News::NoEngine(_)).then_some(of))?;
    assert_eq!(none, 9);
    Ok(())
}

/// Whether a piece of news is the one that a test waits for.
type IsIt = fn(&News) -> bool;

/// Each other kind of news that an engine gives carries its number too, its end among them:
/// with another number the window would not hear of it.
#[test]
fn what_an_engine_did_not_answer_and_its_end_carry_its_number() -> TestResult {
    let (lines, _asked_lines) = channel();
    let reply = |line: &str| match line {
        _ if line.contains("ends") => None,
        _ if line.contains("refused") => Some(r#"{"error":"made up"}"#.into()),
        _ if line.contains("unread") => Some("no answer".into()),
        _ if limit_of(line) > FIRST_ROWS => {
            Some(r#"{"error":"made up","code":"too_large"}"#.into())
        }
        _ => plain(1000)(line),
    };
    let wishes = vec![
        Wish::Start(5, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open("other kinds", SLOW, wishes, move |_| {
        fake(reply, lines.clone())
    })?;
    window.list()?;
    let search = |text: &str| Wish::Search(asked(text, Order::USUAL));
    let kinds: [(Wish, IsIt); 4] = [
        (Wish::More, |news| matches!(news, News::NoMore(_))),
        (search("refused"), |news| matches!(news, News::Refused(..))),
        (search("unread"), |news| {
            matches!(news, News::Unanswered(..))
        }),
        (search("ends"), |news| matches!(news, News::Ended(_))),
    ];
    for (wish, is_it) in kinds {
        window.wish(wish)?;
        assert_eq!(window.next_of(|of, news| is_it(&news).then_some(of))?, 5);
    }
    Ok(())
}

/// Two folders were chosen before the thread looked: the one chosen last is begun, and its
/// news carries its own number.
#[test]
fn of_several_starts_the_last_is_begun_with_its_own_number() -> TestResult {
    let (lines, _asked_lines) = channel();
    let last = Start {
        root: "another folder".into(),
        ..start()
    };
    let wishes = vec![Wish::Start(7, start()), Wish::Start(8, last)];
    let window = Window::open("two starts", SLOW, wishes, move |start| {
        let mut connected = fake(plain(3), lines.clone())?;
        connected.engine.root.clone_from(&start.root);
        Ok(connected)
    })?;
    let first = window.next_of(|of, news| match news {
        News::Engine(engine) => Some((of, engine.root)),
        _ => None,
    })?;
    assert_eq!(first, (8, "another folder".into()));
    Ok(())
}

#[test]
fn an_engine_that_ends_is_said_and_another_can_be_started() -> TestResult {
    let (lines, _asked_lines) = channel();
    let mut started = 0;
    let window = Window::open("ended", FAST, vec![Wish::Start(1, start())], move |_| {
        started += 1;
        let mut answered = 0;
        // The first engine ends at its third question; the second goes on.
        let ends = started == 1;
        let reply = move |_: &str| {
            answered += 1;
            (!ends || answered < 3).then(|| status_line(0))
        };
        fake(reply, lines.clone())
    })?;
    window.status()?;
    let why = window.next(|news| match news {
        News::Ended(why) => Some(why),
        _ => None,
    })?;
    assert!(
        why.starts_with("The engine ended: its output ended"),
        "{why}"
    );
    // Nothing is asked of an engine that is gone, and nothing more is told.
    thread::sleep(Duration::from_millis(100));
    assert!(matches!(window.news.try_recv(), Err(TryRecvError::Empty)));

    window.wish(Wish::Start(1, start()))?;
    window.next(|news| matches!(news, News::Engine(_)).then_some(()))?;
    window.status()?;
    window.status()?;
    window.status()?;
    Ok(())
}

#[test]
fn a_search_the_engine_refuses_is_told_with_its_reason() -> TestResult {
    let (lines, _asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("slow", Order::USUAL)),
    ];
    let window = Window::open("refused", SLOW, wishes, move |_| {
        let reply = |line: &str| {
            Some(match line.contains("\"search\"") {
                true => r#"{"error":"the search was stopped after 5 seconds"}"#.to_string(),
                false => status_line(0),
            })
        };
        fake(reply, lines.clone())
    })?;
    assert_eq!(window.status()?.problems, 1);
    let refused = window.next(|news| match news {
        News::Refused(tried, refusal) => Some((tried.asked.text, refusal)),
        _ => None,
    })?;
    let stopped = Refusal {
        why: "the search was stopped after 5 seconds".into(),
        code: None,
    };
    assert_eq!(refused, ("slow".to_string(), stopped));
    // The engine is still asked.
    window.wish(Wish::Problems(5))?;
    assert_eq!(window.status()?.problems, 5);
    Ok(())
}

#[test]
fn more_rows_are_the_same_question_with_ten_times_the_limit() -> TestResult {
    let (lines, _asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open("more", SLOW, wishes, move |_| {
        // As an engine that sends at most some thousand rows at once.
        let reply = |line: &str| {
            let (limit, total) = (limit_of(line), 50_000);
            Some(match (line.contains("\"search\""), limit > 2000) {
                (true, true) => r#"{"error":"the answer would be larger than 33554432 bytes; ask for less, with limit and problems","code":"too_large"}"#.to_string(),
                (true, false) => found_line(limit.min(total), total, limit),
                (false, _) => status_line(0),
            })
        };
        fake(reply, lines.clone())
    })?;
    let list = window.list()?;
    assert_eq!(
        (list.listing.len(), list.total, list.limit),
        (200, 50_000, 200)
    );
    window.wish(Wish::More)?;
    let list = window.list()?;
    assert_eq!(
        (list.listing.len(), list.cause, list.limit),
        (2000, Cause::More, 2000)
    );

    // The next ten times as many are too large an answer: the list stays, and why is said.
    window.wish(Wish::More)?;
    let why = window.next(|news| match news {
        News::NoMore(why) => Some(why),
        News::List(list) => Some(format!("a list of {} rows", list.listing.len())),
        _ => None,
    })?;
    assert!(
        why.starts_with("The engine does not send 20,000 rows at once"),
        "{why}"
    );
    // Asked again, the list is the one of 2,000 rows, not of 20,000.
    window.wish(Wish::Again)?;
    let list = window.list()?;
    assert_eq!(
        (list.listing.len(), list.cause, list.limit),
        (2000, Cause::Again, 2000)
    );
    Ok(())
}

/// What went without an answer is told for what it was: a status, a search with what it asked
/// for, or the next rows of its list.
#[test]
fn a_question_without_an_answer_is_told_for_what_it_was() -> TestResult {
    let (lines, _asked_lines) = channel();
    let reply = |line: &str| match line.contains("\"search\"") {
        true if limit_of(line) <= FIRST_ROWS && !line.contains("unread") => plain(1000)(line),
        // What cannot be read is no answer, as one that did not come.
        _ => Some("no answer".into()),
    };
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open("what it was", SLOW, wishes, move |_| {
        fake(reply, lines.clone())
    })?;
    let why = window.next(|news| match news {
        News::NoStatus(why) => Some(why),
        _ => None,
    })?;
    assert!(why.starts_with("No status from the engine"), "{why}");
    window.list()?;
    for (wish, text, cause) in [
        (Wish::More, "f", Cause::More),
        (
            Wish::Search(asked("unread", Order::USUAL)),
            "unread",
            Cause::Key,
        ),
    ] {
        window.wish(wish)?;
        let tried = window.next(|news| match news {
            News::Unanswered(tried, _) => Some(tried),
            _ => None,
        })?;
        assert_eq!((tried.asked.text.as_str(), tried.cause), (text, cause));
    }
    Ok(())
}

/// A question that is too long to be answered is asked once: by hand, and at each renewal, the
/// list is asked for with as many rows as it had.
#[test]
fn after_more_rows_without_an_answer_the_list_is_asked_for_as_it_was() -> TestResult {
    let (lines, asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open("more unanswered", SLOW, wishes, move |_| {
        let reply = |line: &str| {
            let (limit, total) = (limit_of(line), 50_000);
            Some(match (line.contains("\"search\""), limit > FIRST_ROWS) {
                // What cannot be read is no answer, as one that did not come.
                (true, true) => "no answer".to_string(),
                (true, false) => found_line(limit, total, limit),
                (false, _) => status_line(0),
            })
        };
        fake(reply, lines.clone())
    })?;
    assert_eq!(window.list()?.listing.len(), FIRST_ROWS);
    window.wish(Wish::More)?;
    window.next(|news| matches!(news, News::Unanswered(..)).then_some(()))?;
    window.wish(Wish::Again)?;
    let limit = window.next(|news| match news {
        News::List(list) => Some(Some(list.limit)),
        News::Unanswered(..) => Some(None),
        _ => None,
    })?;
    assert_eq!(limit, Some(FIRST_ROWS));
    let searches = searches(&asked_lines);
    let limits: Vec<usize> = searches.iter().map(|line| limit_of(line)).collect();
    assert_eq!(limits, [FIRST_ROWS, 2000, FIRST_ROWS]);
    Ok(())
}

#[test]
fn an_order_of_the_windows_own_is_given_only_over_every_match() -> TestResult {
    let (lines, asked_lines) = channel();
    let oldest = Order {
        by: By::Modified,
        descending: false,
    };
    let wishes = vec![Wish::Start(1, start()), Wish::Search(asked("some", oldest))];
    let window = Window::open("own order", SLOW, wishes, move |_| {
        // 5,000 match "some" and 3,000,000 match "many".
        let reply = |line: &str| {
            let total = if line.contains("many") {
                3_000_000
            } else {
                5000
            };
            Some(match line.contains("\"search\"") {
                true => found_line(limit_of(line).min(total), total, limit_of(line)),
                false => status_line(0),
            })
        };
        fake(reply, lines.clone())
    })?;
    // All 5,000 are asked for, by path, and arranged: the oldest is the last by path.
    let list = window.list()?;
    assert_eq!((list.listing.len(), list.total), (5000, 5000));
    assert_eq!(list.order, oldest);
    let first = list.listing.row(0).map(|row| row.path.clone());
    assert_eq!(first, Some(PathBuf::from("f04999")));
    let limits: Vec<usize> = asked_lines
        .try_iter()
        .filter(|line| line.contains("search"))
        .map(|line| limit_of(&line))
        .collect();
    assert_eq!(limits, [FIRST_ROWS, MOST_ROWS]);

    // Of 3,000,000 the window holds the first 200 by path, shows them so and says so.
    window.wish(Wish::Search(asked("many", oldest)))?;
    let list = window.list()?;
    assert_eq!((list.listing.len(), list.total), (200, 3_000_000));
    assert_eq!(list.order, Order::USUAL);
    let first = list.listing.row(0).map(|row| row.path.clone());
    assert_eq!(first, Some(PathBuf::from("f00000")));
    Ok(())
}

/// A window that was put away holds the first page, so no later list brings more.
#[test]
fn a_list_after_the_window_was_put_away_has_the_first_page_only() -> TestResult {
    let (lines, _asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open("put away", SLOW, wishes, move |_| {
        fake(plain(5000), lines.clone())
    })?;
    assert_eq!(window.list()?.listing.len(), FIRST_ROWS);
    window.wish(Wish::More)?;
    assert!(window.list()?.listing.len() > FIRST_ROWS);
    window.wish(Wish::FirstPage)?;
    window.wish(Wish::Again)?;
    assert_eq!(window.list()?.listing.len(), FIRST_ROWS);
    Ok(())
}

/// The window's ends of its two channels to the thread.
type Ends = (Sender<Wish>, Receiver<(u64, News)>);

/// The two ends of a thread that talks to an engine with `total` names, whose every status
/// says that the index has changed. Lists are renewed as the window is seen, and at once.
pub(crate) fn of_a_busy_index(total: usize) -> std::io::Result<Ends> {
    const TEMPO: Tempo = Tempo {
        status_every: |_, _| Duration::from_millis(5),
        renews: |change, _, _, seen| change != Change::None && seen != Attention::Hidden,
    };
    let (lines, _) = channel();
    let window = Window::open("busy", TEMPO, Vec::new(), move |_| {
        let (mut events, mut rows) = (0, plain(total));
        let reply = move |line: &str| match line.contains("\"search\"") {
            true => rows(line),
            false => {
                events += 1;
                Some(status_line(events))
            }
        };
        fake(reply, lines.clone())
    })?;
    Ok((window.wishes, window.news))
}

#[test]
fn the_list_is_made_again_when_the_status_shows_a_change() -> TestResult {
    let (lines, _asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open("renewed", FAST, wishes, move |_| {
        // Each status says that one more event was applied.
        let mut events = 0;
        let reply = move |line: &str| {
            Some(match line.contains("\"search\"") {
                true => found_line(3, 3, limit_of(line)),
                false => {
                    events += 1;
                    status_line(events)
                }
            })
        };
        fake(reply, lines.clone())
    })?;
    assert_eq!(window.list()?.cause, Cause::Again);
    let list = window.list()?;
    assert_eq!(
        (list.cause, list.asked.text.as_str()),
        (Cause::Renewed, "f")
    );
    // No key asked for it, so it did not wait for one.
    assert_eq!(list.timing.waited, Duration::ZERO);
    Ok(())
}

/// The first list of a window that starts its own engine is answered while the scan
/// runs. With the usual pace it would stand for a second or more after the scan,
/// short of names and called partial.
#[test]
fn a_list_of_the_first_scan_is_renewed_when_the_scan_is_over() -> TestResult {
    let (lines, _asked) = channel();
    let mut searches = 0;
    let engine = move |line: &str| {
        let is_search = line.contains("\"search\"");
        searches += usize::from(is_search);
        // The scan is over once the first search has been answered.
        let whole = found_line(3, 3, limit_of(line));
        Some(match (is_search, searches) {
            (true, 1) => found_line(1, 1, limit_of(line)).replace(&trust(), &scanning()),
            (true, _) => whole,
            (false, 0) => status_line(0).replace(&trust(), &scanning()),
            (false, _) => status_line(0),
        })
    };
    let tempo = Tempo {
        status_every: |_, _| Duration::from_millis(20),
        renews: pace::renews,
    };
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("", Order::USUAL)),
    ];
    let window = Window::open("scan over", tempo, wishes, move |_| {
        fake(engine, lines.clone())
    })?;
    let first = window.list()?;
    assert_eq!(first.source.state, State::Scanning);
    assert_eq!(first.listing.len(), 1);
    let renewed = window.list()?;
    assert_eq!(renewed.cause, Cause::Renewed);
    assert_eq!(renewed.source.state, State::Live);
    assert_eq!(renewed.listing.len(), 3);
    let after = renewed.made.saturating_duration_since(first.made);
    assert!(
        after < Duration::from_millis(700),
        "renewed after {after:?}"
    );
    Ok(())
}

/// `busy` says that asking again can help (`docs/architecture.md`, section 7): the same
/// question is asked three times more, and then the engine's words are told. Counted
/// in questions, not in time.
#[test]
fn a_busy_answer_is_asked_again_and_then_said() -> TestResult {
    let (lines, asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("e", Order::USUAL)),
    ];
    // Busy for the first six searches, and not after them.
    let mut searches = 0;
    let reply = move |line: &str| {
        let is_search = line.contains("\"search\"");
        searches += usize::from(is_search);
        Some(match (is_search, searches) {
            (true, ..=6) => BUSY.to_string(),
            (true, _) => found_line(3, 3, limit_of(line)),
            (false, _) => status_line(0),
        })
    };
    let mut reply = Some(reply);
    let window = Window::open("busy", SLOW, wishes, move |_| {
        fake(reply.take().ok_or("started twice")?, lines.clone())
    })?;
    let (text, refusal) = window.next(|news| match news {
        News::Refused(tried, refusal) => Some((tried.asked.text, refusal)),
        _ => None,
    })?;
    assert_eq!(text, "e");
    assert_eq!(refusal.code, Some(Code::Busy));
    assert_eq!(refusal.why, "other large answers came first");
    let searches = |lines: &Receiver<String>| {
        let searches = lines.try_iter().filter(|line| line.contains("\"search\""));
        searches.count()
    };
    // Once, and three times more.
    assert_eq!(searches(&asked_lines), 1 + BUSY_ASKS_AGAIN);

    // Asked by hand, the engine is busy twice more and then answers: one list.
    window.wish(Wish::Again)?;
    let list = window.list()?;
    assert_eq!((list.listing.len(), list.cause), (3, Cause::Again));
    assert_eq!(searches(&asked_lines), 3);
    Ok(())
}

/// A window, the lines its engine is asked, and what holds the engine back.
type HeldUp = (Window, Receiver<String>, Sender<()>);

/// A window whose engine has answered "f" with 200 of 50,000 rows and now holds back its
/// answer to "old", which is `busy`, until the last of the three is dropped. The second is
/// every line it is asked from then on.
fn held_up(name: &'static str) -> Result<HeldUp, Box<dyn std::error::Error>> {
    let (lines, asked_lines) = channel();
    let (release, held) = channel::<()>();
    let mut answers = plain(50_000);
    let reply = move |line: &str| {
        if !line.contains(r#""search":"old""#) {
            return answers(line);
        }
        // The error says that the test has let go, which is what is waited for.
        while held.recv().is_ok() {}
        Some(r#"{"error":"other large answers came first","code":"busy"}"#.into())
    };
    let mut reply = Some(reply);
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open(name, SLOW, wishes, move |_| {
        fake(reply.take().ok_or("started twice")?, lines.clone())
    })?;
    assert_eq!(window.list()?.listing.len(), FIRST_ROWS);
    window.wish(Wish::Search(asked("old", Order::USUAL)))?;
    while !asked_lines.recv_timeout(LIMIT)?.contains("old") {}
    Ok((window, asked_lines, release))
}

/// The searches among the lines that were asked.
fn searches(lines: &Receiver<String>) -> Vec<String> {
    let lines = lines.try_iter();
    lines.filter(|line| line.contains("\"search\"")).collect()
}

/// Nobody waits any more for the answer to a text that was typed over.
#[test]
fn a_busy_answer_is_not_asked_again_once_a_newer_search_waits() -> TestResult {
    let (window, asked_lines, release) = held_up("overtaken")?;
    window.wish(Wish::Search(asked("new", Order::USUAL)))?;
    drop(release);
    assert_eq!(window.list()?.asked.text, "new");
    let searches = searches(&asked_lines);
    assert!(
        searches.len() == 1 && searches[0].contains("new"),
        "{searches:?}"
    );
    Ok(())
}

/// Wishes that came while a search was asked again are done next, not at the next status,
/// which can be half a minute away.
#[test]
fn what_was_wished_while_the_engine_was_busy_is_done_at_once() -> TestResult {
    let (window, _asked_lines, release) = held_up("early")?;
    window.wish(Wish::Problems(7))?;
    window.wish(Wish::Search(asked("new", Order::USUAL)))?;
    drop(release);
    assert_eq!(window.list()?.asked.text, "new");
    assert_eq!(window.status()?.problems, 7);
    Ok(())
}

/// More rows are wished of the list on the screen: beside a new search the wish is void,
/// and the new list begins with its first rows.
#[test]
fn more_rows_wished_beside_a_new_search_are_not_asked_for() -> TestResult {
    let (window, _asked_lines, release) = held_up("more beside")?;
    window.wish(Wish::Search(asked("new", Order::USUAL)))?;
    window.wish(Wish::More)?;
    drop(release);
    let list = window.list()?;
    assert_eq!(
        (list.asked.text.as_str(), list.cause, list.limit),
        ("new", Cause::Key, FIRST_ROWS)
    );
    Ok(())
}

/// A renewal that the engine refuses once is no end of the renewing: what is known of the
/// list on the screen is kept, and the next change renews it.
#[test]
fn a_list_is_renewed_after_a_renewal_that_was_refused() -> TestResult {
    let (lines, _asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open("refused once", FAST, wishes, move |_| {
        let (mut events, mut searches) = (0, 0);
        let reply = move |line: &str| {
            let is_search = line.contains("\"search\"");
            (events, searches) = (events + 1, searches + usize::from(is_search));
            Some(match (is_search, searches) {
                (true, 2) => r#"{"error":"the search was stopped after 5 seconds"}"#.into(),
                (true, _) => found_line(3, 3, limit_of(line)),
                (false, _) => status_line(events),
            })
        };
        fake(reply, lines.clone())
    })?;
    assert_eq!(window.list()?.cause, Cause::Again);
    window.next(|news| matches!(news, News::Refused(..)).then_some(()))?;
    assert_eq!(window.list()?.cause, Cause::Renewed);
    Ok(())
}

/// A code this window does not know changes nothing of what it does: the search is
/// refused once, by the engine's words, and is not asked again.
#[test]
fn a_refusal_with_a_code_of_a_later_engine_is_told_once_by_its_words() -> TestResult {
    let (lines, asked_lines) = channel();
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("ext:rs", Order::USUAL)),
    ];
    let window = Window::open("later", SLOW, wishes, move |_| {
        let reply = |line: &str| {
            Some(match line.contains("\"search\"") {
                true => {
                    r#"{"error":"endings are not built","code":"of_a_later_engine"}"#.to_string()
                }
                false => status_line(0),
            })
        };
        fake(reply, lines.clone())
    })?;
    let (text, refusal) = window.next(|news| match news {
        News::Refused(tried, refusal) => Some((tried.asked.text, refusal)),
        _ => None,
    })?;
    assert_eq!((text.as_str(), refusal.code), ("ext:rs", None));
    assert_eq!(refusal.why, "endings are not built");
    let searches = asked_lines
        .try_iter()
        .filter(|line| line.contains("search"));
    assert_eq!(searches.count(), 1);
    Ok(())
}

/// A status as the thread would tell it, of a live index of 9 entries, with `usage` for
/// both processes.
pub(crate) fn seen_of(usage: Usage) -> Result<Box<Seen>, String> {
    seen_from(&status_line(0), usage)
}

/// A status as the thread would tell it: the engine has lost events so many times and is in
/// `state`.
pub(crate) fn seen_after_losses(lost: u64, state: State) -> Result<Box<Seen>, String> {
    let mut line: Value = serde_json::from_str(&status_line(0)).map_err(|e| e.to_string())?;
    (line["lost"], line["state"]) = (json!(lost), json!(state));
    seen_from(&line.to_string(), Usage::default())
}

/// A status as the thread would tell it, read from `line` as the engine would write it.
pub(crate) fn seen_from(line: &str, usage: Usage) -> Result<Box<Seen>, String> {
    let report = serde_json::from_str(line).map_err(|e| e.to_string())?;
    Ok(Box::new(Seen {
        report,
        problems: PROBLEMS_NAMED,
        at: Instant::now(),
        engine: Some(usage),
        window: Some(usage),
    }))
}

/// A list of made-up rows as the thread would tell it, for the tests of what the window
/// does with one: it answers `text`, holds `rows` of `total`, and a key asked for it.
pub(crate) fn list_of(text: &str, rows: usize, total: usize) -> Result<Box<List>, String> {
    list_from(text, &found_line(rows, total, FIRST_ROWS))
}

/// A list as the thread would tell it, read from `line` as the engine would write it: it
/// answers `text`, and a key asked for it.
pub(crate) fn list_from(text: &str, line: &str) -> Result<Box<List>, String> {
    let reply: Reply = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let timing = Timing {
        waited: Duration::ZERO,
        round_trip: Duration::ZERO,
        read: Duration::ZERO,
        bytes: line.len(),
        rows: reply.rows().len(),
        to_screen: None,
    };
    Ok(Box::new(List {
        serial: 1,
        asked: asked(text, Order::USUAL),
        cause: Cause::Key,
        order: Order::USUAL,
        total: reply.total() as u64,
        hidden: reply.hidden() as u64,
        limit: FIRST_ROWS,
        source: reply.trust().clone(),
        listing: Listing::as_sent(reply),
        timing,
        made: Instant::now(),
        next: Next::default(),
    }))
}

/// The library's engine on a thread, which serves `root` and is found in `folder`, once it can
/// be asked. It ends when its root goes.
fn serves(root: &Path, folder: &Path, bounds: kojast::Bounds) -> Result<Connected, String> {
    let service = kojast::Service {
        folder: folder.to_path_buf(),
        bounds,
        or_else: String::new(),
    };
    let watched = root.to_path_buf();
    let spawned = thread::Builder::new().spawn(move || {
        let (input, output) = (std::io::empty(), std::io::sink());
        // Dropped: how it ended. The test sees what it needs in the news.
        drop(kojast::watch_and_serve(
            &watched,
            None,
            Some(Box::new(input)),
            output,
            &service,
            std::io::sink(),
        ));
    });
    spawned.map_err(|e| e.to_string())?;
    let places = Places {
        service: Ok(folder.to_path_buf()),
        record: None,
        to_serve: link::TO_SERVE,
    };
    let there = Start {
        root: root.to_path_buf(),
        program: "none is started".into(),
        connect: Connect::Running,
    };
    let until = Instant::now() + LIMIT;
    loop {
        match link::connect(&there, &places, &Stopper::default(), &|_| {}) {
            Err(_) if Instant::now() < until => thread::sleep(Duration::from_millis(5)),
            connected => return connected,
        }
    }
}

/// Twenty times in a row, since what is looked for is a race: while the window asks its
/// engine others ask it too, and a second window takes it in
/// place of starting one of its own.
#[test]
fn the_windows_engine_is_found_by_others_while_the_window_asks_it() -> TestResult {
    for round in 0..20 {
        let folder = Folder::new(&format!("shared-{round}"))?;
        let (root, service) = (folder.0.join("root"), folder.0.join("s"));
        std::fs::create_dir(&root)?;
        std::fs::write(root.join("alpha.txt"), "one")?;
        let places = Places {
            service: Ok(service.clone()),
            record: Some(folder.0.join("engines.json")),
            to_serve: link::TO_SERVE,
        };
        assert_eq!(link::served_roots(&places), Vec::<PathBuf>::new());

        let wishes = vec![
            Wish::Start(1, start()),
            Wish::Search(asked("a", Order::USUAL)),
        ];
        let mut connected = Some(serves(&root, &service, kojast::Bounds::default())?);
        let connect = move |_: &Start| connected.take().ok_or("started twice".into());
        let window = Window::open("shared", FAST, wishes, connect)?;
        window.next(|news| matches!(news, News::Engine(_)).then_some(()))?;
        for _ in 0..5 {
            let answer = Client::new(&service, LIMIT).root(&root).status(1);
            assert!(answer.is_ok(), "{round}: {answer:?}");
            window.status()?;
        }
        assert_eq!(link::served_roots(&places), [std::path::absolute(&root)?]);

        // No program of this name is there: it is not started, since one serves.
        let second = Start {
            root: root.clone(),
            program: folder.0.join("no-such-program"),
            connect: Connect::Auto,
        };
        let connected = link::connect(&second, &places, &Stopper::default(), &|_| {})?;
        assert_eq!(connected.engine.whose, Whose::Served);
        assert_eq!(connected.engine.protocol, Some(kojast::PROTOCOL));
    }
    Ok(())
}

/// An answer that is larger than an engine sends is refused by the window's own engine too, by
/// the code for it. That the rows before it stay is seen in the tests of the views.
#[test]
fn an_answer_over_the_engines_bound_is_told_as_too_large() -> TestResult {
    let folder = Folder::new("too-large")?;
    let (root, service) = (folder.0.join("root"), folder.0.join("s"));
    std::fs::create_dir(&root)?;
    for at in 0..40 {
        std::fs::write(root.join(format!("report {at:02}.txt")), "")?;
    }
    let bounds = kojast::Bounds {
        answer: 2000,
        ..kojast::Bounds::default()
    };
    let wishes = vec![
        Wish::Start(1, Start { root, ..start() }),
        Wish::Search(asked("report", Order::USUAL)),
    ];
    let window = Window::open("too large", FAST, wishes, move |start| {
        serves(&start.root, &service, bounds)
    })?;
    let code = window.next(|news| match news {
        News::Refused(_, refusal) => Some(refusal.code),
        _ => None,
    })?;
    assert_eq!(code, Some(Code::TooLarge));
    // The engine is there, and a narrower search is answered.
    window.wish(Wish::Search(asked("report 07", Order::USUAL)))?;
    let list = window.next(|news| match news {
        News::List(list) if list.asked.text == "report 07" => Some(list),
        _ => None,
    })?;
    assert_eq!(list.listing.len(), 1);
    Ok(())
}

/// Each question has a deadline of its own, also one to an engine that the window started:
/// with no time at all there is no answer, at once, and the engine is not taken for gone.
#[test]
fn a_question_ends_at_its_deadline_and_the_next_is_answered() -> TestResult {
    let folder = Folder::new("deadline")?;
    let (root, service) = (folder.0.join("root"), folder.0.join("s"));
    std::fs::create_dir(&root)?;
    let _engine = serves(&root, &service, kojast::Bounds::default())?;
    let question = Question::new("");
    let mut late = link::Served::new(&service, &root, Duration::ZERO);
    let began = Instant::now();
    for lost in [late.search(&question).err(), late.status(1).err()] {
        assert!(matches!(lost, Some(Lost::NotNow(_))), "{lost:?}");
    }
    assert!(began.elapsed() < Duration::from_secs(5));
    let mut in_time = link::Served::new(&service, &root, LIMIT);
    assert!(in_time.search(&question).is_ok() && in_time.status(1).is_ok());
    Ok(())
}

/// The window's own search for the folders that are served, on its thread.
#[test]
fn the_folders_that_are_served_are_told_when_they_are_wished_for() -> TestResult {
    let window = Window::open("roots", SLOW, vec![Wish::Roots], |_| Err("none".into()))?;
    let roots = window.next(|news| match news {
        News::Roots(roots) => Some(roots),
        _ => None,
    })?;
    assert_eq!(roots, ["made up"].map(PathBuf::from));
    Ok(())
}

/// The library says that an engine speaks another protocol in words alone, and by those the
/// window knows it: here they are the library's own, so that other words there turn this red.
/// On Windows nobody can write to the file that an engine holds.
#[test]
#[cfg(target_os = "linux")]
fn an_engine_of_another_protocol_is_known_by_the_librarys_own_words() -> TestResult {
    let folder = Folder::new("another-protocol")?;
    let (root, service) = (folder.0.join("root"), folder.0.join("s"));
    std::fs::create_dir(&root)?;
    let _engine = serves(&root, &service, kojast::Bounds::default())?;
    let file = std::fs::read_dir(&service)?
        .filter_map(|item| Some(item.ok()?.path()))
        .find(|path| path.extension().is_some_and(|ending| ending == "engine"))
        .ok_or("the engine has no file")?;
    let mut says: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?)?;
    says["protocol"] = (kojast::PROTOCOL + 1).into();
    std::fs::write(&file, says.to_string())?;

    let start = Start {
        root: root.clone(),
        program: folder.0.join("no-such-program"),
        connect: Connect::Auto,
    };
    let places = Places {
        service: Ok(service),
        record: Some(folder.0.join("engines.json")),
        to_serve: link::TO_SERVE,
    };
    let refused = link::connect(&start, &places, &Stopper::default(), &|_| {}).err();
    let refused = refused.ok_or("it was used")?;
    for part in [
        format!("version {} of the protocol", kojast::PROTOCOL + 1),
        format!("version {}", kojast::PROTOCOL),
        "Kojast did not start it and does not end it".into(),
    ] {
        assert!(refused.contains(&part), "{refused}");
    }
    Ok(())
}

/// A thread that waits for the answer of an engine that is not Kojast's has nothing that
/// could be ended: it goes with the process.
#[test]
fn a_window_that_closes_does_not_wait_for_an_engine_that_is_not_kojasts() -> TestResult {
    let (answers, answer) = channel::<String>();
    let (say, closed) = channel();
    let waits = thread::Builder::new().spawn(move || drop(answer.recv()))?;
    thread::Builder::new().spawn(move || {
        super::wait_at_most(Duration::from_millis(20), waits, &Stopper::default());
        // Dropped: nothing. The other end is held below.
        drop(say.send(String::new()));
    })?;
    closed.recv_timeout(LIMIT)?;
    drop(answers);
    Ok(())
}

/// A window whose engine has answered "f" with 200 of 50,000 rows and has then refused
/// `next` with `refusal`, and every line it is asked from then on. It refuses `next` four times
/// in all, and answers it after them. Each of its statuses says that the index has changed.
fn refused_after_f(
    name: &'static str,
    tempo: Tempo,
    next: &'static str,
    refusal: &'static str,
) -> Result<(Window, Receiver<String>), Box<dyn std::error::Error>> {
    let (lines, asked_lines) = channel();
    let (mut events, mut refused, mut rows) = (0, 0, plain(50_000));
    let sought = format!(r#""search":"{next}""#);
    let reply = move |line: &str| {
        if line.contains(&sought) && refused <= BUSY_ASKS_AGAIN {
            refused += 1;
            return Some(refusal.to_string());
        }
        if line.contains("\"search\"") {
            return rows(line);
        }
        events += 1;
        Some(status_line(events))
    };
    let mut reply = Some(reply);
    let wishes = vec![
        Wish::Start(1, start()),
        Wish::Search(asked("f", Order::USUAL)),
    ];
    let window = Window::open(name, tempo, wishes, move |_| {
        fake(reply.take().ok_or("started twice")?, lines.clone())
    })?;
    assert_eq!(window.list()?.listing.len(), FIRST_ROWS);
    window.wish(Wish::Search(asked(next, Order::USUAL)))?;
    window.next(|news| matches!(news, News::Refused(..)).then_some(()))?;
    while asked_lines.try_recv().is_ok() {}
    Ok((window, asked_lines))
}

const BUSY: &str = r#"{"error":"other large answers came first","code":"busy"}"#;

const UNSUPPORTED: &str = r#"{"error":"a word with a colon is not built","code":"unsupported"}"#;

/// More rows are wished of the list on the screen. Of a text that the engine refused there is
/// no such list, whoever wishes: a scroll, or a script.
#[test]
fn more_rows_are_not_asked_of_a_text_that_was_refused() -> TestResult {
    let (window, asked_lines) = refused_after_f("more refused", SLOW, "f:", UNSUPPORTED)?;
    window.wish(Wish::More)?;
    // The answer to a status comes after whatever was asked for the wish before it.
    window.wish(Wish::Problems(7))?;
    while window.status()?.problems != 7 {}
    assert_eq!(searches(&asked_lines), [""; 0]);
    Ok(())
}

/// The engine was too busy for "fo" and is free again: the rows of "f" that are scrolled are
/// not swapped for a list of "fo".
#[test]
fn a_scroll_does_not_bring_the_list_of_another_search() -> TestResult {
    let (window, _asked_lines) = refused_after_f("more busy", SLOW, "fo", BUSY)?;
    window.wish(Wish::More)?;
    window.wish(Wish::Problems(7))?;
    let brought = window.next(|news| match news {
        News::List(list) => Some(Some((list.asked.text, list.cause))),
        News::Status(seen) if seen.problems == 7 => Some(None),
        _ => None,
    })?;
    assert_eq!(brought, None);
    Ok(())
}

/// The rows that stay are a still picture: what changes on the disk has neither them nor the
/// refused text asked for again.
#[test]
fn rows_that_stay_after_an_unsupported_search_are_not_renewed() -> TestResult {
    let (window, asked_lines) = refused_after_f("still", FAST, "f:", UNSUPPORTED)?;
    for _ in 0..5 {
        window.status()?;
    }
    assert_eq!(searches(&asked_lines), [""; 0]);
    Ok(())
}

/// `busy` passes: the search in the box is asked again when the index changes, and its list
/// takes the place of the earlier rows. That a scroll does not do so is the test
/// `a_scroll_does_not_bring_the_list_of_another_search`.
#[test]
fn a_search_refused_as_busy_is_asked_again_at_the_next_renewal() -> TestResult {
    let (window, _asked_lines) = refused_after_f("owed", FAST, "fo", BUSY)?;
    let list = window.list()?;
    assert_eq!(
        (list.asked.text.as_str(), list.cause, list.limit),
        ("fo", Cause::Renewed, FIRST_ROWS)
    );
    Ok(())
}

/// After a refusal the next search that is answered has its next rows as ever.
#[test]
fn more_rows_of_an_answer_after_a_refusal_are_its_own() -> TestResult {
    let (window, asked_lines) = refused_after_f("answered", SLOW, "f:", UNSUPPORTED)?;
    window.wish(Wish::Search(asked("fo", Order::USUAL)))?;
    assert_eq!(window.list()?.limit, FIRST_ROWS);
    window.wish(Wish::More)?;
    let list = window.list()?;
    assert_eq!(
        (list.asked.text.as_str(), list.cause, list.limit),
        ("fo", Cause::More, 2000)
    );
    assert!(
        searches(&asked_lines)
            .iter()
            .all(|line| line.contains(r#""fo""#))
    );
    Ok(())
}
