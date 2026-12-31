# Design note: the blocks in the product (W24)

2026-12-30, third pass, after two readers. Figures are medians from `bench/results/raw/2026-12-30-*-b5e1dcd-prototype-<part>-<tree>-<system>.json`; the part is named in brackets. The experiment's report is `Compact index experiment 2.md`, beside this file. `code` is `C:\Code` (700,455 entries), `drive` is `C:\` (2,770,735), both on Windows; `corpus` is on Linux (1,146,498). Memory is bytes per entry of the index alone: private bytes on Windows; on Linux resident anonymous memory (`RssAnon`), another measure. Lines of code are of `d9d4fbe`. The owner is the thread that owns the index.

## 1. The boundary (W23)

`Index` in `kojast-core` holds entries only. What `walk` returns and the file holds becomes `SavedIndex` in `kojast`: the same fields, with `entries: Index`.

```rust
#[derive(Clone)]                            // W25: a clone is the snapshot, one count raised
pub struct Index { blocks: Arc<Vec<Arc<Block>>>, /* counters */ }       // W23: a `Map`
impl Index {
    pub fn from_rows(rows: Vec<Row>) -> Result<Self, Misfit>;           // any order
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_;               // path order
    pub fn len(&self) -> usize;
    pub fn get(&self, path: &Path) -> Option<Entry>;
    /// Gives what was there. All below a folder goes if it is one no more.
    pub fn put(&mut self, path: &Path, entry: Entry) -> Result<Option<Entry>, Misfit>;
    pub fn remove(&mut self, path: &Path);                              // with all below
    pub fn clear_below(&mut self, folder: &Path);                       // the folder stays
    /// One change, but for the names in `keep`. Gives every name that had an entry and
    /// has none now, and every one that was a folder and is none now.
    pub fn set_children(&mut self, folder: &Path, listed: &BTreeMap<OsString, Entry>,
        keep: &BTreeSet<OsString>) -> Result<Vec<OsString>, Misfit>;
    pub fn search(&self, what: &Wanted, threads: &impl Threads,         // `threads`: W25
        stop: &Stop) -> Result<Hits<'_>, Stopped>;                      // `stop`: W26c
    pub fn scan_is_over(&mut self) -> Result<(), Misfit>;               // W25: checks depths
    pub fn is_loose(&self) -> bool;                                     // W25: time to pack
    pub fn pack_some(&mut self, blocks: usize) -> Result<bool, Misfit>; // W25: true = done
}
#[derive(Clone)] pub struct Wanted { /* words, order, limit, view */ }
impl Wanted { pub fn new(query: &Query) -> Self; }          // W25: Result<_, TooManyWords>
pub type Stop = Arc<dyn Fn() -> bool + Send + Sync>;        // asked once a block
pub enum Stopped { Asked, ShareLost }
pub struct Hits<'a> { index: &'a Index, /* which blocks have matches */ }
impl Hits<'_> {
    pub fn total(&self) -> usize;
    pub fn hidden(&self) -> usize;
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_;   // builds a path when taken
}
pub trait Threads {                                         // the core starts none
    /// `share(0)` to `share(count - 1)`, in order; `None` if one was lost.
    fn share_out<T: Send + 'static>(&self, count: usize,
        share: impl Fn(usize) -> T + Send + Sync + 'static) -> Option<Vec<T>>;
}
pub enum Misfit { NoFolder(PathBuf), Twice(PathBuf) }
```

- **Sharing.** `search` clones `blocks`, `what` and `stop` into the closure. `Hits` borrows the `Index` it was asked of: the owner's, which stands still until the answer is made, as today; from W26c the client's own clone. The first change after a clone copies the list, not the blocks.
- **`Threads`** has two implementations: the caller's thread (core) and the pool (W43). The core reads no clock; `kojast` makes `Stop`.
- **`Misfit`** ends the engine. A map takes `x/a` without `x`; blocks would show it under a wrong path. `live.rs` never does this.
- **Doubled names.** In a listing the last one counts; the walk settles that in `list_folder`, before a doubled folder is walked twice. Only `from_rows` refuses doubles, as loading does today (`index.rs:111`).
- **Inside** are `Map` (W23) and `Blocks` (W25), with the same methods; the product knows only `Index`. Which files move: section 7.

