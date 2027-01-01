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
             own: always start an engine of this window's own, which ends with it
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
    /// Always one of its own.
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
mod tests {
    use super::*;

    fn parsed(words: &[&str]) -> Result<Args, String> {
        match parse(words.iter().map(OsString::from)) {
            (args, None) => Ok(args),
            (_, Some(why)) => Err(why),
        }
    }

    #[test]
    fn a_script_named_before_a_fault_is_all_that_is_kept() {
        let words = ["--root", "made up", "--script", "keys.txt", "--rot"];
        let (args, why) = parse(words.iter().map(OsString::from));
        let expected = Args {
            script: Some("keys.txt".into()),
            ..Args::default()
        };
        assert_eq!(args, expected);
        assert_eq!(why.as_deref(), Some("unknown option --rot"));
    }

    #[test]
    fn no_words_ask_for_nothing_in_particular() {
        assert_eq!(parsed(&[]), Ok(Args::default()));
        assert_eq!(Args::default().connect, None);
    }

    #[test]
    fn every_option_is_read() {
        let args = parsed(&[
            "--root",
            "made up",
            "--engine",
            "bin/kojast",
            "--connect",
            "own",
            "--settings",
            "kept.json",
            "--search",
            "two words",
            "--new-instance",
            "--background",
            "--script",
            "keys.txt",
            "--timing-log",
            "times.log",
        ]);
        let expected = Args {
            root: Some("made up".into()),
            engine: Some("bin/kojast".into()),
            connect: Some(Connect::Own),
            settings: Some("kept.json".into()),
            what: What::Search("two words".into()),
            new_instance: true,
            background: true,
            script: Some("keys.txt".into()),
            timing_log: Some("times.log".into()),
        };
        assert_eq!(args, Ok(expected));
        let connect = |word| parsed(&["--connect", word]).map(|args| args.connect);
        assert_eq!(connect("auto"), Ok(Some(Connect::Auto)));
        assert_eq!(connect("running"), Ok(Some(Connect::Running)));
    }

    #[test]
    fn the_root_can_stand_alone() {
        let root = |words: &[&str]| parsed(words).map(|args| args.root);
        assert_eq!(root(&["made up"]), Ok(Some("made up".into())));
        assert_eq!(
            root(&["--connect", "own", "made up"]),
            Ok(Some("made up".into()))
        );
        // After `--` a root may begin with a dash.
        assert_eq!(root(&["--", "-odd"]), Ok(Some("-odd".into())));
    }

    #[test]
    fn what_is_wrong_is_said() {
        for (words, part) in [
            (&["--root"][..], "--root needs a value"),
            (
                &["--connect", "sometimes"],
                "--connect takes auto, own or running",
            ),
            (&["--rot", "x"], "unknown option --rot"),
            (&["a", "b"], "one folder"),
            (&["--root", "a", "b"], "one folder"),
            (&["--root", "a", "--root", "b"], "--root is given twice"),
            (&["--help"], "help"),
            (&["-h"], "help"),
        ] {
            let said = parsed(words);
            assert!(
                said.as_ref().is_err_and(|why| why.contains(part)),
                "{words:?}: {said:?}"
            );
        }
    }
}
