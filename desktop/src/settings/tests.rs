//! The tests of `settings.rs`, each in a temporary folder of its own.

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A folder of its own for one test, removed when the test is over.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> io::Result<Self> {
        let name = format!("kojast-desktop-settings-{name}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        // Dropped: the error that there is none, left over from a run before.
        drop(std::fs::remove_dir_all(&path));
        std::fs::create_dir_all(&path)?;
        Ok(Folder(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Dropped: the error. A folder that stays is in the system's place for such.
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// Settings of which none is the usual one.
pub fn chosen() -> Kept {
    Kept {
        root: "made up/with a space".into(),
        connect: Connect::Running,
        is_tidy: true,
        order: Order {
            by: By::Modified,
            descending: true,
        },
        name_share: 0.25,
        is_panel_open: true,
        stays_in_tray: false,
        leaves_after_opening: false,
        key_from_anywhere: "Win+F9".into(),
        place: Some(Place {
            at: Some((-40.0, 12.5)),
            size: (900.0, 500.0),
            scale: 1.5,
            is_maximized: true,
        }),
    }
}

#[test]
fn what_is_written_is_read_back_the_same() -> TestResult {
    let folder = Folder::new("round")?;
    // The folder of the settings is made with the first of them.
    let file = folder.0.join("Kojast").join("settings.json");
    assert_eq!(open(file.clone()).kept, Kept::default());
    for kept in [chosen(), Kept::default()] {
        write(&file, &kept, &open(file.clone()).kept)?;
        let opened = open(file.clone());
        assert_eq!((opened.kept, opened.wrong), (kept, None));
        assert_eq!(opened.file.as_ref(), Some(&file));
    }
    // Nothing is left beside it.
    assert_eq!(std::fs::read_dir(folder.0.join("Kojast"))?.count(), 1);
    Ok(())
}

/// A file of a later program, or one with a field fewer.
#[test]
fn a_field_it_does_not_know_is_passed_over() -> TestResult {
    let folder = Folder::new("unknown")?;
    let file = folder.0.join("settings.json");
    std::fs::write(
        &file,
        "\u{feff}{\"root\": \"made up\", \"a later one\": [1], \"is_tidy\": true}",
    )?;
    let opened = open(file);
    let expected = Kept {
        root: "made up".into(),
        is_tidy: true,
        ..Kept::default()
    };
    assert_eq!((opened.kept, opened.wrong), (expected, None));
    Ok(())
}

#[test]
fn a_broken_file_gives_the_usual_settings_and_is_left_as_it_is() -> TestResult {
    let folder = Folder::new("broken")?;
    let file = folder.0.join("settings.json");
    for broken in [
        "{\"root\": \"made up\",",
        "",
        "{\"connect\": \"sometimes\"}",
    ] {
        std::fs::write(&file, broken)?;
        let opened = open(file.clone());
        assert_eq!(opened.kept, Kept::default());
        let why = opened.wrong.unwrap_or_default();
        assert!(why.contains("settings.json") && why.contains("not understood"));
        // With no file to write to, it cannot be written over.
        assert_eq!(opened.file, None, "{broken}");
        assert_eq!(std::fs::read_to_string(&file)?, broken);
    }
    Ok(())
}

/// What a script chooses is not what the person chose: its window reads no settings and
/// writes none, unless the command line names a file for them.
#[test]
fn a_script_never_touches_the_real_file() {
    let script = Args {
        script: Some("keys.txt".into()),
        ..Args::default()
    };
    assert_eq!(file_for(&script), Ok(None));
    assert_eq!(of(&script), Opened::default());
    let named = Args {
        settings: Some("made-up.json".into()),
        ..script
    };
    assert_eq!(file_for(&named), Ok(Some("made-up.json".into())));
}

/// What `file` holds after the window has changed every field of its own in it, when it held
/// `text` before.
fn after_a_write(file: &Path, text: &str) -> Result<String, Box<dyn std::error::Error>> {
    std::fs::write(file, text)?;
    let opened = open(file.to_owned());
    assert_eq!(opened.wrong, None);
    write(file, &chosen(), &opened.kept)?;
    assert_eq!(open(file.to_owned()).kept, chosen(), "it was not written");
    Ok(std::fs::read_to_string(file)?)
}

#[test]
fn a_field_it_does_not_know_inside_the_order_stays_when_the_order_changes() -> TestResult {
    let folder = Folder::new("inside-order")?;
    let text = r#"{"order": {"by": "name", "descending": false, "then": "size"}}"#;
    let now = after_a_write(&folder.0.join("settings.json"), text)?;
    let now: serde_json::Value = serde_json::from_str(&now)?;
    assert_eq!(now["order"]["then"], "size");
    Ok(())
}

#[test]
fn a_field_it_does_not_know_inside_the_place_stays_when_the_place_changes() -> TestResult {
    let folder = Folder::new("inside-place")?;
    let text = r#"{"place": {"at": null, "size": [800, 600], "scale": 1,
        "is_maximized": false, "screen": {"name": "the left one"}}}"#;
    let now = after_a_write(&folder.0.join("settings.json"), text)?;
    let now: serde_json::Value = serde_json::from_str(&now)?;
    assert_eq!(now["place"]["screen"]["name"], "the left one");
    Ok(())
}

/// A long number, one with many decimals, one beyond every float, and one with a zero at
/// its end: each by itself, in a list, and inside an object that the window writes.
#[test]
fn a_number_that_fits_no_float_is_written_back_as_it_was() -> TestResult {
    let folder = Folder::new("numbers")?;
    let file = folder.0.join("settings.json");
    for number in [
        "123456789012345678901234567890",
        "0.12345678901234567890123456789",
        "1e400",
        "-2.50",
    ] {
        let text = format!(
            r#"{{"one": {number}, "list": [{number}],
                "order": {{"by": "size", "descending": false, "one": {number}}}}}"#
        );
        let now = after_a_write(&file, &text).map_err(|e| format!("{number}: {e}"))?;
        assert_eq!(now.matches(number).count(), 3, "{number}:\n{now}");
    }
    Ok(())
}