| The product touches the map | Now by |
|---|---|
| `live.rs:222-230`, refused | `clear_below(folder)`, `forget(folder)`, then the new `refused` |
| `live.rs:247-270`, `reconcile` | below |
| `live.rs:274-307` | `put`, `remove`, with `forget` where today `remove` runs |
| `watch.rs:492`, `main.rs:232`; `index.rs:74, 92-119`, `walk.rs:71` | `len`; `rows`, `from_rows` |
| `watch.rs:509`, `answer.rs:189, 266, 289-321`, `view.rs:86-186` | `search`; `Answer` writes rows from `Hits` one by one |

`forget(path)` is `close(path)`, then `refused` and `failed` lose all at and below it. `reconcile` becomes, in this order:

1. The names not touched go into one map, name to `Look`; a later one replaces an earlier one, also `Nothing` or `Unreadable`.
2. `set_children` with those that are entries; `keep` is the touched names.
3. `forget` each name given back. A refused folder that vanished during a loss then leaves no `denied`.
4. `failed` loses the folder's untouched names and gets the unreadable ones.
5. Each listed folder that is not open is read again.

W35 and W30 merge first and change these places: W23 redoes this on the merged file. By the plan neither needs another method: a shallow re-list is `get` for each name, then `set_children`; an error that passes makes no call, and its marks join `forget`; a folder that cannot be followed is a line in `unwatched`.

## 2. The points

| Point | Decided, by which figure | The next task |
|---|---|---|
| **Block** | As the prototype. One buffer had to save a tenth after 500,000 changes and costs more: `code` 67.6, with 16 KB 81.4; `drive` 68.4, 90.3 (changes-memory) | W25: 512 entries, 60,000 name bytes |
| **Names** | Lower case and a bit per capital; others whole beside. The `code` tree in other scripts: not packed 77.7 against 46.7; packed 79.5 against 54.9, and of these 24.6, 11.7 are the longer names with their bits, about 10 the second copies (fill). **It stays so in this phase:** one buffer is worse as the product holds it (86.4), and no other layout was measured | W40 reports it, without a must |
| **Listing** | One change. Nothing changed, no block rewritten (listed-again). Fills `drive` in 4.0 s, name by name 14.0 (fill) | W25 |
| **Who answers; `complete`** | The owner; from W26c the client's thread. "All the feed has delivered is applied" | W26c: `inbox.rs` goes; W38: in the protocol's text |
| **Threads** | Our own pool: 146 lines, 150 allowed. Slowest 1% on `drive`, `e` and by size: one client 5.7 and 8.5 ms, must 40 and 50. **Eight clients miss it:** 49.4 and 70.0; `rayon` 54.2 and 75.7 (threads). The choice stands. At ten million entries one thread misses the must for `e` (87.9 ms, must 50), so there the pool is needed; with one client it is slower than `rayon` (19.4 against 17.1) and inside the must | W43 builds it; W26c judges eight clients again, off the owner |
| **Packing after the scan** | **None,** against the plan's rule: it raises memory, `code` 46.7 to 54.9, `drive` 50.7 to 55.3, `corpus` 39.9 to 45.9, ten million 48.1 to 57.9 (fill) | W26b: `scan_is_over` checks the depths: up by one at most, only after a folder |
| **Packing later** | At 1.3 times a fresh packing, which does not see the growth: after two million changes they are at 1.07 and 1.08 | Also after as many changes as entries: chosen, never measured at that point. 32 blocks at a time: 4 to 11 ms [estimate from the average of a whole packing]; W25 times it |
| **Refused, failed, unwatched** | Side tables by path | W26c copies a table for a state only if it changed |
| **`open`** | A flag bit of the entry; more only for folders that wait | W27 |
| **Linux watches** | One table of parent, watch and name: 9.5 bytes per entry on `corpus` [estimate: 54 bytes and a name per folder, with the mean name of all entries, as the records have none for folders] | W27; a watch can stand for two paths |
| **View, order** | Inside `search`. Path and size are the only orders today; time goes to the next phase | W25 |
| **Bound of an answer** | One buffer of 256 KB; an answer that outgrows it is first counted | W26d: over 32 MB today's error line, before any row |
| **Words** | A word within another is dropped; more than 64 left is an error line, **which a client can see** (S3) | W25, with the protocol's text |
| **Model check** | In the core's tests, with faults switched on there | W25 |
| **Saving** | Needs fixed widths, a version, depths checked | next phase |

