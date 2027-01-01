//! The pictures of six states of the window, to see that a change of its code changes
//! nothing of what it draws (`tracker/desktop/plan.md`, DK1b).
//!
//! Two of the tests here are left out of a usual run, since one opens a window and the
//! other needs pictures to compare:
//!
//! ```text
//! KOJAST_PICTURES=DIR         cargo test --test same_pictures -- --ignored played
//!   and with KOJAST_TIMING_LOG=FILE the window writes its timings of that play to FILE
//! KOJAST_PICTURES=DIR KOJAST_PICTURES_BEFORE=OTHER \
//!                             cargo test --test same_pictures -- --ignored are_the_same
//! ```
//!
//! The first plays `scripts/no-folder.script` and `scripts/six-states.script` on a tree of
//! made-up names in a temporary folder and leaves six pictures in `DIR`. It needs the
//! engine, built in release at the root of the repository. The second compares two such
//! folders pixel by pixel.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The six pictures that the two scripts take.
const PICTURES: [&str; 6] = [
    "1-no-folder.png",
    "2-list.png",
    "3-no-match.png",
    "4-panel.png",
    "5-help.png",
    "6-tidy.png",
];

/// The tree: each file with its size in bytes. Names that nobody has. `.git` and
/// `node_modules` are what the tidy view leaves out.
const FILES: [(&str, usize); 12] = [
    ("reports/annual report 2025.txt", 2048),
    ("reports/annual report 2026.txt", 4096),
    ("reports/notes on the report.md", 300),
    ("reports/figures.csv", 70_000),
    ("atlas/readme.md", 1200),
    ("atlas/src/main.rs", 5000),
    ("atlas/src/report.rs", 900),
    ("atlas/.git/config", 120),
    ("atlas/.git/objects/pack/made-up.pack", 250_000),
    ("web/package.json", 400),
    ("web/node_modules/left-pad/index.js", 640),
    ("music/evening report.flac", 3_000_000),
];

/// The moment every entry of the tree was changed last: 2026-03-04 05:06 UTC.
const CHANGED: u64 = 1_772_600_760;

/// A folder of this test in the system's place for such, emptied first and removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> std::io::Result<Self> {
        let name = format!("kojast-desktop-{name}-{}", std::process::id());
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

/// Opens a file or a folder to set its times.
fn to_set_times(path: &Path) -> std::io::Result<File> {
    let mut options = File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS, without which a folder is
        // not opened.
        options.access_mode(0x0100).custom_flags(0x0200_0000);
    }
    #[cfg(not(windows))]
    options.read(true);
    options.open(path)
}

/// Makes the tree below `root`, every entry changed last at the same moment, so that the
/// column of times is the same in every run.
fn make_tree(root: &Path) -> std::io::Result<()> {
    let mut made = BTreeSet::from([root.to_path_buf()]);
    for (name, size) in FILES {
        let path = root.join(name);
        let above = path.ancestors().skip(1);
        made.extend(
            above
                .take_while(|folder| folder.starts_with(root))
                .map(PathBuf::from),
        );
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&path, vec![b'.'; size])?;
        made.insert(path);
    }
    let changed = SystemTime::UNIX_EPOCH + Duration::from_secs(CHANGED);
    // Last of all: making an entry changes the time of its folder.
    for path in made {
        to_set_times(&path)?.set_modified(changed)?;
    }
    Ok(())
}

