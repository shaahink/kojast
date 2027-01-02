//! The command line of the window. No input or output: the words come in, and what was
//! asked for, or what is wrong with them, goes out.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::platform::instance::What;

/// What a window started without a console cannot print, so it shows it.
pub const USAGE: &str = "\
usage: kojast-desktop [DIR | --root DIR] [--engine FILE] [--connect auto|own|running]
                      [--settings FILE] [--script FILE] [--timing-log FILE]
                      [--show | --toggle | --search TEXT | --quit] [--new-instance]
                      [--background]

DIR          the folder to search; without it the one of the last time, and the first
             time the window asks for one
--engine     the kojast program to start; without it the one beside this program,
             else the one on the PATH
--connect    auto: use the engine that already serves DIR (kojast watch --serve),
                   and start one if none does; this is the default
             own: start an engine that ends with this window; if Kojast has already
                  started one that serves DIR, use that (end it first with --quit
                  for a new one), and use no engine that somebody else started
             running: only use an engine that already serves DIR
--settings   where what is chosen is kept; without it the user's own settings.json,
             and nowhere with --script
--show, --toggle, --search TEXT, --quit
             asks it of the Kojast that runs: to come to the front, or to go if it is
             there; to search for TEXT; to end with its engine. A start with none of them
             is --show
--new-instance
             a window beside the one that runs
--background starts with the window put away, as at sign-in
--script     plays key presses from FILE, to measure the window (see its README)
--timing-log writes one line for each question asked to a new FILE: times, counts
             and the text that was searched for";

/// Which engine the window uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Connect {
    /// The one that serves the root, else one of its own.
    #[default]
    Auto,
    /// One of its own, or one that Kojast had started already; none of somebody else's.
    Own,
    /// Only one that serves the root.
    Running,
}

/// What the command line asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// The folder to search.
    pub root: Option<PathBuf>,
    /// The engine's program.
    pub engine: Option<PathBuf>,
    /// Which engine to use, if it is said.
    pub connect: Option<Connect>,
    /// What the Kojast that runs is asked, or the first one does.
    pub what: What,
    /// This window runs beside any other.
    pub new_instance: bool,
    /// The window is not shown at the start.
    pub background: bool,
    /// Where the settings are kept.
    pub settings: Option<PathBuf>,
    /// Key presses to play.
    pub script: Option<PathBuf>,
    /// Where to write what each question took.
    pub timing_log: Option<PathBuf>,
}

impl Args {
    /// Whether the window starts put away. `root` is the folder that the settings hold:
    /// without any there is a question to answer, and a window is to be seen. So it is for a
    /// script, which shows and hides the window itself.
    pub fn starts_away(&self, root: &str) -> bool {
        let has_folder = self.root.is_some() || !root.is_empty();
        self.background && has_folder && self.script.is_none()
    }
}

/// Reads the words after the program's name: what is asked for, and what is wrong with the
/// words if anything is, without the usage; `--help` is such a fault, with nothing wrong.
/// With a fault nothing is asked for but the script that was named before it, so that a
/// script can take a picture of the page that says what is wrong.
pub fn parse(words: impl IntoIterator<Item = OsString>) -> (Args, Option<String>) {
    let mut args = Args::default();
    match read(words, &mut args) {
        Ok(()) => (args, None),
        Err(why) => {
            let script = args.script.take();
            let only_the_script = Args {
                script,
                ..Args::default()
            };
            (only_the_script, Some(why))
        }
    }
}

fn read(words: impl IntoIterator<Item = OsString>, args: &mut Args) -> Result<(), String> {
    let mut words = words.into_iter();
    let (mut given, mut options_ended) = (Vec::new(), false);
    while let Some(word) = words.next() {
        let option = word
            .to_str()
            .filter(|word| !options_ended && word.starts_with('-'));
        let Some(option) = option else {
            if args.root.replace(word.into()).is_some() {
                return Err("the window searches one folder".into());
            }
            continue;
        };
        if given.contains(&word) {
            return Err(format!("{option} is given twice"));
        }
        given.push(word.clone());
        let mut value = || words.next().ok_or(format!("{option} needs a value"));
        match option {
            "--" => options_ended = true,
            "--help" | "-h" => return Err("help was asked for".into()),
            "--root" => {
                if args.root.replace(value()?.into()).is_some() {
                    return Err("the window searches one folder".into());
                }
            }
            "--engine" => args.engine = Some(value()?.into()),
            "--show" => args.what = What::Show,
            "--toggle" => args.what = What::Toggle,
            "--quit" => args.what = What::Quit,
            "--search" => {
                args.what = What::Search(value()?.to_string_lossy().into_owned());
            }
            "--new-instance" => args.new_instance = true,
            "--background" => args.background = true,
            "--settings" => args.settings = Some(value()?.into()),
            "--script" => args.script = Some(value()?.into()),
            "--timing-log" => args.timing_log = Some(value()?.into()),
            "--connect" => {
                args.connect = Some(match value()?.to_str() {
                    Some("auto") => Connect::Auto,
                    Some("own") => Connect::Own,
                    Some("running") => Connect::Running,
                    _ => return Err("--connect takes auto, own or running".into()),
                });
            }
            _ => return Err(format!("unknown option {option}")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