## 3. A snapshot and the truth of `complete` (W26c)

**One lock holds the count of unapplied batches, the latest state and `live_at`,** the last moment the index was live. The state is a clone of the index and all else an answer says. Three functions touch it, each in one hold of the lock:

- `raise`: if the count is 0 and the state is live, `live_at` is now; then the count goes up. So the first `behind` after an idle hour is not an hour old.
- `publish(state, applied)`: stores the state and lowers the count by the batches in it.
- `read`: gives state, count and age: now if live, else `live_at`.

So no order is left to get wrong. The test runs a hook between the halves of `publish` that must find the lock held; it is red when each half takes the lock itself.

**The root** has a second lock, around what `check_root` needs (`place`, `listable`), which leaves `Feed`. Whoever looks holds it over the look, `raise` and the message to the owner. Otherwise one client takes the change (`feed/windows.rs:111`), and a second sees none, reads count 0 and says `complete`. The client's thread looks before each answer, then calls `read`, as strict as today. The owner applies the news. If the root is gone, that is noted under the lock, no later question is answered, and the message makes the owner end the engine with today's error. The test is the same hook, between look and `raise`.

**The owner publishes** when its queue is empty, else 20 ms after the last time; until then answers truly say `behind`. 20 ms is under half of what a question may take during a burst (50). **A search stops** after 5 s with an error line (S3): a client has 30 s in all (K37), and the slowest 1% on one thread is 44 ms on `drive`, 193 at ten million. Both are chosen.

## 4. Shadow mode (W26a)

It compares everything after every change in churn, whose trees are small. On `C:\Code` it compares what a change named, all below it, the blocks touched and their neighbours, and the count; everything when the scan and the burst end; and every answer. Damage elsewhere that heals before then is missed there. A fault in `live.rs` always passes, since both sides run it; churn looks for that.

## 5. Text for `docs/architecture.md`, section 10

W23 adds it when it builds the boundary; until then it is only here.

> The index is a list of blocks in path order, each with some hundred entries in columns. An entry has a depth and no parent: its parent is the nearest entry before it that is one less deep, so all below a folder is one run. A change rewrites one block. A search goes over the names, side by side in lower case; a path is built only for a row that is sent. A copy of the list is a snapshot, which questions read while changes go on. Nothing outside the module `index` of `kojast-core` knows how entries are kept. Built so far: the boundary, in front of the map.

## 6. Gate A

| Point of the gate | Reads |
|---|---|
| 1, the records | All exist; `threads-corpus-linux` was `in_use` and decides nothing |
| 2, the two figures | **Go.** Every median is at most 6.98 ms (20 allowed); filled by listing and packed, `code` 54.9, `drive` 55.3 (65 allowed) |
| 2, the stop rule | **Open:** no question over 1.5 times Everything's, see below |
| 3, each point by its rule | Yes, but packing after the scan goes against the rule: a decision by the run |
| 4, two readers | Read; each finding is answered here. The orchestrator checks |

**Memory** (fill, changes-memory). By listing or by name, straight after packing, after 20 questions or before changes: `code` 54.9 to 58.4, `drive` 55.3 to 63.1. Not packed, as the product will hold it: 46.7 and 50.7. The map: 228 to 255.

**Time,** in ms (questions: "blocks, packed"). The map uses one thread, so its like is "blocks, packed, one thread": for `e` on `code` 75 against 5.30, on `drive` 331 against 24.3; by size 256 against 7.82 and 1,047 against 33.6.

| | `code` | `drive` | No go if Everything is under, on `drive` | Everything |
|---|---|---|---|---|
| no match | 0.42 | 2.09 | 1.39 | [open] |
| `e` | 1.31 | 4.96 | 3.31 | [open] |
| `e` by size | 2.10 | 6.98 | **4.65** | [open] |
| ending | 1.22 | 3.04 | 2.03 | [open] |
| exact name | 0.45 | 2.54 | 1.69 | [open] |
| `package.json` | 0.67 | 2.37 | 1.58 | [open] |
| below a folder | 0.23 | 0.28 | 0.19 | [open] |
| largest | 1.24 | 3.29 | 2.19 | [open] |

