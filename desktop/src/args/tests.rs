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
