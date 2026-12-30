# Kojast decisions

One row per decision. **This file is only ever added to:** a decision that changes gets a new row that names the old one, and the old row stays. New rows go at the end, with the next number.

- **Who:** "owner"; "design" for the proposal of 2026-12-28, which the owner did not confirm point by point; or "by the run", with the rule used, as `TRACKER.md` ("How the run decides without the owner") asks. The owner can reverse any row. A blank reason means that none was written down.
- **State** is of 2026-12-29, the start of phase three.
- C, P, R and D with a number are findings in `tracker/phase-3/findings.md`. "Proposal" is `reports/Design proposal 2026-12-28.md`.

## Direction and scope

| Id | Date, who | Decision | Reason | Rejected | Detail |
|---|---|---|---|---|---|
| K1 | 2026-12-28, owner | The name is Kojast | Persian for "where is it?"; free on crates.io that day. Trademarks, domains and package managers were not checked | | `docs/knowledge.md` 5a |
| K2 | 2026-12-28, owner | The pitch: Everything, on every OS, with an index you can trust. The weight is on the last clause | The user-needs research | | the same; `reports/Kojast user needs and scale.md` |
| K3 | 2026-12-28, owner | Speed and memory need only be near Everything's | The reasons to exist are reliability, one tool on three systems, live updates, views of large files and disk use, and integrations | Speed as the reason to exist | `docs/knowledge.md` 5a |
| K4 | 2026-12-28, owner | For Linux and macOS users with no equivalent, people who work across systems, programs that want an index to ask, and anyone who wants an open tool | On Windows alone Everything already serves well | | the same |
| K5 | 2026-12-28, owner | Version one is a command-line tool and library for Linux and Windows, without admin rights. Its first users are the owner and the owner's agents | The cold review: the design was three products on three systems | macOS, the privileged helper, the elevated session, the MCP server and the Everything bridge, until there is evidence for them | Proposal, section 0 |
| K6 | 2026-12-28, owner | First a walking skeleton checked against an outside oracle, then a measured index, then a decision on whether and how to go on | The same review | The build order of the proposal, section 15 | the same |
| K7 | 2026-12-28, owner | When the compact index replaces the first one, it is compared with Everything at once, on the same tree and queries. If it is clearly slower by design, stop and rethink | No late surprise on speed | | `tracker/week-2.md`, "Owner's requirements to carry forward" |
| K8 | 2026-12-28, owner | Largest files stay in version one; largest folders and folder totals are the first addition after the skeleton | Reports on size are a strength to keep | Leaving them out: the cold review cut `aggregate` | the same |
| K9 | 2026-12-28, owner | Git and other conventions are a view at query time that counts what it hides | | Leaving entries out of the index | the same |

## The decision table of the proposal

Section 13 of the proposal, row by row. The reasons are given there in full.

| Id | Decision (all 2026-12-28, design) | Reason | State |
|---|---|---|---|
| K10 | 1: a new project under the MIT licence | No existing tool is a sound base; GPL code would bind the licence | Built |
| K11 | 2: a daemon per user, and an optional privileged helper | Smallest privileged part; no index served to another user | Changed: `kojast watch --serve`, one engine per root, started by the user. The helper is not built |
| K12 | 3: one `Source` trait; scan and live updates share one path | One path to test | Changed: no trait. One module per system (`feed/`), and `live.rs` decides on listings and events alike. `kojast index` has a walk of its own |
| K13 | 4: an immutable mapped base and a delta in memory | Fast start, small updates | Not built. Replaced by K31 |
| K14 | 5: entries numbered in name order, each name stored once | 35.4 bytes per entry in the first prototype | Not built. Replaced by K31, which keeps path order |
| K15 | 6: names in lower case, with a bit for each capital | Faster search in single runs | Not built in the product. The blocks of K31 store names so |
| K16 | 7: threads, no async runtime | Simpler; few connections | Built |
| K17 | 8: a protocol of JSON lines with status, cap, token and scope | Any language; small honest answers | Changed: status and limit are built. `truncated` is a field of its own, because an answer can be cut and partial at once. No token, no scope |
| K18 | 9: no plugin system | A plugin API is a promise that is hard to keep, and a hole in a privileged process | Holds |
| K19 | 10: index everything; ignore rules are a filter at query time, off by default | Leaving out at index time is what hides files | Built: `--view tidy`, default `all` |
| K20 | 11: names are kept without loss | Legal names can be invalid Unicode | Built, in the system's own form; in JSON such a name is an object with its raw numbers |
| K21 | 12: working without admin rights is the main product | Managed machines often cannot elevate | Built. There is no other mode |
| K22 | 13: the source is chosen per root, by the type of volume | One machine mixes file systems | Not built: the feed is chosen by system when the program is compiled |
| K23 | 14: a root that cannot be reached keeps its entries, labelled offline | Everything's users lose entries when a share drops | Not built: `watch` ends with an error when its root goes away |
| K24 | 15: for agents the command line first, MCP thin and optional | Lower cost in tokens | The command line with `--json` is built, MCP is not |

