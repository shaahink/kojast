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

## The blocks in the product

Made while the design note for Gate A was written (W24). The detail is in `reports/Design note, the blocks in the product.md`, at the section named. K31 stands; what a row changes in an earlier one is said in it.

| Id | Date, who | Decision | Reason | Rejected | Detail |
|---|---|---|---|---|---|
| K60 | 2026-12-30, by the run; rule: simpler | The index is not packed after the first scan; only its depths are checked | Packing raises memory by 4.7 to 9.8 bytes per entry. It goes against the plan's rule | Always once after the scan, the plan's rule for W24 | the design note, sections 2 and 6 |
| K61 | 2026-12-30, by the run; rule: honest | It is packed at 1.3 times a fresh packing, or after as many changes as entries | The first trigger does not see the growth. The second is chosen, not measured; W40 judges it | The first trigger alone | the design note, sections 2 and 6 |
| K62 | 2026-12-30, by the run; rule: faster | Packing goes by 32 blocks between messages | An estimated 4 to 11 ms, under the 20 a question may wait | Packing all at once | the design note, section 2 |
| K63 | 2026-12-30, by the run; rule: simpler | One buffer per block is not built. Keeps the block of K31 | It costs memory after changes on every tree | One buffer of 16 or 8 KB per block | the design note, section 2 |
| K64 | 2026-12-30, by the run; rule: simpler | Names in other scripts stay as they are in this phase | One buffer is worse unpacked, and no other layout was measured | One buffer per block for such names | the design note, section 2 |
| K65 | 2026-12-30, by the run; rule: honest | Count, state and age are under one lock | No order is left to get wrong; the plan had an order and a test for it | Publishing before lowering the count, reading the count before the state | the design note, section 3 |
| K66 | 2026-12-30, by the run; rule: honest | Each client's thread looks at the root, under a second lock that covers look, count and message | Two clients could otherwise give a false `complete`; a look by the owner alone would let answers be old | A look by the owner alone, before it publishes | the design note, section 3 |
| K67 | 2026-12-30, by the run; rule: honest | Only the owner ends the engine; no question is answered once the root is known to be gone | As today | | the design note, section 3 |
| K68 | 2026-12-30, by the run; rule: simpler | The state is published when the queue is empty, else every 20 ms | Under half of the 50 ms a question may take in a burst; answers say `behind` until then | | the design note, section 3 |
| K69 | 2026-12-30, by the run; rule: honest | A search stops after 5 s with an error line. Adds to K37 | S3: no question may hold a thread without end. Well inside a client's 30 s; the slowest 1% at ten million entries is 309 ms, with eight clients on `rayon` | No limit | the design note, section 3 |
| K70 | 2026-12-30, by the run; rule: honest | At most 64 words, those within another dropped; more is an error line. Adds to K37 | S3. A client can see it. Leaving words out silently would give wrong answers; 64 is chosen | No bound; leaving words out | the design note, section 2 |
| K71 | 2026-12-30, by the run; rule: simpler | `Index` holds entries only; `SavedIndex` in `kojast` has the rest | The live rules own the lists of problems | | the design note, section 1 |
| K72 | 2026-12-30, by the run; rule: honest | A listing is given as a map; the last of a doubled name counts, and only a loaded file is refused for one | As today; the blocks would hold both | Refusing a listing with doubles | the design note, section 1 |
| K73 | 2026-12-30, by the run; rule: honest | `set_children` gives back every name that vanished or is a folder no more | `refused`, `failed` and `open` are cleaned by it; else an answer says `denied` for ever | Giving back only the folders | the design note, section 1 |
| K74 | 2026-12-30, by the run; rule: honest | An entry without its folder is an error that ends the engine; a saved file with one is refused | Blocks would show it under a wrong path. A file made by hand can meet it, none of ours | Taking it in as the map does | the design note, section 1 |
| K75 | 2026-12-30, by the run; rule: simpler | The trait `Threads` in the core, implemented by the caller's thread and by the pool. Keeps K47's "no threads" | The core starts no thread, and the pool stays in `kojast` | Threads started in the core | the design note, section 1 |
| K76 | 2026-12-30, by the run; rule: simpler | The core is told when to stop by a function passed in. Keeps K47 | It reads no clock (`docs/engineering.md`, principle 5) | A moment in time, which makes the core read the clock | the design note, section 1 |
| K77 | 2026-12-30, by the run; rule: simpler | `serde` and `exact_path.rs` move to the core. Narrows K47: no dependency on a system, but on `serde` | One JSON form of a row for file and answer | A second type of row in `kojast` | the design note, sections 1 and 7 |
| K78 | 2026-12-30, by the run; rule: honest | The pool is a task of its own, W43, before shadow mode | Shadow mode then runs through it | Building it with W26b, after shadow mode | the design note, section 7 |
| K79 | 2026-12-30, by the run; rule: faster | Our own pool, although it misses the must with eight clients. Narrows K46: the target for the slowest 1% is judged with one client until W26c | It meets it with one, and with eight on the whole drive it is faster than `rayon`; W26c judges it again | `rayon`; one thread; threads started for each question | the design note, section 2 |
| K80 | 2026-12-30, by the run; rule: honest | Shadow mode compares everything in churn, and a part on `C:\Code`. Narrows Gate B of K43 | 700,455 entries cannot be compared after each of 88,810 listings; what is not seen is said | Everything after every change, on every tree | the design note, section 4 |
| K81 | 2026-12-30, by the run; rule: simpler | Search below a folder, and the order by time, go to the next phase. Adds the order by time to K44's next phase | Nothing built today asks for either | | the design note, sections 2 and 7 |
| K82 | 2026-12-30, by the run; rule: honest | An answer over 256 KB is counted first; over 32 MB an error line comes before any row. Keeps the 32 MB of K37 | No client gets half an answer | An answer cut off in the middle | the design note, section 2 |
| K83 | 2026-12-30, by the run; rule: simpler | A side table is copied for a state only if it changed | With few watches on Linux 134,743 folders are unwatched | Copying all side tables each time | the design note, section 2 |

