//! Throwaway spike: does the index layout proposed in section 3 of
//! `reports/Research before the build, 2026-12.md`
//! reach its bytes-per-entry estimate on a real tree, and how fast is a
//! brute-force substring search over it?
//!
//! Not product code. It has no live updates, no saved index and no tests.
//! It exists to turn two estimates into measurements before the design is fixed.
//!
//! Usage: `layout-spike <root> [--threads N] [query ...]`
//! A query may start with `^` (name starts with) or end with `$` (name ends with).

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant, UNIX_EPOCH};

use memchr::{memchr, memchr2, memmem};

// ---------------------------------------------------------------- allocator

/// Counts live heap bytes so memory is reported exactly on every platform.
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(by: usize) {
    let now = LIVE.fetch_add(by, Relaxed) + by;
    PEAK.fetch_max(now, Relaxed);
}

// SAFETY: every call is forwarded unchanged to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            grew(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        LIVE.fetch_sub(l.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, new) };
        if !q.is_null() {
            if new >= l.size() {
                grew(new - l.size());
            } else {
                LIVE.fetch_sub(l.size() - new, Relaxed);
            }
        }
        q
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

// --------------------------------------------------------------------- walk

/// Entries in the order the walk met them; ids are positions.
#[derive(Default)]
struct Raw {
    parent: Vec<u32>,
    name_end: Vec<u32>,
    names: Vec<u8>,
    size: Vec<u64>,
    mtime: Vec<u32>,
    is_dir: Vec<bool>,
}

impl Raw {
    fn push(&mut self, parent: u32, name: &[u8], size: u64, mtime: u32, is_dir: bool) -> u32 {
        let id = self.parent.len() as u32;
        self.parent.push(parent);
        self.names.extend_from_slice(name);
        self.name_end.push(self.names.len() as u32);
        self.size.push(size);
        self.mtime.push(mtime);
        self.is_dir.push(is_dir);
        id
    }
    fn name(&self, id: u32) -> &[u8] {
        let start = if id == 0 {
            0
        } else {
            self.name_end[id as usize - 1]
        };
        &self.names[start as usize..self.name_end[id as usize] as usize]
    }
    fn len(&self) -> usize {
        self.parent.len()
    }
}

struct Child {
    name: Vec<u8>,
    size: u64,
    mtime: u32,
    is_dir: bool,
}

#[cfg(unix)]
fn name_bytes(n: &std::ffi::OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    n.as_bytes().to_vec()
}
#[cfg(not(unix))]
fn name_bytes(n: &std::ffi::OsStr) -> Vec<u8> {
    n.to_string_lossy().into_owned().into_bytes()
}

fn read_one(dir: &Path) -> Option<Vec<Child>> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut out = Vec::new();
    for ent in rd.flatten() {
        let Ok(ft) = ent.file_type() else { continue };
        let (size, mtime) = match ent.metadata() {
            Ok(md) => (
                if ft.is_dir() { 0 } else { md.len() },
                md.modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs() as u32),
            ),
            Err(_) => (0, 0),
        };
        out.push(Child {
            name: name_bytes(&ent.file_name()),
            size,
            mtime,
            is_dir: ft.is_dir(),
        });
    }
    Some(out)
}

/// Parallel walk. Workers read folders; this thread alone assigns ids.
fn walk(root: &Path, threads: usize) -> (Raw, usize) {
    type Work = (PathBuf, u32);
    let queue: Arc<(Mutex<Vec<Work>>, Condvar)> = Arc::default();
    let done = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<(PathBuf, u32, Option<Vec<Child>>)>();

    let workers: Vec<_> = (0..threads)
        .map(|_| {
            let (queue, done, tx) = (queue.clone(), done.clone(), tx.clone());
            std::thread::spawn(move || {
                loop {
                    let job = {
                        let mut q = queue.0.lock().unwrap();
                        loop {
                            if let Some(j) = q.pop() {
                                break Some(j);
                            }
                            if done.load(Relaxed) {
                                break None;
                            }
                            q = queue.1.wait(q).unwrap();
                        }
                    };
                    let Some((dir, id)) = job else { return };
                    let children = read_one(&dir);
                    if tx.send((dir, id, children)).is_err() {
                        return;
                    }
                }
            })
        })
        .collect();
    drop(tx);

    let mut raw = Raw::default();
    let mut denied = 0usize;
    let root_id = raw.push(u32::MAX, root.to_string_lossy().as_bytes(), 0, 0, true);
    queue.0.lock().unwrap().push((root.to_path_buf(), root_id));
    queue.1.notify_one();
    let mut outstanding = 1usize;
    while outstanding > 0 {
        let (dir, id, children) = rx.recv().unwrap();
        outstanding -= 1;
        let Some(children) = children else {
            denied += 1;
            continue;
        };
        let mut new_work = Vec::new();
        for c in children {
            let cid = raw.push(id, &c.name, c.size, c.mtime, c.is_dir);
            if c.is_dir {
                new_work.push((dir.join(String::from_utf8_lossy(&c.name).as_ref()), cid));
            }
        }
        if !new_work.is_empty() {
            outstanding += new_work.len();
            queue.0.lock().unwrap().extend(new_work);
            queue.1.notify_all();
        }
    }
    done.store(true, Relaxed);
    queue.1.notify_all();
    for w in workers {
        w.join().unwrap();
    }
    (raw, denied)
}

