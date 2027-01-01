```
task:     DK-C3
status:   blocked: W39 and the repairs of its reader's first look are pushed, the reader's second look is owed; then DK-E6 and DK-E2a; DK27 and W39-2 wait for chunk 2
gated:    383fa0e (W39 and W39-fix)   red: d7bed11, hosted run 53095680016, red in the 18 new tests on both systems; the repair's test: 8719284, hosted run 53103601471, red in that test alone on both systems
gate:     none yet for the chunk; W39 and its repairs: hosted quick gate of the pull request, run 53105261871: windows GREEN, linux GREEN
lines:    product +1172 -450 (expected 600 for W39; the stop line of 1,200 is 28 away), of them 253 moved unchanged from ask.rs into client/reach.rs, so 919 new; tests +1066; worked 3:40 from this builder's first build place, waits for hosted runs in it, the builder before not recorded
closes:   none
differs:  W39 changes eight files its list does not name, each judged needed or harmless by the reader (chunk-3.md, "Differs from the plan") | two of the red tests, the two of a deadline with a stand-in, are changed in form so that no speed of the machine decides them (K-DK-C3-4) | the repair's red run was started by hand, since the red branch's pull request no longer merges (X-DK-C3-3) | what is left of the reader's finding 1 is said and not repaired (K-DK-C3-5)
```

Chunk 3 of the desktop plan: W39, DK-E6, DK-E2a, in the draft pull request 150. W39 (`70becbc`) is done and was read at its check point: `broken`, by one finding. `67eb5eb` and `383fa0e` repair that and five smaller ones, each with a test seen red. What a program gets from the library, how a deadline ends and what it does not end, each test with the line it guards, and what ran where and how often: `tracker/desktop/notes/chunk-3.md`, "W39" and "W39-fix".

## Changelog

- L-DK-C3-1, Added: `kojast status [--root DIR] [--json] [--problems N]` asks the running engine how its index stands: the state, the entries, what may be missing and why, and which program answers.
- L-DK-C3-2, Added: a typed client in the library (`Client`, `Question`, `Answered`, `Unanswered`), which `kojast search` and `kojast status` use. A program that asks through it writes and reads no line itself.
- L-DK-C3-3, Changed: a question that gives up at its deadline leaves no thread behind, also through the older `ask`; it is told as "no answer from the engine", with what was waited for.

## Decisions

| K-DK-C3-1 | 2027-01-01, by the run; rule: honest | The client starts no thread: every wait ends at the question's one deadline by the system's own call | A thread that waits is what the old `ask` could leave behind. A pipe opened for overlapped use on Windows, a socket that never waits and `poll` on Linux; no new dependency | A thread for each question with a wait on a channel, as before | `client/reach.rs`, `serve/windows.rs`, `serve/linux.rs`; `nothing_of_the_client_starts_a_thread` |
| K-DK-C3-2 | 2027-01-01, by the run; rule: honest | A deadline that passes is `Why::TimedOut` whatever had come; a line without its end is never given out | Since W26d2 rows are sent as they are made, so a part of an answer can look like rows | To give out what had come, marked as cut | `Lines::next`; `a_deadline_that_passes_while_the_engine_still_writes_is_an_error_and_no_answer` |
| K-DK-C3-3 | 2027-01-01, by the run; rule: simpler | A new error type, `Unanswered` with `Why`, and not new cases of `NotAnswered`; `ask` stays as a thin layer until W39-2 | The window matches `NotAnswered` in full, and an engine commit may not turn it red (B3) | New cases of `NotAnswered` | `client/unanswered.rs`, `ask.rs` |
| K-DK-C3-4 | 2027-01-01, by the run; rule: honest | The two deadline tests with a stand-in begin the client's time only when the stand-in has done all it does, and so ask through `reach` and `Lines` and not through `Client` | With 300 ms for all of it, a machine that stood still that long failed them: no test depends on timing | A longer time for a `Client`; a time that grows | `serve/tests.rs`; shown red by a fault made by hand |
| K-DK-C3-5 | 2027-01-01, by the orchestrator's ruling; rule: honest, then simpler | A root that an engine names in its file, as written or as on the disk, is found by its text, and the disk is asked nothing about it. The resolving of any other root is not bounded by the deadline, and the documents say so | The reader saw 21 s on Windows for a root on a share that does not answer, with a deadline of 0 and of 1 s (1.2 s before W39, at the price of a thread left behind). An engine is taken at its word for its root; two that name the same text make the client resolve | A thread for the resolving, which could give up in time and would be left behind | `named` in `client/reach.rs`; `a_root_that_an_engine_names_is_found_without_asking_the_disk_about_it`; `docs/architecture.md`, section 7 |
| K-DK-C3-6 | 2027-01-01, by the orchestrator's ruling; rule: honest | `Refused::code` stands, though no command prints it | The plan names it, the field has been in the engine's line since W26d1, and a program that asks again on `busy` needs it. DK-E2a, which adds a code, has `--json` pass an error's code on | To take it out of the library until a command prints it | `client/unanswered.rs` |

## Findings

| X-DK-C3-1 | DK-C3 | The hosted run `tests-20` repeats only the integration tests of `kojast`. Tests of threads and connections inside the crate (`src/serve/tests.rs`) get their 20 rounds on the owner's machine | T2-3, or left: a line of `ci.yml` |
| X-DK-C3-2 | DK-C3 | `Refused::code` is given out by the library and printed by no command: with `--json` an error prints its words only | DK-E2a (K-DK-C3-6) |
| X-DK-C3-3 | DK-C3 | A second red commit of a chunk cannot be run by the red branch's pull request: with the chunk's own commits in its tree it conflicts with the phase branch as soon as both changed a line of a document. The run was started by hand on the branch | T2-3, or left: `tools/red.ps1` could start it so |
| X-DK-C3-4 | DK-C3 | A root found by its text is not asked about on the disk, so a link that was turned since the engine started is no longer seen by the client; the engine has to see it, and on Windows does not yet (issues 44, 115) | W30b-4 |

## Bugs for GitHub

none