**K84. W38 goes before W23, and W30 after it** (2026-12-30, by the run; rule: faster, since no result changes). The plan had W30, W23, W38. W38 only moves code inside `kojast` and is wanted whether Gate A says go or not, so it runs beside W35 while the gate is read; W23 then walks through the files as both left them. W30 adds a case to the lister and the live rules and can run beside W25, which touches neither. *Rejected:* the plan's order, which leaves one lane idle while the gate is read.

**K85. The error line of the protocol gets no code in version 1** (2026-12-30, by the run; rule: honest). W38 asks for error codes and for no changed byte. The kinds of error are a type in `protocol.rs`, `Refusal`; the line still has the one field `error` with words for people, and a client tells an error by that field, wherever it stands and whatever it holds. *Rejected:* a second field, which would be version 2.

**K86. The engine is given the words that name options** (2026-12-30, by the run; rule: simpler). One error over the pipe says how to get an answer that is too large from a saved index, with options of `kojast`. The library may not name them and the bytes may not change, so `Service` has a field, `or_else`, that `main.rs` fills. The text for people gets its words the same way, as `Hints`. *Rejected:* leaving them out of the line and adding them in the client, which changes the line.

**K87. `watch.rs` stays, as the place where the engine is put together** (2026-12-30, by the run; rule: simpler). The plan names three modules. Starting the feed, the listers, the console and the service uses all of them, and `serve.rs` and `console.rs` use the engine's question; in `engine.rs` it would close the circle that W38 has to open.

Made while the blocks were ported (W25), where the design note leaves something open. The code is `crates/kojast/src/blocks`.

