# Engine comparison, 2026-12-29: independent review

Marks: **[measured L41]** is a line of the raw file; **[code]** has file and line, under `crates/kojast/src` unless another folder is given; **[estimate]** is my own reckoning. Nothing was run for this review except reading and arithmetic.

## Verdict

The way Kojast follows changes is worth building on; the way it stores, searches and saves is a placeholder and measures like one. The query and count figures are sound enough to act on, but the change-on-disk comparison is not: the two programs were timed to different finishing lines, and Everything's 500 ms is probably shaped by the script's own waits. Most of the query floor, the memory growth and the 51 s scan come from a few local choices that can be fixed without a new index. The most serious finding is not speed: a search during the first scan can say `"status":"complete"` while most entries are still missing. Spend the next week making the skeleton honest, bounded and reachable by a second process, then replace the index. The path-keyed map cannot serve a whole drive, so do not tune it beyond that.

## 1. Is the measurement sound?

**Reliable:** the query times as an order of magnitude, the counts, the gap between the two scans, and the one-shot times. Kojast's searches are limited by the processor: 144 searches used 65.5 s of processor time (L32, L170) [measured], against about 65 s of wall time reckoned from the medians [estimate].

**Do not rely on these:**

| Figure | Problem |
|---|---|
| Change seen: Kojast 4.1 ms, Everything 505.7 ms | Kojast's clock stops at a `status` reply; the search that confirms it runs afterwards and is left out [code: `bench/windows/kojast_vs_everything.py:346-353`]. Everything's stops when a search returns the file [code: same file, 357-361]. Like for like, Kojast is near 300 ms, because its search takes that long [estimate]. |
| Everything's 500 ms as its delay | The script sleeps exactly 0.5 s after each detection [code: same file, 374, 379], so each change may start at the same point of a refresh cycle. The first run was 368.7 ms and the other 19 were 494.8 to 521.7 ms (L180-181) [measured], the pattern such locking would give [estimate]. |
| "Per entry held: 256 bytes" (L216) | This is Kojast's best moment. After the questions it is 527 bytes, from L170 and L146 [estimate: arithmetic]. |
| First scan, 51.2 s, as a constant | An earlier run gave 40.5 s [brief]. Browser processes used about one core just before this one (L15) [measured]. |
| `es.exe`, 277 to 408 ms | `docs/knowledge.md` section 4 says 80 ms or more. Battery or load probably inflated process start [estimate]. |
| Differences between Kojast's small queries | `cargo.toml` 341 ms and no match 297 ms (L41, L131) [measured] do the same work apart from 75 rows. Read all of them as "about 300 ms". |

Two more cautions:

- **Each Kojast time includes cleaning up after the previous search.** The copied map is freed after the reply is flushed [code: `watch.rs:235-239`], and the script asks again at once. That is fair for fast typing, but overstates an isolated query.
- **"First byte" is not a first page.** Every match is collected before writing starts [code: `answer.rs:57-65`, `watch.rs:238`].

Battery did not spoil Everything's query figures: `test`, first 100, was 24.1 ms (L70) and 24.8 ms on mains earlier (`docs/knowledge.md` section 2).

**Missing:** a burst of changes (a build, 20,000 files), searches during a scan or burst, event and loss counts, time inside the engine, a start after downtime, the whole drive, and Linux.

## 2. Where time and memory go

