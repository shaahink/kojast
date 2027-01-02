```
task:     DK-C4-2
status:   repaired after the second reader (BROKEN at 3eeaf86), to be read again
gated:    bcee708   red: 3d4b17c, run 53262828460 (`forms/endings.rs`); for the repair b43480e, run 53301525492 (13 tests), then b0adbce, run 53302445868 (`read` of each part by its own terms); all on `task/dk-c4-red`, pull request 247
gate:     hosted at bcee708, runs 53307501053 (ci) and 53307500967 (desktop): windows, linux and every commit pass | local quick gate one amend earlier: all steps pass on both systems but the lints, for eight missing lines of documentation, which bcee708 has; not run again locally (both places were taken) | the full gate is not asked for yet
lines:    product +426 -72 (expected 350, stop line 500), comments included, without what is under `cfg(test)`; `xtask` +176 -7 apart
closes:   none
differs:  the design note has no form of `read` that tells `*.rs` from `ext:rs`: it is `name_ends` (K-DK-C4-2-6) | its example names `kind: file` beside `endings`, the red test and the product do not | `nothing_fits` in `read` is not in the design note (K-DK-C4-2-7) | `tests/client.rs`, `tests/acceptance.rs` and `tests/watch.rs` held refused texts of this form too, not `tests/serve.rs` alone
```
**What is built (DK-E3).** The parser in `question.rs` (`Asked`: each term for itself, then `narrow`), the tables in `kinds.rs`, the naive way in `index/map.rs` (`ends_so`), the fast way in `blocks/block.rs` (`keep_kind`, `keep_endings`): a single ending is one more word to look for, several are looked up among the names the words left. Ledger rows F15, F16 and F17 of `tracker/found-not-built.md` are for the fold.

**Each check seen red once, by hand on Windows.** The counting test: the ending not looked for as a word (10,003 names compared for 3), a path built for each name compared (5 for 2). The order of the words: 401 looks for 2. `Fault::EndingAnywhere`: by both model checks. `kept_seeds_stay_green`: the call of `ask_for_forms` taken out (0 for 18). Planted in the running engine, `cargo xtask churn --seeds 2` with and without `--shadow`, all red: the ending ignored, and matched anywhere (each in the blocks alone and in the map too); the kind ignored in both; without its dot (blocks, both); unchecked below a folder (blocks); the first dot only (blocks); the second of two terms dropped (both); `nothing_fits` dropped (both). Most are seen first by `misread` (exit 3); with it off the last five kinds are red by `ask_for_forms`, or in shadow mode by the difference. **What the first round did not cover.** "Red for all five" held for those five engines only. The tree had no name that ends in an ending's letters without the dot, none of two dots and none of a kind's table, and no form was asked below a folder or with two terms: an engine wrong in one of these was green. The second reader found it. **The reader's findings:** narrowing, churn's tree and forms, the call of `ask_for_forms`, the quotation mark, the empty ending of a list, the builder's methods, the comment in `watch.rs`, the order of the words, the tables (`doc:` has txt, htm, html), N1 and `docs/verification.md`: each done, in this repair.

**Seen green only, or not checked.** The words of the refusals, the tables and `read as:` have no fault put in. `a_letter_that_a_terminal_acts_on_is_escaped_in_an_ending` and `a_folder_that_is_not_there_is_an_error_though_nothing_fits` were never red. The speed of several endings without a word, which reads every name of a file: with the round at the end. `cargo xtask shadow` was not run.

## Changelog
- L-DK-C4-2-1, Added: `ext:rs`, `ext:mp3;flac`, `*.rs`, `file:`, `folder:` and the kinds `audio:`, `zip:`, `doc:`, `exe:`, `image:`, `video:` in a search; `Question::endings` and `Question::only` in the library.

## Decisions

| K-DK-C4-2-1 | 2027-01-02, by the coordinator; rule: honest | `ext:rs` finds files alone, `*.rs` files and folders | So the design note has it; a folder can be named so | One meaning for both | `docs/matches.md` |
| K-DK-C4-2-2 | 2027-01-02, by the coordinator; rule: honest | A kind (`audio:` and kin) lists its endings in `read.endings` | The reader sees what the word stood for | A name of the kind in `read` | `kinds.rs` |
| K-DK-C4-2-3 | 2027-01-02, by the coordinator; rule: honest | What the design gives no meaning to is refused by name, with what to write: `folder:src`, `ext:mp*`, `ext:` | A guess would be an answer to another question | To take `folder:src` for `folder: src` | `What::Instead` |
| K-DK-C4-2-4 | 2027-01-02, by the coordinator; rule: simpler | Tests that held a text as refused which is built now got one that still is: `tests/serve.rs` (`size:1kb`), `tests/acceptance.rs`, `tests/watch.rs`, `tests/client.rs` | They test refusals and not this form |  | the tests |
| K-DK-C4-2-5 | 2027-01-02, by the coordinator; rule: simpler | The tables of endings are in `docs/matches.md` and in `kinds.rs`, and a test holds one to the other | A reader needs them, and two lists drift |  | `the_document_lists_each_table` |
| K-DK-C4-2-6 | 2027-01-02, by the run; rule: simpler | `read.name_ends` is `.rs` for `*.rs`, a part of its own | `endings` stays what it is for `ext:`, files alone, and a client that does not know the new part cannot take it for that | `endings` with a mark that folders count | `HowRead` |
| K-DK-C4-2-7 | 2027-01-02, by the coordinator; rule: honest | A second term of endings or kinds narrows, and is never refused; if nothing is left, `read` has `nothing_fits`. A part is left out only when its own terms exclude each other; every other part says what was read | `audio: *.mp3` has an answer: the run had refused it because "no name ends in both", which is false | To refuse it (the first round); to join them | `Asked::narrow` |
| K-DK-C4-2-8 | 2027-01-02, by the run; rule: honest | `folder: ext:rs` is allowed and finds nothing | Each part has its meaning, and the empty answer is true | To refuse it | `Asked::narrow` |
| K-DK-C4-2-9 | 2027-01-02, by the coordinator; rule: honest | An empty ending in a list (`ext:mp3;`) is refused in its own words, and so is a quotation mark behind `ext:`; in `*.a"b` the mark is a letter | The list may not be typed to its end; `ext:"a b"` would end at the space | To pass over it | `endings_in` |
| K-DK-C4-2-10 | 2027-01-02, by the coordinator; rule: simpler | The builder has `endings` and `only`, which put their term before the text; no public field | Behind the text, a quotation mark left open would swallow it | A program writes the text itself | `client.rs` |
| K-DK-C4-2-11 | 2027-01-02, by the run; rule: simpler | Churn's names for this form are a fixed folder that no change touches | The changes of each seed stay what they were; the pinned number changes for these names alone | To draw them from the seed | `for_the_forms` |

## Findings

| X-DK-C4-2-1 | DK-C4-2 | A row that does not keep to `read` ends churn with "COULD NOT COMPARE", exit code 3, and not as a fault of the product: red all the same, but the words mislead. It was so for words and folders before [seen] | an issue, by the coordinator |
| X-DK-C4-2-2 | DK-C4-2 | `tools/gate.ps1 -Quick` alone ends with 1 before it runs anything: it starts itself again and the single argument is spread letter by letter ("-" for `System`). `-System both -Quick` works [seen; the cause by reading] | issue 254 |

## Bugs for GitHub: none