// -------------------------------------------------------------------- index

/// Entry ids are ranks in name order, so entries sharing a name are adjacent
/// and neither a per-entry name column nor a name-order array is needed.
struct Index {
    /// `\0 name \0 name \0 ...`: each distinct name once, in sort order.
    arena: Vec<u8>,
    /// Start of each distinct name in `arena`; one extra element at the end.
    name_off: Vec<u32>,
    /// First entry id carrying each distinct name; one extra element at the end.
    name_first: Vec<u32>,
    parent: Vec<u32>,
    /// `u32::MAX` means "look in `big`".
    size: Vec<u32>,
    mtime: Vec<u32>,
    is_dir: Vec<u8>,
    big: HashMap<u32, u64>,
    by_size: Vec<u32>,
    by_mtime: Vec<u32>,
    /// How often each byte occurs in `arena`, case folded; picks the search anchor.
    hist: [u32; 256],
}

fn fold_cmp(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
    let fa = a.iter().map(u8::to_ascii_lowercase);
    let fb = b.iter().map(u8::to_ascii_lowercase);
    fa.cmp(fb).then_with(|| a.cmp(b))
}

impl Index {
    fn build(raw: &Raw) -> Index {
        let n = raw.len();
        let mut order: Vec<u32> = (0..n as u32).collect();
        order.sort_unstable_by(|&a, &b| {
            fold_cmp(raw.name(a), raw.name(b))
                .then_with(|| raw.parent[a as usize].cmp(&raw.parent[b as usize]))
        });
        let mut new_id = vec![0u32; n];
        for (rank, &old) in order.iter().enumerate() {
            new_id[old as usize] = rank as u32;
        }
        let mut ix = Index {
            arena: vec![0],
            name_off: Vec::new(),
            name_first: Vec::new(),
            parent: Vec::with_capacity(n),
            size: Vec::with_capacity(n),
            mtime: Vec::with_capacity(n),
            is_dir: Vec::with_capacity(n),
            big: HashMap::new(),
            by_size: Vec::new(),
            by_mtime: Vec::new(),
            hist: [0; 256],
        };
        let mut prev: Option<&[u8]> = None;
        for (rank, &old) in order.iter().enumerate() {
            let name = raw.name(old);
            if prev != Some(name) {
                ix.name_off.push(ix.arena.len() as u32);
                ix.name_first.push(rank as u32);
                ix.arena.extend_from_slice(name);
                ix.arena.push(0);
                prev = Some(name);
            }
            let p = raw.parent[old as usize];
            ix.parent
                .push(if p == u32::MAX { p } else { new_id[p as usize] });
            let s = raw.size[old as usize];
            if s >= u32::MAX as u64 {
                ix.big.insert(rank as u32, s);
                ix.size.push(u32::MAX);
            } else {
                ix.size.push(s as u32);
            }
            ix.mtime.push(raw.mtime[old as usize]);
            ix.is_dir.push(raw.is_dir[old as usize] as u8);
        }
        ix.name_off.push(ix.arena.len() as u32);
        ix.name_first.push(n as u32);
        // A name group is ordered by the walk's parent ids, not the final ones,
        // so `lookup` scans the group instead of binary-searching it.
        for &b in &ix.arena {
            ix.hist[b.to_ascii_lowercase() as usize] += 1;
        }
        let mut by_size: Vec<u32> = (0..n as u32).collect();
        by_size.sort_unstable_by_key(|&e| std::cmp::Reverse(ix.size_of(e)));
        ix.by_size = by_size;
        let mut by_mtime: Vec<u32> = (0..n as u32).collect();
        by_mtime.sort_unstable_by_key(|&e| std::cmp::Reverse(ix.mtime[e as usize]));
        ix.by_mtime = by_mtime;
        ix.arena.shrink_to_fit();
        ix.name_off.shrink_to_fit();
        ix.name_first.shrink_to_fit();
        ix.big.shrink_to_fit();
        ix
    }