| Id | Date, who | Decision | Reason | Rejected | Detail |
|---|---|---|---|---|---|
| K88 | 2026-12-30, by the run; rule: honest | `Misfit` has a third case, `TooLong`: a name with more bytes than a block may hold (60,000), or an entry in more than 65,535 folders | The columns count in 16 bits. No system has such names, but a file made by hand can, and cutting the number would show wrong names | Cutting it off; leaving the entry out | `blocks.rs`, `Misfit` |
| K89 | 2026-12-30, by the run; rule: simpler | The trait `Threads` of K75 also says how many shares can be done at once, `count` | The search shares out as the prototype does, four shares for each thread and one share for one thread; with `share_out` alone it cannot know | A fixed number of blocks to a share | `blocks/search.rs` |
| K90 | 2026-12-30, by the run; rule: simpler | For the second trigger of K61 a change is an entry put in, removed or changed, and counting begins when `scan_is_over` is called; an index made from rows counts at once | Otherwise filling an index would be a reason to pack it, against K60. A put that changes nothing writes nothing and does not count | Counting calls; counting from the start | `blocks.rs`, `is_loose` |
| K91 | 2026-12-30, by the run; rule: simpler. **Over since W23a: one copy of each** | The rules of the view `tidy` and the way a text is taken apart are in the blocks a second time until W23 has both in one crate | They are private in `view.rs` and `answer.rs`, which W25 does not touch. A test compares the two texts of the rules, and the model check the answers | Making them visible in the crate now | `view.rs`, `TIDY`; `search.rs`, `fragments` |
| K92 | 2026-12-30, by the run; rule: honest | A share that panics makes the answer `None` and costs the pool no thread: the panic is caught where the shares are done, and the pool answers the next question. That question gives nothing, whatever else was found | The caller is told, so nothing is silent. A pool that shrank or refused would add a state that W26b, which ends the engine on `ShareLost`, does not need | Ending the pool; starting a thread again in the place of one that is lost | `pool.rs`, `Question::work` |
| K93 | 2026-12-30, by the run; rule: honest | Who asks owns the question, and each thread of the pool has a channel by which it is told of it with a `Weak`; which thread is called first goes round. The answer is whole when the channel of the shares closes. Dropping the pool closes the channels and waits for no thread. Differs from the prototype's queue under a lock | No count can be missed, so no wait is without end; an answered question holds no snapshot, even if a busy thread has yet to hear of it. Asking borrows the pool, so no share runs when it is dropped | The prototype's queue with a lock and two condition variables; one channel for all threads, which would wake one after the other; joining the threads | `pool.rs` |

Made while the live rules were changed (W35).

**K94. Whether a folder is still the same is asked of its watch on Linux, and not asked on Windows** (2026-12-30, by the run; rule: simpler, since no answer is less honest; C3). On Linux a second watch of the same folder has the same number, so nothing has to be stored. On Windows the only case is a name in the folder that nobody can tell any more; it says nothing about the folder, and whatever replaces the folder has an event of its own. *Rejected:* device and inode, or a file id, kept for each folder, as the plan had it.

**K95. An error that is not a refusal removes nothing, and what it is about is named** (2026-12-30, by the run; rule: honest; C4). A folder is asked for four times in all, and one time more in the same way when another listing succeeds. Then it is `unwatched`, and the state `degraded`, if something is known below it, because that is no longer followed; else `failed`, so that one such folder does not keep an index from being `live`. A later event about it, or a touch above it, asks once and not four times, or a folder that fails for good in a busy place would keep the index `behind`. If the error is about the details of one name, its entry stays as it was and is in `failed`, and its folder is listed again once, a second later. While that listing or another is awaited, each further failed look owes one more, also a second after the last, since the awaited one skips the name; there is one at a time, however many names fail. So a name that goes on failing and changing keeps the index `behind`, at the cost of one listing of its folder a second. *Rejected:* `denied`, which is not so; asking on a timer without end, except for the root (K96); taking a file out of the index because its details could not be read once.

