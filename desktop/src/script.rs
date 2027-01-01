//! A script of key presses, to measure the window in the same way twice. This file reads
//! one; `script/player.rs` plays it. No input or output here.
//!
//! One step to a line; an empty line and one that begins with `#` are passed over:
//!
//! ```text
//! type TEXT       presses each character of TEXT, each when the answer to the one before
//!                 is on the screen, as a person types who reads what comes
//! burst TEXT      presses them all in one frame, as nobody can
//! key NAME        Enter, Escape, Backspace, Up, Down, PageUp, PageDown, Home, End, F5 or
//!                 F1; Home and End are pressed with Ctrl, which moves to the first and
//!                 last row
//! clear           empties the search box
//! answer          waits until the answer to what is in the box is on the screen
//! scanned         waits until the engine says that its first scan is over
//! wait MS         waits so many milliseconds
//! view all|tidy   chooses the view
//! order COLUMN    chooses a column, as a click on its title: path, name, size or modified
//! more            asks for more rows, as scrolling to the end does
//! index           opens or closes the panel about the index
//! hide            puts the window away, as Escape does
//! show            shows it again, as the icon and the key from anywhere do
//! repeat SECONDS  starts again from the first line, until so many seconds have passed
//!                 since the script began; then goes on with the next line
//! rounds N        starts again from the first line, until the script was played N times;
//!                 then goes on with the next line
//! shot FILE       writes what the window draws to FILE, as a PNG picture
//! steady          from here on, draws what differs from run to run as one fixed word (what
//!                 something took, memory, processor time, the number of a process, the
//!                 versions, the paths of this machine), and times in UTC, and keeps the pointer of the
//!                 system out of the window: for pictures that are compared with those of
//!                 another run
//! wheel X Y N     turns the wheel N lines with the pointer at X across and Y down; with
//!                 N below zero what is there moves up, as when one reads on
//! click X Y       clicks at X across and Y down, in points from the top left of the
//!                 window; rightclick X Y does it with the right button
//! quit            closes the window
//! ```

pub mod hands;
pub mod picture;
pub mod player;

/// A key that a script can press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Opens the picked row.
    Enter,
    /// Empties the search box, or closes the panel.
    Escape,
    /// Takes the last character from the search box.
    Backspace,
    /// One row up.
    Up,
    /// One row down.
    Down,
    /// One screen up.
    PageUp,
    /// One screen down.
    PageDown,
    /// With Ctrl: the first row.
    Home,
    /// With Ctrl: the last row.
    End,
    /// Asks again.
    F5,
    /// Opens or closes the page of help.
    F1,
}

/// A column, as a script names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    /// The folder, which orders by the whole path.
    Path,
    /// The name.
    Name,
    /// The size.
    Size,
    /// The time of the last change.
    Modified,
}

/// One step of a script.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Press each character and wait for its answer.
    Type(String),
    /// Press all characters at once.
    Burst(String),
    /// Press one key.
    Key(Pressed),
    /// Empty the search box.
    Clear,
    /// Wait for the answer to what is in the box.
    Answer,
    /// Wait until the engine says that its first scan is over.
    Scanned,
    /// Wait so many milliseconds.
    Wait(u64),
    /// Choose the view; `true` is tidy.
    View(bool),
    /// Choose a column.
    Order(Column),
    /// Ask for more rows.
    More,
    /// Open or close the panel about the index.
    Index,
    /// Put the window away.
    Hide,
    /// Show it again.
    Show,
    /// Start again until so many seconds have passed.
    Repeat(u64),
    /// Start again until the script was played so many times.
    Rounds(u64),
    /// Turn the wheel with the pointer at this place; fewer than no lines moves down.
    Wheel {
        /// Across and down.
        at: (f32, f32),
        /// How many lines.
        lines: f32,
    },
    /// Write what the window draws to this file, as a PNG picture.
    Shot(String),
    /// Draw what differs from run to run as a fixed word.
    Steady,
    /// Click at this place, counted in points from the top left of the window.
    Click {
        /// Across and down.
        at: (f32, f32),
        /// With the right button.
        is_right: bool,
    },
    /// Close the window.
    Quit,
}

