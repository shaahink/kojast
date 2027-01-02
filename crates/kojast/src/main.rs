//! The `kojast` command line. Reads arguments, calls the library, prints the
//! answer. Exit code 0 means answered (even if partial or empty), 1 that it
//! failed, 2 that the arguments were wrong or left it open which engine to ask, 3 that no
//! engine is running for the root.

use std::collections::HashSet;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use kojast::{
    Answered, Bounds, Client, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Hints, OUTPUT_BUFFER,
    PROTOCOL, Question, Service, Sort, Unanswered, View, Why, load, save, search, service_folder,
    status_text, unix_seconds, walk, watch, watch_and_serve,
};
use kojast_core::fault;

/// How long a search or a status waits for the engine.
const PATIENCE: Duration = Duration::from_secs(30);

/// How to get what a text answer leaves out.
const HINTS: Hints = Hints {
    all_rows: "; --limit 0 shows all",
    hidden: "; --view all shows them",
    all_problems: "; --problems 0 names all",
};

/// What an engine tells a client whose answer is larger than an engine sends.
const OR_SAVED: &str = ", or for all of it from a saved index, which has no such bound: \
                        kojast index --root DIR, then kojast search QUERY --saved";

fn usage() -> String {
    let default_view = format!("{DEFAULT_VIEW:?}").to_lowercase();
    let most = Bounds::default().answer >> 20;
    format!(
        "\
usage: kojast index --root DIR [--index-file FILE]
       kojast search QUERY [--root DIR | --saved | --index-file FILE] [--json]
                     [--sort path|size] [--limit N] [--view all|tidy] [--problems N]
       kojast status [--root DIR] [--json] [--problems N]
       kojast watch --root DIR [--serve] [--record-feed FILE]
       kojast --version

index   walks DIR and saves what it finds, replacing the previous index
search  asks the running engine (watch --serve), the one for DIR if there are several;
        with --saved it reads the saved index instead, with --index-file this one
        exit code 3: no engine is running for DIR
        lists entries whose name contains every word of QUERY, in any case and order;
        words in double quotes are one, and the quotes must reach kojast through the
        shell: '\"two words\"'; an empty QUERY lists all
        a full path in QUERY (C:\\dir, /dir, '\"/my dir\"') is a folder: only what is below
        it is listed; it is told by DIR as the index was given it or, by an engine, as the
        system resolves it, and one that the index does not have is an error
        ext:rs or 'ext:mp3;flac' finds files whose name ends so, '*.rs' folders too;
        audio: zip: doc: exe: image: video: find the files with the endings of that kind;
        file: finds files alone and folder: folders alone; each of these narrows the others
        not built, and refused by name so that none is looked for as letters by chance:
        the signs | ! < > * ?, any other word with a colon (size:1mb, regex:x), a part of
        a path (src/main) and a second folder; in double quotes each but the last is
        plain letters
        after the rows it says how QUERY was read: every word that it looked for, which
        endings and kind it kept to, and below which folder
        put -- before a QUERY that starts with a dash
        --json prints the engine's own line, whose field read says how QUERY was read;
        an error of the engine is then also one line of JSON on the error output, with
        the code that says what kind it is, if it has one: the line that begins with {{,
        for lines in words can stand before it (engines passed over) and after it
        a saved index refuses the same texts; the line of JSON is there for a folder only
        --limit N shows N of them at most, 0 shows all; without it, {DEFAULT_LIMIT};
        an engine sends at most {most} MiB; for more: kojast index, then --saved
        --view tidy hides and counts what tools make: .git, node_modules, build output,
        caches; --view all hides nothing; without it, {default_view}
        --problems N names at most N folders of each kind that could not be read or are
        not watched, 0 names all; without it, {DEFAULT_PROBLEMS}; they are always counted
status  asks the running engine how its index stands: its state, how many entries it
        has, whether anything may be missing and why, and which program it is; the one
        for DIR if there are several; exit codes as for search; --json prints the
        engine's own line, and its errors as for search
watch   indexes DIR in memory and keeps up with its changes until its input ends;
        answers each input line with one line of JSON; a line is status, search QUERY
        or, to give a limit or a view, {{\"search\":\"QUERY\",\"limit\":N,\"view\":\"tidy\"}}
        with --serve, kojast search and kojast status can ask it, and only you; it
        then goes on when its input ends, until it is stopped
        --record-feed also writes the raw bytes of the change feed to a new FILE,
        which must not be inside DIR
--version prints the version of this program and of the protocol it speaks
"
    )
}

/// The features that this crate has and the core has not, and whether it was built with them.
/// Every other one switches on that of the core with the same name, which tells of it.
const FEATURES: &[(&str, bool)] = kojast_core::features![
    "deliberate-fault-drops-every-hundredth-entry",
    "deliberate-fault-ignores-every-fiftieth-event",
];

/// A program with a feature is not the product: each only breaks it or slows it down for a
/// check. So it is named.
fn version(own: &[(&str, bool)], of_core: &[(&str, bool)]) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let on = own.iter().chain(of_core).filter(|(_, is_on)| *is_on);
    let on: Vec<&str> = on.map(|(name, _)| *name).collect();
    let built_with = match &on[..] {
        [] => String::new(),
        on => format!(" [{}]", on.join(", ")),
    };
    format!("kojast {version} (protocol {PROTOCOL}){built_with}")
}

enum Command {
    Index {
        root: PathBuf,
        file: Option<PathBuf>,
    },
    Search {
        question: Question,
        json: bool,
        source: Source,
    },
    Status {
        root: Option<PathBuf>,
        json: bool,
        problems: usize,
    },
    Watch {
        root: PathBuf,
        record: Option<PathBuf>,
        serve: bool,
    },
    Version,
}

/// Where a search gets its answer.
enum Source {
    /// The engine for this root, or the only one.
    Engine(Option<PathBuf>),
    /// A saved index: this file, or the user's own.
    Saved(Option<PathBuf>),
}

fn main() -> ExitCode {
    let command = match parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(why) => {
            eprintln!("kojast: {why}\n{}", usage());
            return ExitCode::from(2);
        }
    };
    // Only a search can be answered from a saved index.
    let or_saved = if matches!(command, Command::Search { .. }) {
        ", or search the saved index with --saved"
    } else {
        ""
    };
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // `cargo xtask` tells by this code that shadow mode has found a difference.
            #[cfg(feature = "shadow-mode")]
            if let Some(kojast::Error::Differs(_)) = e.downcast_ref() {
                eprintln!("kojast: {e}");
                return ExitCode::from(4);
            }
            let (more, code) = advice(e.downcast_ref().map(Unanswered::why), or_saved);
            eprintln!("kojast: {e}{more}");
            ExitCode::from(code)
        }
    }
}

