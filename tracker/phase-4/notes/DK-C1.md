```
task:     DK-C1
status:   blocked: waits for T3-2 (the gate's step `churn`) to land on `phase-4`; then the rebase, the full gate on the last commit of code or tests and the dry landing
gated:    332c0a3   red: 0cdf52e, hosted run 53082329286, red in what_could_not_be_opened_is_said_from_when_that_is_known
gate:     hosted full gate, run 53080203331: windows GREEN, linux GREEN
lines:    product none; window +3386 -2575 with about 2,150 moved, documents +249 -9 (expected 1,190 for DK1a to DK3); tests +2716 with about 1,000 moved, the workflow +162; worked on hosted machines and through the lock
closes:   none
differs:  chunk 1 is split, and this is DK1a, DK1b, DK2 and DK3 (DK4 and DK5 are `DK-C1b`); the six pictures are played on the hosted Windows machine only; rule 3 passes over one struct by name; the table of bounds is text; `desktop.yml` finds the other side of the pictures and names no commit
```
**What was done.** The first four tasks of chunk 1 of `tracker/desktop/plan.md`; the window is outside the product's gate, so its own checks are `desktop.yml` (new), on every pull request that touches `desktop/`, `crates/` or the workflow. **The gate is owed once more,** after the rebase over T3-2, on the last commit of code or tests: since the gated one came the narrowed rule, the workflow without an id, the repair `DK3-fix` with its red commit, and seven tests. `gated` and `gate` above then change.

- **DK1a.** The window takes the protocol's number from `kojast::PROTOCOL`, reads `code` and `version`, tells a refusal by its code (`too_large` ends the asking for more rows, `busy` is asked again three times) and keeps the rows of the earlier text when a search is refused. `desktop.yml` builds it against the `crates/` of the same commit on both systems, and each commit of a pull request by itself.
- **DK1b.** A script's step `steady` draws what differs from run to run as one word. `tests/same_pictures.rs` plays six states in a real window on a tree of made-up names and compares two folders of pictures pixel by pixel. The hosted Windows machine opens a window; two plays differed until the system's pointer was kept out (`DK1b-fix`).
- **DK2.** `worker.rs`, `link.rs`, `answers.rs` become `engine.rs` and eleven files under `engine/`; no file there has over 400 lines outside tests and no function over 60.
- **DK3.** `Model { search, results, engine, screen }` (7, 10, 6 and 7 fields), `Message` (26), `Effect` (10), `update` (57 lines, hands on), `keys.rs` (one table, and the help page made from it). `Window` has 11 fields, none of the three kinds.
- **The second reader** (their comment is on pull request 140) said broken for one thing, since repaired red first: after DK3 the note "Not opened" took its time from the beginning of the frame, before the look at the file, and could be over before it was drawn. Of what else they found, seven tests are added here and the rest is named for DK4, DK5 and DK27 in `tracker/desktop/notes/chunk-1.md`, which also has one test with the line it guards for each task, every instant of the window before DK3 and now, and the differences in what the window does.
- **Checked.** `desktop.yml` and `ci.yml` green on each pushed head but for three runs of `desktop.yml`: DK1b before its repair (53076224158), and two commits titled red, one for a picture that differs (53080867431) and one for the note (53082329286, both systems). The six pictures of DK2, DK3 and the heads after them equal those of `DK1b-fix` in every green run. Locally: 132 unit tests, 3 rule tests; 29 tests seen red with a fault planted. Nothing was shown on the owner's screen and nothing timed.

## Changelog

- L-DK-C1-1, Changed: the desktop window says what the engine's refusal means by its code, keeps the list while a search is refused, and shows the versions of both programs.

## Decisions

| K-DK-C1-1 | 2027-01-01, by the run; rule: honest | The window reads a refusal by its `code`, never by its words; a code it does not know is shown by its words, once | Words change, and a later engine has more codes | Matching the words | `engine/answers.rs`, `Refusal::of` |
| K-DK-C1-2 | 2027-01-01, by the run; rule: honest | A refused search keeps the rows of the earlier text, named as such | The list would come and go at each key on the way to a good question | Emptying the list | `update/news.rs` |
| K-DK-C1-3 | 2027-01-01, by the run; rule: simpler | From a script's step `steady` the system's pointer does not reach the window, and timed notes are not drawn | Two plays of one commit gave other pictures on the hosted machine | Moving the pointer away by a system call | `window.rs`, `Pressed` |
| K-DK-C1-4 | 2027-01-01, by the coordinator; rule: honest | Rule 3 (no struct over 12 fields) passes over `FoundFields` alone, until DK27 | It has the 17 fields of the engine's line; `serde(flatten)` would read every answer twice | Splitting it | `desktop/tests/rules.rs` |
| K-DK-C1-5 | 2027-01-01, by the coordinator; rule: simpler | The model's table of bounds is text in the head of `model.rs`; DK5's rule reads it | A constant that nothing reads is refused by the lints | A constant for tests only | `model.rs` |
| K-DK-C1-7 | 2027-01-01, by the run; rule: honest | A message that says how an effect ended has the moment it is sent as its time; every other message the beginning of its frame | The effect may take longer than a note stays | One time for all | `window.rs`, `Window::say` |
| K-DK-C1-8 | 2027-01-01, by the run; rule: honest | `desktop.yml` lets a commit titled `<task>, red: ...` off its tests, never the head: it is built and linted, named in a warning with its failing tests, and counted apart | A fault is shown red before its repair, and nothing red is called green | No red commits | `.github/workflows/desktop.yml` |
| K-DK-C1-6 | 2027-01-01, by the coordinator; rule: honest | `desktop.yml` names no commit by its id: the pictures' other side is the base if it can play them, else the newest commit titled `DK-C1: DK1b` | A rebase and the landing change every id | The id written into the step, as the plan had it | `.github/workflows/desktop.yml` |

## Findings

| X-DK-C1-1 | DK-C1 | The 20 s the window waits for a served engine were the sum of the engine's bounds and since W26d2 are the window's own: the making of rows after the first byte has none. Whether a largest answer takes longer is not known [nothing timed] | DK27: the typed client takes the deadline, and a late answer is an honest error |

## Bugs for GitHub

none