Of Everything there are two older figures: no match 14 ms, `e` 13 (`plan.md`; 1.5 times is 19.5), over a connection and its 1.19 million entries. The prototype was timed inside its process. This session's baseline rows fill the column. The honest comparison is Gate B's, where the product too is asked over its pipe.

**Ten million made-up entries** (10,000,482, Windows; memory measured once):

- Memory (fill, "blocks, by listing"): 48.1 bytes per entry filled, 57.9 packed; must 80, stretch 60. The peak of the process is 632 MB; the map, filled by name, 3,115.
- `e` takes 16.8 ms (must 50, stretch 25), by size 25.0 (no target); on one thread 87.9 and 118.6 (questions).
- Eight clients, our own pool, median and slowest 1% (threads): `e` 145 and 184 ms, by size 207 and 266; `rayon` 183 and 214, 259 and 309. No target is set for eight at this size.

**A risk of the design: memory after long churn** (changes-memory, "blocks"):

| Changes | `code` | `drive` | `corpus` |
|---|---|---|---|
| 500,000 | 67.6 | 68.4 | 66.6 |
| two million | **82.6** | 69.7 | 71.4 |
| then packed | 69.9 | 65.8 | 72.5 |

On `code` the index alone passes the 80 allowed for the whole engine. Part is the divisor: entries fell from 670,975 to 619,063 after the first row; the bytes still grew by 12.7%. Of the 80, 11.6 are left on `drive` after 500,000 changes, nothing on `code` after two million. W27 lowers what is beside the index; W40 judges the triggers on both systems. If packing does not hold it, the next step is each distinct name stored once (K31).

**Not measured:** questions and changes on an index not packed after its filling by listing; packing by ranges; publishing. The questions ran on `rayon`. The check for a quiet machine is weaker than W21's: three quick samples, marked above 15% of all eight processors; the load before was 10 on `fill-code`, 3 and 5 on the `questions` of `code` and `drive`.


## 7. Changes to the plan that follow

Applied to both files on 2026-12-30. "Replace A by B" quotes the text as it stood.

### `TRACKER.md`

- **Task table,** a new row after W25: `| Swap | W43 a pool of our own for searching | W25 | todo |`. In the row of W26a replace `W25, W38` by `W25, W38, W43`.
- **Gate B, point 2,** replace the text by: "Shadow mode (W26a): the map and the blocks side by side in the real engine. Through 100 churn seeds on each system everything is compared after every change. Through one scan and one burst of `C:\Code` the comparison after a change is of what the change named, all below it, the blocks it touched and their neighbours, and the number of entries; everything is compared at the end of the scan and of the burst. No difference, in entries or in answers."

### `tracker/phase-3/plan.md`

**W24, the table of rules**
- Row "Packing", replace the rule by: "Not after the first scan; the depths are checked then. Afterwards when the structures hold more than 1.3 times what a fresh packing would, or after as many changes as there are entries, by ranges of 32 blocks, never holding a question more than 20 ms".
- Row "A snapshot and the truth of `complete`", replace the first sentence by: "One lock holds the count of what is unapplied and the latest state, so that neither is seen without the other".
- Row "`tidy` and the order by size and time on blocks", strike "and time".