/// What is said after an error, and the exit code.
fn advice(why: Option<&Why>, or_saved: &str) -> (String, u8) {
    let list = |roots: &[PathBuf]| -> String {
        roots.iter().map(|root| format!("\n  {root:?}")).collect()
    };
    match why {
        Some(Why::NoEngine { served, .. }) => {
            let start = "; start one with: kojast watch --root DIR --serve";
            let running = match &served[..] {
                [] => String::new(),
                served => format!("\nengines are running for:{}", list(served)),
            };
            (format!("{start}{or_saved}{running}"), 3)
        }
        Some(Why::WhichRoot(roots)) => (format!("; say which with --root:{}", list(roots)), 2),
        Some(Why::TimedOut(_)) => ("; ask again in a moment".into(), 1),
        _ => (String::new(), 1),
    }
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let command = args.next().ok_or("no command given")?;
    if command == "--version" {
        return match args.next() {
            None => Ok(Command::Version),
            Some(more) => Err(format!("--version takes nothing, not {more:?}")),
        };
    }
    let (mut root, mut file, mut query) = (None, None, None);
    let (mut json, mut sort, mut limit, mut view, mut record) = (false, None, None, None, None);
    let (mut problems, mut options_ended) = (None, false);
    let (mut saved, mut serve) = (false, false);
    let mut given = HashSet::new();
    while let Some(arg) = args.next() {
        // Else all but the last would be passed over, such as one of two roots.
        let is_option = !options_ended && arg.as_encoded_bytes().starts_with(b"-");
        if is_option && !given.insert(arg.clone()) {
            return Err(format!("{} is given twice", arg.to_string_lossy()));
        }
        let mut value = || args.next().ok_or(format!("{arg:?} needs a value"));
        match arg.to_str() {
            Some("--") if !options_ended => options_ended = true,
            Some("--root") if !options_ended => root = Some(PathBuf::from(value()?)),
            Some("--index-file") if !options_ended => file = Some(PathBuf::from(value()?)),
            Some("--record-feed") if !options_ended => record = Some(PathBuf::from(value()?)),
            Some("--json") if !options_ended => json = true,
            Some("--saved") if !options_ended => saved = true,
            Some("--serve") if !options_ended => serve = true,
            Some("--sort") if !options_ended => {
                sort = Some(match value()?.to_str() {
                    Some("path") => Sort::Path,
                    Some("size") => Sort::Size,
                    _ => return Err("--sort takes path or size".into()),
                });
            }
            Some("--limit") if !options_ended => {
                // Dropped: why it is no number. The error below says what is wanted.
                let number = value()?.to_str().and_then(|text| text.parse().ok());
                limit = Some(number.ok_or("--limit takes a whole number, 0 for all")?);
            }
            Some("--problems") if !options_ended => {
                // Dropped: why it is no number. The error below says what is wanted.
                let number = value()?.to_str().and_then(|text| text.parse().ok());
                problems = Some(number.ok_or("--problems takes a whole number, 0 for all")?);
            }
            Some("--view") if !options_ended => {
                view = Some(match value()?.to_str() {
                    Some("all") => View::All,
                    Some("tidy") => View::Tidy,
                    _ => return Err("--view takes all or tidy".into()),
                });
            }
            Some(option) if !options_ended && option.starts_with('-') => {
                return Err(format!("unknown option {option}"));
            }
            Some(text) if query.is_none() => query = Some(text.to_string()),
            Some(text) => return Err(format!("unexpected argument {text:?}")),
            None => return Err(format!("{arg:?} is not valid Unicode")),
        }
    }
    if record.is_some() && command != "watch" {
        return Err("only watch takes --record-feed".into());
    }
    if limit.is_some() && command != "search" {
        return Err("only search takes --limit".into());
    }
    if view.is_some() && command != "search" {
        return Err("only search takes --view".into());
    }
    if problems.is_some() && command != "search" && command != "status" {
        return Err("only search and status take --problems".into());
    }
    if saved && command != "search" {
        return Err("only search takes --saved".into());
    }
    if serve && command != "watch" {
        return Err("only watch takes --serve".into());
    }
    match (command.to_str(), root, query) {
        (Some("index"), Some(root), None) if !json && sort.is_none() => {
            Ok(Command::Index { root, file })
        }
        (Some("index"), ..) => Err("index takes --root DIR and --index-file only".into()),
        (Some("search"), Some(_), Some(_)) if saved || file.is_some() => {
            Err("--root asks an engine; it does not go with --saved or --index-file".into())
        }
        (Some("search"), root, Some(query)) => Ok(Command::Search {
            question: Question::new(query)
                .sort(sort.unwrap_or(Sort::Path))
                .limit(limit.unwrap_or(DEFAULT_LIMIT))
                .view(view.unwrap_or(DEFAULT_VIEW))
                .problems(problems.unwrap_or(DEFAULT_PROBLEMS)),
            json,
            source: if saved || file.is_some() {
                Source::Saved(file)
            } else {
                Source::Engine(root)
            },
        }),
        (Some("search"), ..) => Err("search takes one QUERY".into()),
        (Some("status"), root, None) if sort.is_none() && file.is_none() => Ok(Command::Status {
            root,
            json,
            problems: problems.unwrap_or(DEFAULT_PROBLEMS),
        }),
        (Some("status"), ..) => Err("status takes --root DIR, --json and --problems only".into()),
        (Some("watch"), Some(root), None) if !json && sort.is_none() && file.is_none() => {
            Ok(Command::Watch {
                root,
                record,
                serve,
            })
        }
        (Some("watch"), ..) => Err("watch takes --root DIR, --serve and --record-feed only".into()),
        _ => Err(format!("unknown command {command:?}")),
    }
}