**K96. A root that is not watched is asked for again every second, whatever the reason** (2026-12-30, by the run; rule: honest; C4). It was given up, or refused, or listed but not watched. No event of it comes then, so no event and no other listing can have it asked for, and the index would stay `degraded` on a healthy disk until it is started again. The owner of the index does it at its next turn after a second, and wakes for it if nothing comes. A second is the longest pause of the four tries, and one listing of one folder costs next to nothing. If only the watch is missing, that alone is tried, and all is read in depth once it is there. A refused root is treated the same: on Linux nothing says that access is back, and one refusal among the tries would otherwise end them for good. *Rejected:* only with a question, since an index that nobody asks would stay wrong; a full round of four each time, which would keep the state at `behind`; leaving a refused root alone until the engine is started again.

Made while the blocks were tried at their usual limits (W44).

| Id | Date, who | Decision | Reason | Rejected | Detail |
|---|---|---|---|---|---|
| K97 | 2026-12-30, by the run; rule: honest | `is_loose` counts the fixed part of the last block in full. Keeps the 1.3 of K61 | It reckoned each block as if it were full, so a tree of fewer than about 30 entries was called loose after any change, though packing would give nothing back | Making a fresh packing to compare with, which costs as much as packing | `blocks.rs`, `is_loose` |

Made at the close of the first run (W32).

