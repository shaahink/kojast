# The three lists of 2026-12-30

Drawn up with the issues at the close of phase three, from the branch `phase-3` at `ca556f9`, by reading. They hold what was not made an issue. `carried.md`, table 3, cites them by number and says where each point goes. **They are kept as they stood that day,** shortened in a few words: the figures are of that day, and a note in brackets says what has changed since, as far as it was looked at on 2027-01-01.

## (a) Targets missed

1. Right again after 20,000 new files, on `C:\Code`: 16.73 s if a client asks throughout without pause, 10.71 s if it asks after the last file; the must is 3.3 s. Answers say `behind` meanwhile. X62, `tracker/phase-3/gate-b.md`. [5.7 to 5.8 s at the marks of phase four; W28a]
2. Memory for an entry after the scan: 88 bytes on `C:\Code`, 91 on the whole drive; the must is 80. Linux 159, where 90 is only hoped for. W27.
3. Peak memory with all rows asked for: 3.35 times what is held at rest (207 MiB); the must is 1.25 times. P19. [2.63 times since; W26d2]
4. Memory after long change: in the prototype the index alone took 67.6 bytes an entry after 500,000 changes and 82.6 after two million, where 80 is the must for the whole engine. The product was not measured. X15. [W40s and W40s-2 have measured it on a small tree]
5. Eight clients at once on the whole drive, slowest 1%: 49.4 ms for `e` and 70.0 by size in the prototype, against 40 and 50. The targets are judged with one client for now. X16, K79, X70.
6. A start from a saved index in under 1 s is a target with nothing built for it: an engine scans at every start, 18 s for the whole drive. K108, W31.
7. Slower than before the switch, without a target: all rows of a search over 200,000 entries, 432 ms by size and 371 by path, where it took 355 and 245. X69.
8. Slower than before the switch, without a target: `kojast index` on `C:\Code` 6.45 s where it took 5.55, and a search of the saved file 2.12 s where it took 1.97. K126, `tracker/phase-3/w26b.md`.
9. Names that are not ASCII cost 79.5 bytes an entry in the prototype's index alone, against 54.9 for the same tree with its own names. No must. X17.

## (b) Weak or flaky checks

1. The gate's step "churn, faulted" wants 5 of 10 seeds red and gets 3 to 10 on unchanged code, so it is red now and then by chance. X55.
2. The figure `burst_made_asked_after` differs by a third between two runs of one build, and decides nothing yet. X20.
3. `dot_net_gives_the_size_a_file_has_now_when_asked_by_path` (`xtask/tests/listing_facts.rs`) is red under load. X45.
4. The step "tests" was red once on Windows under load, and which test it was is not known. X45.
5. The step "shadow" was red once under load: the first scan was not over in 30 s. X65.
6. `a_bad_file_costs_only_its_own_engine` was red once on Linux. The likely cause, a child process that holds a copy of a lock, is not shown. X12.
7. Random changes to a tree (churn) hardly see a fault in two of the rules for listings: 0 to 2 of 10 seeds. Unit tests guard them. X32.
8. Packing of the index in several steps, by the product's own rule, was met only 20 times, in 12 large random sequences, with a harness outside the repository. X69, `tracker/phase-3/gate-b.md`.
9. The random check of the compact index runs the product's own listing rule on both sides; its form at usual sizes never has a name that failed; and the faulted walk no longer loses a folder. X53.
10. In shadow mode two questions that the live rules ask of the index (`get`, `has_below`) were asked 0 times in all runs. `docs/verification.md`, section 2.
11. The check that every entry has the right depth runs once, after the first scan, and not after a loss of events. Names and order are checked in shadow mode only. X64.
12. That the faulted rules are switched on in `kojast` is checked as text and by no build. X48.
13. `cargo xtask bench-compare` can end with "WITHIN THE LIMITS" while every must is missed. X41.
14. The test for the short name set by hand (X29) is ignored and asserts the wrong answer, so nothing tells when it changes. X38. [W45 has repaired most of X29 since]
15. The tests on memory maps print `SKIPPED` and pass without Python, or without overlayfs, as on a hosted runner. `tracker/phase-3/x61.md`.
16. Never tested, only relied on: a real second user is refused; other computers are refused; the user's folder on Windows is closed to others; serving as administrator is refused. `SECURITY.md`; the design note on asking the engine, section 10.
17. The full gate runs by itself only from `main`; a pull request runs no faulted step. X9. [T4 runs it on every push to a phase branch]
18. Two of the three records behind Gate B are marked "disturbed" and were let stand. K128.
19. `a_file_is_not_opened_when_its_folder_is_listed` could be red if another program makes Windows refresh the folder. `tracker/week-2.md`, W14.
20. An error dropped under a name of its own, as in `drop(result)`, is not seen by the gate's rule. X14, `docs/engineering.md`.