fn run(command: Command) -> Result<(), Box<dyn Error>> {
    let mut out = io::stdout().lock();
    match command {
        Command::Version => writeln!(out, "{}", version(FEATURES, fault::FEATURES))?,
        Command::Index { root, file } => {
            let index = walk(&root)?;
            let file = match file {
                Some(file) => file,
                None => {
                    let file = default_index_file()?;
                    if let Some(folder) = file.parent() {
                        fs::create_dir_all(folder)?;
                    }
                    file
                }
            };
            save(&index, &file)?;
            let now = unix_seconds(SystemTime::now())?;
            writeln!(out, "{} entries saved to {file:?}", index.entries.len())?;
            write!(out, "{}", status_text(&index, now))?;
        }
        Command::Search {
            question,
            json,
            source,
        } => {
            let sort = question.query().sort;
            let file = match source {
                Source::Engine(root) => {
                    let answered = told(client(root)?.search(&question), json)?;
                    if json {
                        out.write_all(answered.line())?;
                    } else {
                        write!(out, "{}", answered.read()?.to_text(sort, HINTS))?;
                    }
                    return Ok(out.flush()?);
                }
                Source::Saved(file) => file.map_or_else(default_index_file, Ok)?,
            };
            let index = load(&file)?;
            let now = unix_seconds(SystemTime::now())?;
            let answer = search(&index, &question.query(), now).inspect_err(|why| {
                if let (true, kojast::Error::NotInIndex(refused)) = (json, why) {
                    eprintln!("{}", refused.line());
                }
            })?;
            let mut out = io::BufWriter::with_capacity(OUTPUT_BUFFER, &mut out);
            if json {
                answer.write_json(&mut out)?;
                writeln!(out)?;
            } else {
                write!(out, "{}", answer.to_text(sort, HINTS))?;
            }
            out.flush()?;
        }
        Command::Status {
            root,
            json,
            problems,
        } => {
            let answered = told(client(root)?.status(problems), json)?;
            if json {
                out.write_all(answered.line())?;
            } else {
                let report = answered.read()?;
                write!(out, "{}", report.to_text(answered.engine(), HINTS))?;
            }
        }
        Command::Watch {
            root,
            record,
            serve,
        } => {
            drop(out); // Another thread writes the answers.
            if let Some(record) = &record {
                refuse_inside(&root, record)?;
            }
            let record = record.map(fs::File::create_new).transpose()?;
            let input = io::BufReader::new(io::stdin());
            if !serve {
                return Ok(watch(&root, record, input, io::stdout())?);
            }
            let mut service = Service::of_this_user()?;
            service.or_else = OR_SAVED.into();
            // A program in the background that reads from its terminal is stopped on
            // Linux, and would keep its place while it is.
            let is_terminal = io::stdin().is_terminal();
            let input = (!is_terminal).then(|| Box::new(input) as _);
            let out = io::stdout();
            return Ok(watch_and_serve(
                &root,
                record,
                input,
                out,
                &service,
                io::stderr(),
            )?);
        }
    }
    out.flush()?;
    Ok(())
}

