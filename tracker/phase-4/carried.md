# Phase four: what is carried, entry by entry

Beside `plan.md`, which names this file. Four tables: the owner's ideas, the open issues, the three lists that are not issues, and what the desktop window asked of the engine. Each line says where the thing goes in this phase: a task of **the twelve** (`plan.md`, section 7), a task that runs only **if ahead**, **later**, or **not**, with the reason.

The opening task (O1) checks tables 2 and 4 against GitHub and the branch as they are when the run starts, and adds what is new by the rules written there.

## 1. `IDEAS.md`, entry by entry

| Entry | Where it goes | Why |
|---|---|---|
| Security audit | If ahead: W42a, W42b, W42c close what the review of 2026-12-30 found in the service. A second audit: later | The review's findings come before a new review |
| AI-agent friendly | Later. W39 (a typed client) is the piece in reach, if ahead | The trial with a real agent needs search below a folder first (note N1) |
| Seamless install on all platforms | Later | There is no release |
| Smart update | Later. What it means for the index after downtime is experiment E4 | |
| Keyboard friendly; shortcuts | Later, with the design of the window | The window is a trial for now, by the owner's word |
| Integrations | Later; W39 is their base | |
| Everything import | Later. N1 lists which words of Everything's syntax Kojast would take | |
| Multi tab | Later, a question for the window | |
| Insights: sizes, cleaning | Later. E5 (if ahead) counts what tool-made folders hold | Folder totals stay the owner's first wish after the engine |
| A tool mindset, with scoping | **The twelve, as an experiment:** E1 (below a folder), and scopes in N1 | |
| Consistency and modularity | **The twelve, for the way of working:** T1 to T4. The pass through the repository: later, between phases | |
| What people complain about in search | Later; research, no build | The orchestrator's attention is the scarce thing in a night |
| More modern, given AI | Later; research | |
| Safety of actions; permissions | Later | Kojast still changes no file for anyone |
| Guardrails against misuse | **Partly the twelve:** W26d1 bounds the work and the memory behind an answer (#51). Names never shown to a scoped client: later, with scopes | |
| For agents: a small tool for one problem | **The twelve, as a test:** N1 judges every form of question by it | |
| Other systems: VPS, Docker, VM | Later. W30c is the honest first step: a folder on another file system says so | |
| Steadier measurements | Before and now in turn exists already. A tree that does not change: T6, if ahead | |
| A round of deeper optimisation | Later, as the owner said: after the edge cases | The tasks that measure first (W28a, W27b, W47) collect what it will need, when they run |
| A general file tool for agents | Later; E1 and E4 are its ground | |
| External and slow drives | Later; needs the drives and the owner. W30c is groundwork | |
| An index from remote sources | Not now | "A bit random", in the owner's words; nothing stands against it later |
| Order in the repository between phases | **Partly the twelve:** the scripts that lived outside the repository are in `tools/`; T2 adds landing and folding. The rest: later, after a merge | |
| Logging and diagnostics | Later. Table 4 lists what the window missed | It wants a design of its own |
| About 300 MB held; smarter indexing | **The twelve:** W40s shows whether memory grows in long use. W27b (what is held beside the entries) with D2 B or if ahead; E5 if ahead | |
| The latest version of Everything | D3 b; by default at the start of the run after | Needs the owner once |
| Everything without its service | Later, with the entry above | Needs the owner |
| A service at all? | **Nothing in the plan needs one.** E4 is a start without a scan with no service and no rights | The owner leans to no |
| Hashing to skip parts of a new walk | **The twelve:** E4 measures the cheap sign, a folder's time of change, and counts what it misses | A hash of a listing does not save the listing |
| Throughput for many agents | W47, with D2 B or if ahead. W26d1 bounds how many answers with all rows are made at once. Many questions in one request: later, in N1's list | |
| Sorting and filtering for the window | **The twelve, as an experiment:** E1 (orders by name and time; kind, size, time, ending) | |
| Search by path, by type in a path, in several paths | **The twelve:** E1, E2 and N1; E3 if ahead | The owner's fear, answered with figures |
| The desktop window with Everything's features | Later. It exists as a trial; what it missed is table 4 | |
| Tree snapshot | Later; the owner is asked what he means. E4 is the nearest reading | Two words |
| Everything's change logs | D3 b | |

## 2. The open issues, one by one

As listed on 2026-12-30: 33 issues, numbers 34 to 66. **An issue opened after that** is read by O1. If it is labelled `severity: high`, tells of a wrong answer, a lost entry, a false `complete`, a crash or a hang of the engine, and its repair can be named as one task with the files it owns, it takes the sixth product place (W30d's, or with D2 B the place of W28a), and the task it displaces leads "if ahead". At most two such issues enter this way; a third and any other new issue are listed first for the owner at the close.

| Issue | Where it goes |
|---|---|
| 34 a drive mounted over a watched folder (high) | W30m, if ahead: it needs the table of mounts watched. W30c marks what is on another file system when it is listed; the issue stays open after W30c with a comment |
| 35 network drives (high) | W30c for Linux (the twelve); W30f for Windows, if ahead. It closes with both |
| 36 a hand-set short name (high) | W45 |
| 37 a colon or backslash in a name (high) | W30a; the event side in W45 |
| 38 hard links, 39 open files, 43 maps in containers | Accepted limits; they stay open with their label |
| 40 `tidy` and case by drive | Later: case rules by volume |
| 41 `kojast index` and a moved folder | Later; a known limit (K57) |
| 42 a dead reading thread | W30b |
| 44 the root moved away and back | Later; it needs a design: a look at the root for every batch would cost a burst dearly [estimate, from 0.4 ms a look] |
| 45 one failed look at the root | W30b |
| 46 the second form of a loss | W45 |
| 47 a search beyond 5 s | O1 checks whether W26c closed it (X52, K141); what is left is W26d2's |
| 48 a folder that stays given up | The owner's question (R15 in the plan) |
| 49 a touch with watches run out, 50 a file that keeps failing | W30d |
| 51 the work behind a refused answer | W26d1 |
| 52 Linux, the engines' folder | W42b, if ahead |
| 53, 59, 60, 61, 64 the pipe and its client | W42a, if ahead |
| 54 a rename refused while Kojast looks | No task; into "Known" at the close |
| 55 saving and reading at once, 56 a saved index from another system | No task; N2 names both for the new file |
| 57 the root unnamed while it is tried again | W30b |
| 58 a name that stays failed | W30d, if inside its size |
| 62, 63 messages | W42c, if ahead |
| 65 "No space left on device" | W30c |
| 66 a thread left behind | With W30b's second part, if inside its size |

## 3. The three lists that are not issues

Drawn up with the issues on 2026-12-30, from the same sources.

**(a) Targets missed.**

| Point | Where it goes |
|---|---|
| The index right after a burst while asked without pause | W28a, with D2 B or if ahead |
| Bytes an entry, Windows and Linux | W27b, W27c, with D2 B or if ahead |
| The peak with all rows asked for | W26d1 bounds it for clients of a serving engine; the must itself is W26d2's, if ahead |
| All rows slower than before the switch (X69) | W26d1 (each path built once) |
| Memory after long change (X15) | W40s, the twelve |
| Eight clients at once (X70) | W47, with D2 B or if ahead; reported without a must (R10) |
| A start from a saved index under 1 s | E4, N2 |
| `kojast index` a sixth slower (K126) | No task; the cause is the saved file's form, which N2 replaces |
| Names that are not ASCII | E5 counts it, if ahead; no must |

**(b) Weak or flaky checks.**

| Point | Where it goes |
|---|---|
| 1 "churn, faulted" red by chance (X55); 3, 4, 5 tests red under load (X45, X65) | T3 |
| 2 the burst figure that wobbles (X20) | Judged in the closing window with six bursts of 20,000; if one build against itself is not within a fifth, the row decides nothing and says so |
| 6 `a_bad_file_costs_only_its_own_engine` (X12) | W42b, if ahead |
| 7 churn hardly sees a fault in two rules (X32); 10 two questions never asked in shadow mode | Later |
| 8 packing in several steps hardly met; 11 depths checked once | W40s counts the steps of packing by the product's own rule; the rest with the full soak, later |
| 9 what the random check no longer sees (X53) | Later, with the full soak |
| 12 faulted rules switched on in `kojast` checked as text (X48); 17 the full gate runs by itself only from `main` (X9) | T4 |
| 13 `bench-compare` says "within the limits" with musts missed (X41) | T5, first of "if ahead"; until then the table is read |
| 14 the ignored test of the short name | W45 |
| 15 tests that print `SKIPPED` and pass | W30c's notes say where each of its fact tests ran; a count in the gate's last line is T3's, if inside its size |
| 16 a real second user | The owner's |
| 18 records marked disturbed | The closing window |
| 19, 20 | Recorded, no task |

**(c) Not sure whether bugs.**

| Point | Where it goes |
|---|---|
| 1 a file made a moment ago and `complete` | Into "Known" at the close; waiting until caught up is later |
| 2, 4, 5, 9 | Accepted and written down already |
| 3 `é` | E6, if ahead |
| 6 a program started by an administrator from Git Bash | W42a's reader, if ahead |
| 7 a write through a memory map on Windows | W45, if inside its size |
| 8 other drives and file systems | Later |
| 10 a lister that panics closes the connection without a reason | W30b's reader |
| 11 a folder deleted under a name like a short one | W45's notes; no repair |
| 12, 13 the listers' queue | W28b, if ahead |
| 14 `kojast index` calls a passing error a refusal | W30a, if inside its size |
| 15, 16 | Recorded in `tracker/phase-4/findings.md` by O1; no task |
| 17 two points of the security review that are in no findings file | W42a's reader, if ahead |
| 18 the check of depths during packing | With the full soak, later |

## 4. What the desktop window asked of the engine

From `desktop/README.md`, "What the window needs from the engine and does not have", as it stood on the desktop's branch on 2026-12-30: thirteen wants. O1 reads the file as merged and adds a line for anything new, by this rule: if a task gives it, name the task; if it is a form of question, it goes into N1; if it is about the saved index or the start, into N2; otherwise it is "later", with a line in `IDEAS.md`. **Nothing is built for the window in this phase's first night.**

| Wanted | Where it goes |
|---|---|
| The engine's own time for an answer | Later: diagnostics |
| The length and the start of the first scan in `status` | Later: diagnostics |
| The engine's process id or memory in `status` | Later: diagnostics |
| An offset or a continuation for a search | N1 |
| Orders by name and by time, and both directions | E1, N1 |
| Matching the path, wildcards, regular expressions, "or" and "not" | E2, N1; E3 if ahead |
| Filters by ending, size, date and kind; a search below one folder | E1, N1 |
| More than one root in one engine | Later. An engine serves one root by design (`reports/Design note, asking the running engine.md`, section 9); N1 says what "several folders" means below one root, and names this as open |
| The words of a query, or the matched ranges of a name | N1 |
| A kind of refusal that a program can read | W26d1 (the code for "too large") |
| The count of what a scan will find | Later: diagnostics. The engine does not know it; N2 says what a start from a saved index could say |
| A typed client in the library, with the first line and exact paths | W39, if ahead |
| Serving a saved index | N2 |