## The gates of phase two

Built in phase two on defaults, and accepted by the owner on 2026-12-29 (`TRACKER.md`, decisions 1 and 9). The options are in `tracker/week-2.md`, "Gates".

| Id | Gate | Decision | Reason | Rejected | Detail |
|---|---|---|---|---|---|
| K25 | G1 | An answer has at most 100 rows unless the request says otherwise. It always gives the total and says when it was cut | Answers of 74 to 97 MB | A limit only on request, so that no script gets a cut answer it did not ask for | `tracker/week-2.md`, W12 |
| K26 | G2 | A space means "and" | `package json` found nothing where Everything found 153 | A query as one text, spaces included | `docs/matches.md`, "What a search matches" |
| K27 | G3 | During a scan, details come from the folder listing. On Windows a file that is open then may show an old size until its next event | With several listers it took the first scan from 38 to 46 s down to 8.2 s | Asking for each entry | `tracker/week-2.md`, W14 |
| K28 | G4 | The design note on asking the running engine, with its five points, K33 to K37 | | | `reports/Design note, asking the running engine.md` |
| K29 | G5 | Go for the compact index | K31 | | `reports/Compact index experiment.md` |
| K30 | G6 | The default view is `all`; `.gitignore` is not read, and the `ignore` crate is not added | | `tidy` as the default | `tracker/week-2.md`, W19 |

**K31. Blocks changed in place, and not base, delta and merge** (2026-12-29, owner; `TRACKER.md`, decision 1). It replaces K13 and K14.

- *Reason:* the slowest question while changes go on (whole drive, `e`: 9 ms, where the delta during a merge took 122), a copy of the list of blocks as a snapshot, and simplicity. **Not memory:** on the whole drive after 500,000 changes and a merge the delta holds 59.2 bytes per entry and the blocks 68.8.
- *How fair the comparison was* (P10): mostly. The design of the proposal's section 7, with names in order and stored once, was never built; the variant called "delta" was made of the same blocks and was handicapped.
- *Rejected:* base, delta and merge; each distinct name stored once, which is smaller and the next step if memory matters more.
- *Detail:* `reports/Compact index experiment.md`; the figures here are from `bench/results/raw/compact-index-w17-repeat-whole-drive-2026-12-29.log`.

**K32. What `docs/matches.md` calls a match** (2026-12-29, owner; `TRACKER.md`, decision 9). The page has ten decisions of its own, numbered there, each with its alternative. They are not repeated here.

## Asking the running engine

The five points of "To decide" in the design note, accepted with G4 on 2026-12-29 by the owner. All are built.

| Id | Decision | Reason | Rejected | Detail |
|---|---|---|---|---|
| K33 | `kojast search` asks the running engine and ends with exit code 3 if there is none. The saved file is read only with `--saved` or `--index-file` | An old answer would look like a current one | Falling back to the saved file; starting an engine unasked | section 1 |
| K34 | On Linux without a runtime folder, engine and client refuse | `/tmp` is shared with others, and the two could choose differently | A folder in `/tmp` | section 2 |
| K35 | A question is answered at once from what the index holds, and says `behind` | A right answer after an unknown time looks like a hang | Waiting until the events before it are applied | section 5 |
| K36 | On Windows `--serve` refuses if it was elevated from an ordinary login | It would show ordinary programs names that only an administrator can list | | section 2 |
| K37 | 8 clients at once; 5 s to ask, 10 s to read the answer, 30 s for the client in all; 32 MB for an answer; 10 paths in a list of problems | Bounds on what a stuck client can hold up. Each is one constant | A thread per client without deadlines | sections 4 and 6 |

## Decided during phases one and two

| Id | Date, who | Decision | Reason | Detail |
|---|---|---|---|---|
| K38 | 2026-12-29, with the owner | The CI job on a real Mac runs weekly and by hand, not on a push | macOS is not in version one, and its runners are often short | `tracker/week-2.md`, "Running on both systems" |
| K39 | 2026-12-29, owner | The raw logs stay public with the names of the busiest programs in them | "As long as it's not personal let it go." | `tracker/week-2.md`, "For the owner", 18 |
| K40 | 2026-12-29, owner | The two figures that got worse with W16 (catching up after a burst, peak memory for all rows) are for phase three | | the same, 21 |

## The start of phase three

Given by the owner on 2026-12-29; the words are in `TRACKER.md`, "The owner's word". Decision 1 there is K31.

