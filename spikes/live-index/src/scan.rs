//! A scan in a file: the listings in the order in which eight listers handed them in, or
//! one made up from such a file. These files hold the names of a disk and stay under
//! `target/`.
//!
//! A file is two numbers (entries, folders listed) and then the listings: the folder, how
//! many names, and for each the name, kind, size and time. The same form holds entries in
//! path order: listings of the root whose names are whole paths.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::UNIX_EPOCH;

use kojast::{Entry, Kind};

use crate::block::KINDS;
use crate::blocks::Named;
use crate::model::{bytes, to_path};
use crate::path;
use crate::random::Random;

/// As in `crates/kojast/src/lister.rs`.
const LISTERS: usize = 8;
const ROOM: usize = 64;

pub struct Listing {
    pub folder: Vec<u8>,
    pub names: Named,
}

pub struct Writer {
    to: BufWriter<File>,
    pub entries: usize,
    pub listings: usize,
}

impl Writer {
    pub fn new(file: &Path) -> Self {
        let mut to = BufWriter::new(File::create(file).expect("make the file"));
        to.write_all(&[0; 16]).expect("write");
        Writer {
            to,
            entries: 0,
            listings: 0,
        }
    }

    pub fn listing(&mut self, folder: &[u8], names: &[(Vec<u8>, Entry)]) {
        write_bytes(&mut self.to, folder);
        write_count(&mut self.to, names.len());
        for (name, entry) in names {
            write_bytes(&mut self.to, name);
            write_entry(&mut self.to, *entry);
        }
        self.entries += names.len();
        self.listings += 1;
    }

    pub fn finish(mut self) {
        self.to.rewind().expect("write");
        for count in [self.entries, self.listings] {
            let count = (count as u64).to_le_bytes();
            self.to.write_all(&count).expect("write");
        }
        self.to.flush().expect("write");
    }
}

pub struct Reader {
    from: BufReader<File>,
    pub entries: usize,
    left: usize,
}

impl Reader {
    pub fn open(file: &Path) -> Self {
        let mut from = BufReader::new(File::open(file).expect("open the file"));
        let mut count = || u64::from_le_bytes(read(&mut from)) as usize;
        let (entries, left) = (count(), count());
        Reader {
            from,
            entries,
            left,
        }
    }
}

impl Iterator for Reader {
    type Item = Listing;
    fn next(&mut self) -> Option<Listing> {
        self.left = self.left.checked_sub(1)?;
        let folder = read_bytes(&mut self.from);
        let count = read_count(&mut self.from);
        let names = (0..count)
            .map(|_| (read_bytes(&mut self.from), read_entry(&mut self.from)))
            .collect();
        Some(Listing { folder, names })
    }
}

pub fn write_count(to: &mut impl Write, count: usize) {
    to.write_all(&(count as u32).to_le_bytes()).expect("write");
}

pub fn write_bytes(to: &mut impl Write, bytes: &[u8]) {
    write_count(to, bytes.len());
    to.write_all(bytes).expect("write");
}

pub fn write_entry(to: &mut impl Write, entry: Entry) {
    let has_size = u8::from(entry.size.is_some());
    to.write_all(&[entry.kind as u8, has_size]).expect("write");
    let numbers = [entry.size.unwrap_or(0), entry.modified as u64];
    for number in numbers {
        to.write_all(&number.to_le_bytes()).expect("write");
    }
}

pub fn read<const N: usize>(from: &mut impl Read) -> [u8; N] {
    let mut bytes = [0; N];
    from.read_exact(&mut bytes).expect("a whole record");
    bytes
}

pub fn read_count(from: &mut impl Read) -> usize {
    u32::from_le_bytes(read(from)) as usize
}

pub fn read_bytes(from: &mut impl Read) -> Vec<u8> {
    let mut bytes = vec![0; read_count(from)];
    from.read_exact(&mut bytes).expect("a whole record");
    bytes
}

pub fn read_entry(from: &mut impl Read) -> Entry {
    let [kind, has_size] = read(from);
    let size = u64::from_le_bytes(read(from));
    Entry {
        kind: KINDS[usize::from(kind)],
        size: (has_size == 1).then_some(size),
        modified: i64::from_le_bytes(read(from)),
    }
}

