# Design note: the blocks in the product (W24)

2026-12-30. Figures are medians from `bench/results/raw/2026-12-30-*-b5e1dcd-prototype-<part>-<tree>-<system>.json`, cited as part: metric, "subject". `code` is `C:\Code` (700,455 entries) and `drive` is `C:\` (record `whole-drive`, 2,770,735), both on Windows; `corpus` is on Linux (1,146,498). Memory is private bytes per entry of the index alone. Lines of code are of commit `d9d4fbe`. The owner is the engine's thread that owns the index.

## 1. The boundary (W23)

`Index` in `kojast-core` holds entries only; the lists of problems stay in `live.rs`. What `walk` returns and the file holds becomes `SavedIndex` in `kojast`: the same fields, with `entries: Index`.

```rust
impl Index {
    pub fn from_rows(rows: Vec<Row>) -> Result<Self, Misfit>; // any order: walk, load
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_;     // path order: save, tests
    pub fn len(&self) -> usize;
    pub fn get(&self, path: &Path) -> Option<Entry>;
    /// Gives what was there. All below a folder goes if it is one no more.
    pub fn put(&mut self, path: &Path, entry: Entry) -> Result<Option<Entry>, Misfit>;
    pub fn remove(&mut self, path: &Path);                    // with all below
    pub fn clear_below(&mut self, folder: &Path);             // the folder stays
    /// One change, but for the names in `keep`. Gives the names that are folders no more.
    pub fn set_children(&mut self, folder: &Path, listed: &BTreeMap<OsString, Entry>,
        keep: &BTreeSet<OsString>) -> Result<Vec<OsString>, Misfit>;
    pub fn search(&self, what: &Wanted, threads: &impl Threads, // `threads`: from W25
        until: Option<Instant>) -> Result<Hits<'_>, Stopped>;   // `until`: from W26c
    /// W25. Checks all depths; from here on changes are counted for `is_loose`.
    pub fn scan_is_over(&mut self) -> Result<(), Misfit>;
    pub fn is_loose(&self) -> bool;                             // W25: time to pack
    pub fn pack_some(&mut self, blocks: usize) -> Result<bool, Misfit>; // W25: true = done
    pub fn snapshot(&self) -> Snapshot;                         // W26c: derefs to `&Index`
}
impl Wanted { pub fn new(query: &Query) -> Result<Self, TooManyWords>; }
impl Hits<'_> {                                                 // no place is public
    pub fn total(&self) -> usize;
    pub fn hidden(&self) -> usize;
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_;       // builds a path when taken
}
pub trait Threads {                                             // the core starts none
    /// `share(0)` to `share(count - 1)`, in order; `None` if one was lost.
    fn share_out<T: Send + 'static>(&self, count: usize,
        share: impl Fn(usize) -> T + Send + Sync + 'static) -> Option<Vec<T>>;
}
pub enum Misfit { NoFolder(PathBuf), Twice(PathBuf) }
```

- **`Misfit`:** a map takes `x/a` without `x`; blocks would show it under a wrong path. `live.rs` never does this; if it did, the engine would end.
- **`listed` is a map** because a listing can name a thing twice. Today the last one counts; the prototype would hold both or panic.

| The product touches the map | Now by |
|---|---|
| `live.rs:113`, the public field | a private `Index` |
| `live.rs:222-227`, refused | `clear_below` |
| `live.rs:254-268`, `reconcile` | `set_children`; `live.rs` keeps `failed`, closes the folders given back, asks for listed folders that are not open |
| `live.rs:283-287`; `299-301` | `put`; `remove` |
| `watch.rs:492`, `main.rs:232` | `len` |
| `watch.rs:509`, `answer.rs:189, 266, 289-321` | `search`. `Searched` and `Found` go; `Answer` writes rows from `Hits` one by one |
| `view.rs:86-186` | inside `search` |
| `index.rs:74, 92-119` (`store.rs`), `walk.rs:71` | `rows`, `from_rows` |
| Tests in `watch.rs`, `live.rs`, `lister.rs`, `acceptance.rs` | `get`, `rows`, `put` |

## 2. The points

| Point | Decided, by which figure | The next task |
|---|---|---|
| **Block** | As the prototype. One buffer had to lower memory after 500,000 changes by a tenth, and raises it: `code` 67.6, with 16 KB 81.4, with 8 KB 93.2; `drive` 68.4, 90.3, 103.3 (changes-memory: `index_alone_per_entry_after_500000_changes`). `e` is no faster with it: 1.45, 1.54, 1.66 ms; 5.86, 6.42, 7.11 (changes-questions: `question_e_after_500000_changes`) | W25: ten buffers a block, 512 entries, 60,000 name bytes. The wide sizes are kept sorted, and a change of an entry keeps flag bits it does not know |
| **Names** | Lower case and a bit per capital; others whole beside them. The `code` tree in other scripts: 79.5 packed against 54.9, 77.7 against 46.7 not packed (fill, `non-latin`). **It stays so in this phase:** all in one buffer saves 1.3 | W40 reports it, without a must. W25: turning bytes into a path without `unsafe` needs `cfg` in one core file |
| **Listing** | One change. Nothing changed, no block rewritten, on all three trees (listed-again: `whole_tree_unchanged_blocks_rewritten`, "blocks, one change"). `drive` is filled in 4.0 s, name by name in 14.0 (fill: `fill_time`) | W25 |
| **Who answers** | The owner; from W26c the client's thread, from a snapshot | W26c: `status` too; then `inbox.rs` goes |
| **`complete`** | "All the feed has delivered is applied" | W38: in the protocol's text |
| **Threads** | Our own pool: 146 lines (`pool.rs`, module `own`) where 150 are allowed, and its slowest 1% is inside the must (20 ms; `drive` 40, by size 50). No match, `e`, `e` by size: `code` 0.46, 1.39, 2.38 ms; `drive` 2.12, 5.70, 8.54 (threads: p99 of `question_*_one_client`, "our own pool"). | W26b builds it in `kojast`. One thread misses the must on `drive`: `e` 24.3 ms, by size 33.6 (questions: "blocks, packed, one thread"). One processor: the caller's thread |
| **Packing after the scan** | **None,** against the plan's rule: it raises memory, `code` 46.7 to 54.9, `drive` 50.7 to 55.3, `corpus` 39.9 to 45.9 (fill: `index_alone_per_entry_filled`, `_packed`, "blocks, by listing"). Questions hardly need it: on `drive`, filled name by name, the slowest takes 7.73 ms, packed 6.98 | W26b: `scan_is_over` checks the depths instead: up by one at most, only after a folder; else `Misfit` |
| **Packing later** | At 1.3 times a fresh packing, **which does not see the growth:** after two million changes the structures are at 1.07 (`code`) and 1.08 (`drive`). Packing then took memory from 82.6 to 69.9, 69.7 to 65.8, but on `corpus` 71.4 to 72.5 (changes-memory: `_after_2000000_changes`, `_packed_after_changes`, "blocks") | `is_loose` is also true after as many changes as there are entries. That number is chosen, not measured; W40 judges it. The owner packs 32 blocks at a time between messages: 0.12 ms a block on `drive`, 0.34 on `non-latin` (fill: `pack_time` over `blocks_filled`), so 11 ms at most, and checks their depths |
| **Refused, failed, unwatched** | Side tables by path. 105 refused on `C:\` (`engine-w15-whole-drive-2026-12-29.log`) | W26c copies a table for a snapshot only if it changed: with few watches on Linux 134,743 are unwatched |
| **`open`** | A flag bit of the entry; more only for folders that wait | W27 |
| **Linux watches** | One table of parent, watch and name, with two hash tables: at most 54 bytes and the name per folder [estimate]. With 144,740 folders and names of 21 bytes (fill, `corpus`: `folders`, `name_length`) that is 9.5 bytes per entry | W27; a watch can stand for two paths for a moment |
| **View, order** | Inside `search`. `tidy` takes a round of its own to find what is hidden | W25: shares sort, the caller merges |
| **Rows** | By path, `Hits` keeps which blocks have matches and finds the rows again; by size, 16 bytes a match | W25, so that W26d leaves the index alone |
| **Bound of an answer** | One buffer of 256 KB. An answer that outgrows it is first counted, on the same snapshot | W26d: over 32 MB a client gets today's error line before any byte of the answer |
| **Model check** | In the core's tests, faults switched on in test code | W25 |
| **Saving** | Needs blocks written one by one, fixed widths, a version, depths checked | next phase |

## 3. A snapshot and the truth of `complete` (W26c)

One type holds the count of unapplied batches and the latest state: snapshot, side tables, folders that wait, whether the scan is over, marker, counters. Only two functions touch them.

- `publish(state, applied)` stores the state, **then** lowers the count by the batches in it.
- `read()` reads the count, **then** takes the state.

Either one turned round gives count 0 with an old state: a false `complete`. The test steps through both and is red for each.

The owner publishes when its queue is empty, else 20 ms after the last time; until then answers say `scanning` or `behind`, which is true. No record has the cost of publishing: W26c measures it.

**The root** is looked at by the client's thread before each answer; then it reads the clock, then `read()`. If the root changed, it raises the count and tells the owner, so its answer says `behind`. If the root is gone there is no answer, as today. **A search stops** after 5 s with an error line.

## 4. What the prototype lacks

| Missing | Task |
|---|---|
| Names touched during a listing, folders given back, doubled names | W23 on the map, W25 |
| `tidy`, hidden matches counted, order by time | W25; W26b lets a client ask for time. No record times `tidy`: W25 does, against the map |
| At most 64 words, else an error; a word within another dropped | W25 |
| Names that are not Unicode, back to paths | W25 |
| Rows doubled or without a folder; the saved file, same format | W23, W26b |
| Trust data and age | W26c |
| Deadline; bound of an answer | W26c; W26d |

**W26a** cannot compare 700,455 entries after each of 88,810 listings. After a change it compares what the change named, all below it, and the count; everything when the scan or a burst ends; and every answer.

## 5. Text for `docs/architecture.md`, section 10

> The index is a list of blocks in path order, each with some hundred entries in columns. An entry has a depth and no parent: its parent is the nearest entry before it that is one less deep, so all below a folder is one run. A change rewrites one block. A search goes over the names, side by side in lower case; a path is built only for a row that is sent. A copy of the list is a snapshot, which questions read while changes go on. Nothing outside the module `index` of `kojast-core` knows how entries are kept. Built so far: the boundary, in front of the map.

## 6. Gate A

| | `code` | `drive` | Go | No go |
|---|---|---|---|---|
| Slowest median of the eight questions, `e` by size (questions: `question_e_by_size`, "blocks, packed") | 2.10 ms | 6.98 ms | at most 20 ms | over 1.5 times Everything's |
| Filled in scan order and packed (fill: `index_alone_per_entry_packed`, "blocks, by listing") | 54.9 | 55.3 | at most 65 | over 80 |
| The same, not packed: what the product will hold (`_filled`) | 46.7 | 50.7 | | |

**Verdict: go, by point 2 of the gate,** with no "must" missed. Filled name by name and packed, the highest reading, is 57.6 and 62.9: also go. Every question is under 19.5 ms, 1.5 times what Everything takes for `e` (`plan.md`).

Still open, or not measured:

- **Point 1:** the record of ten million entries: being measured. The others exist. `threads-corpus-linux` says `in_use`, so it decides nothing; those of Windows are quiet.
- **Point 4:** the two readers.
- Everything was not asked in this session. Questions on an index filled by listing and not packed were not timed. All changes began on a packed index. The questions ran on `rayon`; in `threads` our own pool is no slower at the median.
- **Stop rule:** in the column "No go" the blocks are not built into the product. Neither figure is there.

## 7. Changes to the plan that follow

- **W24, row "Packing":** "Not after the first scan. Afterwards when the structures hold more than 1.3 times what a fresh packing would, or after as many changes as there are entries; by ranges of 32 blocks, never holding a question more than 20 ms."
- **W23, Do, add:** "(5) The trees made by hand in `acceptance.rs` get the folders they lack, and the deliberate fault drops every hundredth file, not entry. (6) An entry without its folder is an error, `Misfit`, which `live.rs` passes on and which ends the engine."
- **W23, Do (1), add:** "One file of the core turns bytes into paths and has `cfg` for a system; it is on the list in `rules.rs`."
- **W25, Do (4), add:** "a check of all depths without packing". **Do (6):** strike "below a folder"; W29 brings it.
- **W25, Do, add:** "A change of an entry keeps the flag bits it does not know. A query has at most 64 words, else an error."
- **W25, Done when,** the timing: "on one thread, within 1.5 times the prototype's 'blocks, packed, one thread' in the `questions` records. `tidy` and the order by time have no figure there and no target: they are timed against the map and may not be slower."
- **W26a, Do:** "compares after each change what the change named, all below it, and the number of entries; everything when the scan or a burst ends; and every answer." **Gate B, point 2,** "compared after every change", is read so.
- **W26b, Do:** instead of "the index is packed once after the first scan": "the depths are checked after the first scan, and the index is packed when it is loose. The pool of our own is built here, in `kojast`, as the first commit. A client can ask for the order by time." **Expected:** about 500 lines.
- **W26c, Do, add:** "A search stops after 5 s. `inbox.rs` goes." **Done when, add:** "the cost of publishing, and the memory held by snapshots, are measured."
- **W27, Done when, add:** "Beside the index at most 11.6 bytes per entry may be left on the whole drive: it holds 68.4 of the 80 after 500,000 changes."
- **W40, Do, add:** "the soak with and without packing by the number of changes, on both systems; if it gains nothing, that trigger goes. The non-Latin tree is reported without a must."