/// An error if the new file `record` would be inside `root`, by whatever path: there each
/// batch written to it is a change, which makes the next batch, without end.
fn refuse_inside(root: &Path, record: &Path) -> Result<(), String> {
    let resolve = |path: &Path| {
        let resolved = fs::canonicalize(path);
        resolved.map_err(|e| format!("cannot open {path:?}: {e}"))
    };
    let folder = match record.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    if resolve(folder)?.starts_with(resolve(root)?) {
        return Err(format!(
            "the file for --record-feed, {record:?}, is inside the root {root:?}: writing to it \
             would be a change to record, without end"
        ));
    }
    Ok(())
}

/// The client for the engine of `root`, or for the only one.
fn client(root: Option<PathBuf>) -> Result<Client, Box<dyn Error>> {
    let client = Client::new(service_folder()?, PATIENCE);
    Ok(match root {
        Some(root) => client.root(root),
        None => client,
    })
}

/// What came of a question, as it was given: the engines that were passed over on the way
/// are told first, answered or not. With `--json` an error of the engine is passed on as
/// well, as a line of JSON with its code, before `main` says it in words.
fn told<T>(asked: Result<Answered<T>, Unanswered>, json: bool) -> Result<Answered<T>, Unanswered> {
    let passed_over = match &asked {
        Ok(answered) => answered.passed_over(),
        Err(unanswered) => unanswered.passed_over(),
    };
    for engine in passed_over {
        eprintln!("kojast: {engine}");
    }
    if let (true, Err(Why::Refused(refused))) = (json, asked.as_ref().map_err(Unanswered::why)) {
        eprintln!("{}", refused.line());
    }
    asked
}

