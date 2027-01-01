//! How counts, sizes, times and names are written on the screen. Text in, text out: nothing
//! here reads a clock or a file, except [`local`], which asks the system for its time zone.

use std::borrow::Cow;
use std::path::Path;
use std::time::Duration;

use chrono::TimeZone;

/// A whole number with a comma between each three digits.
pub fn count(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// `value` with three digits that count, or `None` if it then reads 1000 or more.
fn three_digits(value: f64) -> Option<String> {
    let digits = match value {
        value if value < 9.995 => 2,
        value if value < 99.95 => 1,
        value if value < 999.5 => 0,
        _ => return None,
    };
    Some(format!("{value:.digits$}"))
}

/// The size of a file. A unit is 1024 of the one before, as in Explorer and in Everything,
/// with three digits that count.
pub fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{} B", count(bytes));
    }
    let mut value = bytes as f64 / 1024.0;
    for unit in ["KB", "MB", "GB", "TB", "PB"] {
        // 1023.5 KB and more would read "1024 KB".
        if value < 1023.5 {
            let digits = three_digits(value).unwrap_or_else(|| format!("{value:.0}"));
            return format!("{digits} {unit}");
        }
        value /= 1024.0;
    }
    let digits = three_digits(value).unwrap_or_else(|| format!("{value:.0}"));
    format!("{digits} EB")
}

/// How long something took, with the digits that tell two measurements apart: hundredths
/// of a millisecond below ten of them, whole seconds only from a minute on.
pub fn span(time: Duration) -> String {
    let seconds = time.as_secs_f64();
    if let Some(digits) = three_digits(seconds * 1000.0) {
        return format!("{digits} ms");
    }
    // 59.95 s and more would read "60.0 s".
    if seconds < 59.95
        && let Some(digits) = three_digits(seconds)
    {
        return format!("{digits} s");
    }
    let whole = seconds.round() as u64;
    if whole < 3600 {
        format!("{} min {} s", whole / 60, whole % 60)
    } else {
        format!("{} h {} min", whole / 3600, whole % 3600 / 60)
    }
}

/// How long ago a moment was, for an age in seconds. A negative age is said as it is: the
/// clock has been set back.
pub fn ago(seconds: i64) -> String {
    match seconds {
        i64::MIN..0 => format!(
            "{} s ahead: the clock was set back",
            count(seconds.unsigned_abs())
        ),
        0 => "now".into(),
        1..60 => format!("{seconds} s ago"),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86_400 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", count(seconds.unsigned_abs() / 86_400)),
    }
}

fn written<Z: TimeZone>(seconds: i64, zone: &Z, form: &str) -> String
where
    Z::Offset: std::fmt::Display,
{
    let moment = zone.timestamp_opt(seconds, 0).single();
    moment.map_or_else(String::new, |moment| moment.format(form).to_string())
}

/// A moment, in seconds since 1970 UTC, as a date and a time to the minute in `zone`.
/// Empty if the zone has no such moment.
pub fn when<Z: TimeZone>(seconds: i64, zone: &Z) -> String
where
    Z::Offset: std::fmt::Display,
{
    written(seconds, zone, "%Y-%m-%d %H:%M")
}

/// The time of day of a moment, to the second, in `zone`.
pub fn clock<Z: TimeZone>(seconds: i64, zone: &Z) -> String
where
    Z::Offset: std::fmt::Display,
{
    written(seconds, zone, "%H:%M:%S")
}

/// The time zone of this machine.
pub fn local() -> chrono::Local {
    chrono::Local
}

/// Whether what differs from run to run is drawn as it is, or as one fixed word: the step
/// `steady` of a script, for pictures that are compared with those of another run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steady(pub bool);

impl Steady {
    /// What stands in place of a figure.
    pub const WORD: &'static str = "steady";

    /// A figure that this run measured or that names this machine: what something took,
    /// memory, processor time, the number of a process, a path above the root.
    pub fn figure(self, real: impl Into<String>) -> String {
        match self.0 {
            true => Self::WORD.to_string(),
            false => real.into(),
        }
    }

    /// A moment as [`when`] writes it: in UTC, else in the zone of this machine.
    pub fn when(self, seconds: i64) -> String {
        match self.0 {
            true => when(seconds, &chrono::Utc),
            false => when(seconds, &local()),
        }
    }
}

/// How much of one processor was used: `busy` out of `of`, as a percentage. More than one
/// thread at work gives more than 100.
pub fn share(busy: Duration, of: Duration) -> String {
    if of.is_zero() {
        return String::new();
    }
    let percent = busy.as_secs_f64() / of.as_secs_f64() * 100.0;
    if percent < 9.95 {
        format!("{percent:.1}%")
    } else {
        format!("{percent:.0}%")
    }
}

/// Bytes for each entry, rounded down. `None` without entries.
pub fn per_entry(bytes: u64, entries: u64) -> Option<u64> {
    bytes.checked_div(entries)
}

/// The name and the folder of a path, as text. A part that is not valid Unicode shows
/// as the replacement character; what is done with the path uses the path itself.
pub fn parts(path: &Path) -> (String, String) {
    let text = |part: Option<&std::ffi::OsStr>| {
        part.map_or_else(String::new, |part| part.to_string_lossy().into_owned())
    };
    let folder = path.parent().map(Path::as_os_str);
    (text(path.file_name()), text(folder))
}

/// The folder of a row as the list shows it, from the root and the row's folder below
/// it. Below a root that is a whole drive, or the top of the file system, it is the whole
/// path. Below any other root it is the part below the root, since the root is the same
/// for every row and would push what differs out of the column; what lies in the root
/// itself is in `.`.
pub fn folder(root: &Path, below: &str) -> String {
    let whole;
    let shown = match (root.parent(), below) {
        (None, _) => {
            whole = root.join(below);
            whole.to_string_lossy()
        }
        (Some(_), "") => ".".into(),
        (Some(_), below) => below.into(),
    };
    plain(&shown).into_owned()
}

/// Whether a character of a name can make it look like another name in a window: a control
/// character, one that changes the direction of the text around it, a line separator, or
/// one that takes no room. The list is that of the engine (`misleading.rs` in `kojast`)
/// without the two joiners U+200C and U+200D: Persian and other scripts are written with
/// them, and a window, unlike a terminal, shows them as the letters' shapes.
pub fn is_misleading(letter: char) -> bool {
    letter.is_control()
        || matches!(letter,
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
            | '\u{2028}' | '\u{2029}'
            | '\u{00AD}' | '\u{200B}' | '\u{2060}' | '\u{FEFF}')
}

/// `text` with each misleading character written as `\u{..}`, so that it is seen.
pub fn plain(text: &str) -> Cow<'_, str> {
    if !text.contains(is_misleading) {
        return Cow::Borrowed(text);
    }
    let mut shown = String::with_capacity(text.len() + 16);
    for letter in text.chars() {
        if is_misleading(letter) {
            shown += &format!("\\u{{{:x}}}", u32::from(letter));
        } else {
            shown.push(letter);
        }
    }
    Cow::Owned(shown)
}

/// A path as a sentence names it: in quotes, as it is written, without a character that
/// could mislead.
pub fn quoted(path: &std::path::Path) -> String {
    format!("\"{}\"", plain(&path.to_string_lossy()))
}

#[cfg(test)]
mod tests;
