# Design note: the blocks in the product (W24)

2026-12-30. **Pass one:** a figure to come is written `[W24a: part, tree: metric, subject]`, on Windows unless it says Linux; "both trees" are `C:\Code` and `C:\`. W17 means `bench/results/raw/compact-index-w17-repeat-*.log`. Lines are of commit `d9d4fbe`. The owner is the engine's thread that owns the index.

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

- **`Misfit`:** a map takes `x/a` without `x`; blocks would show it under a wrong path. `live.rs` never does this, so its `apply` and `listed` pass the error on and the engine ends.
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

W23 must also give the made-up trees of `acceptance.rs:454-457` their folders, and let the fault that drops every hundredth entry drop files only: a folder dropped alone is a `Misfit`.

## 2. The points

| Point | Decided, by which figure | The next task |
|---|---|---|
| **Block** | As the prototype, unless one buffer lowers memory after 500,000 changes by a tenth and slows `e` by less than a fifth, on both trees. `[W24a: changes-memory, both trees: index_alone_per_entry_after_500000_changes, "blocks" and "one buffer of 16 KB", "of 8 KB"]` `[W24a: changes-questions, both trees: median of question_e_after_500000_changes, the same]` | **If not:** ten buffers a block, 512 entries, 60,000 name bytes. **If so:** the better of the two sizes, 1,024 entries, unpacked into one block that `Index` keeps for it. Either way W25 keeps the wide sizes sorted, and a change of an entry keeps flag bits it does not know |
| **Names** | Lower case and a bit per capital; others whole beside them. `[W24a: fill, non-latin: index_alone_per_entry_packed, "blocks, by listing"]` | W25: turning bytes into a path without `unsafe` needs `cfg` in one core file, listed in `rules.rs` |
| **Listing** | One change. Blocks rewritten if nothing changed: `[W24a: listed-again, both trees: whole_tree_unchanged_blocks_rewritten, "blocks, one change"]` | W25 |
| **Who answers** | The owner; from W26c the client's thread, from a snapshot | W26c: `status` too; then `inbox.rs` goes |
| **`complete`** | "All the feed has delivered is applied" | W38: in the protocol's text |
| **Threads** | Our own pool if under 150 lines (146 in the prototype) and its slowest 1% is at most 20 ms on `C:\Code`, on `C:\` 40, or 50 for `e` by size; else `rayon`. `[W24a: threads, both trees: p99 of question_no_match_one_client, question_e_one_client, question_e_by_size_one_client, "our own pool"]` | W26b builds it in `kojast`: one thread needs 21.9 ms for `e` on `C:\` (W17). One processor: the caller's thread |
| **Packing** | Once after the first scan; then at 1.3 times a fresh packing. **That does not see the growth:** after 500,000 changes the structures were at 1.09 times, private memory at 78.5 against 59.2 bytes (W17, `C:\Code`). `[W24a: changes-memory, both trees: structures_per_entry_ and index_alone_per_entry_, each after_2000000_changes and packed_after_changes, "blocks"]` | `is_loose` is also true after as many changes as half the entries. The owner packs at most 10 ms at a time between messages: `[W24a: fill, whole-drive: pack_time over blocks_filled, "blocks, by listing"]` ms a block. Each time depths are checked: up by one at most, only after a folder; else `Misfit` |
| **Refused, failed, unwatched** | Side tables by path. 105 refused on `C:\` (W15) | W26c copies a table for a snapshot only if it changed: unwatched can be 134,743 |
| **`open`** | A flag bit of the entry; more only for folders that wait | W27 |
| **Linux watches** | One table of parent, watch and name, with two hash tables: at most 54 bytes and the name per folder [estimate]. `[W24a: fill, corpus, Linux: folders, entries_filled, name_length]` | W27; a watch can stand for two paths for a moment |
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

**W26a** cannot compare 650,000 entries after each of 83,560 listings. After a change it compares what the change named, all below it, and the count; everything when the scan or a burst ends; and every answer.

## 5. Text for `docs/architecture.md`, section 10

> The index is a list of blocks in path order, each with some hundred entries in columns. An entry has a depth and no parent: its parent is the nearest entry before it that is one less deep, so all below a folder is one run. A change rewrites one block. A search goes over the names, side by side in lower case; a path is built only for a row that is sent. A copy of the list is a snapshot, which questions read while changes go on. Nothing outside the module `index` of `kojast-core` knows how entries are kept. Built so far: the boundary, in front of the map.

## 6. Gate A

| On both trees | Go | Go, "must" missed | No go | Measured |
|---|---|---|---|---|
| Slowest median of the eight standard questions | at most 20 ms | | over 1.5 times Everything's | `[W24a: questions, both trees: median of each question_*, "blocks, packed"]` |
| Private bytes per entry, index alone, filled in scan order, packed | at most 65 | to 80 | over 80 | `[W24a: fill, both trees: index_alone_per_entry_packed, "blocks, by listing"]` |

- If one buffer is chosen, its own subjects are read.
- Everything takes 14 ms for no match and 13 for `e` (`plan.md`), so the stop is 21 and 19.5 ms. The plan has no figure for the other questions.
- The rule leaves out a question over 20 ms but not over the stop. It is read like memory between 65 and 80.
- Records that must exist: scan order with and without packing, Linux, ten million entries, non-Latin names, eight clients, three ways of threads. `[W24a: names of these records]`
- **Stop rule:** on no go the blocks are not built into the product; the run goes on with W22, W30, W34 to W38 and closes.

**Verdict:** `[W24a: both figures, and what the rule says]`