/// One index per user, in the system's place for files that can be rebuilt.
fn default_index_file() -> Result<PathBuf, String> {
    let folder = |name| {
        let folder = std::env::var_os(name).map(PathBuf::from);
        folder.filter(|folder| folder.is_absolute())
    };
    let cache = if cfg!(windows) {
        folder("LOCALAPPDATA")
    } else {
        folder("XDG_CACHE_HOME").or_else(|| Some(folder("HOME")?.join(".cache")))
    };
    let cache = cache.ok_or("no cache folder is set for this user; use --index-file FILE")?;
    Ok(cache.join("kojast").join("index.kojast-index"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_can_be_asked_for() {
        let command = parse(["--version".into()].into_iter());
        assert!(command.is_ok(), "{:?}", command.err());
        let product = concat!("kojast ", env!("CARGO_PKG_VERSION"), " (protocol 2)");
        assert_eq!(version(&[], &[]), product);
        let other = version(
            &[("a", false), ("b", true)],
            &[("c", false), ("shadow-mode", true)],
        );
        assert_eq!(other, format!("{product} [b, shadow-mode]"));
        let more = parse(["--version".into(), "more".into()].into_iter());
        assert!(more.is_err());
    }

    /// W39-3. Exit code 3, and to start an engine, is for "no engine" alone: when the time has
    /// run out one may be starting, and a script that starts another would be wrong.
    #[test]
    fn a_question_whose_time_ran_out_is_to_be_asked_again() {
        let late = Why::TimedOut("no answer from the engine: it is still starting".into());
        let again = ("; ask again in a moment".to_string(), 1);
        assert_eq!(advice(Some(&late), ", or else"), again);
        let failed = Why::Failed("cannot look".into());
        assert_eq!(advice(Some(&failed), ", or else"), (String::new(), 1));
        let (asked, served) = (None, Vec::new());
        let (start, code) = advice(Some(&Why::NoEngine { asked, served }), ", or else");
        assert!(
            start.contains("--serve, or else") && code == 3,
            "{start} {code}"
        );
    }

    /// The lines of the section `[features]` of a manifest, without their spaces.
    fn features_in(manifest: &str) -> Vec<String> {
        let lines = manifest.lines().skip_while(|line| *line != "[features]");
        let lines = lines.skip(1).take_while(|line| !line.starts_with('['));
        let lines = lines.map(|line| line.split_whitespace().collect::<String>());
        let is_told = |line: &String| !line.is_empty() && !line.starts_with('#');
        lines.filter(is_told).collect()
    }

    #[test]
    fn a_feature_is_seen_however_its_line_is_spaced() {
        let manifest =
            "[a]\nb = []\n[features]\nc = []\n\n# d = []\ne=[]\n f  =  [\"c\"]\n[g]\nh = []\n";
        assert_eq!(features_in(manifest), ["c=[]", "e=[]", "f=[\"c\"]"]);
    }

    /// So that a new one cannot be left out of `--version`.
    #[test]
    fn every_feature_is_told_by_the_version() {
        let none = |(name, _): &(&str, bool)| format!("{name}=[]");
        let of_core: Vec<String> = fault::FEATURES.iter().map(none).collect();
        assert_eq!(
            of_core,
            features_in(include_str!("../../kojast-core/Cargo.toml"))
        );

        let switch = |(name, _): &(&str, bool)| format!("{name}=[\"kojast-core/{name}\"]");
        let own = FEATURES.iter().map(none);
        let all: Vec<String> = own.chain(fault::FEATURES.iter().map(switch)).collect();
        assert_eq!(all, features_in(include_str!("../Cargo.toml")));
        assert!(all.len() > 10, "{all:?}");
    }
}
