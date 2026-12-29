# Engine comparison, 2026-12-29: response

Part A was written before the review arrived, so the two readings are independent. Part B sets the review against it. Part C is what is put to the owner; nothing in it is decided.

## A. Our own reading, before the review

**A1. One more measurement.** To see where the 280 to 390 ms of every search go, a throwaway program outside the repository called the engine's own `walk` and `search` on the same folder and timed the parts, 7 runs each, medians [measured, same machine and session, on battery, while the reviewer was working; not in the raw file]:

| Part | Time |
|---|---|
| Plain walk, 638,787 entries | 3.6 s |
| Copying the whole map, as `watch` does before each search | 91 ms, and 41 ms to free it |
| The pass over all entries, no match | 281 ms |
| The pass, 478,240 matches (`e`) | 364 ms |
| Writing those matches as JSON, 74 MB | 157 ms |
| Writing all entries as JSON, 97 MB | 170 ms |

So the fixed cost is the pass itself, about 440 ns per entry, not the copy and not the map. Per entry it takes the last part of a path, converts it, and builds a new lower-cased string letter by letter (`answer.rs`, `name_contains` and `lower`) [code].

**A2. What the figures say.**

- **Search:** about 300 ms whatever is typed, against 12 to 25 ms for Everything's first 100 rows. An answer of everything takes 1.0 to 1.1 s, a third of it the pass and the rest writing and reading 74 to 97 MB of JSON. There is no way to ask for the first rows only.
- **First scan:** 40 to 51 s in `watch`, 4.3 to 4.7 s in `kojast index`, for the same folder. `watch` lists with one thread and opens every entry to read its details (`watch.rs`, `list` and `look`); the plain walk uses all threads and takes the details from the listing (`walk.rs`, `list_folder`) [code]. Opening every entry was chosen so that an open file is not shown with an old size.
- **One command at a time:** 5.6 s for `kojast search`, nearly all of it loading the 97 MB JSON file, against 0.3 s for `es.exe`. For an agent that runs one command per question this is the figure that counts.
- **Memory:** 156 MB after the scan, 256 bytes per entry, against 109 for Everything. It rises to 308 to 321 MB after large answers and stays there: the copy and the answer are freed, the memory is not given back. It did not keep rising.
- **A change on the disk:** 1.5 to 4 ms until Kojast has it, about 500 ms for Everything.
- **Counts:** equal for ten of twelve searches, entry for entry for the empty one except 20 files with a second hard-link name, which Kojast has and Everything 1.4 has not. `package json` differs by design of each.
- **What is indexed:** 84% of what Kojast holds under this folder is in folders the owner has told Everything to leave out. Kojast has no such list.

**A3. What we would do, before hearing the review.**

1. Go on to the index of `docs/architecture.md` as planned, and do not tune the map: the cost found in A1 is string work per entry, which that index removes by design.
2. Before that, four small changes that make the skeleton bearable for the five days of use (W8): a limit and a total in `search` of `watch`; lower-casing without a new string per entry; no copy of the map per search; a faster first scan in `watch`.
3. Put two questions to the owner that are about meaning, not speed: whether a space means "and", and whether an exclusion list belongs in version one.
4. For one-shot use, let `kojast search` ask a running `kojast watch` instead of loading a file.

## B. The review against it

The review is in `2 Review.md`. Its claims that mattered most were checked by hand before this was written; those checks are [measured] on the same machine and session, on battery, and are not in the raw file.

**Where the review found what we had missed**