## (c) Not sure whether bugs

1. A file made a moment ago can be missing from an answer that says `complete`, since the system has not reported it yet. It was decided that `complete` means all that was reported (K54, C6). A user will meet it, and it is in no "Known" list.
2. Eight connections of the same user's programs can shut out all others. S4; accepted with gate G4.
3. Asked for `e`, `é` is not found, as it is in Everything. X22; decided as new behaviour (K105), so a feature.
4. Linux: in a folder that can be listed but not entered, the names are known but cannot be found by a search. They are named as failed, and the answer is `partial`. Honest, and out of scope in `docs/matches.md`. `tracker/week-1.md`, note on W2.
5. Linux: folders over the limit of watches stay old until an event or a restart. The answer says `degraded`. The promise to walk them on a timer was moved to the proposals. C21, issue 48.
6. A program that an administrator starts from the Bash of Git for Windows may list folders that the user is denied. X11. It is not clear that Kojast does anything wrong.
7. Windows: whether a file written through a memory map is always reported was never tried. `docs/platform-facts.md`. It may be the twin of issues 39 and 43; a test comes first.
8. Drives other than NTFS and ext4, Linux folders set to ignore case, and Windows without long paths were never tried. `tracker/week-1.md`, W5, 9. Known gaps, no known fault.
9. Two engines can serve one folder, or one engine cannot be found, if two shells name different runtime folders or the system removes the folder at logout. The design note on asking the engine, section 10.
10. If a listing thread panics, clients get a closed connection and no reason. The engine itself says why, and no input is known that causes it. `tracker/phase-3/w35.md`, "What is left". [The client's words are "the engine ended the connection too early"]
11. Windows: deleting a folder with content under a name like `x~1` still makes its parent be read with all below it. Slow, and right in the end. `tracker/phase-3/w35.md`, C3.
12. After lost changes, old requests for listings stay in the queue and the new reading waits behind them. Slow, and the answer says `behind`; about one first scan, inside its target. C15.
13. A delayed listing that is no longer wanted still runs once. Wasted work only. X39.
14. `kojast index` calls every listing error but "gone" a refusal, so a passing disk error is shown as `denied`, while `docs/matches.md`, decision 7, says that only a refusal by access counts. The answer is `partial` either way. [Repaired by W30a]
15. `kojast index` does not guard against a folder being swapped for a link between being seen and being listed. Such a race could show the link's target under the folder; not tried. `tracker/week-1.md`, note on W2. [Read in the code on 2027-01-01: still so]
16. Windows: while an engine runs, a folder above the indexed one can perhaps not be renamed at all, since the engine keeps the indexed folder open. An inference from the fact test `a_folder_cannot_be_renamed_while_something_below_it_is_open`; no source said it, and it was not tried with the engine.
17. Two points of the security review that are in no findings file: up to 64 KiB is lost for each unusual pipe error, and a pipe is used on after a failed wait. No way to cause either was found.
18. If the check of the depths fails during packing, the index has already forgotten where packing was. Harmless as long as such an error ends the engine. `tracker/phase-3/w44.md`.