    fn len(&self) -> usize {
        self.parent.len()
    }
    fn names(&self) -> usize {
        self.name_off.len() - 1
    }
    fn size_of(&self, e: u32) -> u64 {
        match self.size[e as usize] {
            u32::MAX => self.big[&e],
            s => s as u64,
        }
    }
    fn name_bytes(&self, name: u32) -> &[u8] {
        let (a, b) = (
            self.name_off[name as usize],
            self.name_off[name as usize + 1],
        );
        &self.arena[a as usize..b as usize - 1]
    }
    fn name_of_entry(&self, e: u32) -> u32 {
        (self.name_first.partition_point(|&f| f <= e) - 1) as u32
    }
    fn path(&self, mut e: u32) -> String {
        let mut parts = Vec::new();
        loop {
            parts.push(self.name_bytes(self.name_of_entry(e)));
            e = self.parent[e as usize];
            if e == u32::MAX {
                break;
            }
        }
        let mut s = Vec::new();
        for p in parts.iter().rev() {
            if !s.is_empty() && s.last() != Some(&b'/') && s.last() != Some(&b'\\') {
                s.push(b'/');
            }
            s.extend_from_slice(p);
        }
        String::from_utf8_lossy(&s).into_owned()
    }

    /// Largest name index at or after `cur` whose start is `<= at`.
    fn name_at(&self, cur: usize, at: u32) -> usize {
        let off = &self.name_off[..self.names()];
        let mut lo = cur;
        let mut step = 1;
        while lo + step < off.len() && off[lo + step] <= at {
            lo += step;
            step *= 2;
        }
        let hi = (lo + step).min(off.len());
        lo + off[lo..hi].partition_point(|&o| o <= at) - 1
    }

    /// Distinct names containing `needle` (already lower-case). Searches the
    /// names as stored, with no folded copy: SIMD-scan for the needle's rarest
    /// byte in either case, then compare ignoring ASCII case.
    fn search_raw(&self, needle: &[u8], hits: &mut Vec<u32>) {
        hits.clear();
        let (idx, &b) = needle
            .iter()
            .enumerate()
            .filter(|&(_, &b)| b != 0)
            .min_by_key(|&(_, &b)| self.hist[b as usize])
            .expect("needle has a non-separator byte");
        let up = b.to_ascii_uppercase();
        let lead = (needle[0] == 0) as usize;
        let (hay, len) = (&self.arena[..], needle.len());
        let (mut pos, mut cur) = (0usize, 0usize);
        while pos < hay.len() {
            let found = if up == b {
                memchr(b, &hay[pos..])
            } else {
                memchr2(b, up, &hay[pos..])
            };
            let Some(rel) = found else { break };
            let p = pos + rel;
            if p >= idx
                && p - idx + len <= hay.len()
                && hay[p - idx..p - idx + len].eq_ignore_ascii_case(needle)
            {
                cur = self.name_at(cur, (p - idx + lead) as u32);
                hits.push(cur as u32);
                pos = self.name_off[cur + 1] as usize;
            } else {
                pos = p + 1;
            }
        }
    }

    /// Same result from a lower-cased copy of the arena, for comparison only.
    fn search_folded(&self, folded: &[u8], needle: &[u8], hits: &mut Vec<u32>) {
        hits.clear();
        let finder = memmem::Finder::new(needle);
        let lead = (needle[0] == 0) as usize;
        let (mut pos, mut cur) = (0usize, 0usize);
        while let Some(rel) = finder.find(&folded[pos..]) {
            cur = self.name_at(cur, (pos + rel + lead) as u32);
            hits.push(cur as u32);
            pos = self.name_off[cur + 1] as usize - lead;
        }
    }

