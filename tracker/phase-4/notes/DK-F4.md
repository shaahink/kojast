```
task:     DK-F4
status:   doing: the red tests of piece 1 are pushed, no repair is written
gated:    not yet   red: b12b4a0 (branch `task/dk-f4-red`, pull request 250), hosted run 53269596813, red in nine on Linux and seven on Windows
gate:     not yet
lines:    not yet; expected outside tests: piece 1 about 140, piece 2 about 90, piece 3 none
closes:   #218 with piece 1; #214 and #228 with pieces 2 and 3; #221 stays open until its first comment is whole
differs:  #228, point 3, is in piece 1, since it is the same lines as #218
```

**The cut, as proposed to the orchestrator** (not yet ruled on):

| Piece | Holds | Lines outside tests |
|---|---|---|
| 1, whose engine it is | #218, points 1 to 4; #228, point 3; the sentences of `desktop/README.md` on `--connect own` and on `process`; the panel's hover that says an engine does not name its process | about 140 |
| 2, the scan's own figure | #214 with its two places in the README; #228, points 1 (a folder's name) and 2 (the lock held while waiting) | about 90, more taken away than added |
| 3, guards | #221 with both comments; #228, point 4 (tests on time) | none |

**The red tests of piece 1,** all in `desktop/src/engine/link/tests.rs`. They start `desktop/examples/stand_in.rs`, the library's engine as a process of its own that serves in the test's folder. `cargo test` builds it; `cargo test NAME` does not, so `cargo build --examples` first.

| Of | Test | On |
|---|---|---|
| #218, 1 | `a_start_with_its_own_engine_has_one_beside_one_that_such_a_start_left` | both |
| #218, 1 | `a_start_with_its_own_engine_has_one_beside_one_that_an_ordinary_start_left` | both |
| #218, 2 | `an_answer_without_a_process_number_is_not_taken_for_the_childs` | Linux |
| #218, 2 | `an_engine_without_a_process_number_keeps_its_entry_in_the_record` | Linux |
| #218, 3 | `a_second_window_beside_one_with_its_own_engine_has_one_and_leaves_the_firsts` | both |
| #218, 3 | `two_windows_with_their_own_engine_that_start_at_once_both_have_one` | both |
| #218, 4 | `an_engine_that_stays_is_noted_before_its_first_answer` | both |
| #218, 4 | `an_engine_that_ends_with_its_window_is_noted_before_its_first_answer` | both |
| #228, 3 | `an_engine_that_is_not_the_noted_process_is_not_called_kojasts_own` | both |

None has been seen green: no repair was written, not even to try them.

**The plan of piece 1:**

1. `connect` looks first for `Connect::Own` too. An engine of Kojast's own that answers is used and left as it is; one of somebody else's is refused, with words that name whose it is.
2. Whose it is, is told by the process that the status names, compared with the living entries of the record for the folder.
3. The engine is noted right after it was started, before its first answer. So the record may hold two living entries of one folder for a moment, and a start that failed takes its own away and no other.
4. The record is read and written under a lock, or two starts at once lose an entry. That is also the first point of #191 (DK-F3b).
5. A start that lost the folder to another looks again and uses it if the record names it. `answers` takes only an answer with the child's own number.

**Waits for a ruling:** that an engine which was left is used and not ended (1); the lock of the record here and not in DK-F3b (4); and that of two windows without a record the second has no engine and says so.

## Changelog
none yet

## Decisions
none yet

## Findings
none yet

## Bugs for GitHub
none