| Id | No. | Decision | Reason | Rejected |
|---|---|---|---|---|
| K41 | 2 | The prototype is ported test-first, file by file under the product's lints, its model check first | | Writing it anew blind; copying it whole |
| K42 | 3 | A second short experiment comes before the design note | Never measured: an index filled in the order of a scan, Linux, several clients, ten million entries (P1, P2, P9) | |
| K43 | 4 | Three stretches. Gate A and Gate B decide by written rules | The run must not wait for the owner | Two stops for the owner |
| K44 | 5 | In: records, the gate's checks, repairs to the live rules, folders that cannot be followed, the split of `watch.rs`, shadow mode, a soak. Next phase: search below a folder, the saved index, waiting until caught up | Saving in blocks now would fix a file format before the layout is settled (P18) | |
| K45 | 6 | Targets with a "must" and a "stretch" | The targets before would have passed a result twice as slow as Everything (P14) | |
| K46 | 7 | `memchr`, and a small pool of threads of our own | Threads started for each question cost a good part of a millisecond (P6) | `rayon`, unless the pool passes 150 lines or misses the target for the slowest 1% |
| K47 | 8 | One new crate, `kojast-core`: index, search, view, live rules, event types. No I/O, no threads, no `unsafe` | | |
| K48 | 9 | `docs/matches.md` is approved, with decision 6 reworded and the line on "and" added; G1, G3, G4 and G6 are accepted as built | Everything was being built on unapproved gates (R6) | |
| K49 | 10 | The run edits the design documents to say what is built; the owner approves by merging the phase | They had not changed since the first commit, because only the owner could edit them (R7) | |
| K50 | 11 | One JSON record per measurement, generated tables, one file of targets, a command that fails on a regression | No record a program could read (D4); three tables of targets that disagreed (D7) | |
| K51 | 12 | `week-2` and `ci-red-proof` are deleted and the branch is `phase-3`; a pull request per task with the Linux and Windows checks required; the twenty `history/*` tags stay and no more are made | Two pull requests were merged within minutes, one of 24,727 added lines (R10); the raw files cite commits that only the tags reach (D10) | |
| K52 | 13 | An independent security review of the `unsafe` blocks; the owner reads its summary | They were read once, by one reader (D24) | |
| K53 | 14 | The machine is on mains, left alone and kept from sleeping | | |

## Known limits, kept for now

**K54. `complete` means that all the feed has delivered is applied** (2026-12-29, owner, by decision 5 in `TRACKER.md`; C6). It does not mean "all that is on the disk". A client that makes a file and asks at once can get `complete` without that file, because the system has not delivered the change yet. *Reason:* the engine cannot know of a change it has not been told of. Waiting until caught up is for the next phase; until then a client that needs its own change asks again.

**K55. Case rules go by system, not by volume** (2026-12-29, by the run; rule: what is simpler, since no entry is lost by it; C16). The view `tidy` compares its names without regard to ASCII case on Windows and exactly elsewhere. On a volume or folder with the other rule it can hide or show the wrong folder. What it hides is counted, and `--view all` shows it. By volume, as the proposal says, is for the next phase.

**K56. Only what is shown is escaped** (2026-12-30, by the run; rule: what is simpler, since the answer stays exact; S1, S2). Characters that can mislead a reader of a terminal are escaped in the text output and in JSON answers. The saved index, the file of an engine and the request a client sends are written as they are: programs read them, and nobody is shown them. *Rejected:* escaping everywhere, which would change two file formats for no reader.

**K57. A root that goes away while `kojast index` walks is an error** (2026-12-30, by the run; rule: honest). A folder or file that vanished during the walk is gone and no problem, as for the engine (`tracker/week-2.md`, W20, "Confirmed and not fixed", 1). If the root itself has vanished, every folder still to be listed would look gone too, and a small part of the tree would be saved as `complete`. So nothing is saved then, as the engine ends when its root goes away. *Known limit:* a folder that is moved within the root while the walk runs can be missed under both names, and the index still says `complete`; the walk hears of no changes. `kojast watch` does.

**K58. A fault in a live rule is found by a unit test, not by churn** (2026-12-30, by the run; rule: simpler). Each of the four faults is a cargo feature of its own, and the gate names the one test that must be red. *Rejected:* more faulted churn runs, which see two of the four hardly ever (`tracker/week-1.md`, W4). The fault in rule 3 is built on Linux only, because on Windows it changes nothing.

**K59. A cited test counts if it runs on one of the systems the citing line is built for** (2026-12-30, by the run; rule: simpler). A line built for both may cite a test of one, since most such comments speak of one system by name. A name of fewer than four words in backticks only has to be a word of the code, because it cannot be told whether a test or something else is meant. *Rejected:* a mark for citations, in some hundred comments.