| Review's point | Checked | Result |
|---|---|---|
| A search during the first scan can answer `complete` | Asked `kojast watch` one second after its start, at 17,618 of 638,788 entries | `status` said `scanning`; a search for `cargo.toml` answered `"status":"complete"` with 12 of its 75 results. **Confirmed. This is a fault, not a speed figure.** |
| "4 ms against 506 ms" compares two finishing lines, and the script's fixed 0.5 s waits kept step with Everything | 60 changes after random waits, each clock stopped by a search that returns the change | Everything: 12 to 997 ms, median 358, so it looks about once a second and the steady 500 was made by the script. Kojast on a small root, where a search takes 4 ms: 5 to 13 ms. **Confirmed.** The script now waits at random and reports both clocks. |
| Large answers are written through a small buffer | Compared with A1 | Building 97 MB of JSON in memory takes 170 ms, yet first byte to last took 656 ms. Fits. We had put all of it down to JSON. |
| The saved file is parsed twice, and searching it is slower than walking again (5.6 s against 4.3 s) | Read `store.rs` | Agreed. |
| The equal counts cover only the 16% of Kojast's entries that Everything also holds | Arithmetic from the raw file | Agreed. The other 84% are checked only by the project's own compare test, on small trees. |
| Ignoring is already decided | `TRACKER.md`, the owner's statement of 2026-12-28 | It is: a view at query time that counts what it hides, never by leaving entries out. Our question A3.3 on an exclusion list is withdrawn. The review adds that a limit of 100 without that view would bury useful rows: `readme` has 9,544 matches here, 421 after exclusions. |
| A space should mean "and" | `docs/architecture.md` section 7 | It says so: "a few fragments in any order, all required". So this is a gap, not an open question. Answering 0 with `complete` is the false "nothing found" that `docs/knowledge.md` warns of. |

**Where the review doubted us and the check settled it**

- Hard links. The review was right that the raw file did not show it. Asked directly: Everything holds none of the 20 paths and all 20 of their other names. The script prints the link counts from now on.

**Where the two readings add up**

- The 300 ms. The review names the copy and the string work together. A1 splits them: about two thirds the pass, one third copying and freeing. Read A1 as proportions; it ran at a lower battery level and its parts add up to more than the 300 ms of the raw file.
- The first scan: both found the same cause, one lister that opens every entry.
- What to do first: both say a few changes to the skeleton, then the compact index, and no more tuning of the map than that.

**Where we do not simply follow the review**

- **A default limit of 100.** A limit is needed, but a default one cuts the answers of every script that does not ask. Whether the limit is a default or must be asked for is the owner's choice; in either case the answer must give the total and say that it was cut.
- **Listing details in the `watch` scan.** The review asks for a test of a file that is open during the listing. That test exists (`the_listing_of_an_open_file_is_old_until_the_file_is_asked`), and it says what the faster scan costs: such a file shows an old size until its next event. That is a choice about what the index promises, so it is the owner's.
- **Efforts in days.** They are the review's estimates for a person and were not checked.
- **"Near 300 ms" for Kojast's change time.** True on this root today, but it is the time of one search, not of noticing the change. The index has the change within a few milliseconds.

## C. For the owner to decide

Nothing below is done. Effects are estimates until measured with `bench/windows/kojast_vs_everything.py`.

| # | Proposal | Expected | Open point for the owner |
|---|---|---|---|
| 1 | Every answer of `watch` carries the scan state and the unwatched folders, and is never `complete` unless the index is live | Removes the fault found in B | None; this is a repair |
| 2 | `search` takes a limit and always gives the total; a space means "and" | Answers of 74 to 97 MB become a few KB; whole answer near the first-byte time; `package json` agrees with Everything | Limit by default or on request; `docs/matches.md` (W1) is still unapproved and would change |
| 3 | Search without copying the map and without a new string per name; write through a large buffer. Then stop tuning the map | About 300 ms to 60 to 150 ms; memory after large answers from about 320 MB to under 200 MB | None |
| 4 | First scan in `watch`: details from the listing, several listers | 40 to 51 s down to 5 to 12 s | A file open during the scan may show an old size until its next event |
| 5 | `kojast search` asks the running engine instead of loading a file | 5.6 s to under 0.5 s | Needs a design: who starts the engine, and a pipe or socket only its user can open |
| 6 | Then the planned experiment: a compact index that takes live changes, with today's map as the model to check it against | Target of `docs/knowledge.md` section 5 | Whether 1 to 5 come first (the review's and our advice) or the experiment starts now |
| 7 | Measurement: repeat this run on mains with the corrected script, add a burst of changes and a search during the scan, then commit script and raw file together and add the figures to `docs/knowledge.md` | Figures that can be quoted | The run through the windows waits until the engine has changed |

Decisions:

(open)
