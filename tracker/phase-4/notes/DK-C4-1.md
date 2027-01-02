```
task:     DK-C4-1
status:   done
gated:    f6c906c   red: 3d4b17c and d628f1d (branch `task/dk-c4-red`, pull request 247), hosted runs 53262828460 and 53276083992; the first red in the seven tests of `forms/below.rs` and in `a_folder_asked_for_while_the_scan_runs_is_an_error_that_says_the_index_is_not_whole` on both systems, among those of the other forms; the second on both systems in the two tests `a_saved_index_...` of `forms/below.rs` and in `a_folder_that_a_whole_index_refuses_is_not_taken_for_found`
gate:     hosted full gate, run 53278298564: windows GREEN, linux GREEN
lines:    product +498 -130 (expected 300 to 350, stop line 500), comments included, without what is under `cfg(test)`; `xtask` +151 -24 apart
closes:   none
differs:  `read.below` is a full path and not the relative one of the design note (K-DK-C4-1-2) | the case of the resolved root without `\\?\` came after the red commit (K-DK-C4-1-3): `a_folder_is_compared_with_the_root_as_given_and_as_resolved` was red on Windows for it, and then it was built | the searched folder's share of the view `tidy` is found below that folder alone, which the plan did not ask for | the design note is changed, its sentence and its example of `read.below`, to what K-DK-C4-1-2 rules: the owner is to be told at the landing | `kojast::Error` is `#[non_exhaustive]`, as W39-2 made the library's other enums
```

**What was built (DK-E2b).** `below.rs` in the core makes a typed path regular and finds its names below the root (`Roots`, `Wanted::within`). `blocks/below.rs` finds every folder of these names but for case, level by level, and gives the stretch of each; `end_of` in `blocks.rs` now steps over whole blocks by a binary search of their first paths, for every caller. A search looks only at the blocks of those stretches (`look_at_all`), also for what `tidy` hides, for which the folders that lead there are asked too. `Stopped::NotInIndex` is the answer of both indexes when there is no such folder; `questions.rs` makes the error of it with the trust of the same snapshot.

**Each check seen red once, by hand on Windows.** The counting test, `a_search_below_a_folder_looks_at_no_other_block`: every block looked at and cut (196 looks for 2), and the end found by walking every block (98 walks for 2). The fault "a folder ends one entry early" (`Fault::FolderEndsEarly`) by the model check, in `a_folder_that_ends_one_entry_early_is_found`. Hidden folders above the one asked for left out: two tests red. The same early end built into the running engine, with the two new questions of `xtask`: `cargo xtask churn --seeds 3 --shadow` says DIFFER on all three seeds, each at a question below a folder.

**Time, a look and no record** (release build, Windows, the machine not quiet, made-up trees, one thread, median of 51): a folder among 100,000 folders of 9 files each 2.7 ms, nearly all of it to find the folder among its neighbours; one folder of 100,000 files among ten 0.28 ms, with `tidy` 1.2 ms; the whole of that index 3.4 and 5.3 ms. **Not done or not checked.** The speed on a real tree, beside the figures of F12 and F14: with the round at the end. A root whose path is not Unicode is named in `read.below` with U+FFFD in place of what is not. `cargo xtask shadow` ran once on a small made-up folder with a burst of 3,000 files, and on no real tree.

**After the check-point reader,** who said HOLDS at a50cf67 with nine findings (e6a343f since the move onto `f5b5780`, where `git range-diff` finds all six commits equal). Of a saved index `not_in_index` is the line of an engine's error, with `state` and `status`, and says when the index is not whole; `no_folder` in `protocol.rs` makes both. Churn asks a quiet index for its folders (`ask_for_folders`). Faults planted once by hand, each red in the test that is new for it: a root known only as itself (`churn --seed 1`, with and without `--shadow`, both MATCH before; `WRONG below`), each way of a folder that only the map or only the blocks have, a name that begins another in `end_of` (4,502 for 1,500), `tidy` looking at all blocks (199 looks for 6).

## Changelog

- L-DK-C4-1-1, Added: a full path in a search (`C:\dir`, `/dir`, in quotes if it has a space) lists only what is below that folder. One that the index does not have is an error with the code `not_in_index`, which says how the index stands, of a saved index too.

## Decisions

| K-DK-C4-1-1 | 2027-01-02, by the coordinator; rule: simpler | `not_in_index` carries `state` and `status`, as in every answer | The design says it carries how the index stands; the same words for the same thing | New names of fields | `Told` in `protocol.rs` |
| K-DK-C4-1-2 | 2027-01-02, by the coordinator; rule: honest | `read.below` is the folder as the text named it, in full and regular, and for the root the root as given | `read` says what was understood, and two folders that differ in case are one thing asked for | The folders found; the relative path of the design note's example | `Wanted::within` |
| K-DK-C4-1-3 | 2027-01-02, by the coordinator; rule: honest | The resolved root counts without its `\\?\` too | Nobody types that form, so without it the root as resolved would be compared for nothing | To keep to the letter of the design note | `plain` in `below.rs` |
| K-DK-C4-1-4 | 2027-01-02, by the coordinator; rule: simpler | A saved index knows only the root as given, and its error says so | The saved file has no other, and its format stays | The resolved root in the file | `Error::NotInIndex` |
| K-DK-C4-1-5 | 2027-01-02, by the coordinator; rule: simpler | The folder itself is no row | Below means below | To list it first | `find_below` |
| K-DK-C4-1-6 | 2027-01-02, by the run; rule: honest | A second folder in a text is `unsupported`, also the same one again | The design refuses several folders | To take the last | `question::read` |
| K-DK-C4-1-7 | 2027-01-02, by the run, confirmed by the coordinator; rule: honest | Churn judges a refused folder when the index is quiet, and only counts those refused in the midst of changes | `complete` does not promise a change that the feed has not delivered (K54), so a folder just made can rightly be refused by a whole index | To take each refusal by a whole index for a difference | `found_or_refused` |

## Findings

| X-DK-C4-1-1 | DK-C4-1 | To find where a folder begins, `named` (`blocks/below.rs`) steps over each of its neighbours: 202 walks over depths in the tree of the counting test, which counts looks at names and not these; 1.8 to 2.7 ms for a folder among 100,000 [a machine in use] | an issue, by the coordinator |
| X-DK-C4-1-2 | DK-C4-1 | A given root that is not regular (`C:/dir/x`, doubled separators) has no folder found by its regular form; only a program that builds `Roots` itself can give one [by reading] | an issue, by the coordinator |

## Bugs for GitHub

none
