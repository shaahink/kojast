```
task:     DK-C4-2
status:   built, to be read
gated:    e62e667   red: 3d4b17c (branch `task/dk-c4-red`, pull request 247), hosted run 53262828460, in the six tests of `forms/endings.rs` among those of the other forms
gate:     local quick gate at 6ef253b: windows GREEN, linux GREEN; the hosted quick gate is in the pull request; the full gate is not asked for yet
lines:    product +285 -64 (expected 350, stop line 500), comments included, without what is under `cfg(test)`; `xtask` +103 -6 apart
closes:   none
differs:  the design note has no form of `read` that tells `*.rs` from `ext:rs`: it is `name_ends` (K-DK-C4-2-6) | its example names `kind: file` beside `endings`, the red test and the product do not | the plan asks for new methods of the client's builder; there is none (K-DK-C4-2-10) | `tests/client.rs`, `tests/acceptance.rs` and `tests/watch.rs` held refused texts of this form too, not `tests/serve.rs` alone
```
**What is built (DK-E3).** The parser in `question.rs` (`take_form`), the tables in `kinds.rs`, the naive way in `index/map.rs` (`ends_so`), the fast way in `blocks/block.rs` (`keep_kind`, `keep_endings`): a single ending is one more word to look for, several are looked up among the names the words left. Ledger rows F15, F16 and F17 of `tracker/found-not-built.md` are for the fold.

**Each check seen red once, by hand on Windows.** The counting test, `names_are_compared_only_where_the_ending_was_found_as_a_word`: the ending not looked for as a word (10,003 names compared for 3), a path built for each name compared (5 for 2). The fault `Fault::EndingAnywhere` is found by both model checks. Planted in the running engine: one that ignores the ending and one that matches it anywhere, each in the blocks alone and in the map too, and one that ignores the kind in both. `cargo xtask churn --seeds 2` is red for all five with and without `--shadow`, first by `misread` (exit 3). With `misread` switched off, all five again: without `--shadow` `ask_for_forms` says WRONG (exit 1); with it the blocks alone are a difference (exit 4), and both wrong alike are seen by `ask_for_forms` only.

**Seen green only, or not checked.** The refusals, the tables and the line `read as:` were written with their tests, without a fault put in. The speed on a real tree, and of several endings without a word, which reads every name of a file: with the round at the end. `cargo xtask shadow` was not run. The tables are a choice of common endings and follow no standard.

## Changelog

- L-DK-C4-2-1, Added: `ext:rs`, `ext:mp3;flac`, `*.rs`, `file:`, `folder:` and the kinds `audio:`, `zip:`, `doc:`, `exe:`, `image:`, `video:` in a search.

## Decisions

| K-DK-C4-2-1 | 2027-01-02, by the coordinator; rule: honest | `ext:rs` finds files alone, `*.rs` files and folders | So the design note has it; a folder can be named so | One meaning for both | `docs/matches.md` |
| K-DK-C4-2-2 | 2027-01-02, by the coordinator; rule: honest | A kind (`audio:` and kin) lists its endings in `read.endings` | The reader sees what the word stood for | A name of the kind in `read` | `kinds.rs` |
| K-DK-C4-2-3 | 2027-01-02, by the coordinator; rule: honest | What the design gives no meaning to is refused by name, with what to write: `folder:src`, `ext:mp*`, `ext:` | A guess would be an answer to another question | To take `folder:src` for `folder: src` | `What::Instead` |
| K-DK-C4-2-4 | 2027-01-02, by the coordinator; rule: simpler | Tests that held a text as refused which is built now got one that still is: `tests/serve.rs` (`size:1kb`), `tests/acceptance.rs`, `tests/watch.rs`, `tests/client.rs` | They test refusals and not this form |  | the tests |
| K-DK-C4-2-5 | 2027-01-02, by the coordinator; rule: simpler | The tables of endings are in `docs/matches.md` and in `kinds.rs`, and a test holds one to the other | A reader needs them, and two lists drift |  | `the_document_lists_each_table` |
| K-DK-C4-2-6 | 2027-01-02, by the run; rule: simpler | `read.name_ends` is `.rs` for `*.rs`, a part of its own | `endings` stays what it is for `ext:`, files alone, and a client that does not know the new part cannot take it for that | `endings` with a mark that folders count | `HowRead` |
| K-DK-C4-2-7 | 2027-01-02, by the run; rule: honest | A second term of endings is refused, also the same again: `ext:mp3 ext:flac`, `audio: *.mp3`; so is a second `file:` or `folder:` | All terms have to hold, so it would find nothing or say nothing new; as with a second folder | To join them (then a space means "or"); an empty answer | `is_first_of_endings` |
| K-DK-C4-2-8 | 2027-01-02, by the run; rule: honest | `folder: ext:rs` is allowed and finds nothing | Each part has its meaning, and the empty answer is true | To refuse it | `Wanted::kinds` |
| K-DK-C4-2-9 | 2027-01-02, by the run; rule: honest | An empty ending in a list (`ext:mp3;`) is refused like `ext:` | It can be a list not typed to its end | To pass over it | `take_form` |
| K-DK-C4-2-10 | 2027-01-02, by the run; rule: simpler | No new method of the client's builder; `HowRead` has `endings`, `name_ends` and `kind`, and no public field | The form is in the text, as the folder is (DK-C4-1) | A builder method that writes text | `question.rs` |

## Findings

| X-DK-C4-2-1 | DK-C4-2 | A row that does not keep to `read` ends churn with "COULD NOT COMPARE", exit code 3, and not as a fault of the product: red all the same, but the words mislead. It was so for words and folders before [seen] | an issue, by the coordinator |
| X-DK-C4-2-2 | DK-C4-2 | `tools/gate.ps1 -Quick` alone ends with 1 before it runs anything: it starts itself again and the single argument is spread letter by letter ("-" for `System`). `-System both -Quick` works [seen; the cause by reading] | an issue, by the coordinator |

## Bugs for GitHub

none
