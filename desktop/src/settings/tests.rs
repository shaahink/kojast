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