/// Lists everything below `root` as the engine's first scan does: folders are asked for in
/// the order in which the names of a listing are applied, eight threads list them, and the
/// listings are taken in the order in which they are finished.
pub fn record(root: &Path, file: &Path) {
    let root = fs::canonicalize(root).expect("the root is there");
    let (ask, asked) = channel::<PathBuf>();
    let asked = Arc::new(Mutex::new(asked));
    let (hand_over, listings) = sync_channel(ROOM);
    for _ in 0..LISTERS {
        let (asked, hand_over, root) = (Arc::clone(&asked), hand_over.clone(), root.clone());
        thread::spawn(move || {
            let next = || asked.lock().ok()?.recv().ok();
            while let Some(folder) = next() {
                let listing = list(&root.join(&folder));
                if hand_over.send((folder, listing)).is_err() {
                    return;
                }
            }
        });
    }
    let mut writer = Writer::new(file);
    let (mut waiting, mut refused, mut failed) = (1, 0, 0);
    ask.send(PathBuf::new()).expect("the listers wait");
    while waiting > 0 {
        let (folder, listing) = listings.recv().expect("the listers work");
        waiting -= 1;
        let Ok((names, unreadable)) = listing else {
            refused += 1;
            continue;
        };
        failed += unreadable;
        writer.listing(bytes(&folder), &names);
        for (name, entry) in &names {
            if entry.kind == Kind::Folder {
                let below = folder.join(to_path(name));
                ask.send(below).expect("the listers wait");
                waiting += 1;
            }
        }
    }
    println!(
        "  recorded {} entries in {} listings; {refused} folders not listed, {failed} entries unreadable",
        writer.entries, writer.listings
    );
    writer.finish();
}

fn list(folder: &Path) -> std::io::Result<(Named, usize)> {
    let mut failed = 0;
    let mut names = Vec::new();
    for item in fs::read_dir(folder)? {
        let item = item?;
        match item.metadata().ok().and_then(|meta| entry_of(&meta)) {
            Some(entry) => names.push((item.file_name().as_encoded_bytes().to_vec(), entry)),
            None => failed += 1,
        }
    }
    Ok((names, failed))
}

/// As `entry_of` in `crates/kojast/src/walk.rs`.
fn entry_of(meta: &fs::Metadata) -> Option<Entry> {
    let kind = if meta.is_symlink() {
        Kind::Link
    } else if meta.is_dir() {
        Kind::Folder
    } else if meta.is_file() {
        Kind::File
    } else {
        Kind::Other
    };
    let time = meta.modified().ok()?;
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as i64,
        Err(before) => {
            let before = before.duration();
            -(before.as_secs() as i64) - i64::from(before.subsec_nanos() > 0)
        }
    };
    Some(Entry {
        kind,
        size: (kind == Kind::File).then_some(meta.len()),
        modified: seconds,
    })
}

