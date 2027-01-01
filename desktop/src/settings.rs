//! What was chosen, kept from one start to the next: one JSON file in the user's own folder of
//! settings, or the one that `--settings` names.
//!
//! It is written through a file beside it and a rename, so that it is whole at every moment.
//! A file that cannot be understood is never written over: somebody may have changed it by
//! hand, and a mistake in it must not cost the rest. What is written by hand while the window
//! runs stays too: a write reads the file again and changes only the fields the window did.

use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::value::{RawValue, to_raw_value};
use serde_json::{Map, Value};

use crate::args::{Args, Connect};
use crate::format;
use crate::listing::{By, Order};
use crate::platform::folders;

/// What is kept. A field that the file does not name has its usual value, and one that this
/// program does not know is passed over and stays in the file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The folder that is searched; empty while none was named.
    pub root: String,
    /// Which engine is used.
    #[serde(with = "ConnectWord")]
    pub connect: Connect,
    /// The tidy view, in place of all.
    pub is_tidy: bool,
    /// The order of the list.
    #[serde(with = "OrderWords")]
    pub order: Order,
    /// The name's share of the width that name and folder have together.
    pub name_share: f32,
    /// The panel about the index is open.
    pub is_panel_open: bool,
    /// Closing the window puts it away, where something can bring it back.
    pub stays_in_tray: bool,
    /// The window is put away when a file has opened.
    pub leaves_after_opening: bool,
    /// The key that shows the window from anywhere, such as `Ctrl+Alt+Space`; none if empty.
    pub key_from_anywhere: String,
    /// Where the window is, once it has been somewhere.
    pub place: Option<Place>,
}

impl Default for Kept {
    fn default() -> Self {
        Kept {
            root: String::new(),
            connect: Connect::Auto,
            is_tidy: false,
            order: Order::USUAL,
            name_share: 0.5,
            is_panel_open: false,
            // Where there is no icon to bring it back, the person is to choose it.
            stays_in_tray: cfg!(windows),
            leaves_after_opening: true,
            key_from_anywhere: "Ctrl+Alt+Space".into(),
            place: None,
        }
    }
}

/// Where the window is on the screen, in points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// Its corner at the top left, with its frame. Not every system says it.
    pub at: Option<(f32, f32)>,
    /// The size of its inside.
    pub size: (f32, f32),
    /// How many pixels a point has there.
    pub scale: f32,
    /// It fills the screen; the rest is then what it goes back to.
    pub is_maximized: bool,
}

/// [`Connect`] as the file and the command line name it.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Connect", rename_all = "lowercase")]
enum ConnectWord {
    Auto,
    Own,
    Running,
}

/// [`By`] in lower case.
#[derive(Serialize, Deserialize)]
#[serde(remote = "By", rename_all = "lowercase")]
enum ByWord {
    Path,
    Name,
    Size,
    Modified,
}

/// [`Order`], field by field.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Order")]
struct OrderWords {
    #[serde(with = "ByWord")]
    by: By,
    descending: bool,
}

/// The settings as a window starts with them.
#[derive(Debug, Default, PartialEq)]
pub struct Opened {
    /// What was kept, or the usual.
    pub kept: Kept,
    /// Where the engines are noted that Kojast started: beside the settings, and there also
    /// while those are broken. Without a place for settings there is none for these.
    pub engines: Option<PathBuf>,
    /// Where they are written from now on, if anywhere.
    pub file: Option<PathBuf>,
    /// Why they are not read, or not written, for a person.
    pub wrong: Option<String>,
}

/// The file for a window that was started so: the one it names, else the user's own. A
/// script has none unless it names one: what it does is not what the person chose.
fn file_for(args: &Args) -> Result<Option<PathBuf>, String> {
    match (&args.settings, &args.script) {
        (Some(file), _) => Ok(Some(file.clone())),
        (None, Some(_)) => Ok(None),
        (None, None) => Ok(Some(folders::settings()?.join("settings.json"))),
    }
}