**W23**
- Do (1), add: "`exact_path.rs` moves too, as `Row` needs it; `Entry`, `Kind` and `Row` keep `serde`. `kojast-core` may use `serde` and `memchr` (`packages.rs`; `docs/engineering.md` section 3). The files of the core with `cfg` for a system are `exact_path.rs`, `view.rs` and the tests of the search (`rules.rs`). `fault.rs` and the four features of the live rules move with `live.rs`; `kojast` has features of the same names that switch them on, and prints the warning, since the core prints nothing. `xtask/src/check.rs` runs the three tests as `-p kojast-core --lib live::tests::...`; the fourth, `watch::tests::...`, stays with `-p kojast`."
- Do (2), add: "What `walk` returns and the file holds is `SavedIndex`, in `kojast`. The map inside `Index` is called `Map`; the blocks of W25 will be `Blocks`, with the same methods. The calls of `live.rs` are walked through again on the file as W35 and W30 left it."
- Do (3), add: "The model is `Map` itself."
- Do, add: "(5) `walk` keeps the last of a doubled name, folder by folder, before the folders are walked; `from_rows` refuses doubles and rows without their folder, and only loading a file can meet them. (6) The deliberate fault of the walk drops every hundredth entry that is no folder; `docs/verification.md` says so. (7) The trees made by hand in `acceptance.rs` get the folders they lack. (8) An entry without its folder is an error, `Misfit`, which `live.rs` passes on and which ends the engine."
- Done when, add: "Tests, red first where today's code can show it: a refused folder that vanished during a loss leaves no `denied`; a later `Nothing` or `Unreadable` in a listing takes back an earlier entry of that name; a doubled folder is walked once."

**W25**
- Do (4), add: "and a check of all depths without packing".
- Do (5), add: "a name in `keep` breaks a run of new names, as a known name does, since it may stand between them; doubled names cannot reach it".
- Do (6), replace "by path, by size, by time, below a folder, `tidy`" by "by path, by size, `tidy`; on the caller's thread, through the trait `Threads`".
- Do, add: "(7) A word within another word is dropped; more than 64 words left are an error line, which a client can see: the comment on `watch`, the protocol's text and `CHANGELOG.md` say so. (8) A change of an entry keeps the flag bits it does not know. (9) The file that turns bytes back into paths, `path.rs`, has `cfg` for a system and goes on the list in `rules.rs`."
- "Tested beyond the prototype", add: "a listing whose touched name stands between two new ones".
- Done when, replace "is within 1.5 times the prototype's" by "on one thread is within 1.5 times the prototype's 'blocks, packed, one thread' (records `questions`); `tidy`, which has no figure there, is no slower than on the map; packing 32 blocks is timed on both trees and on the non-Latin tree, at most 20 ms".

**W43. A pool of our own for searching** (new, after W25)
- **Findings:** P6; decision 7.
- **Read:** `spikes/live-index/src/pool.rs`, module `own`; the note, sections 1 and 2.
- **Do:** in `kojast`, a small pool of threads that is there when a question comes, as the second implementation of the core's `Threads`; the first is the caller's thread. The caller takes shares too. With one processor no thread is started and the caller's is used. A share that is lost gives `None`, never a wait without end, and the engine then ends with an error. The pool's threads end with it. No `expect`, no `unsafe`, no new dependency. Shadow mode asks through it.
- **Done when:** each has its test, red first: the shares come back in order; a share that panics gives `None`; eight callers at once each get their own shares; one processor; the pool ends its threads. They pass 20 times in a row on each system. With one client the slowest 1% of no match, `e` and `e` by size on `C:\Code` and the whole drive is inside the must; eight clients are recorded, and judged in W26c.
- **Expected:** under 150 lines of product code, or `rayon` by decision 7; and tests. Second reader: yes (threads).

**W26a**
- Do, replace "applies every change to both and compares them after each; a difference ends it with an error that names the path" by "applies every change to both and compares them. In churn, everything after every change. On `C:\Code`, after a change what it named, all below it, the blocks it touched and their neighbours, and the number of entries; everything at the end of the scan and of the burst. Every answer is asked of both. A difference ends it with an error that names the path. Not seen: a fault in `live.rs` itself, which both sides run, and on `C:\Code` damage elsewhere that heals before the end".

**W26b**
- Do, replace "the index is packed once after the first scan" by "the depths are checked after the first scan, and the index is packed when it is loose, 32 blocks at a time between messages".

**W26c**
- "As the note has it. The test of the publication order comes first, red with the order turned round." Replace by: "As the note has it: one lock for count, state and age, and a second for the look at the root. Two tests come first, each with a hook between the two halves that must find the lock held: publishing the state and lowering the count; looking at the root and raising the count. Each is red when the halves take the lock one by one. A third: after an idle hour, by a clock that is passed in, the first answer that says `behind` is not an hour old. A search stops after 5 s with an error line. `inbox.rs` goes."
- "What is left of `inbox.rs`'s sharing of time is removed if nothing needs it." Strike.
- Done when, replace "eight clients at once" by "eight clients at once, judged against the musts for the slowest 1%, which the prototype's pool misses on the whole drive (49.4 ms for `e`, 70.0 by size); measured: publishing, the look at the root under its lock, the memory held by snapshots".