| Figure | Cause | Survives a new index? |
|---|---|---|
| About 300 ms for any query (L131) | The whole map, one heap path per entry, is copied [code: `watch.rs:282`] and later freed. Each name is then converted into a new lower-case string [code: `answer.rs:81-90`]. That is 464 ns per entry held, against 15 ns for Everything, IPC included [estimate: L131 / L23, L133 / L28]. | No |
| Large answers: `e` 1,087 ms, empty 1,045 ms (L114, L141) | Every match becomes a row with its own path [code: `answer.rs:61-65`] and is written as JSON, with no limit. From first byte to last costs about 7 to 11 ms per MB [estimate from L50-146]. Output goes straight to standard output [code: `main.rs:114`, `watch.rs:298`]; its buffer is, from memory, 1 KB, so 97 MB would be some 95,000 writes [estimate]. | **Yes**, until there is a limit and a larger buffer |
| 156 MB after the scan (L32) | A full relative path per entry in the map [code: `live.rs:108`], and a second path map for folders [code: `live.rs:123`] | No |
| 321 MB after questions, peak 416 (L170) | For the empty search, map, copy and rows exist together. The copy is freed, so this is probably memory the allocator keeps, not a leak [estimate]; 308 MB at the end (L195) fits that. | No |
| Scan: 51.2 s in `watch` (L24), 4.3 s in `index` (L186) | Two different listers. `index` uses eight threads and takes details from the folder listing [code: `walk.rs:15`, `walk.rs:143`]. `watch` has one lister thread and asks for every entry again by path [code: `watch.rs:104`, `watch.rs:340-346`, `watch.rs:364-367`]. That is about 80 µs per entry [estimate]. | **Yes** |
| One-shot search, 5.6 s (L187) | The 97 MB file is parsed twice, first only for its format number [code: `store.rs:75`, `store.rs:82`]. Flattened rows and untagged paths make the parser buffer each row [code: `index.rs:44`, `exact_path.rs:18`], and each row is looked up and then inserted [code: `index.rs:111-116`]. | No |

**The saved-file search is slower than walking the disk again and saving: 5.6 s against 4.3 s (L186-187) [measured].** It saves no time in its present form.

Another cost would survive: a renamed folder is listed again with everything below it, and lost events mean listing the whole root again [code: `live.rs:156-159`, `live.rs:268-269`]. With today's lister the latter takes about as long as the first scan [estimate].

## 3. Correctness

**What the counts show.** For ten of the twelve searches the counts are equal after exclusions (L152-162) [measured]. That is good evidence that the walk and the name match are right where both programs look.

**What they do not show.** The exclusions remove 536,447 of Kojast's 638,790 entries, 84% (L163) [estimate: arithmetic]. Nothing checks those. Only the empty search was compared path by path; the others compare totals [code: `bench/windows/kojast_vs_everything.py:295-303`].

**Remaining differences:**