| Id | Date, who | Decision | Reason | Rejected | Detail |
|---|---|---|---|---|---|
| K98 | 2026-12-30, by the run; **against the owner's decision 12, for him to confirm or undo** | The tag `history/phase-3-w24a-prototype` was made and stays until he says | The records of the second experiment cite commits of the prototype's branch, and a squashed merge does not contain them: without the tag the figures point at nothing | Merging without squashing: against "one squashed commit per task". Copying the commits' ids into a file: an id nobody can check out | Pull request 10; `tracker/phase-3/findings.md`, X42 |
| K99 | 2026-12-30, by the run; rule: honest | After Docker stopped (X33), Linux is judged on the hosted machines: the quick gate of the pull request and the full gate started by hand on a task's last code. The run does not start Docker again | Its start-up found no file system on the data disk and tried to format it; only the owner can decide to risk the disk or to copy it first | Starting it once more to see: could lose the corpus and the builds. Merging on Windows's word alone: three tasks changed code that is different on Linux | X33, X43; the runs are named in X40 |
| K100 | 2026-12-30, by the run; rule: honest | W23, the boundary, is not started in this run, and with it W26a to W26d, W27, W28, W30, W39, W40 and W42. The run closes with the ground laid and the blocks and the pool checked beside the engine | It needs W35, which was merged at 06:27 after four readers, and then about ninety minutes, a reader and Linux, with no new engine task allowed after 08:00. Hurried, it would put the night's work at risk | Starting it and stopping half-way: a branch that moves every file of the core, left open | `TRACKER.md`, the state at the close |
| K101 | 2026-12-30, the owner ("Don't care about those you mentioned delete. Option 1 and continue") | Docker's data disk of 68 GB was deleted without a copy and Docker made a new one; the images and the corpus are made again | There is no second drive for a copy; what the disk held beside this project he does not need; drive C: had 21 GB free and has 93 since | Starting Docker on the old disk: the file would have stayed at 68 GB until compacted, which needs admin, and its start-up might have formatted it anyway | X33. The corpus is made from the same export of 2026-12-28, so figures on Linux stay comparable with the earlier ones. This ends K99: Linux is judged on this machine again |
| K102 | 2026-12-30, by the run; rule: simpler | W23 is done in two parts, each merged by itself: W23a, the crate and the moves with X23; W23b, the boundary with the six points of X35 | Since the close of the first run W23 carries the blocks, the pool, X23, X28, X35 and X38 beside its own eight points, well over twice its expected 450 lines. A move that changes no behaviour can be checked as a move; mixed with new behaviour it cannot | One pull request: a reader could not tell a moved line from a changed one. Three parts: X35 belongs to the boundary and not beside it | `tracker/phase-3/plan.md`, W23 |
| K103 | 2026-12-30, the owner, asked one by one | He confirms four decisions of the run as made: K77 (the core may use `serde`), K79 (our own pool, the slowest 1% judged with eight clients only after W26c), K80 (shadow mode compares a part on `C:\Code` and everything at the ends), K98 (the tag `history/phase-3-w24a-prototype` stays; no other is made) | The reasons given with each | For K80 he was offered a small real folder with everything compared after every change, and held what is planned to be enough | the four rows above |
| K104 | 2026-12-30, the owner | X29 gets the small repair: a short name set by hand while the engine runs is followed. A name set before the engine started stays a known limit, written down | A false `complete` is what this product must not give; the full repair costs an open or a listing for many ordinary names | Accepting it as a limit; the full repair | `tracker/phase-3/findings.md`, X29; done after the switch |
| K105 | 2026-12-30, the owner | Asked for `e`, Kojast shall also find `é`, as Everything does, with an option to be exact. Built in the next phase and measured first | It is what a user of Everything expects; in the blocks it costs memory or time, which is not known yet | Staying exact; building it into the blocks in this phase, which would delay the switch | X22 |
| K106 | 2026-12-30, the owner | The draft pull request of `phase-3` is merged once, after the switch | One merge, and `main` and the branch do not part during the run | Merging now; not before he has read the code | pull request 20 |
| K107 | 2026-12-30, the owner | When Gate B is judged the run reports the figures and goes on with the third stretch without waiting for him; he can stop it at any time | He does not want a run to wait for him | Closing at the switch | `TRACKER.md` |
| K108 | 2026-12-30, the owner | Of the six old targets of X31 three are targets: a change is seen in under 1 s; a selective question takes under 10 ms at 2.7 million entries; a start from a saved index takes under 1 s (the next phase's, with W31). "No slower than Everything on any standard question" is no target and stops nothing now; in his words it is kept in mind for later, as something that may be reached. Dropped: a first index on Windows under 5 s, and on Linux under 10 s cold and 2 s warm | The first two are met by the prototype or today; the third belongs to the saved index; a faster first scan is not planned | Making "no slower than Everything" a must now | X31; the rows in `bench/targets.toml` come with X41 |

Made while the core became a crate of its own (W23a).

| Id | Date, who | Decision | Reason | Rejected | Detail |
|---|---|---|---|---|---|
| K109 | 2026-12-30, by the run; rule: simpler | The timings of the blocks are in `kojast`, not beside the blocks in the core. For them `Blocks` says how many blocks and bytes it has | They read a saved file, and the core neither reads files nor has `serde_json` | `serde_json` for the tests of the core: a dependency that nobody has allowed. Timing made-up trees only | `crates/kojast/src/timing.rs` |
| K110 | 2026-12-30, by the run; rule: simpler | `Query` is in the core as it was, with its field `problems`, which the core does not read | One type for what is asked. The blocks take the same | A second type without the field, copied from the first for each question | `search.rs`, `Query` |
| K111 | 2026-12-30, by the run; rule: simpler | `unix_seconds` stays in `kojast`, in `walk.rs` | It turns the system's times into ours and fails with the error of `kojast`; the core has numbers only | An error type in the core for this one case | `walk.rs`, `unix_seconds` |
| K112 | 2026-12-30, by the run; rule: honest | On Windows a name such as `a:b`, or one with a backslash, in a listing is a misfit for the map too, and ends `kojast index` and the engine with an error (K74) until W30 makes it a failed name (X25) | The map stored it at a path that is not its own, so the index was wrong and said `complete`. The blocks refuse it | To let the map take it until W30: the two would differ in shadow mode | `index/map.rs`, `is_name` |
| K113 | 2026-12-30, by the run; rule: simpler | `Index` holds its map in an enum. In the tests of the core the enum can hold the blocks too, so the live rules are tested over both | The six points of X35 have to hold for both, and there is no trait with one implementation in the product | `Live` generic over what holds the entries; a second copy of each test | `index.rs`, `Held` |
| K114 | 2026-12-30, by the run; rule: honest | `set_children` has two sets of names that stay: `touched` and `failed`. Both have the same effect | What each means is said where it is given. The note had one, `keep` | One set under a wider name | `index.rs`, `set_children` |
| K115 | 2026-12-30, by the run; rule: simpler | `clear_below` and `set_children` give names directly in the folder and not every path that went. `Live::forget` takes from its side tables all at and below each | The tables are sorted by path, so all below a name is one range | Every path that went: a list as long as the subtree | `live.rs`, `forget` |
| K116 | 2026-12-30, by the run; rule: honest | A search of which a thread lost its share ends the engine with an error. Only a search that was stopped or has too many words is an error line | A thread that panicked is a mistake in this program, as with a lister that fails. The map has no shares, so it cannot happen yet | An error line, and going on | `engine.rs`, `search` |
| K117 | 2026-12-30, by the run; rule: simpler | A search of a saved index has no limit of time | It is a process of its own: nobody else waits for it, and its user can end it | The 5 seconds of K69 there too | `answer.rs`, `search` |
| K118 | 2026-12-30, by the run; rule: faster | `walk` puts its listings into path order itself, each being sorted already. `Index::from_rows` still sorts and still checks every row | To sort all paths again, part by part, was the largest part of building the index. Rows that come in order cost `from_rows` one pass, and no check depends on the order they come in | To trust the order of the walk in `from_rows`; to go back to the map's own sort, without the checks | `walk.rs`, `in_path_order` |
| K119 | 2026-12-30, by the run; rule: honest | In shadow mode the engine answers from the map, and the first difference ends it with an error. `cargo xtask` knows that by exit code 4 and is red | Going on would give answers of which one side is wrong, and later differences would follow from the first | To print it and go on; to give the answer of the blocks | `index/shadow.rs`, `shadow.rs`, `main.rs` |
| K120 | 2026-12-30, by the run; rule: honest | The feature `shadow-mode` does not build unless `KOJAST_ALLOW_SHADOW_MODE` is set, as a deliberate fault does not without its variable | `--all-features` would otherwise make a Kojast that holds everything twice and compares it all the time | To rely on the feature not being a default one | `shadow.rs` |
| K121 | 2026-12-30, by the run; rule: simpler | The engine always searches through a `Pool`: of one thread, which starts none, as the map has no shares; of up to eight in shadow mode | One way to search in the engine, and the pool is no longer unused code. W26b changes a number | The pool in shadow mode only | `engine.rs`, `searchers` |
| K122 | 2026-12-30, by the run; rule: simpler | The gate runs shadow mode with seeds 1 to 10, with a fault in the blocks for 3 seeds, all of which must be red; the quick gate with 3 seeds. The 100 seeds and the real trees are commands to run by hand | A seed took 13 to 18 s on Windows. Each fault run ends at its first difference, so a seed that misses it is itself a mistake | 100 seeds in the gate: about half an hour | `check.rs`, `steps` |
| K123 | 2026-12-30, the owner ("if it doesn't interfere with current run go for it") | A task that could change speed is looked at quickly before it merges: the release builds before and after, in turn, the first scan and four questions on `C:\Code`, three rounds, about three minutes; the medians go into the task's evidence, named a quick look. The sessions of W21's command are kept for what decides: Gate B, a slowdown the quick look shows and a repair must take back, and the close | A session takes 35 minutes to an hour and nothing else may build meanwhile; twice today the proving took twice as long as the writing. The quick look found the slowdown of W23b before any session ran | A session for every task, as until now; no look at all between gates | `tracker/phase-3/w26a.md`; the script becomes a command of `xtask` in the third stretch |
| K130 | 2026-12-30, by the run; rule: honest | A named difference in shadow mode is exit code 4 of `cargo xtask` too, and the faulted step takes no other. That step runs 4 seeds: with an odd one the blocks keep old details, with an even one their `tidy` hides nothing | Exit code 1 also said that the index does not match the disk. The first fault is seen in entries, the second in answers alone; one that loses capitals is seen in entries as well (X58, X60) | A second flag for the second fault; the capitals as the second fault | `check.rs`, `churn.rs`, `main.rs` |
