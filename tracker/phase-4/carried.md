# Phase four: what is carried, entry by entry

Beside `plan.md`, which names this file. Four tables: the owner's ideas, the open issues, the three lists that are not issues, and what the desktop window asked of the engine. Each line says where the thing goes: **early** (a task among the first fourteen of the list in `plan.md`, section 8, before the second mark), **later in the list** (after that mark, in the list's order, if the run goes on that long), **not in this run**, or **not**, with the reason.

The opening task checks tables 2 and 4 against GitHub and the branch as they are when the run starts, and adds what is new by the rules written there.

## 1. `IDEAS.md`, entry by entry

| Entry | Where it goes | Why |
|---|---|---|
| Security audit | Later in the list: W42a, W42b, W42c close what the review of 2026-12-30 found in the service. A second audit: not in this run | The review's findings come before a new review |
| AI-agent friendly | Not in this run. W39 (a typed client) is the piece in reach, later in the list | The trial with a real agent needs search below a folder first (note N1) |
| Seamless install on all platforms | Not in this run | There is no release. V1 says how a release is made |
| Smart update | Not in this run. What it means for the index after downtime is experiment E4 | |
| Keyboard friendly; shortcuts | Not in this run; with the design of the window | The window is a trial for now, by the owner's word |
| Integrations | Not in this run; W39 is their base | |
| Everything import | Not in this run. N1 lists which words of Everything's syntax Kojast would take | |
| Multi tab | Not in this run; a question for the window | |
| Insights: sizes, cleaning | Not in this run. E5 (later) counts what tool-made folders hold | Folder totals stay the owner's first wish after the engine |
| A tool mindset, with scoping | **Early, as an experiment:** E1 (below a folder), and scopes in N1 | |
| Consistency and modularity | **Early, for the way of working:** T1 to T4. The pass through the repository: not in this run | |
| What people complain about in search | Not in this run; research, no build | The orchestrator's attention is the scarce thing |
| More modern, given AI | Not in this run; research | |
| Safety of actions; permissions | Not in this run | Kojast still changes no file for anyone |
| Guardrails against misuse | **Partly early:** W26d1 bounds the work and the memory behind an answer (#51). Names never shown to a scoped client: with scopes | |
| For agents: a small tool for one problem | **Early, as a test:** N1 judges every form of question by it | |
| Other systems: VPS, Docker, VM | Not in this run, and the VPS is not used (the owner, 2026-12-30). W30c is the honest first step: a folder on another file system says so | |
| Steadier measurements | Before and now in turn exists already. A tree that does not change: T6, later in the list | |
| A round of deeper optimisation | Not in this run, as the owner said: after the edge cases | The tasks that measure first (W28a, W27b, W47) collect what it will need, when they run |
| A general file tool for agents | Not in this run; E1 and E4 are its ground | |
| External and slow drives | Not in this run; needs the drives and the owner. W30c is groundwork | |
| An index from remote sources | Not now | "A bit random", in the owner's words; nothing stands against it later |
| Order in the repository between phases | **Partly early:** the scripts that lived outside the repository are in `tools/`; T2 adds landing and folding. The rest: after a merge | |
| Logging and diagnostics | Not in this run. Table 4 lists what the window missed | It wants a design of its own |
| About 300 MB held; smarter indexing | **Early:** W40s shows whether memory grows in long use. W27b (what is held beside the entries) and E5: later in the list | |
| The latest version of Everything | **Early:** E0 (the owner, 2026-12-30) | |
| Everything without its service | **Early:** E0 runs 1.5 without its service and says what it then cannot do | |
| A service at all? | **Nothing in the plan needs one.** E4 is a start without a scan with no service and no rights; E0 shows what Everything is without one | The owner leans to no |
| Hashing to skip parts of a new walk | **Early:** E4 measures the cheap sign, a folder's time of change, and counts what it misses | A hash of a listing does not save the listing |
| Throughput for many agents | W26d1 (early) bounds how many answers with all rows are made at once. W47: later in the list. Many questions in one request: in N1's list | |
| Sorting and filtering for the window | **Early, as an experiment:** E1 (orders by name and time; kind, size, time, ending) | |
| Search by path, by type in a path, in several paths | **Early:** E1, E2 and N1. Wildcards (E3): later in the list. Regular expressions: not in this run, GitHub issue 70 (the owner, 2026-12-30) | The owner's fear, answered with figures |
| The desktop window with Everything's features | Not in this run. It exists as a trial; what it missed is table 4 | |
| Tree snapshot | Not in this run; the owner is asked what he means. E4 is the nearest reading | Two words |
| Everything's change logs | E0 (early) measures 1.5 itself. Reading its change logs for ideas: not in this run | |
| Versioning (the owner, 2026-12-30; not yet in `IDEAS.md`) | **Early:** V1, fourth in the list | "As we go from next version onwards" |

## 2. The open issues, one by one

As listed on 2026-12-30: 33 bugs, numbers 34 to 66, and issue 70.

**An issue that is new** (opened by the owner after that, or by the run itself for a bug it found, R12) is read when it appears. It enters the list if it is labelled `severity: high`, tells of a wrong answer, a lost entry, a false `complete`, a crash or a hang of the engine, and its repair can be named as one task with the files it owns. The first such issue takes W30d's place in the list, and W30d moves behind the second mark. The second takes W45's place if W45 has not started, and otherwise the next place after the second mark. A third and any other new issue are listed first for the owner at the next mark.

| Issue | Where it goes |
|---|---|
| 34 a drive mounted over a watched folder (high) | W30m, first after the second mark: it needs the table of mounts watched, and W30c first. W30c marks what is on another file system when it is listed; the issue stays open after W30c with a comment |
| 35 network drives (high) | W30c for Linux (early); W30f for Windows, later in the list. It closes with both |
| 36 a short name set by hand (high) | W45 |
| 37 a colon or backslash in a name (high) | W30a; the event side in W45 |
| 38 hard links, 39 open files, 43 maps in containers | Accepted limits; they stay open with their label |
| 40 `tidy` and case by drive | Not in this run: case rules by volume |
| 41 `kojast index` and a moved folder | Not in this run; a known limit (K57) |
| 42 a dead reading thread | W30b |
| 44 the root moved away and back | Not in this run; it needs a design: a look at the root for every batch would cost a burst dearly [estimate, from 0.4 ms a look] |
| 45 one failed look at the root | W30b |
| 46 the second form of a loss | W45 |
| 47 a search beyond 5 s | The opening checks whether W26c closed it (X52, K141); what is left is W26d2's |
| 48 a folder that stays given up | The owner's question (R15 in the plan) |
| 49 a touch with watches run out, 50 a file that keeps failing | W30d |
| 51 the work behind a refused answer | W26d1 |
| 52 Linux, the engines' folder | W42b, later in the list |
| 53, 59, 60, 61, 64 the pipe and its client | W42a, later in the list |
| 54 a rename refused while Kojast looks | No task; in "Known" since fold 12 |
| 55 saving and reading at once, 56 a saved index from another system | No task; N2 names both for the new file |
| 57 the root unnamed while it is tried again | W30b |
| 58 a name that stays failed | W30d, if inside its size |
| 62, 63 messages | W42c, later in the list |
| 65 "No space left on device" | W30c |
| 66 a thread left behind | With W30b's second part, if inside its size |
| 70 regular expressions | Not in this run (the owner, 2026-12-30); it stays open for later |

## 3. The three lists that are not issues

Drawn up with the issues on 2026-12-30, from the same sources. Their text is in `three-lists.md`, beside this file.

**(a) Targets missed.**

| Point | Where it goes |
|---|---|
| The index right after a burst while asked without pause | W28a, later in the list |
| Bytes an entry, Windows and Linux | W27b, W27c, later in the list |
| The peak with all rows asked for | W26d1 bounds it for clients of a serving engine; the must itself is W26d2's, later in the list |
| All rows slower than before the switch (X69) | W26d1 (each path built once) |
| Memory after long change (X15) | W40s, early |
| Eight clients at once (X70) | W47, later in the list; reported without a must (R10) |
| A start from a saved index under 1 s | E4, N2 |
| `kojast index` a sixth slower (K126) | No task; the cause is the saved file's form, which N2 replaces |
| Names that are not ASCII | E5 counts it, later in the list; no must |

**(b) Weak or flaky checks.**

| Point | Where it goes |
|---|---|
| 1 "churn, faulted" red by chance (X55); 3, 4, 5 tests red under load (X45, X65) | T3. Until it lands, the exception in the plan's section 10 |
| 2 the burst figure that wobbles (X20) | Judged at each mark with six bursts of 20,000; if one build against itself is not within a fifth, the row decides nothing and says so |
| 6 `a_bad_file_costs_only_its_own_engine` (X12) | W42b, later in the list |
| 7 churn hardly sees a fault in two rules (X32); 10 two questions never asked in shadow mode | #163 |
| 8 packing in several steps hardly met; 11 depths checked once | W40s compares the rows through two million changes; the rest with the full soak, #166 |
| 9 what the random check no longer sees (X53) | #163; it does not need the soak |
| 12 faulted rules switched on in `kojast` checked as text (X48); 17 the full gate runs by itself only from `main` (X9) | T4 |
| 13 `bench-compare` says "within the limits" with musts missed (X41) | T5, later in the list; until then the table is read |
| 14 the ignored test of the short name | W45 |
| 15 tests that print `SKIPPED` and pass | W30c's notes say where each of its fact tests ran; a count in the gate's last line is T3's, if inside its size |
| 16 a real second user | The owner's |
| 18 records marked disturbed | Each mark's window; the Linux record phase three owes is the opening's |
| 19, 20 | Recorded, no task |

**(c) Not sure whether bugs.**

| Point | Where it goes |
|---|---|
| 1 a file made a moment ago and `complete` | In "Known" since fold 12 (#164); waiting until caught up is not in this run, #168 |
| 2, 5 | Accepted and written down already |
| 4, 9 | Accepted; in "Known" since fold 12 (#164) |
| 3 `é` | E6, last in the list |
| 6 a program started by an administrator from Git Bash | W42a's reader |
| 7 a write through a memory map on Windows | W45 landed without it; #165 |
| 8 other drives and file systems | Not in this run; in "Known" since fold 12 (#164) |
| 10 a lister that panics closes the connection without a reason | W30b landed, and its notes do not name the point; in "Known" since fold 12 (#164) |
| 11 a folder deleted under a name like a short one | W45's notes; no repair |
| 12, 13 the listers' queue | W28b, last in the list |
| 14 `kojast index` calls a passing error a refusal | done by W30a |
| 15 a folder swapped for a link while `kojast index` walks | #162 |
| 16 a folder above the indexed one that cannot be renamed, Windows | #164, where one try is asked for |
| 17 two points of the security review that are in no findings file | W42a's reader |
| 18 the check of depths during packing | With the full soak, #166 |

## 4. What the desktop window asked of the engine

From `desktop/README.md`, "What the window needs from the engine and does not have", as it stood on the desktop's branch on 2026-12-30: thirteen wants. The opening reads the file as merged (or on `task/desktop`, if it is not) and adds a line for anything new, by this rule: if a task gives it, name the task; if it is a form of question, it goes into N1; if it is about the saved index or the start, into N2; otherwise it is "not in this run", with a line in `IDEAS.md`. **Nothing is built for the window in this run.**

| Wanted | Where it goes |
|---|---|
| The engine's own time for an answer | Not in this run: diagnostics |
| The length and the start of the first scan in `status` | Done by DK-E6 (`41aed0c`) |
| The engine's process id or memory in `status` | The process: done by DK-E6 (`41aed0c`). The memory: not in this run. Its version came with V1-2 |
| An offset or a continuation for a search | N1 |
| Orders by name and by time, and both directions | E1, N1 |
| Matching the path, wildcards, "or" and "not" | E2, N1; wildcards E3, later in the list. Regular expressions: issue 70 |
| Filters by ending, size, date and kind; a search below one folder | E1, N1 |
| More than one root in one engine | Not in this run. An engine serves one root by design (`reports/Design note, asking the running engine.md`, section 9); N1 says what "several folders" means below one root, and names this as open |
| The words of a query, or the matched ranges of a name | N1 |
| A kind of refusal that a program can read | W26d1 (the code for "too large") |
| The count of what a scan will find | Not in this run: diagnostics. The engine does not know it; N2 says what a start from a saved index could say |
| A typed client in the library, with the first line and exact paths | Done by W39 (`41aed0c`) |
| Serving a saved index | N2 |