    fn entries(&self, hits: &[u32]) -> usize {
        hits.iter()
            .map(|&h| (self.name_first[h as usize + 1] - self.name_first[h as usize]) as usize)
            .sum()
    }

    fn top_by_name(&self, hits: &[u32], k: usize) -> Vec<String> {
        hits.iter()
            .flat_map(|&h| self.name_first[h as usize]..self.name_first[h as usize + 1])
            .take(k)
            .map(|e| self.path(e))
            .collect()
    }

    fn top_by_size(&self, hits: &[u32], k: usize) -> Vec<String> {
        let total = self.entries(hits);
        let ranges = hits
            .iter()
            .map(|&h| self.name_first[h as usize]..self.name_first[h as usize + 1]);
        let picked: Vec<u32> = if total <= 4096 {
            let mut v: Vec<u32> = ranges.flatten().collect();
            v.sort_unstable_by_key(|&e| std::cmp::Reverse(self.size_of(e)));
            v.truncate(k);
            v
        } else {
            let mut bits = vec![0u64; self.len().div_ceil(64)];
            for e in ranges.flatten() {
                bits[e as usize / 64] |= 1 << (e % 64);
            }
            self.by_size
                .iter()
                .copied()
                .filter(|&e| bits[e as usize / 64] >> (e % 64) & 1 == 1)
                .take(k)
                .collect()
        };
        picked.into_iter().map(|e| self.path(e)).collect()
    }

    /// The entry called exactly `name` inside folder `parent`, with no extra map.
    fn lookup(&self, parent: u32, name: &[u8]) -> Option<u32> {
        let (mut lo, mut hi) = (0usize, self.names());
        while lo < hi {
            let mid = (lo + hi) / 2;
            match fold_cmp(self.name_bytes(mid as u32), name) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => {
                    let (a, b) = (self.name_first[mid], self.name_first[mid + 1]);
                    return (a..b).find(|&e| self.parent[e as usize] == parent);
                }
            }
        }
        None
    }

    fn report_memory(&self) {
        let n = self.len() as f64;
        let rows: [(&str, usize); 9] = [
            (
                "name bytes (distinct, with separators)",
                self.arena.capacity(),
            ),
            (
                "name offsets (4 per distinct name)",
                self.name_off.capacity() * 4,
            ),
            (
                "first entry per name (4 per distinct name)",
                self.name_first.capacity() * 4,
            ),
            ("parent (4)", self.parent.capacity() * 4),
            ("size (4)", self.size.capacity() * 4),
            ("mtime (4)", self.mtime.capacity() * 4),
            ("is_dir (1)", self.is_dir.capacity()),
            ("size order (4)", self.by_size.capacity() * 4),
            ("mtime order (4)", self.by_mtime.capacity() * 4),
        ];
        let mut total = 0;
        for (what, bytes) in rows {
            total += bytes;
            println!(
                "  {what:<44} {:>8.2} MB  {:>6.2} B/entry",
                bytes as f64 / 1e6,
                bytes as f64 / n
            );
        }
        println!(
            "  {:<44} {:>8.2} MB  {:>6.2} B/entry",
            "TOTAL of the above",
            total as f64 / 1e6,
            total as f64 / n
        );
        println!(
            "  files over 4 GiB kept in the overflow map: {}",
            self.big.len()
        );
    }
}

// --------------------------------------------------------------------- main

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

fn timed<T>(runs: usize, mut f: impl FnMut() -> T) -> (Duration, T) {
    let mut times = Vec::new();
    let mut last = None;
    for _ in 0..runs {
        let t = Instant::now();
        last = Some(std::hint::black_box(f()));
        times.push(t.elapsed());
    }
    (median(times), last.unwrap())
}

fn us(d: Duration) -> String {
    format!("{:>9.1}", d.as_secs_f64() * 1e6)
}