**W27**
- Done when, add: "Beside the index at most 11.6 bytes per entry may be left on the whole drive after 500,000 changes. On `C:\Code` the index alone holds 82.6 after two million: what is missed there is reported with its cause."

**W40**
- Do, add: "The soak runs with and without the packing by number of changes, on both systems; if that trigger gains nothing it goes. If packing does not hold the must, the record says so and names the next step, each distinct name stored once (K31). The non-Latin tree is reported, without a must."

**Next phase**
- Add after "W29 a search below a folder, with completeness judged for that folder": ", and the order by time as something a client can ask for".

## Decisions by the run

In `docs/decisions.md` as K60 to K83, in this order; each is of 2026-12-30, by the run, W24.

| Decision | Rule | Reason |
|---|---|---|
| The index is not packed after the first scan; only its depths are checked | simpler | Packing raises memory by 4.7 to 9.8 bytes per entry. It goes against the plan's rule |
| It is packed at 1.3 times a fresh packing, or after as many changes as entries | honest | The first trigger does not see the growth. The second is chosen, not measured; W40 judges it |
| Packing goes by 32 blocks between messages | faster | An estimated 4 to 11 ms, under the 20 a question may wait |
| One buffer per block is not built | simpler | It costs memory after changes on every tree |
| Names in other scripts stay as they are in this phase | simpler | One buffer is worse unpacked, and no other layout was measured |
| Count, state and age are under one lock | honest | No order is left to get wrong; the plan had an order and a test for it |
| Each client's thread looks at the root, under a second lock that covers look, count and message | honest | Two clients could otherwise give a false `complete`; a look by the owner alone would let answers be old |
| Only the owner ends the engine; no question is answered once the root is known to be gone | honest | As today |
| The state is published when the queue is empty, else every 20 ms | simpler | Under half of the 50 ms a question may take in a burst; answers say `behind` until then |
| A search stops after 5 s with an error line | honest | S3: no question may hold a thread without end. Well inside a client's 30 s; the slowest 1% at ten million entries is 309 ms, with eight clients on `rayon` |
| At most 64 words, those within another dropped; more is an error line | honest | S3. A client can see it. Leaving words out silently would give wrong answers; 64 is chosen |
| `Index` holds entries only; `SavedIndex` in `kojast` has the rest | simpler | The live rules own the lists of problems |
| A listing is given as a map; the last of a doubled name counts, and only a loaded file is refused for one | honest | As today; the blocks would hold both |
| `set_children` gives back every name that vanished or is a folder no more | honest | `refused`, `failed` and `open` are cleaned by it; else an answer says `denied` for ever |
| An entry without its folder is an error that ends the engine; a saved file with one is refused | honest | Blocks would show it under a wrong path. A file made by hand can meet it, none of ours |
| The trait `Threads` in the core, implemented by the caller's thread and by the pool | simpler | The core starts no thread, and the pool stays in `kojast` |
| The core is told when to stop by a function passed in | simpler | It reads no clock (`docs/engineering.md`, principle 5) |
| `serde` and `exact_path.rs` move to the core | simpler | One JSON form of a row for file and answer |
| The pool is a task of its own, W43, before shadow mode | honest | Shadow mode then runs through it |
| Our own pool, although it misses the must with eight clients | faster | It meets it with one, and with eight on the whole drive it is faster than `rayon`; W26c judges it again |
| Shadow mode compares everything in churn, and a part on `C:\Code` | honest | 700,455 entries cannot be compared after each of 88,810 listings; what is not seen is said |
| Search below a folder, and the order by time, go to the next phase | simpler | Nothing built today asks for either |
| An answer over 256 KB is counted first; over 32 MB an error line comes before any row | honest | No client gets half an answer |
| A side table is copied for a state only if it changed | simpler | With few watches on Linux 134,743 folders are unwatched |
