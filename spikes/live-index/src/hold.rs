//! One index in a process of its own, so that the system can say what it costs. The
//! entries come through standard input, never through a file, and so nothing else is held.

use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use kojast::{Entry, Kind};

use crate::ask::Ask;
use crate::block::Block;
use crate::blocks::{BLOCK_MAX, Blocks};
use crate::change::Change;
use crate::check;
use crate::delta::Delta;
use crate::model::{Model, to_path};

/// The other side: starts the process and talks to it.
pub struct Holder {
    child: Child,
    to: BufWriter<ChildStdin>,
    from: BufReader<ChildStdout>,
}

/// What a process holds, in bytes.
pub struct Held {
    /// The sum of what the structures hold, by the index itself.
    pub structures: usize,
    pub private: usize,
    /// The most private memory at any moment so far.
    pub peak: usize,
}

impl Holder {
    pub fn start(what: &str) -> Self {
        let program = std::env::current_exe().expect("this program has a path");
        let mut child = Command::new(program)
            .args(["hold", what])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start the holder");
        let to = BufWriter::new(child.stdin.take().expect("piped"));
        let from = BufReader::new(child.stdout.take().expect("piped"));
        Holder { child, to, from }
    }

    /// `b`: the entries are complete. `q`: some searches. `m`: merge. `t`: pack
    /// the blocks.
    pub fn tell(&mut self, tag: u8) {
        self.to.write_all(&[tag]).expect("the holder reads");
    }

    pub fn entry(&mut self, path: &[u8], entry: Entry) {
        self.tell(b'e');
        write_path(&mut self.to, path);
        write_entry(&mut self.to, entry);
    }

    pub fn change(&mut self, change: &Change) {
        match change {
            Change::Put(path, entry) => {
                self.tell(b'p');
                write_path(&mut self.to, path);
                write_entry(&mut self.to, *entry);
            }
            Change::Remove(path) => {
                self.tell(b'r');
                write_path(&mut self.to, path);
            }
            Change::Rename(from, to) => {
                self.tell(b'R');
                write_path(&mut self.to, from);
                write_path(&mut self.to, to);
            }
            Change::ListAgain(..) => unreachable!("the large runs do not make these"),
        }
    }

    pub fn held(&mut self) -> Held {
        self.tell(b's');
        self.to.flush().expect("the holder reads");
        let mut line = String::new();
        self.from.read_line(&mut line).expect("the holder answers");
        let structures = line.trim().parse().expect("a number");
        let (private, peak) = self.asked_of_windows();
        Held {
            structures,
            private,
            peak,
        }
    }

    fn asked_of_windows(&self) -> (usize, usize) {
        // Asked of the system from outside: asking from inside would need `unsafe`.
        let script = format!(
            "$p = Get-Process -Id {}; \"$($p.PrivateMemorySize64) $($p.PeakPagedMemorySize64)\"",
            self.child.id()
        );
        let numbers = crate::measure::powershell(&script);
        let mut numbers = numbers.split_whitespace().map(|n| n.parse().unwrap_or(0));
        let mut next = || numbers.next().unwrap_or(0);
        (next(), next())
    }

    /// Private memory before anything was sent.
    pub fn held_empty(&self) -> usize {
        self.asked_of_windows().0
    }

    pub fn stop(self) {
        drop(self.to); // The end of its input ends it.
        let mut child = self.child;
        child.wait().expect("the holder ends");
    }
}

fn write_path(to: &mut impl Write, path: &[u8]) {
    to.write_all(&(path.len() as u32).to_le_bytes())
        .expect("the holder reads");
    to.write_all(path).expect("the holder reads");
}

fn write_entry(to: &mut impl Write, entry: Entry) {
    let has_size = u8::from(entry.size.is_some());
    to.write_all(&[entry.kind as u8, has_size])
        .expect("the holder reads");
    to.write_all(&entry.size.unwrap_or(0).to_le_bytes())
        .expect("the holder reads");
    to.write_all(&entry.modified.to_le_bytes())
        .expect("the holder reads");
}

fn read<const N: usize>(from: &mut impl Read) -> [u8; N] {
    let mut bytes = [0; N];
    from.read_exact(&mut bytes).expect("a whole message");
    bytes
}

fn read_path(from: &mut impl Read) -> Vec<u8> {
    let mut path = vec![0; u32::from_le_bytes(read(from)) as usize];
    from.read_exact(&mut path).expect("a whole message");
    path
}

fn read_entry(from: &mut impl Read) -> Entry {
    let [kind, has_size] = read(from);
    let kinds = [Kind::File, Kind::Folder, Kind::Link, Kind::Other];
    let size = u64::from_le_bytes(read(from));
    Entry {
        kind: kinds[usize::from(kind)],
        size: (has_size == 1).then_some(size),
        modified: i64::from_le_bytes(read(from)),
    }
}

enum Holds {
    Blocks(Blocks),
    Delta(Delta),
    Map(Model),
}

pub fn run(what: &str) {
    let mut input = BufReader::new(std::io::stdin().lock());
    let (mut building, mut open) = (Blocks::new(BLOCK_MAX), Block::default());
    let mut model = Model::empty();
    let mut holds = None;
    let mut tag = [0];
    while input.read(&mut tag).expect("standard input") == 1 {
        let change = match tag[0] {
            b'e' => {
                let (path, entry) = (read_path(&mut input), read_entry(&mut input));
                if what == "map" {
                    model.0.entries.insert(to_path(&path), entry);
                } else {
                    building.push(&mut open, &path, entry);
                }
                continue;
            }
            b'b' => {
                building.finish(std::mem::take(&mut open));
                building.list.shrink_to_fit();
                let blocks = std::mem::replace(&mut building, Blocks::new(BLOCK_MAX));
                holds = Some(match what {
                    "blocks" => Holds::Blocks(blocks),
                    "delta" => Holds::Delta(Delta::new(blocks)),
                    _ => Holds::Map(std::mem::replace(&mut model, Model::empty())),
                });
                continue;
            }
            b'p' => Change::Put(read_path(&mut input), read_entry(&mut input)),
            b'r' => Change::Remove(read_path(&mut input)),
            b'R' => Change::Rename(read_path(&mut input), read_path(&mut input)),
            tag => {
                let holds = holds.as_mut().expect("the entries are complete");
                command(holds, tag);
                continue;
            }
        };
        match holds.as_mut().expect("the entries are complete") {
            Holds::Blocks(blocks) => check::apply(blocks, &change),
            Holds::Delta(delta) => delta.apply(&change),
            Holds::Map(model) => model.apply(&change),
        }
    }
}

fn command(holds: &mut Holds, tag: u8) {
    match (tag, holds) {
        (b's', holds) => println!(
            "{}",
            match holds {
                Holds::Blocks(blocks) => blocks.bytes(),
                Holds::Delta(delta) => delta.bytes(),
                Holds::Map(model) => model.bytes(),
            }
        ),
        (b'q', holds) => {
            for ask in [
                Ask::text("e"),
                Ask {
                    by_size: true,
                    ..Ask::text("")
                },
            ] {
                for _ in 0..10 {
                    let answer = match holds {
                        Holds::Blocks(blocks) => blocks.answer(&ask),
                        Holds::Delta(delta) => delta.answer(&ask),
                        Holds::Map(model) => model.answer(&ask),
                    };
                    std::hint::black_box(answer);
                }
            }
        }
        (b't', Holds::Blocks(blocks)) => blocks.pack(),
        (b'm', Holds::Delta(delta)) => {
            delta.begin_merge(BLOCK_MAX);
            delta.finish_merge();
        }
        _ => unreachable!("not told to this one"),
    }
}