#[cfg(target_os = "linux")]
fn rss_line() -> String {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .filter(|l| l.starts_with("VmRSS") || l.starts_with("RssAnon"))
        .collect::<Vec<_>>()
        .join("  ")
}
#[cfg(not(target_os = "linux"))]
fn rss_line() -> String {
    String::from("(resident memory not read on this platform)")
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(
        args.next()
            .expect("usage: layout-spike <root> [--threads N] [query ...]"),
    );
    let mut threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut queries: Vec<String> = Vec::new();
    while let Some(a) = args.next() {
        if a == "--threads" {
            threads = args
                .next()
                .and_then(|v| v.parse().ok())
                .expect("--threads N");
        } else {
            queries.push(a);
        }
    }
    if queries.is_empty() {
        queries = [
            "kernel32",
            "e",
            "test",
            ".dll$",
            "^readme",
            "node_modules",
            "zzqqxx",
        ]
        .map(String::from)
        .to_vec();
    }

    let t = Instant::now();
    let (raw, denied) = walk(&root, threads);
    let walk_time = t.elapsed();
    println!(
        "walk: {} entries in {:.2} s with {threads} threads ({denied} folders unreadable)",
        raw.len(),
        walk_time.as_secs_f64()
    );

    let t = Instant::now();
    let ix = Index::build(&raw);
    let build_time = t.elapsed();
    let peak = PEAK.load(Relaxed);
    drop(raw);
    println!(
        "build: {:.2} s (single thread); peak heap during walk+build {:.1} MB",
        build_time.as_secs_f64(),
        peak as f64 / 1e6
    );
    println!(
        "entries {}  distinct names {} ({:.1}%)  folders {}",
        ix.len(),
        ix.names(),
        100.0 * ix.names() as f64 / ix.len() as f64,
        ix.is_dir.iter().filter(|&&d| d == 1).count()
    );
    println!("\nmemory, steady state:");
    ix.report_memory();
    let live = LIVE.load(Relaxed);
    println!(
        "  live heap, whole process: {:.2} MB = {:.2} B/entry",
        live as f64 / 1e6,
        live as f64 / ix.len() as f64
    );
    println!("  {}", rss_line());

    let folded = ix.arena.to_ascii_lowercase();
    println!("\nqueries (median of 15, microseconds, engine only):");
    println!(
        "  {:<14} {:>9} {:>9} | {:>9} {:>9} | {:>9} {:>9}",
        "query", "names", "entries", "raw", "folded", "top100nm", "top100sz"
    );
    let mut hits = Vec::new();
    for q in &queries {
        let mut needle = q.to_ascii_lowercase().into_bytes();
        if needle.first() == Some(&b'^') {
            needle[0] = 0;
        }
        if needle.last() == Some(&b'$') {
            *needle.last_mut().unwrap() = 0;
        }
        let (t_raw, ()) = timed(15, || ix.search_raw(&needle, &mut hits));
        let raw_hits = hits.clone();
        let (t_fold, ()) = timed(15, || ix.search_folded(&folded, &needle, &mut hits));
        assert_eq!(raw_hits, hits, "the two searches disagree for {q}");
        let (t_name, by_name) = timed(15, || ix.top_by_name(&hits, 100));
        let (t_size, by_size) = timed(15, || ix.top_by_size(&hits, 100));
        println!(
            "  {:<14} {:>9} {:>9} | {} {} | {} {}",
            q,
            hits.len(),
            ix.entries(&hits),
            us(t_raw),
            us(t_fold),
            us(t_name),
            us(t_size)
        );
        if q == "kernel32" {
            for p in by_name.iter().take(2).chain(by_size.iter().take(2)) {
                println!("      {p}");
            }
        }
    }

    // (parent, name) lookups, as a change-journal record would need.
    let step = (ix.len() / 100_000).max(1);
    let probes: Vec<(u32, Vec<u8>, u32)> = (0..ix.len() as u32)
        .step_by(step)
        .filter(|&e| ix.parent[e as usize] != u32::MAX)
        .map(|e| {
            (
                ix.parent[e as usize],
                ix.name_bytes(ix.name_of_entry(e)).to_vec(),
                e,
            )
        })
        .collect();
    let t = Instant::now();
    let mut found = 0;
    for (p, n, e) in &probes {
        found += (ix.lookup(*p, n) == Some(*e)) as usize;
    }
    let el = t.elapsed();
    println!(
        "\nlookup by (parent, name) with no extra map: {} of {} correct, {:.2} us each",
        found,
        probes.len(),
        el.as_secs_f64() * 1e6 / probes.len() as f64
    );
    let biggest = (0..ix.names())
        .map(|g| ix.name_first[g + 1] - ix.name_first[g])
        .max()
        .unwrap_or(0);
    println!("largest same-name group: {biggest} entries");
}
