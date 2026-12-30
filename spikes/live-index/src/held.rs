//! For the second experiment: every index that is compared behind one type, how a scan
//! fills it, and one of them alone in a process so that the system can say what it costs.

use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

use crate::ask::{Answer, Ask};
use crate::block::{Block, Columns, Store};
use crate::blocks::{BLOCK_MAX, Blocks, BlocksOf};
use crate::change::Change;
use crate::check;
use crate::fixed::Fixed;
use crate::model::Model;
use crate::path;
use crate::scan::{self, Reader, Writer};

/// A little less than 16 and 8 KiB, so that with what a heap adds they are not more.
pub type Fixed16 = BlocksOf<Fixed<16_352>>;
pub type Fixed8 = BlocksOf<Fixed<8_160>>;
/// The buffer is full long before this for most names; it is for very short ones.
const FIXED_MAX: usize = 1024;

pub enum Index {
    Blocks(Blocks),
    Fixed16(Fixed16),
    Fixed8(Fixed8),
    Map(Model),
    /// Only reads what the others are filled with, to see what the reading costs.
    Nothing(usize),
}

/// The same for each kind of blocks, and something else for the other two.
macro_rules! each {
    ($index:expr, $blocks:ident => $same:expr, $map:pat => $of_map:expr, $n:pat => $of_nothing:expr) => {
        match $index {
            Index::Blocks($blocks) => $same,
            Index::Fixed16($blocks) => $same,
            Index::Fixed8($blocks) => $same,
            Index::Map($map) => $of_map,
            Index::Nothing($n) => $of_nothing,
        }
    };
}

impl Index {
    pub fn new(what: &str) -> Self {
        match what {
            "blocks" => Index::Blocks(BlocksOf::new(BLOCK_MAX)),
            "one buffer of 16 KB" => Index::Fixed16(BlocksOf::new(FIXED_MAX)),
            "one buffer of 8 KB" => Index::Fixed8(BlocksOf::new(FIXED_MAX)),
            "map" => Index::Map(Model::empty()),
            "nothing" => Index::Nothing(0),
            _ => panic!("no index is called {what}"),
        }
    }

    /// `sorted`: `file` holds the entries in path order, and they are pushed one behind the
    /// other, as in the first experiment. `by name`: each name of each listing is put in by
    /// itself, as `put` in `live.rs` does. `by listing`: a listing is one change.
    pub fn fill(&mut self, how: &str, file: Reader) {
        fn sorted<B: Store>(blocks: &mut BlocksOf<B>, file: Reader) {
            let mut open = Block::default();
            for (path, entry) in file.flat_map(|listing| listing.names) {
                blocks.push(&mut open, &path, entry);
            }
            blocks.finish(open);
            blocks.list.shrink_to_fit();
        }
        for_each_listing_or(self, how, file, |index, file| {
            each!(index, blocks => sorted(blocks, file), _ => unreachable!(), _ => unreachable!());
        });
    }

    pub fn put(&mut self, path: &[u8], entry: kojast::Entry) {
        let change = |model: &mut Model| model.apply(&Change::Put(path.to_vec(), entry));
        each!(self, blocks => blocks.put(path, entry), model => change(model), n => *n += 1);
    }

    pub fn apply(&mut self, change: &Change) {
        each!(self, blocks => check::apply_with_runs(blocks, change), model => model.apply(change), _ => {});
    }

    pub fn pack(&mut self) {
        each!(self, blocks => blocks.pack(), _ => {}, _ => {});
    }

    pub fn answer(&self, ask: &Ask) -> Answer {
        each!(self, blocks => blocks.answer(ask), model => model.answer(ask), _ => Answer { total: 0, rows: Vec::new() })
    }

    pub fn len(&self) -> usize {
        each!(self, blocks => blocks.len(), model => model.0.entries.len(), n => *n)
    }