/// The settings for a window that was started so.
pub fn of(args: &Args) -> Opened {
    match file_for(args) {
        Ok(Some(file)) => Opened {
            engines: Some(file.with_file_name("engines.json")),
            ..open(file)
        },
        Ok(None) => Opened::default(),
        Err(why) => Opened {
            wrong: Some(format!("The settings are not kept: {why}.")),
            ..Opened::default()
        },
    }
}

/// Reads the settings in `file`. If there is none they are the usual ones, and it is made
/// when something is chosen. If it cannot be read or understood they are the usual ones too,
/// a line says so, and it is left as it is.
fn open(file: PathBuf) -> Opened {
    let why = match std::fs::read_to_string(&file) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Opened {
                file: Some(file),
                ..Opened::default()
            };
        }
        Err(e) => e.to_string(),
        Ok(text) => match understood(&text) {
            Ok((kept, _)) => {
                return Opened {
                    kept,
                    file: Some(file),
                    ..Opened::default()
                };
            }
            Err(e) => e.to_string(),
        },
    };
    let named = format::quoted(&file);
    Opened {
        wrong: Some(format!(
            "The settings in {named} are not understood: {why}. This window has the usual ones, \
             keeps nothing, and leaves that file as it is."
        )),
        ..Opened::default()
    }
}

/// The fields of an object by their names, each as the text that stands for it: a number keeps
/// its last digit, which a float would not.
type Texts = BTreeMap<String, Box<RawValue>>;

/// The settings that a file says, and its text without the mark of its encoding, with which
/// some editors begin a file.
fn understood(text: &str) -> serde_json::Result<(Kept, &str)> {
    let text = text.trim_start_matches('\u{feff}');
    // An object, and not a list, which would pass for settings without their names.
    serde_json::from_str::<Texts>(text)?;
    Ok((serde_json::from_str(text)?, text))
}

/// What is to stand in the file.
#[derive(Serialize)]
#[serde(untagged)]
enum Standing {
    /// An object into which something is put.
    Object(BTreeMap<String, Standing>),
    /// Anything else, as its text.
    Text(Box<RawValue>),
}

/// `value` put into what stands there as `text`. Of an object the fields are put in, each by
/// this same rule, and the others stay as they are.
fn put(value: &Value, text: &str) -> serde_json::Result<Standing> {
    let Value::Object(fields) = value else {
        return Ok(Standing::Text(to_raw_value(value)?));
    };
    // Dropped: that no object stood there, such as a place that was not known.
    let mut texts: Texts = serde_json::from_str(text).unwrap_or_default();
    let mut all = BTreeMap::new();
    for (name, value) in fields {
        let before = texts.remove(name);
        let before = before.as_ref().map_or("", |text| text.get());
        all.insert(name.clone(), put(value, before)?);
    }
    all.extend(
        texts
            .into_iter()
            .map(|(name, text)| (name, Standing::Text(text))),
    );
    Ok(Standing::Object(all))
}

/// Writes what the window changed: the fields in which `kept` differs from `before`, which
/// the file was last given or held at the start. Every other field stays as the file has it
/// now, inside the order and the place too. A file that is not understood is left as it is,
/// and that is the error.
pub fn write(file: &Path, kept: &Kept, before: &Kept) -> io::Result<()> {
    let fields = |kept| serde_json::from_str::<Map<_, _>>(&serde_json::to_string(kept)?);
    let (text, before) = match std::fs::read_to_string(file) {
        Err(e) if e.kind() == ErrorKind::NotFound => ("{}".into(), fields(before)?),
        Err(_) => ("{}".into(), Map::new()),
        Ok(held) => (held, fields(before)?),
    };
    serde_json::from_str::<Texts>(&text).map_err(|e| {
        io::Error::other(format!(
            "the file is not understood and stays as it is: {e}"
        ))
    })?;
    let mut changed = fields(kept)?;
    changed.retain(|name, value| before.get(name) != Some(value));
    let now = put(&Value::Object(changed), &text)?;
    folders::write_whole(file, &serde_json::to_string_pretty(&now)?)
}

#[cfg(test)]
pub mod tests;