/// Runs the window until its script closes it. It is ended after `patience` if it has not.
fn play(window: &mut Command, patience: Duration) -> TestResult {
    let mut child = window.spawn()?;
    let until = Instant::now() + patience;
    loop {
        if let Some(status) = child.try_wait()? {
            return match status.success() {
                true => Ok(()),
                false => Err(format!("the window ended with {status}").into()),
            };
        }
        if Instant::now() > until {
            child.kill()?;
            child.wait()?;
            return Err(format!("the window was still there after {patience:?}").into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The engine that was built in release into the folder the window was built into.
fn engine() -> Result<PathBuf, String> {
    let window = Path::new(env!("CARGO_BIN_EXE_kojast-desktop"));
    let target = window
        .ancestors()
        .nth(2)
        .ok_or("the window is in no folder")?;
    let name = format!("kojast{}", std::env::consts::EXE_SUFFIX);
    let engine = target.join("release").join(name);
    match engine.is_file() {
        true => Ok(engine),
        false => Err(format!(
            "no engine at {}: build it with `cargo build --release -p kojast` at the root",
            engine.display()
        )),
    }
}

/// The folder that a variable of the environment names.
fn folder_in(variable: &str) -> Result<PathBuf, String> {
    let folder = std::env::var_os(variable);
    let folder = folder.ok_or(format!("{variable} names no folder"))?;
    std::path::absolute(&folder).map_err(|e| format!("{variable}: {e}"))
}

#[test]
#[ignore = "opens a window; KOJAST_PICTURES names the folder for the pictures"]
fn the_six_states_are_played() -> TestResult {
    let pictures = folder_in("KOJAST_PICTURES")?;
    std::fs::create_dir_all(&pictures)?;
    let folder = Folder::new("pictures")?;
    let tree = folder.0.join("tree");
    std::fs::create_dir(&tree)?;
    make_tree(&tree)?;
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts");

    // The pictures are named in the scripts, and written where the window runs.
    let window = || {
        let mut window = Command::new(env!("CARGO_BIN_EXE_kojast-desktop"));
        window.current_dir(&pictures);
        window
    };
    let script = scripts.join("no-folder.script");
    play(
        window().arg("--script").arg(script),
        Duration::from_secs(60),
    )?;
    let script = scripts.join("six-states.script");
    let mut with_folder = window();
    with_folder.arg("--root").arg(&tree);
    with_folder
        .args(["--connect", "own"])
        .arg("--engine")
        .arg(engine()?);
    // The timings of this play, if a file is named for them (`--timing-log`).
    if let Some(log) = std::env::var_os("KOJAST_TIMING_LOG") {
        with_folder.arg("--timing-log").arg(log);
    }
    play(
        with_folder.arg("--script").arg(script),
        Duration::from_secs(180),
    )?;

    // Six states, so six pictures of which no two are the same.
    let mut taken = Vec::new();
    for name in PICTURES {
        assert!(pictures.join(name).is_file(), "{name} was not written");
        let picture = read(&pictures.join(name))?;
        assert!(
            !taken.contains(&picture),
            "{name} shows what a picture before it shows"
        );
        taken.push(picture);
    }
    Ok(())
}

/// One picture: its width, its height, and the bytes of its pixels.
type Picture = (u32, u32, Vec<u8>);

fn read(path: &Path) -> Result<Picture, Box<dyn std::error::Error>> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info()?;
    let size = reader
        .output_buffer_size()
        .ok_or("the picture is too large")?;
    let mut pixels = vec![0; size];
    let frame = reader.next_frame(&mut pixels)?;
    pixels.truncate(frame.buffer_size());
    Ok((frame.width, frame.height, pixels))
}

/// The names of the pictures in a folder.
fn pictures_in(folder: &Path) -> std::io::Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(folder)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if name.ends_with(".png") {
            names.insert(name);
        }
    }
    Ok(names)
}

/// What differs between the pictures of two folders, one line for each picture that is not
/// the same in both: it is in one only, it has another size, or some of its pixels differ,
/// with how many, the first of them and the rectangle that holds them all.
fn differences(one: &Path, two: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let (in_one, in_two) = (pictures_in(one)?, pictures_in(two)?);
    if in_one.is_empty() && in_two.is_empty() {
        return Err("neither folder has a picture: nothing was compared".into());
    }
    let mut said = Vec::new();
    for name in in_one.union(&in_two) {
        match (in_one.contains(name), in_two.contains(name)) {
            (true, false) => said.push(format!("{name}: only in {}", one.display())),
            (false, _) => said.push(format!("{name}: only in {}", two.display())),
            (true, true) => {
                let (first, second) = (read(&one.join(name))?, read(&two.join(name))?);
                said.extend(difference(&first, &second).map(|what| format!("{name}: {what}")));
            }
        }
    }
    Ok(said)
}

/// What differs between two pictures, if anything does.
fn difference(one: &Picture, two: &Picture) -> Option<String> {
    let ((width, height, pixels), (other_width, other_height, others)) = (one, two);
    if (width, height, pixels.len()) != (other_width, other_height, others.len()) {
        return Some(format!(
            "{width} by {height} in one and {other_width} by {other_height} in the other"
        ));
    }
    // The bytes of one pixel: the pictures of the window have four.
    let each = pixels.len() / (*width as usize * *height as usize).max(1);
    let pairs = pixels.chunks(each.max(1)).zip(others.chunks(each.max(1)));
    let differing = pairs.enumerate().filter(|(_, (a, b))| a != b);
    let places: Vec<(usize, usize)> = differing
        .map(|(at, _)| (at % *width as usize, at / *width as usize))
        .collect();
    let (first_x, first_y) = *places.first()?;
    let across = places.iter().map(|(x, _)| *x);
    let down = places.iter().map(|(_, y)| *y);
    Some(format!(
        "pixels that differ: {}; the first at {first_x} across and {first_y} down; all within \
         {}..={} across and {}..={} down",
        places.len(),
        across.clone().min()?,
        across.max()?,
        down.clone().min()?,
        down.max()?
    ))
}

#[test]
#[ignore = "compares the pictures in KOJAST_PICTURES with those in KOJAST_PICTURES_BEFORE"]
fn the_pictures_of_the_two_folders_are_the_same() -> TestResult {
    let (now, before) = (
        folder_in("KOJAST_PICTURES")?,
        folder_in("KOJAST_PICTURES_BEFORE")?,
    );
    let said = differences(&before, &now)?;
    assert!(said.is_empty(), "{}", said.join("\n"));
    for name in PICTURES {
        assert!(now.join(name).is_file(), "{name} is missing in both");
    }
    Ok(())
}

/// Writes a small picture of one colour, with one pixel of another if a place is named.
fn write(path: &Path, size: (u32, u32), other: Option<(u32, u32)>) -> TestResult {
    let mut pixels = vec![200_u8; (size.0 * size.1 * 4) as usize];
    if let Some((x, y)) = other {
        pixels[((y * size.0 + x) * 4) as usize] = 201;
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), size.0, size.1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    Ok(writer.finish()?)
}

#[test]
fn two_folders_with_one_differing_pixel_are_told_apart() -> TestResult {
    let folder = Folder::new("told-apart")?;
    let (one, two) = (folder.0.join("one"), folder.0.join("two"));
    std::fs::create_dir_all(&one)?;
    std::fs::create_dir_all(&two)?;
    // Nothing to compare is not "the same".
    assert!(differences(&one, &two).is_err());

    for folder in [&one, &two] {
        write(&folder.join("a.png"), (7, 5), None)?;
        write(&folder.join("b.png"), (7, 5), Some((1, 1)))?;
    }
    assert_eq!(differences(&one, &two)?, Vec::<String>::new());

    // One pixel, one of its four bytes, by one.
    write(&two.join("b.png"), (7, 5), Some((6, 4)))?;
    let said = differences(&one, &two)?;
    let expected = "b.png: pixels that differ: 2; the first at 1 across and 1 down; all \
                    within 1..=6 across and 1..=4 down";
    assert_eq!(said, [expected]);
    write(&two.join("b.png"), (7, 5), None)?;
    let said = differences(&one, &two)?;
    let expected = "b.png: pixels that differ: 1; the first at 1 across and 1 down; all \
                    within 1..=1 across and 1..=1 down";
    assert_eq!(said, [expected]);

    // Another size, and a picture that only one folder has.
    write(&two.join("b.png"), (5, 7), Some((1, 1)))?;
    write(&two.join("c.png"), (2, 2), None)?;
    let said = differences(&one, &two)?;
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[0], "b.png: 7 by 5 in one and 5 by 7 in the other");
    assert!(said[1].starts_with("c.png: only in "), "{said:?}");
    Ok(())
}