    /// What the structures say they hold, and in how many blocks.
    pub fn held(&self) -> (usize, usize) {
        each!(self, blocks => (blocks.bytes(), blocks.list.len()), model => (model.bytes(), 0), _ => (0, 0))
    }
}

fn for_each_listing_or(
    index: &mut Index,
    how: &str,
    file: Reader,
    sorted: impl FnOnce(&mut Index, Reader),
) {
    let is_blocks = !matches!(index, Index::Map(_) | Index::Nothing(_));
    if how == "sorted" && is_blocks {
        return sorted(index, file);
    }
    for listing in file {
        if how == "by listing" && is_blocks {
            let (folder, names) = (listing.folder, listing.names);
            each!(index, blocks => { blocks.set_children(&folder, names); }, _ => {}, _ => {});
            continue;
        }
        for (name, entry) in listing.names {
            index.put(&path::join(&listing.folder, &name), entry);
        }
    }
}

/// Writes the entries of a scan in path order.
pub fn sort(scan: &Path, to: &Path) {
    let mut blocks = Blocks::new(BLOCK_MAX);
    Reader::open(scan).for_each(|listing| {
        blocks.set_children(&listing.folder, listing.names);
    });
    let mut writer = Writer::new(to);
    let mut names = Vec::new();
    for block in &blocks.list {
        block.each_path(|at, path| names.push((path.to_vec(), block.entry(at))));
        writer.listing(b"", &names);
        names.clear();
    }
    writer.finish();
}

pub fn write_changes(to: &mut BufWriter<File>, changes: &[Change]) {
    for change in changes {
        match change {
            Change::Put(path, entry) => {
                to.write_all(b"p").expect("write");
                scan::write_bytes(to, path);
                scan::write_entry(to, *entry);
            }
            Change::Remove(path) => {
                to.write_all(b"r").expect("write");
                scan::write_bytes(to, path);
            }
            Change::Rename(from, new) => {
                to.write_all(b"R").expect("write");
                scan::write_bytes(to, from);
                scan::write_bytes(to, new);
            }
            Change::ListAgain(..) => unreachable!("the mixed changes have none"),
        }
    }
}

pub fn read_change(from: &mut impl Read) -> Change {
    match scan::read(from) {
        [b'p'] => Change::Put(scan::read_bytes(from), scan::read_entry(from)),
        [b'r'] => Change::Remove(scan::read_bytes(from)),
        [b'R'] => Change::Rename(scan::read_bytes(from), scan::read_bytes(from)),
        _ => panic!("not a change"),
    }
}

/// The process that holds one index: `alone WHAT HOW WORK`. It opens its files, says so,
/// and does what it is told line by line. Nothing it is filled with is held but the
/// listing it is at.
pub fn alone(what: &str, how: &str, work: &Path) {
    let name = if how == "sorted" { "sorted" } else { "scan" };
    let mut file = Some(Reader::open(&work.join(name)));
    let mut changes = File::open(work.join("changes")).ok().map(BufReader::new);
    let mut index = Index::new(what);
    let mut lines = std::io::stdin().lock().lines();
    loop {
        let (blocks_held, blocks) = index.held();
        println!("{} {blocks_held} {blocks}", index.len());
        let Some(line) = lines.next() else { return };
        let line = line.expect("standard input");
        let start = Instant::now();
        match line.split_once(' ').unwrap_or((&line, "")) {
            ("fill", _) => index.fill(how, file.take().expect("filled once")),
            ("pack", _) => index.pack(),
            ("ask", _) => {
                let largest = Ask {
                    by_size: true,
                    ..Ask::text("")
                };
                for ask in [Ask::text("e"), largest] {
                    for _ in 0..10 {
                        std::hint::black_box(index.answer(&ask));
                    }
                }
            }
            ("change", count) => {
                let from = changes.as_mut().expect("there is a file of changes");
                for _ in 0..count.parse().expect("a number") {
                    index.apply(&read_change(from));
                }
            }
            _ => panic!("not told what to do"),
        }
        println!("{}", start.elapsed().as_secs_f64());
    }
}