/// Reads a script. The error names the line and what is wrong with it.
pub fn parse(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let step = step(line).map_err(|why| format!("line {}: {why}", number + 1))?;
        steps.push(step);
    }
    Ok(steps)
}

/// One line that is a step. All that follows the first space is its value, as written.
fn step(line: &str) -> Result<Step, String> {
    let (word, value) = line.split_once(' ').unwrap_or((line, ""));
    let text = || match value {
        "" => Err(format!("{word} needs a text")),
        value => Ok(value.to_string()),
    };
    let number = |of: &str| {
        let number = value.trim().parse::<u64>();
        number.map_err(|_| format!("{word} takes a whole number of {of}"))
    };
    let alone = |step: Step| match value.trim() {
        "" => Ok(step),
        _ => Err(format!("{word} takes nothing")),
    };
    match word {
        "type" => Ok(Step::Type(text()?)),
        "burst" => Ok(Step::Burst(text()?)),
        "key" => Ok(Step::Key(key(value.trim())?)),
        "clear" => alone(Step::Clear),
        "answer" => alone(Step::Answer),
        "scanned" => alone(Step::Scanned),
        "wait" => Ok(Step::Wait(number("milliseconds")?)),
        "view" => match value.trim() {
            "all" => Ok(Step::View(false)),
            "tidy" => Ok(Step::View(true)),
            _ => Err("view takes all or tidy".into()),
        },
        "order" => Ok(Step::Order(match value.trim() {
            "path" => Column::Path,
            "name" => Column::Name,
            "size" => Column::Size,
            "modified" => Column::Modified,
            _ => return Err("order takes path, name, size or modified".into()),
        })),
        "more" => alone(Step::More),
        "index" => alone(Step::Index),
        "hide" => alone(Step::Hide),
        "show" => alone(Step::Show),
        "repeat" => Ok(Step::Repeat(number("seconds")?)),
        "rounds" => Ok(Step::Rounds(number("rounds")?)),
        "shot" => Ok(Step::Shot(text()?)),
        "steady" => alone(Step::Steady),
        "wheel" | "click" | "rightclick" => pointed(word, value),
        "quit" => alone(Step::Quit),
        _ => Err(format!("unknown step {word}")),
    }
}

/// A step at a place in the window, with its numbers: `wheel`, `click` or `rightclick`.
fn pointed(word: &str, value: &str) -> Result<Step, String> {
    let numbers = value.split_whitespace().map(str::parse::<f32>);
    let numbers: Vec<_> = numbers.collect();
    match (word, numbers.as_slice()) {
        ("wheel", [Ok(x), Ok(y), Ok(lines)]) => Ok(Step::Wheel {
            at: (*x, *y),
            lines: *lines,
        }),
        ("wheel", _) => Err("wheel takes three numbers: across, down and lines".into()),
        (_, [Ok(x), Ok(y)]) => Ok(Step::Click {
            at: (*x, *y),
            is_right: word == "rightclick",
        }),
        _ => Err(format!("{word} takes two numbers: across and down")),
    }
}

fn key(name: &str) -> Result<Pressed, String> {
    Ok(match name.to_lowercase().as_str() {
        "enter" => Pressed::Enter,
        "escape" => Pressed::Escape,
        "backspace" => Pressed::Backspace,
        "up" => Pressed::Up,
        "down" => Pressed::Down,
        "pageup" => Pressed::PageUp,
        "pagedown" => Pressed::PageDown,
        "home" => Pressed::Home,
        "end" => Pressed::End,
        "f5" => Pressed::F5,
        "f1" => Pressed::F1,
        _ => return Err(format!("unknown key {name}")),
    })
}

#[cfg(test)]
mod tests;
