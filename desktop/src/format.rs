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
mod tests {
    use super::*;
    use chrono::FixedOffset;

    #[test]
    fn a_count_has_a_comma_between_each_three_digits() {
        for (number, text) in [
            (0, "0"),
            (7, "7"),
            (999, "999"),
            (1000, "1,000"),
            (12_345, "12,345"),
            (2_771_034, "2,771,034"),
            (u64::MAX, "18,446,744,073,709,551,615"),
        ] {
            assert_eq!(count(number), text);
        }
    }

    #[test]
    fn a_size_has_three_digits_that_count_and_a_unit_of_1024() {
        for (bytes, text) in [
            (0, "0 B"),
            (1, "1 B"),
            (1023, "1,023 B"),
            (1024, "1.00 KB"),
            (1536, "1.50 KB"),
            (10 * 1024, "10.0 KB"),
            (123_456, "121 KB"),
            (1 << 20, "1.00 MB"),
            (5 << 30, "5.00 GB"),
            (1_500_000_000_000, "1.36 TB"),
            (u64::MAX, "16.0 EB"),
        ] {
            assert_eq!(size(bytes), text, "{bytes}");
        }
    }

    /// 1,048,575 bytes are 1023.999 KB, which no reader takes for less than a megabyte.
    #[test]
    fn a_size_that_rounds_up_to_1024_takes_the_next_unit() {
        assert_eq!(size((1 << 20) - 1), "1.00 MB");
        assert_eq!(size((1 << 30) - 1), "1.00 GB");
        assert_eq!(size(1024 * 1024 - 600), "1023 KB");
    }

    #[test]
    fn a_span_keeps_the_digits_that_tell_two_measurements_apart() {
        let micros = Duration::from_micros;
        for (time, text) in [
            (micros(0), "0.00 ms"),
            (micros(84), "0.08 ms"),
            (micros(840), "0.84 ms"),
            (micros(2134), "2.13 ms"),
            (micros(9996), "10.0 ms"),
            (micros(13_440), "13.4 ms"),
            (micros(134_400), "134 ms"),
            (micros(999_600), "1.00 s"),
            (micros(1_240_000), "1.24 s"),
            (micros(34_560_000), "34.6 s"),
            (micros(59_960_000), "1 min 0 s"),
            (Duration::from_secs(125), "2 min 5 s"),
            (Duration::from_secs(3725), "1 h 2 min"),
        ] {
            assert_eq!(span(time), text, "{time:?}");
        }
    }

    #[test]
    fn an_age_is_said_in_its_largest_whole_unit() {
        for (seconds, text) in [
            (0, "now"),
            (1, "1 s ago"),
            (59, "59 s ago"),
            (60, "1 min ago"),
            (3599, "59 min ago"),
            (3600, "1 h ago"),
            (86_400 * 3, "3 d ago"),
            (-5, "5 s ahead: the clock was set back"),
        ] {
            assert_eq!(ago(seconds), text, "{seconds}");
        }
    }

    #[test]
    fn a_moment_is_written_in_the_zone_given() -> Result<(), String> {
        let east = FixedOffset::east_opt(3 * 3600 + 1800).ok_or("no such zone")?;
        let utc = FixedOffset::east_opt(0).ok_or("no such zone")?;
        assert_eq!(when(0, &utc), "1970-01-01 00:00");
        assert_eq!(when(0, &east), "1970-01-01 03:30");
        assert_eq!(when(1_798_637_109, &utc), "2026-12-30 13:25");
        assert_eq!(clock(1_798_637_109, &utc), "13:25:09");
        assert_eq!(when(-1, &utc), "1969-12-31 23:59");
        // No calendar has it.
        assert_eq!(when(i64::MAX, &utc), "");
        assert_eq!(clock(i64::MAX, &utc), "");
        Ok(())
    }

    #[test]
    fn a_share_of_one_processor_is_a_percentage() {
        let (ms, second) = (Duration::from_millis, Duration::from_secs(1));
        assert_eq!(share(ms(0), second), "0.0%");
        assert_eq!(share(ms(3), second), "0.3%");
        assert_eq!(share(ms(500), second), "50%");
        assert_eq!(share(ms(2500), second), "250%");
        // Nothing can be said of no time at all.
        assert_eq!(share(ms(5), ms(0)), "");
    }

    #[test]
    fn bytes_per_entry_are_rounded_down_and_need_an_entry() {
        assert_eq!(per_entry(1000, 3), Some(333));
        assert_eq!(per_entry(0, 3), Some(0));
        assert_eq!(per_entry(1000, 0), None);
    }

    #[test]
    fn a_path_is_shown_as_its_name_and_its_folder() {
        let separator = std::path::MAIN_SEPARATOR;
        let path = format!("made up{separator}Folder{separator}Read Me.txt");
        let (name, folder) = parts(Path::new(&path));
        assert_eq!(name, "Read Me.txt");
        assert_eq!(folder, format!("made up{separator}Folder"));
        assert_eq!(
            parts(Path::new("alone")),
            ("alone".to_string(), String::new())
        );
        assert_eq!(parts(Path::new("")), (String::new(), String::new()));
    }

    #[test]
    fn a_character_that_misleads_is_written_out_and_a_joiner_is_not() {
        // A name that would read "made up gpj.exe" backwards from its fifth letter on.
        assert_eq!(plain("made\u{202e}up"), "made\\u{202e}up");
        assert_eq!(plain("a\u{1}b\u{7f}"), "a\\u{1}b\\u{7f}");
        assert_eq!(plain("a\u{2028}b\u{feff}"), "a\\u{2028}b\\u{feff}");
        // Persian for "I want", written with a zero-width non-joiner, and a family emoji
        // written with zero-width joiners: both are letters here.
        for text in [
            "plain.txt",
            "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}",
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        ] {
            assert!(matches!(plain(text), Cow::Borrowed(_)), "{text}");
        }
        // Every character the engine escapes is escaped here, but the two joiners.
        for letter in ['\u{61c}', '\u{200e}', '\u{200f}', '\u{2066}', '\u{2069}'] {
            assert!(is_misleading(letter), "{letter:?}");
        }
        for letter in ['\u{ad}', '\u{200b}', '\u{2060}', '\u{2029}', '\u{9}'] {
            assert!(is_misleading(letter), "{letter:?}");
        }
        assert!(!is_misleading('\u{200c}') && !is_misleading('\u{200d}'));
    }

    #[test]
    fn a_folder_is_shown_below_its_root() {
        let root = Path::new("made-up").join("root");
        assert_eq!(folder(&root, ""), ".");
        assert_eq!(folder(&root, "notes"), "notes");
        let below = Path::new("notes").join("2026");
        let below = below.to_string_lossy();
        assert_eq!(folder(&root, &below), below);
        assert_eq!(folder(&root, "odd\u{202e}name"), "odd\\u{202e}name");
    }

    #[cfg(windows)]
    #[test]
    fn below_a_whole_drive_a_folder_is_shown_with_it() {
        let drive = Path::new("Q:\\");
        assert_eq!(folder(drive, ""), "Q:\\");
        assert_eq!(folder(drive, "notes\\2026"), "Q:\\notes\\2026");
    }

    #[cfg(unix)]
    #[test]
    fn below_the_top_of_the_file_system_a_folder_is_shown_with_it() {
        let top = Path::new("/");
        assert_eq!(folder(top, ""), "/");
        assert_eq!(folder(top, "notes/2026"), "/notes/2026");
    }
}
