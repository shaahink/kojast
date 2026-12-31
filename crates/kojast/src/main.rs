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
    Bounds, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Hints, NotAnswered, OUTPUT_BUFFER,
    PROTOCOL, Query, Reply, Service, Sort, View, ask, error_in, load, request, save, search,
    service_folder, status_text, unix_seconds, walk, watch, watch_and_serve,
};
use kojast_core::fault;

/// How long a search waits for the engine.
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
       kojast watch --root DIR [--serve] [--record-feed FILE]
       kojast --version

index   walks DIR and saves what it finds, replacing the previous index
search  asks the running engine (watch --serve), the one for DIR if there are several;
        with --saved it reads the saved index instead, with --index-file this one
        exit code 3: no engine is running for DIR
        lists entries whose name contains every word of QUERY, in any case and order;
        words in double quotes are one, and the quotes must reach kojast through the
        shell: '\"two words\"'; an empty QUERY lists all
        put -- before a QUERY that starts with a dash
        --limit N shows N of them at most, 0 shows all; without it, {DEFAULT_LIMIT};
        an engine sends at most {most} MiB; for more: kojast index, then --saved
        --view tidy hides and counts what tools make: .git, node_modules, build output,
        caches; --view all hides nothing; without it, {default_view}
        --problems N names at most N folders of each kind that could not be read or are
        not watched, 0 names all; without it, {DEFAULT_PROBLEMS}; they are always counted
watch   indexes DIR in memory and keeps up with its changes until its input ends;
        answers each input line with one line of JSON; a line is status, search QUERY
        or, to give a limit or a view, {{\"search\":\"QUERY\",\"limit\":N,\"view\":\"tidy\"}}
        with --serve, kojast search can ask it, and only you; it then goes on when its
        input ends, until it is stopped
        --record-feed also writes the raw bytes of the change feed to a new FILE,
        which must not be inside DIR
--version prints the version of this program and of the protocol it speaks
"
    )
}