/// The other side: starts that process and asks the system about it from outside.
pub struct Alone {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    /// What the process held just before it was filled.
    before: u64,
}

pub struct Held {
    pub seconds: f64,
    pub entries: usize,
    pub structures: usize,
    pub blocks: usize,
    /// Private bytes (Linux: `RssAnon`) more than just before the filling.
    pub index: u64,
}

impl Alone {
    pub fn start(what: &str, how: &str, work: &Path, system: &mut System) -> Self {
        let program = std::env::current_exe().expect("this program has a path");
        let mut child = Command::new(program)
            .args(["alone", what, how])
            .arg(work)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start the process");
        let to = child.stdin.take().expect("piped");
        let mut from = BufReader::new(child.stdout.take().expect("piped"));
        line(&mut from);
        let before = system.private_bytes(child.id()).0;
        Alone {
            child,
            to,
            from,
            before,
        }
    }

    pub fn tell(&mut self, what: &str, system: &mut System) -> Held {
        writeln!(self.to, "{what}").expect("the process reads");
        let seconds = line(&mut self.from).parse().expect("a number");
        let line = line(&mut self.from);
        let mut numbers = line.split(' ').map(|n| n.parse().expect("a number"));
        let mut next = || numbers.next().expect("three numbers");
        Held {
            seconds,
            entries: next(),
            structures: next(),
            blocks: next(),
            index: system
                .private_bytes(self.child.id())
                .0
                .saturating_sub(self.before),
        }
    }

    /// The most it held at any moment, all of the process.
    pub fn stop(mut self, system: &mut System) -> u64 {
        let most = system.private_bytes(self.child.id()).1;
        drop(self.to); // The end of its input ends it.
        self.child.wait().expect("the process ends");
        most
    }
}

fn line(from: &mut impl BufRead) -> String {
    let mut line = String::new();
    from.read_line(&mut line).expect("the process answers");
    assert!(line.ends_with('\n'), "the process ended early");
    line.trim_end().to_string()
}

/// Asks the system what a process holds, now and at most: on Windows private bytes and
/// their peak, on Linux `RssAnon` and the peak of all that is resident (`VmHWM`).
pub struct System {
    #[cfg(windows)]
    shell: (Child, ChildStdin, BufReader<ChildStdout>),
}

#[cfg(windows)]
impl System {
    pub fn new() -> Self {
        // One shell for all questions. Asking from inside would need `unsafe`.
        let script = "while ($null -ne ($id = [Console]::In.ReadLine())) { \
            $p = Get-Process -Id $id; \"$($p.PrivateMemorySize64) $($p.PeakPagedMemorySize64)\" }";
        let mut shell = Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start powershell");
        let to = shell.stdin.take().expect("piped");
        let from = BufReader::new(shell.stdout.take().expect("piped"));
        System {
            shell: (shell, to, from),
        }
    }

    pub fn private_bytes(&mut self, process: u32) -> (u64, u64) {
        writeln!(self.shell.1, "{process}").expect("the shell reads");
        let line = line(&mut self.shell.2);
        let (now, most) = line.split_once(' ').expect("two numbers");
        let number = |text: &str| text.parse().expect("a number");
        (number(now), number(most))
    }
}

#[cfg(unix)]
impl System {
    pub fn new() -> Self {
        System {}
    }

    pub fn private_bytes(&mut self, process: u32) -> (u64, u64) {
        let status = std::fs::read_to_string(format!("/proc/{process}/status"));
        let status = status.expect("read what the process holds");
        // The kernel says kB and means 1024 bytes.
        let bytes = |name: &str| {
            let line = status.lines().find_map(|line| line.strip_prefix(name));
            let number = line.and_then(|line| line.split_whitespace().next());
            number.expect(name).parse::<u64>().expect("a number") * 1024
        };
        (bytes("RssAnon:"), bytes("VmHWM:"))
    }
}
