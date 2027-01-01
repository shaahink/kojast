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
//! repeat SECONDS  starts again from the first line, until so many seconds have passed
//!                 since the script began; then goes on with the next line
//! shot FILE       writes what the window draws to FILE, as a PNG picture
//! steady          from here on, draws what differs from run to run as one fixed word (what
//!                 something took, memory, processor time, the number of a process, the
//!                 paths of this machine), and times in UTC, and keeps the pointer of the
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
    /// Start again until so many seconds have passed.
    Repeat(u64),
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
        "repeat" => Ok(Step::Repeat(number("seconds")?)),
        "shot" => Ok(Step::Shot(text()?)),
        "steady" => alone(Step::Steady),
        "wheel" => {
            let mut numbers = value.split_whitespace().map(str::parse::<f32>);
            match (
                numbers.next(),
                numbers.next(),
                numbers.next(),
                numbers.next(),
            ) {
                (Some(Ok(x)), Some(Ok(y)), Some(Ok(lines)), None) => {
                    Ok(Step::Wheel { at: (x, y), lines })
                }
                _ => Err("wheel takes three numbers: across, down and lines".into()),
            }
        }
        "click" | "rightclick" => {
            let mut numbers = value.split_whitespace().map(str::parse::<f32>);
            match (numbers.next(), numbers.next(), numbers.next()) {
                (Some(Ok(x)), Some(Ok(y)), None) => Ok(Step::Click {
                    at: (x, y),
                    is_right: word == "rightclick",
                }),
                _ => Err(format!("{word} takes two numbers: across and down")),
            }
        }
        "quit" => alone(Step::Quit),
        _ => Err(format!("unknown step {word}")),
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
mod tests {
    use super::*;

    #[test]
    fn every_step_is_read() {
        let text = "# a made-up session\n\
                    type tax 2026\n\
                    burst report\r\n\
                    \n\
                    key PageDown\n\
                    key f5\n\
                    clear\n\
                    answer\n\
                    wait 250\n\
                    view tidy\n\
                    view all\n\
                    order modified\n\
                    more\n\
                    index\n\
                    repeat 600\n\
                    key F1\n\
                    steady\n\
                    shot pictures/after the search.png\n\
                    click 120 48.5\n\
                    rightclick 300 200\n\
                    wheel 900 400 -12\n\
                    scanned\n\
                    quit\n";
        let expected = vec![
            Step::Type("tax 2026".into()),
            Step::Burst("report".into()),
            Step::Key(Pressed::PageDown),
            Step::Key(Pressed::F5),
            Step::Clear,
            Step::Answer,
            Step::Wait(250),
            Step::View(true),
            Step::View(false),
            Step::Order(Column::Modified),
            Step::More,
            Step::Index,
            Step::Repeat(600),
            Step::Key(Pressed::F1),
            Step::Steady,
            Step::Shot("pictures/after the search.png".into()),
            Step::Click {
                at: (120.0, 48.5),
                is_right: false,
            },
            Step::Click {
                at: (300.0, 200.0),
                is_right: true,
            },
            Step::Wheel {
                at: (900.0, 400.0),
                lines: -12.0,
            },
            Step::Scanned,
            Step::Quit,
        ];
        assert_eq!(parse(text), Ok(expected));
    }

    /// What is typed is kept as written: spaces inside it and at its end are part of it.
    #[test]
    fn the_text_to_type_is_all_that_follows_the_one_space() {
        assert_eq!(parse("type  a  b "), Ok(vec![Step::Type(" a  b ".into())]));
        assert_eq!(
            parse("type \"two words\""),
            Ok(vec![Step::Type("\"two words\"".into())])
        );
    }

    #[test]
    fn every_key_has_its_name_in_any_case() {
        for (name, key) in [
            ("Enter", Pressed::Enter),
            ("escape", Pressed::Escape),
            ("BACKSPACE", Pressed::Backspace),
            ("Up", Pressed::Up),
            ("Down", Pressed::Down),
            ("PageUp", Pressed::PageUp),
            ("pagedown", Pressed::PageDown),
            ("Home", Pressed::Home),
            ("End", Pressed::End),
            ("F5", Pressed::F5),
        ] {
            assert_eq!(parse(&format!("key {name}")), Ok(vec![Step::Key(key)]));
        }
    }

    #[test]
    fn a_line_that_is_no_step_is_named_with_its_number() {
        for (text, part) in [
            ("clear\ndance", "line 2: unknown step dance"),
            ("key Tab", "line 1: unknown key Tab"),
            (
                "wait soon",
                "line 1: wait takes a whole number of milliseconds",
            ),
            ("repeat", "line 1: repeat takes a whole number of seconds"),
            ("view neat", "line 1: view takes all or tidy"),
            (
                "order date",
                "line 1: order takes path, name, size or modified",
            ),
            ("type", "line 1: type needs a text"),
            ("quit now", "line 1: quit takes nothing"),
        ] {
            let said = parse(text);
            assert!(
                said.as_ref().is_err_and(|why| why.contains(part)),
                "{text:?}: {said:?}"
            );
        }
    }
}
