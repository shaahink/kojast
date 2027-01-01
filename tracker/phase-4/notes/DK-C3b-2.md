```
task:     DK-C3b-2
status:   done
gated:    deab9ff (1377cde moved onto 73517f8 without a change of code)   red: 65916f0, hosted run 53185974677, red on both systems in no_struct_has_over_twelve_fields (the other two reds of that run are turned green by DK-C3b-1)
gate:     hosted full gate, run 53195359715: windows GREEN, linux GREEN; before it the window's check, run 53195349350, green in `window, linux`, `window, windows` and `every commit`; on 1377cde the full gate, run 53190438425, and the window's check, run 53189790433, green on both systems
lines:    product none; window +266 -611 with its README, of it `engine/answers.rs` -368; tests +101 -346
closes:   none
differs:  it is the second half of DK27, built on DK-C3b-1 (pull request 210) and moved by hand onto `phase-4` when that had landed | a state, a status or a reason that the library does not know is no longer shown by its word: the library refuses the whole answer | the smaller points of issue 201 and issue 202 are a task of their own
```

**What was done.** The library's client reads the answers too, so `engine/answers.rs` and its tests are gone, and the window holds `Report`, `Reply`, `Trust<Taken>` and the library's states, statuses and reasons. Nothing under `desktop/src` reads a line of the engine. The rows stay in the `Reply` they came with (`Rows` in `listing.rs`), so up to 100,000 rows are not copied. The two exceptions of B5 and B7 are gone from `tests/rules.rs`. Checks: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` in `desktop/`, and `desktop.yml`.

- **A word that is not known.** It cannot come between a window and an engine of one protocol: `docs/versions.md`, "What raises the protocol's number", has "A new word in a field that is there, such as another `state`, `reasons` or `kind` | Yes: `kojast search` refuses the answer", and the client refuses another number before it asks. What is left: two builds of one number before a release. Then a search goes without an answer, and a status ends the session, as one that could not be read did before.
- **Changed texts:** a status that the engine refuses is told as "No status from the engine: ..." (it was "The engine gave no status: ..."), and an answer that cannot be read in the library's words after "No answer from the engine: ...". No recorded picture changed.
- **How each question is bounded** is as in `DK-C3b-1.md`; nothing of it changed here.
- **Not done or not checked:** the window's memory with its rows in the `Reply` is not measured, nor the round trip: owed to the quiet round, issue 176. Nothing was looked at in a real window.

## Changelog

none

## Decisions

| K-DK-C3b-2-1 | 2027-01-01, by the run; rule: simpler | The window refuses an answer with a word that the library does not know, and the library is not widened to carry such a word | By the rule on the protocol's number it cannot come from an engine of the same number | A case for the unknown in each enum of the library | `docs/versions.md`; `link/served.rs` |
| K-DK-C3b-2-2 | 2027-01-01, by the run; rule: faster | A list keeps the `Reply` and lends its rows | The library gives the rows by reference only, and a copy would hold 100,000 rows twice for a moment | Copying them; a way in the library to take them out | `Rows` in `listing.rs` |

## Findings

none

## Bugs for GitHub

none