- **`package json`, -153.** The brief is right about the cause. It is more than a difference in syntax, though: `docs/architecture.md` section 7 wants fragments in any order, all required. Kojast answers 0 with status `complete`, which is the false "nothing found" that `docs/knowledge.md` section 5d calls the dangerous failure for agents.
- **Empty search, +20.** The hard-link explanation is plausible but is not in the raw file, which was made before the script printed link counts (compare L165-167 with the script's lines 318-320). Two links per file also does not prove that Everything holds the *other* name; that name may lie in an excluded folder. The equal count for `e` (L160) implies that none of the 20 names contains an "e", if the disk was still. Check that too.

**A fault the comparison could not catch.** An answer's `status` depends only on refused and failed paths [code: `answer.rs:94-100`]. The index handed to the search carries neither the scan state nor the unwatched folders [code: `watch.rs:275-284`]. So during the scan, or while folders are unwatched, a search can say `complete`. Only a separate `status` question tells the truth. The script waits for the scan to finish, so it never sees this.

**Also not caught:** wrong sizes, times or kinds, which are never compared; matching of non-ASCII names; errors after bursts or lost events; anything on Linux; and anything both programs miss. The project's compare and churn tests cover sizes, times and kinds on small trees, not on this one.

## 4. The approach

**It is a base to build on, in its change handling.** Everything's service reads the volume's table and journal [claimed]. Without admin rights that route is closed, so watch first, list second, and treat events as hints is the right substitute.

| Part | Judgement |
|---|---|
| Ordering rules (`live.rs:5-33`), feeds, churn and fact tests | Keep. This is the hard part, and it does not depend on the map's layout. |
| Lister in `watch` | Change. Each listing carries a point in the feed [code: `live.rs:184-191`], so several listers fit the rules. |
| Answers: no limit, no total, no state | Change now; every client will depend on them. |
| One thread that applies events, searches and writes | Change later. A client that reads slowly holds up the index [code: `watch.rs:142-163`]. |
| Path-keyed map | Replace. At 2.68 million entries it would need about 650 MB before any question, and over 1 s per query as it is now [estimate]. |
| JSON index file | Replace. `watch` neither loads nor saves it [code: `main.rs:149-152`], so every start is a full scan. |
| Standard input as the only way to a live index | Replace. A second process cannot ask it. |

The layout prototype's 30 to 35 bytes per entry (`docs/knowledge.md` section 2) is for a static index. It does not show that a live one can be that small. `live.rs` also needs "everything below this folder" [code: `live.rs:319-325`], which a name-ordered layout does not give cheaply [estimate]. That is the risk to test before choosing a format.

## 5. Next actions

Ranked by value for effort. All effects and efforts are [estimate]; effort is in working days for a person.

| # | Kind | Do | Should change | Effort | Check |
|---|---|---|---|---|---|
| 1 | Improve | Put scan state and unwatched folders in every answer; never `complete` unless live. Add a default limit of 100 with the total. Read a space as "and". | `e` and empty: whole answer from about 1,050 ms to about the first-byte time; 97 MB to about 15 KB; `package json` from -153 to 0 | 1 to 2 | Counts and `whole` column, with the script reading the new total; add a search during the scan |
| 2 | Improve | Search the live map by reference; compare names without a new string for each | No match from about 300 to 60-150 ms; memory after questions from 321 to under 200 MB | 0.5 to 1 | `zzqqxxyyzz` row; memory after the questions |
| 3 | Improve | In `watch`, take details from the listing, as `walk.rs` does, and use several listers. First add a fact test for a file open during the listing and closed later. | Scan from 51 to 5-12 s; far fewer opened files, so fewer failed renames in other programs | 1 to 2 | "First scan finished"; churn on both systems |
| 4 | Improve | Repair the script: random waits, both clocks stopped by a search, print events and losses, add a 20,000-file burst, compare all paths by name search | Makes the change figures usable; may show Everything near 250 ms on average | 0.5 to 1 | Spread of the ten runs; repeat on mains |
| 5 | Replace | Let `kojast search` ask the running engine through a per-user pipe or socket, instead of loading JSON | One-shot search from 5.6 s to under 0.5 s | 2 to 3 | "One command at a time" |
| 6 | Learn | Give an agent the same file-finding tasks with its shell and with Kojast; the owner uses it daily (W8) | Tells whether the product earns its place | 1 | Not this script: tasks solved, calls, output size |
| 7 | Replace | Experiment: compact index with parent links that takes live changes, tested with a folder move, 100,000 events and a merge | Target 50 to 80 bytes per entry and under 20 ms per query | 4 to 5 | Memory and query rows; the present map as the model to compare with |

**Spend the next week on improving the skeleton: 1 to 4, then 5.** Action 5 replaces the route to the index, not the index. Three reasons:

- Actions 1, 3 and 5 survive any index, so little work is thrown away.
- At the size of this root they should be enough for the first users, and action 6 cannot be fair without them.
- They leave a correct, honest model against which to test the compact index.

Stop tuning the map after action 2. Start action 7 the week after, unless action 6 shows that nobody wants the tool. Leave the saved format and catch-up after downtime until action 7 has settled the layout.

## 6. Anything else

- **"Watch" and "index" are different scanners.** The brief's section 1 lists `walk.rs` under first scan and then speaks of `watch` mode as if only the order differed. `watch` does not use `walk.rs` [code: `walk.rs:1-3`], and that is why the two scan times differ twelvefold.
- **The comparison flatters neither side consistently.** Kojast searches fewer entries than "ev. all" and six times more than "ev. root". Per entry held, its fixed cost is about 30 times Everything's; per returned row of the empty search only about 2.3 times [estimate from L131-146].
- **Noise can bury answers.** `readme` gives 9,544 matches in Kojast and 421 after the exclusions (L153) [measured]. With a limit of 100 in path order, useful rows may never appear. An ignore view at query time that counts what it hides, already the owner's requirement in `TRACKER.md`, should follow action 1 closely.
- **Do not publish the change figures.** "4 ms against 506 ms" would not survive a careful reader.
- **The script and raw file are not committed**, and the script has changed since the run. Repeat on mains with the corrected script, then commit both together.