/// Somebody wrote such a value while the window runs, or a later version did.
#[test]
fn a_known_field_with_a_value_it_does_not_know_is_not_written_over() -> TestResult {
    let folder = Folder::new("unknown-value")?;
    let file = folder.0.join("settings.json");
    for text in [
        r#"{"connect": "sometimes"}"#,
        r#"{"order": {"by": "colour", "descending": true}}"#,
        r#"{"name_share": "wide"}"#,
    ] {
        std::fs::write(&file, text)?;
        let why = write(&file, &chosen(), &Kept::default()).map_err(|e| e.to_string());
        assert!(
            why.is_err_and(|why| why.contains("not understood")),
            "{text}"
        );
        assert_eq!(std::fs::read_to_string(&file)?, text);
    }
    Ok(())
}

/// Some editors begin a file with such a mark. What is read at the start is written to, too.
#[test]
fn a_file_that_begins_with_the_mark_of_its_encoding_gets_what_is_chosen() -> TestResult {
    let folder = Folder::new("mark")?;
    let now = after_a_write(
        &folder.0.join("settings.json"),
        "\u{feff}{\"a later one\": \"made up\"}",
    )?;
    let now: serde_json::Value = serde_json::from_str(now.trim_start_matches('\u{feff}'))?;
    assert_eq!(now["a later one"], "made up");
    Ok(())
}

/// What this program does not know is no reason to refuse the rest.
#[test]
fn a_number_beyond_every_float_in_a_field_it_does_not_know_is_passed_over() -> TestResult {
    let folder = Folder::new("beyond")?;
    let file = folder.0.join("settings.json");
    std::fs::write(&file, r#"{"a later one": 1e999, "is_tidy": true}"#)?;
    let opened = open(file);
    assert_eq!(opened.wrong, None);
    assert!(opened.kept.is_tidy);
    Ok(())
}

/// The window then writes all it has, and not only what was changed last.
#[test]
fn a_file_that_was_deleted_while_kojast_runs_is_made_again_whole() -> TestResult {
    let folder = Folder::new("deleted")?;
    let file = folder.0.join("settings.json");
    let before = chosen();
    let kept = Kept {
        name_share: 0.75,
        ..before.clone()
    };
    write(&file, &kept, &before)?;
    assert_eq!(open(file).kept, kept);
    Ok(())
}

#[test]
fn a_file_that_cannot_be_read_is_not_taken_for_one_that_is_not_there() -> TestResult {
    let folder = Folder::new("not-text")?;
    let file = folder.0.join("settings.json");
    let no_text = b"{\"root\": \"\xff\"}";
    std::fs::write(&file, no_text)?;
    assert!(write(&file, &chosen(), &Kept::default()).is_err());
    assert_eq!(std::fs::read(&file)?, no_text);
    Ok(())
}