/// The features that this crate has and the core has not, and whether it was built with them.
/// Every other one switches on that of the core with the same name, which tells of it.
const FEATURES: &[(&str, bool)] = &[
    (
        "deliberate-fault-drops-every-hundredth-entry",
        cfg!(feature = "deliberate-fault-drops-every-hundredth-entry"),
    ),
    (
        "deliberate-fault-ignores-every-fiftieth-event",
        cfg!(feature = "deliberate-fault-ignores-every-fiftieth-event"),
    ),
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
        query: String,
        json: bool,
        sort: Sort,
        limit: usize,
        view: View,
        problems: usize,
        source: Source,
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
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let list = |roots: &[PathBuf]| -> String {
                roots.iter().map(|root| format!("\n  {root:?}")).collect()
            };
            // `cargo xtask` tells by this code that shadow mode has found a difference.
            #[cfg(feature = "shadow-mode")]
            if let Some(kojast::Error::Differs(_)) = e.downcast_ref() {
                eprintln!("kojast: {e}");
                return ExitCode::from(4);
            }
            let (more, code) = match e.downcast_ref() {
                Some(NotAnswered::NoEngine { served, .. }) => {
                    let start = "; start one with: kojast watch --root DIR --serve, or search \
                                 the saved index with --saved";
                    let running = match &served[..] {
                        [] => String::new(),
                        served => format!("\nengines are running for:{}", list(served)),
                    };
                    (format!("{start}{running}"), 3)
                }
                Some(NotAnswered::WhichRoot(roots)) => {
                    (format!("; say which with --root:{}", list(roots)), 2)
                }
                Some(NotAnswered::Failed(_)) | None => (String::new(), 1),
            };
            eprintln!("kojast: {e}{more}");
            ExitCode::from(code)
        }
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
    if problems.is_some() && command != "search" {
        return Err("only search takes --problems".into());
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
            query,
            json,
            sort: sort.unwrap_or(Sort::Path),
            limit: limit.unwrap_or(DEFAULT_LIMIT),
            view: view.unwrap_or(DEFAULT_VIEW),
            problems: problems.unwrap_or(DEFAULT_PROBLEMS),
            source: if saved || file.is_some() {
                Source::Saved(file)
            } else {
                Source::Engine(root)
            },
        }),
        (Some("search"), ..) => Err("search takes one QUERY".into()),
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
            query,
            json,
            sort,
            limit,
            view,
            problems,
            source,
        } => {
            let query = Query {
                text: &query,
                sort,
                limit,
                view,
                problems,
            };
            let file = match source {
                Source::Engine(root) => {
                    out.write_all(&ask_engine(root.as_deref(), &query, json)?)?;
                    return Ok(out.flush()?);
                }
                Source::Saved(file) => file.map_or_else(default_index_file, Ok)?,
            };
            let index = load(&file)?;
            let now = unix_seconds(SystemTime::now())?;
            let answer = search(&index, &query, now)?;
            let mut out = io::BufWriter::with_capacity(OUTPUT_BUFFER, &mut out);
            if json {
                answer.write_json(&mut out)?;
                writeln!(out)?;
            } else {
                write!(out, "{}", answer.to_text(sort, HINTS))?;
            }
            out.flush()?;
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

/// The answer of a running engine: its own line of JSON, or the text for people.
fn ask_engine(root: Option<&Path>, query: &Query, json: bool) -> Result<Vec<u8>, Box<dyn Error>> {
    let asked = ask(&service_folder()?, root, &request(query), PATIENCE);
    for engine in asked.passed_over {
        eprintln!("kojast: {engine}");
    }
    shown(asked.answer?, query.sort, json)
}

/// What is printed of the line of an engine; an error if it says one.
fn shown(line: Vec<u8>, sort: Sort, json: bool) -> Result<Vec<u8>, Box<dyn Error>> {
    if let Some(why) = error_in(&line)? {
        return Err(format!("the engine could not answer: {why}").into());
    }
    if json {
        return Ok(line);
    }
    let reply: Reply = serde_json::from_slice(&line)?;
    Ok(reply.to_text(sort, HINTS).into_bytes())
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
        let product = concat!("kojast ", env!("CARGO_PKG_VERSION"), " (protocol 1)");
        assert_eq!(version(&[], &[]), product);
        let other = version(
            &[("a", false), ("b", true)],
            &[("c", false), ("shadow-mode", true)],
        );
        assert_eq!(other, format!("{product} [b, shadow-mode]"));
        let more = parse(["--version".into(), "more".into()].into_iter());
        assert!(more.is_err());
    }

    /// To see it fail, build the core alone with a fault: `cargo test -p kojast --bin kojast
    /// --features kojast-core/deliberate-fault-blocks-hide-nothing`, with
    /// `KOJAST_ALLOW_DELIBERATE_FAULT` set.
    #[test]
    fn a_fault_of_the_core_alone_is_told_by_the_version() {
        let version = version(&[], fault::FEATURES);
        let is_told = version.contains(" [") && version.contains("deliberate-fault-");
        assert_eq!(is_told, fault::ANY, "{version}");
    }

    /// The lines of the section `[features]` of a manifest.
    fn features_in(manifest: &str) -> Vec<String> {
        let lines = manifest.lines().skip_while(|line| *line != "[features]");
        let lines = lines.skip(1).take_while(|line| !line.starts_with('['));
        let lines = lines.filter(|line| !line.starts_with('#') && line.contains(" = "));
        lines.map(String::from).collect()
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
        let none = |(name, _): &(&str, bool)| format!("{name} = []");
        let of_core: Vec<String> = fault::FEATURES.iter().map(none).collect();
        assert_eq!(
            of_core,
            features_in(include_str!("../../kojast-core/Cargo.toml"))
        );

        let switch = |(name, _): &(&str, bool)| format!("{name} = [\"kojast-core/{name}\"]");
        let own = FEATURES.iter().map(none);
        let all: Vec<String> = own.chain(fault::FEATURES.iter().map(switch)).collect();
        assert_eq!(all, features_in(include_str!("../Cargo.toml")));
        assert!(all.len() > 10, "{all:?}");
    }

    /// The key alone makes it an error, whatever its value is.
    #[test]
    fn an_error_that_does_not_say_why_is_still_an_error() {
        for line in [r#"{"error":null}"#, r#"{"since":1,"error":7}"#] {
            for json in [true, false] {
                let shown = shown(line.into(), Sort::Path, json).map_err(|e| e.to_string());
                let expected = "the engine could not answer: it does not say why";
                assert_eq!(shown, Err(expected.into()), "{line}, json: {json}");
            }
        }
    }
}