/// A small tree on the disk for trying the machinery.
pub fn make_tree(root: &Path, files: usize) {
    let mut random = Random(24);
    let mut folders = vec![root.to_path_buf()];
    let endings = ["js", "json", "ts", "dll", "txt", "md"];
    fs::create_dir_all(root).expect("make a folder");
    for i in 0..files {
        let folder = random.pick(&folders).clone();
        if i % 9 == 0 && folder.components().count() < root.components().count() + 9 {
            let new = folder.join(format!("Folder {i}"));
            fs::create_dir(&new).expect("make a folder");
            folders.push(new);
        }
        let ending = random.pick(&endings);
        let file = folder.join(format!("SomeFile{:x}.{ending}", random.next() >> 40));
        fs::write(file, vec![b'x'; random.below(900)]).expect("make a file");
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum MadeUp {
    /// Several copies side by side, with other letters in each.
    Many,
    /// One copy, most names in other scripts.
    NonLatin,
}

/// Makes up a scan of about `wanted` entries (0: as many as the real one) from a recorded
/// one: the same folders with as many names in them, at the same depths, names as long,
/// with capitals, digits and endings where they were, but other letters. Where there would
/// be too many entries, files are left out at random all over. Copies come in turn, listing
/// by listing, as from one scan.
pub fn make_up(what: MadeUp, from: &Path, to: &Path, wanted: usize) {
    let real = Reader::open(from).entries;
    let folders = Reader::open(from).left;
    let copies = match what {
        MadeUp::Many => wanted.div_ceil(real),
        MadeUp::NonLatin => 1,
    };
    let files = real.saturating_sub(folders) * copies;
    let too_many = if wanted == 0 {
        0
    } else {
        (copies + real * copies).saturating_sub(wanted)
    };
    let mut random = Random(24);
    let mut writer = Writer::new(to);
    let letters: Vec<Letters> = (1..=copies).map(Letters::new).collect();
    let made_up = |copy: usize, name: &[u8]| match what {
        MadeUp::Many => letters[copy].latin(name),
        MadeUp::NonLatin => other_script(name),
    };
    let top = |copy: usize| match what {
        MadeUp::Many => format!("Copy {copy}").into_bytes(),
        MadeUp::NonLatin => Vec::new(),
    };
    if what == MadeUp::Many {
        let entry = Entry {
            kind: Kind::Folder,
            size: None,
            modified: 1_800_000_000,
        };
        let tops: Named = (0..copies).map(|copy| (top(copy), entry)).collect();
        writer.listing(b"", &tops);
    }
    let mut readers: Vec<Reader> = (0..copies).map(|_| Reader::open(from)).collect();
    let mut is_more = true;
    while is_more {
        is_more = false;
        for (copy, reader) in readers.iter_mut().enumerate() {
            let Some(listing) = reader.next() else {
                continue;
            };
            is_more = true;
            let mut folder = top(copy);
            for name in path::names(&listing.folder) {
                folder = path::join(&folder, &made_up(copy, name));
            }
            let mut names: Named = Vec::new();
            for (name, entry) in &listing.names {
                if entry.kind == Kind::Folder || random.below(files.max(1)) >= too_many {
                    names.push((made_up(copy, name), *entry));
                }
            }
            if cfg!(windows) {
                // NTFS lists a folder in the order of its names, in capitals.
                names.sort_by_cached_key(|(name, _)| String::from_utf8_lossy(name).to_uppercase());
            }
            writer.listing(&folder, &names);
        }
    }
    println!(
        "  made up {} entries in {} listings",
        writer.entries, writer.listings
    );
    writer.finish();
}

/// The part before the ending, which stays as it is so that common endings stay common.
fn stem(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if name.len() - at <= 6 => name.split_at(at),
        _ => (name, ""),
    }
}

/// Other letters for the letters, one for one, so that different names stay different. Each
/// letter goes to one that is about as frequent; `e` stays, since questions ask for it.
struct Letters([u8; 128]);

impl Letters {
    fn new(turn: usize) -> Self {
        let mut to: [u8; 128] = std::array::from_fn(|i| i as u8);
        for group in ["taoinsr", "hdlcum", "fgpbywvk", "xjqz", "0123456789"] {
            let group = group.as_bytes();
            for (i, &letter) in group.iter().enumerate() {
                let other = group[(i + turn) % group.len()];
                to[usize::from(letter)] = other;
                to[usize::from(letter.to_ascii_uppercase())] = other.to_ascii_uppercase();
            }
        }
        Letters(to)
    }

    fn latin(&self, name: &[u8]) -> Vec<u8> {
        let ending = std::str::from_utf8(name).map_or(0, |name| stem(name).1.len());
        let (stem, ending) = name.split_at(name.len() - ending);
        let other = stem
            .iter()
            .map(|b| self.0.get(usize::from(*b)).copied().unwrap_or(*b));
        other.chain(ending.iter().copied()).collect()
    }
}

/// Six names of ten in Cyrillic, two in Arabic letters, one in Chinese, and one left as it
/// is. The ending stays Latin, as it does on a real disk.
fn other_script(name: &[u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(name) else {
        return name.to_vec();
    };
    let (stem, ending) = stem(text);
    let hash = name
        .iter()
        .fold(24, |hash, b| Random(hash ^ u64::from(*b)).next());
    let at = |base: u32, i: u8| char::from_u32(base + u32::from(i)).expect("a letter");
    let mut new = String::new();
    // 52 letters: small ones from 0, capitals from 26.
    let index = |c: char| match c {
        'a'..='z' => Some(c as u8 - b'a'),
        'A'..='Z' => Some(c as u8 - b'A' + 26),
        _ => None,
    };
    let mut letters = stem.chars().peekable();
    while let Some(letter) = letters.next() {
        let Some(i) = index(letter) else {
            new.push(letter);
            continue;
        };
        new.push(match hash % 10 {
            0..6 if i < 26 => at(0x430, i),
            0..6 => at(0x410, i - 26),
            6..8 if i < 26 => at(0x621, i),
            6..8 => at(0x671, i - 26),
            // Two letters to a sign, since such names are shorter.
            8 => match letters
                .next_if(|next| index(*next).is_some())
                .and_then(index)
            {
                Some(next) => at(0x4E00 + u32::from(i) * 53, next),
                None => at(0x4E00 + u32::from(i) * 53, 52),
            },
            _ => letter,
        });
    }
    new.push_str(ending);
    new.into_bytes()
}
