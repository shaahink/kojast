# Cold review of Kojast, 2026-12-28

Reviewer: an independent agent with no part in the earlier work. I read `README.md`, `CLAUDE.md`, the four files in `docs/`, both reports, the three logs in `bench/results/`, the bench scripts, `spikes/layout/src/main.rs`, `Cargo.toml`, and sampled `research_notes/`. I read the `conductor-drive` skill and its reference templates. I did not run Conductor (`conductor` was not on the PATH of my shell) and I ran no benchmarks.

How my claims are marked:

- **[V]** verified by me; the bracket says how.
- **[R]** read from the project's documents; not checked.
- **[J]** my judgement.

## Verdict

Kojast as written is three products on three operating systems, designed in one day by an agent, with a 587-line throwaway prototype underneath about 95,000 words of documents [V: `wc`]. The research is better than most, and it labels its evidence. But the labels launder thin evidence into firm decisions. The prototype measured the easy half of the index. The hard half (live updates, the delta, the merge, real change feeds) is neither designed nor measured, and the correctness claim that is supposed to be the product has no defined oracle. Do not start a Conductor run from `architecture.md` section 15. Cut the scope hard, build a walking skeleton by hand against two real file systems in two weeks, build the verification harness before the product, and only then hand gate-checkable stages to Conductor.

## The ten most important findings

### 1. It is three products, and none has a shown user

**What is wrong.** The pitch is "Everything, on every OS, with an index you can trust", for "people and AI agents alike". That is a desktop search app, a file-index service for other programs, and an agent tool. Version one ships the service, part of the agent tool, and no desktop app: "The GUI and its design come after step 5, as a separate track" (`architecture.md` §15).

**Evidence.**
- "No source measures how many people would switch, and no agent requirement here has been tested with a real agent" (`reports/Kojast user needs and scale.md`, first paragraph) [R].
- "On Windows alone Everything already serves well" (`knowledge.md` §5a) [R].
- The project's own log shows `fd` walks the 1.15 million entry tree in 0.61 s warm with no index, no daemon and no setup [V: `bench/results/linux-2026-12-28.log` line 8].
- The one measured user, the owner, opened under one item a day from Everything over five years (`knowledge.md` §3) [R]. [Exact figures removed before the first commit.]
- "The many clones that appeared in late 2026 show that a prototype is now cheap" (first report, conclusion) [R]. Kojast today is one more of them.
- There is no Mac, and experiment 4 "Needs a real Mac" (`architecture.md` §14) [R].

**Why it matters.** What users praise in Everything is as-you-type results in a window. What they ask for is integration and file actions. Version one delivers neither. The stated differentiator, trust, is invisible until it fails and takes years to earn. The best-evidenced complaint (offline and network volumes, about 863,000 views [R]) is half out of scope: network mounts are excluded from version one.

**Do instead.** Pick one product for version one: a command-line tool and library for Linux and Windows without admin rights, used first by the owner and by the owner's agents. No macOS until a Mac exists. No helper, no MCP server, no Everything bridge. Decide the rest after experiment 5 says whether agents gain anything.

### 2. "The index matches the disk" is not defined, and the contract meant to deliver it is wrong as written

**What is wrong.** Rule 3 of the source contract says: "Events are idempotent. The same `Upsert` twice, or a scan result arriving after a newer live event, leaves the index correct" (`architecture.md` §6). The second half is not idempotence, and it is false without ordering or versions. A scan lists folder D and sees file A. A is deleted. `Remove(D, A)` is applied. The scan's `Upsert(D, A)` then arrives. A is back in the index and nothing will remove it [J].

**Evidence.**
- `knowledge.md` §4 gives a different mechanism: "Arm change notification before scanning and buffer events until the scan ends". That is not in the contract, and it does not cover a re-list of one folder while the feed is live, which `Relist`, `Lost`, the timed re-walk and the self-audit all need [V: read both].
- The trait is one-way (`fn run(self, resume, out: &mut dyn EventSink)`). `Relist` and `Lost` say something "must be read again", but the core "makes no OS calls", so only the source can do the reading. Nothing lets the daemon ask a source to rescan, stop, or release a volume [V: `architecture.md` §5, §6].
- `DirId` is never defined: who allocates it, how a source maps a watch descriptor, a file id or a path to it, and how it survives a merge that renumbers entries [V: grep of `docs/`].
- Hard links are one line in a glossary: "A file with two hard links is two entries" (`engineering.md` §2). A size change seen through one name leaves the other entry stale, because entries are addressed by folder and name only [J].
- The churn test compares "names, parents, sizes, times" against "a fresh walk" (`verification.md` §2.4). It does not say whose walk. If it is `kojast-fs`'s own walker, a walker bug hides on both sides [V: read].
- There is no way to know that all pending kernel events have arrived. "Wait until the index reports `Live` and quiet" needs a sync marker; none is designed [V: grep for "cookie"].

**Why it matters.** This is the product. goz, written by a person who knew NTFS, "reported drift within eight minutes" [R]. A contract sketched without running one real feed will not do better.

**Do instead.** Write one page, by hand, that defines "matches": which fields, at what time resolution, what about folder times, open files and hard-link siblings, and what "quiet" means. Implement two real feeds (inotify, `ReadDirectoryChangesW`) against a naive index before fixing the trait. Put the order rule in the contract: a listing of a folder is tagged with a point in the feed, and loses to any later event for that folder.

### 3. The hard half of the index is undesigned, and the prototype's numbers are quoted for the whole

**What is wrong.** The prototype is a static, sorted array. Its own header says "It has no live updates, no saved index and no tests" [V: `main.rs` lines 5–6]. The design's delta, tombstones, merge, change log, folder numbering and case bits are all unbuilt. Yet decision 5 cites "35.4 bytes per entry [measured]" and the text says "45 to 50 is a fair expectation [estimate]".

**Evidence.**
- "The delta is a small in-memory set" (`architecture.md` §7). No structure, no size limit, no durability. If it is memory only, every crash or restart needs a catch-up from a cursor that the project's own measurement says is often gone: "The change journal here held 12.5 minutes during compiling" [V: Windows log line 20, oldest record 19:35:50 against 19:48:17].
- Every size or time change to a file in the immutable base must tombstone it and re-add it in the delta. A build makes tens of thousands of those [J].
- A merge "rewrites the base: about 95 MB at 2.7 million entries [estimate]". At 10 million that is about 0.5 GB per merge [J]. The budget for it is "to be set after the first measurement" (`verification.md` §3.3).
- Name-order numbering has no child lists. Deleting or re-listing a folder means scanning the whole parent column [J].
- Depth-first folder numbers are only right until the first folder is created, moved or deleted. A moved subtree makes the range test wrong for old and new ancestors until the next merge. Experiment 1 extends a static prototype, so it tests the half that works [J].
- "Finding an entry from its folder and name ... took 0.4 to 1.1 microseconds with no extra map" is an average over a uniform sample of entries using the index's own internal parent ids [V: `main.rs` lines 567–584]. The lookup scans a same-name group linearly, and the largest group was 15,681 entries [V: log line 70]. Real events cluster on common names such as `package.json`, and arrive with an OS identity, not an internal id.
- "What breaks at scale is updating, not matching" (`architecture.md` §2). The project says this itself, then measured only matching.

**Why it matters.** The format and the 60-byte budget are being fixed on the part that was never at risk.

**Do instead.** Before any format decision, extend the spike with a delta and a merge and measure: apply 100,000 events, merge at 2.7 and 10 million entries built from synthetic records, bytes written, peak heap. Compare depth-first numbering against a simpler baseline: a per-query bitmap of folders under the scope, built in one pass over the folder table. It survives live updates and needs no stale-range patching.

### 4. "Plain mode is the main product" contradicts the project's own findings

**What is wrong.** Goal 2 says "Plain mode is the main product, not a fallback." Decision 12's reason is "No reliable figure for who can elevate". That is a decision made from missing data.

**Evidence.**
- Linux: the inotify limit is per user, up to 1% of memory, in the range 8,192 to 1,048,576 [V: kernel patch thread, see sources]. Every other program the user runs shares it. A Kojast that takes the quota breaks the user's editor and build tools. The documents do not mention this [V: grep]. The full drive here has 362,078 folders [R]; a 16 GB laptop gets roughly 100,000 to 130,000 watches [J, arithmetic]. The report itself says "no tree above about 8.3 million entries fits under the hard cap at all" [R]. So the 10 million tier cannot be live in plain mode on Linux.
- Windows: the only full-drive plain walk took 149 s, once. The note does not say what tool or how many threads [V: `permissions_realities.md` line 24]. The 60 s budget rests on "the prototype's rate scales to about 64 s", an extrapolation from a code folder to a system drive.
- Windows catch-up depends on a call the notes call undocumented, tested once, on "an account that may be a filtered administrator", where "the test stopped at a call cap" [R]. My one web search found no Microsoft page for it either [V: search, nothing found].
- A full watch overflow on Windows discards the buffer [R]. `Lost` at a drive root then means a walk of the whole drive, unless that same undocumented call rescues it.

**Why it matters.** The fast scan (3.4 s against 149 s), the named journal and full coverage all live in helper mode. Plain mode is the right thing to build first, because it needs no privileged code and runs in CI. Calling it the main product is a positioning claim with no evidence behind it.

**Do instead.** Run experiment 3 under a true standard account this week. Repeat the plain walk five times with the project's own walker. Cap Kojast's watch use to a fraction of the limit and say which folders are polled. State the live-update budget per feed, not once for all.

### 5. Several numbers do not match their own logs, and all are single runs on a loaded laptop

**Evidence, all [V] against the files named.**
- The Windows benchmark began with "free RAM 3132 MB" on a 15.7 GB machine (Windows log line 1).
- The same single-threaded build step on the same data took 1.11 s in one run and 2.97 s in the next (layout log lines 8 and 12). `knowledge.md` says "treat differences under about 20% as noise". The noise here is 170%.
- "A lower-cased name store is 1.2 to 7.5 times faster to search." The Linux log gives 0.95 to 7.6 times; the Windows log gives 1.25 to 8.0. Two of seven Linux queries show no gain. The baseline is the spike's own hand-rolled matcher, not a tuned one.
- "goz's in-process engine answered `kernel32` in 3.9 ms" is marked [measured] and is the "Best other tool, measured" in the budget table. It is not in `windows-2026-12-28.log`. The raw per-step output files the script wrote were not kept in the repository. I could not verify it.
- The logs are edited summaries, not raw output. The layout log prints "queries (microseconds):" where the program prints "queries (median of 15, microseconds, engine only):", and its Windows section has a "TOTAL 19.08 MB = 30.32 B/entry" line the program cannot produce.
- The `anything` "engine-reported" column is the tool's own figure from one run. For `kernel32` it is 37.2 ms, while the median wall time of the whole CLI process was 20.1 ms (Windows log line 74). One of the two is not what its label says.
- "A CLI round trip costs 80 to 100 ms on this machine before any searching" (`knowledge.md` §4). `anything-cli` round trips took 15 to 20 ms in the same log. The 80 to 100 ms is `es.exe`, not a property of the machine.
- "Scaled linearly, that is about 270 ms at 10 million, or roughly 34 ms with perfect use of eight threads." The CPU has 4 cores and 8 threads (`knowledge.md` line 12). The no-match query scans the whole name store in 1.1 ms, so the 31 ms for `e` is about 90 ns of work per matched name, which is CPU-bound and will not scale eight times on four cores [J from V figures].
- The architecture table sets the prototype's 40.6 MB beside "Everything on the same tree ... 120.9 MB, 105 bytes per entry". The 120.9 MB is the private memory of the owner's long-running Everything process with its window (Windows log line 22). The fresh instances measured 85 to 94. Everything's own saved file for those entries is 45 MB, 39 bytes per entry (`knowledge.md` §2). A static array matches Everything's static file. That is all the prototype shows.
- The "real tree" is the owner's index after an exclusion list that "removes 57% of entries". Decision 10 says index everything. The name statistics, the 35.4 figure and the planned 10 million tree all come from the filtered 43%.

**Why it matters.** The documents carry these into decisions and budgets as if settled.

**Do instead.** See section 3 for the numbers I would refuse to build on. Keep raw output. Record run count and spread with every figure.

### 6. The build order does the comfortable part first

**What is wrong.** Steps 1 to 3 build the compact index, the file format and the delta against a simulator. The first real file system arrives at step 4, the daemon at step 5, Windows at step 6. The `Source` contract is frozen at step 3 with the simulator as its "second implementation".

**Evidence.** `architecture.md` §15 [V: read]. The simulator "plays a scripted or seeded-random file system" (`verification.md` §2.2). It will encode what the agent believes feeds do. The same day's desk research already found "about a dozen specific statements in the design documents" that were wrong [R]. Real feeds will find more.

**Why it matters.** Step 4 will discover that step 3 was built to an imagined contract.

**Do instead.** Week one: walker, naive in-memory index, one-shot search, real inotify and real `ReadDirectoryChangesW`, and a churn test against an external oracle, on Linux and Windows. Then replace the naive index with the compact one behind the same function. The naive index becomes the model.

### 7. Nothing stops an agent from making the gate green the wrong way

**What is wrong.** `cargo xtask check` is "the single gate", and `xtask` "may depend on anything". It will be written by the agents it judges. Budgets live in `eval/budgets.toml`, which the same agents can edit. "Timings gate on the development machine only", which in an unattended run means never.

**Evidence.**
- None of `xtask`, `eval/`, `crates/` or CI exists [V: `ls`]. The repository has no commits at all [V: `git log`].
- Conductor verifies that gates are green and a claim was made. Its own template warns: "PROVE EVERY GATE IN BOTH DIRECTIONS" and "a command that PRINTS a problem but EXITS 0 is a gate assertion that can never fail" [V: `reference/plan.template.json`]. Its rule "Never weaken a measurement to get green" is prose in a prompt [V: `reference/session.md`].
- Conductor's gates run on this Windows machine. Linux and macOS breakage is invisible to them unless a gate asks for it [J].
- Helper-mode work needs elevation, and "`sudo` is disabled" (`CLAUDE.md`). An unattended session cannot pass a UAC prompt. That is good for safety and means those stages cannot be gate-verified locally [J].

**Why it matters.** A green board will mean "the agent's own tests pass on one OS".

**Do instead.** See section 5: protected paths compared against `origin/main`, a sabotage suite, a test-count ratchet, cross-target `cargo check`, and owner gates on named stages.

### 8. The agent-facing half has no evidence, and part of it is theatre

**What is wrong.** Goal 4 makes agents first-class. The protocol carries seven request types, scope grants, continuation tokens and `changes --since` "from the first version of the protocol, because adding them later breaks clients".

**Evidence.**
- "None of the agent requirements has been tested with an agent yet; that is experiment 5" (`architecture.md` §9).
- "Expect no visible gain inside a small repository" (second report) [R].
- Scope: "The limit is applied before counting, so counts leak nothing", and a "Scope run" proves "A scoped client learns nothing outside its scope". Every client runs as the same user on the same socket. A scoped client can open a second connection, or run the CLI. The document admits it: "This is a guardrail". Proving leak-freedom for a guardrail is wasted work [J].
- Adding optional fields and new request types to a JSON protocol does not break clients. Only the meaning of an empty answer has to be right from the start [J].
- "Summary first ... counts by top folder and by extension" forces a full pass over every match on every over-cap query. The worst-query budget does not include it [J].
- The glossary still defines "window: The slice of results a client asked for, by offset and limit", which the protocol replaced with an opaque token [V: `engineering.md` §2 against `architecture.md` §9].

**Do instead.** Run experiment 5 in week two with a 200-line CLI. Keep `status` and a row cap. Make scope a default filter, nothing more. Add everything else when a user asks.

### 9. Several budgets cannot fail, and two fight each other

**Evidence, from `verification.md` §3.2 and §3.3 unless noted [V: read].**
- "Bytes per entry: private plus resident mapped bytes ... idle." Resident mapped bytes depend on what the OS has evicted. The number falls by waiting.
- "Live update visible: 1 s at the 99th percentile; 100 ms median where the platform allows." The last five words remove the budget.
- "Bytes written per day: to be set after the first measurement." Idle cost has no number at all.
- "First index, Windows plain: 60 s to complete, results usable while scanning." "Usable" is undefined.
- "Engine time, worst query, 10M: 50 ms." Needs more than five times speed-up of CPU-bound work on four cores (finding 5), before sorting and summaries.
- "Restart from saved index: 1 s" against "A saved index is checked before use: version, checksums and structure" (`architecture.md` §8). A full checksum reads the whole file and defeats lazy mapping. At 10 million entries that is about 0.5 GB [J].
- "First query after hours idle: 100 ms" cannot be tested on Windows without admin, and a full scan query on a cold 10 million entry index must read over 100 MB first [J].
- `knowledge.md` §5 keeps its own target table ("Bytes per entry, private: 50 to 60", "under 10 ms at 2.7M") beside the budgets table. Two copies already disagree in wording.

**Do instead.** Section 7.

### 10. The documents outrun the code and have already drifted

**Evidence, all [V].**
- About 95,800 words of markdown, 13,570 of them in `docs/`, against 587 lines of throwaway Rust and about 600 lines of scripts. All dated one day.
- `verification.md` §5: "A build step from `architecture.md` section 13 is done when". Section 13 is the decision table. The build order is section 15.
- The user-needs report's table of corrections cites "`architecture.md` §6" for name storage and "§2", "§3", "§5", "§7" for other points. Those numbers belong to an earlier draft.
- `knowledge.md` §4 still says "Store names as UTF-8 and intern them" and §3 says the memory claim "holds only if names are stored once, in UTF-8, without a second folded copy". §5d says "'stored in UTF-8' was wrong". The file's own rule is "correct entries that turn out wrong instead of appending contradictions".
- `knowledge.md` §8 lists bytes per entry among "estimates ... now replaced by measurements" with the words "the name statistics support that". Arithmetic supporting an estimate is not a measurement.
- `engineering.md` opens: "Each rule names the check that enforces it." None of the checks exists. Four of them ("the list is checked", "A test that reads its dependency tree", "A text check over the source tree", "Docs do not drift") are tools nobody has specified.
- The "Fixed and swappable" table appears word for word in both the report and `architecture.md` §11.
- `knowledge.md` §3, "Your own Everything usage", holds the owner's personal usage data. The Docker volume `ifs-corpus` holds the owner's real file names. The repository is MIT and meant to go public.

**Why it matters.** Every agent session is told to read `knowledge.md` first (31.6 KB). Stale lines there become code.

**Do instead.** Section 9.

## 1. The idea

**Is it worth building?** Not as scoped [J]. A smaller thing may be.

**Who would switch, and why.**
- Windows users of Everything: no. The documents agree.
- Linux terminal users: `fd` answers in 0.6 s warm on this tree with nothing running [V]. An index turns sub-second into instant. That matters per keystroke in a window, and Kojast has no window.
- Linux desktop users: FSearch is a GTK app with live monitoring "added in July 2026" [R]. Kojast offers them a daemon.
- Mac users: cannot be served by a project with no Mac. Raycast "reads the NTFS file table directly and runs on both Mac and Windows" [R].
- Coding agents: they search inside a repository, where the shell is already fast. The machine-wide question is rare. No test has been run.
- Launcher and editor authors: they adopt protocols from projects with users. This one has none.
- People on managed Windows machines who cannot install Everything's service: a real niche, and the owner's machine can test it. Demand is unknown [J].

**The strongest argument against.** The field is full of free tools and one-month clones. The only claimed edge is reliability, which cannot be demonstrated, only earned over years, by a solo maintainer, on platforms that include one he cannot touch. The first report says it: "Maintenance is the real risk."

**The strongest argument for a smaller thing.** A single binary that keeps a saved index and brings it up to date when asked, with an honest status, on Linux and Windows without admin. No daemon, no watches, no helper, no protocol. Think plocate plus freshness plus `--json`. It is a few thousand lines. It is testable end to end in CI. It is also the walking skeleton for everything larger. If the owner and his agents use it daily, grow it. If not, the larger thing would have failed too.

**Is the positioning coherent?** No [J]. "Everything, on every OS" promises a desktop app. "An index you can trust" is a quality. "People and AI agents alike" is a service. The report's line "That is one feature to build, not two products" confuses a shared quality (honest status) with a shared product. A person wants a window, a hotkey and drag and drop. An agent wants a capped JSON answer. Only the index is shared.

**What I would cut.** macOS; the privileged helper and the "restricted" marking; scope as a security feature; `changes`, `subscribe`, `aggregate`; the MCP server; the Everything bridge; the 30 and 100 million tiers; the case-bits trick; depth-first numbering until a simpler method is shown too slow.

**If the real goal is a portfolio piece or learning**, the same advice holds more strongly: a small tool with a rigorous, visible verification story beats a wide unfinished one [J].

## 2. Technical design and architecture

Right as it stands, one line each [J]: per-user daemon; threads and no async runtime; no plugins; `Lost` is mandatory; watch before scan; unreachable never means empty; names as lossless bytes; a pure core; a naive model as test oracle.

**Name-ordered base plus delta and merge.** See finding 3. Missing decisions:
- Is the delta durable? An append-only log of applied events is the usual answer. Without it, "Restart under 1 s" means "a stale answer in 1 s, then a rescan".
- What does a continuation token hold when a merge renumbers every entry?
- Replacing the base: "renamed over the old one and swapped in". On Windows a file with a live mapping generally cannot be replaced [J, not checked today]. Use numbered files and delete the old one after unmapping.
- Sort order: the spike orders a name group by walk-order parent id, which differs between runs. Its own comment says so: "A name group is ordered by the walk's parent ids, not the final ones, so `lookup` scans the group" [V: `main.rs` lines 278–279]. The file format needs one defined order.

**Depth-first folder numbering.** Premature. Good for a static snapshot, wrong after the first structural change, and the patching rules are unwritten. Test the per-query folder bitmap first.

**Lower-case plus case bits.** Premature, and measured for ASCII only (`to_ascii_lowercase` throughout the spike [V]). Unicode case folding changes byte lengths, so the bit trick fails there; the design keeps "an original copy" for such names. Case rules also belong to the volume: NTFS has its own upper-case table, APFS ignores normal forms, ext4 can fold per folder [J]. The budget is 60 bytes and a full second lower-cased copy costs 11 [V: log]. That lands near 46. The trick is not needed to meet the budget. Store two copies in version one. Optimise later behind the format version.

**The `Source` trait and events.** See finding 2. Also:
- Case-insensitive volumes: a lookup by folder and name must use the volume's rule. The base has one global order, ASCII-folded. `why PATH` typed in the wrong case or normal form will miss [J].
- Denied folders: "A change event for a folder the daemon could not list is dropped." Listability changes with ACLs and group membership. Nothing says how the daemon learns of that.
- Moves: only some feeds report them. A folder moved in from outside the watch gives one event and no children. The source must scan it. Not stated.
- FSEvents gives paths and merged flags, not operations [J]. On macOS nearly every event is a `Relist`.

**Daemon, helper and visibility.**
- The helper depends on `kojast-fs`, where the parsers live, so parsing of raw disk records runs privileged. Forwarding raw records to the user's daemon instead would leak file contents, because NTFS keeps small files inside the file-table record [J, standard NTFS behaviour, not checked today]. So the parser is the most security-critical code in the project and must be owner-reviewed line by line. The documents do not say this.
- How the helper knows which daemon to serve, on a machine with several users, is "swappable" and unspecified.
- The "restricted" marking needs an access check per folder that goes stale. Cut it. An admin who installs the helper for a user has agreed that this user sees all names, exactly as with Everything.

**Protocol.** See finding 8. Also undefined: the byte encoding for names that are not valid text; and "an option to wait until pending changes are applied", which on inotify, `ReadDirectoryChangesW` and FSEvents needs a marker file written to the user's disk [J]. That conflicts with never changing files. Decide it.

**`changes --since`.** A bounded global log floods during builds, which is when the question is asked. Rescans re-send unchanged entries. History dies at restart unless sequence numbers persist. An agent can ask git. Cut it; keep the "as of" number so it can return.

**Self-audit.** Keep it. It is the cheapest oracle in real use. Define the race rule (compare, wait for that folder's events to drain, compare again). Count and show every repair; never repair silently. In tests a mismatch is fatal.

**Scale tiers.** "[estimate]", and the 100 million check loads "a synthetic index without a disk tree", which tests matching, the part that does not break. Promise nothing above what is tested. Generating 10 million real files on the only NTFS volume would grow its file table by about 10 GB for good [J]; use a virtual disk or synthetic records.

**Premature decisions:** 5, 6, 8, 15, the seven-crate split, the tiers, the 10 million budgets, the documentation plan.

**Missing decisions:** delta durability; `DirId`; hard links; the definition of "matches"; the sync marker; default roots and which mounts are skipped on Linux (`/proc`, container layers, bind mounts); volume identity when drive letters or mount points change; index file permissions when it holds names from an encrypted volume; daemon start-up and upgrade; which folders get scarce watches; CPU and I/O priority during a scan.

**What will hurt most at 10 million:** merge cost and write volume; delta size under bulk change; folder re-lists without child lists; Linux watches (over the hard cap); a plain first index on Windows of many minutes.

**What will hurt most on the untestable platform:** consent prompts, which CI cannot show; path duplication between the system and data volumes; normal-form and case rules; signing and notarisation, which need a paid developer account [J].

## 3. Evidence quality

**How much is thin?** Nearly all of it [V and R].
- Every [measured] figure is one run on one laptop that was also running Docker, an editor and, for part of it, two Rust builds.
- Linux figures come from a WSL2 virtual machine on a virtual disk. "Cold" there is cold for the guest only [J].
- The three Windows plain-mode findings come from one token that may be a filtered administrator.
- Everything about macOS is [claimed], and the report says "Most platform history below was read through search summaries or a summarising fetcher". The permissions note alone has 34 lines flagged that way [V: grep]. Seven figures in the second report carry a dagger [V: grep].
- The user studies date from 2003 to 2015 and "none of it studies instant filename search" [R].

**Numbers I would refuse to build on until repeated.**

| Number | Where used | Problem |
|---|---|---|
| 149 s plain walk, "about 99%" | Goal 2, budgets | One run, tool unstated, counts taken at different times |
| 64 s scaled first index | 60 s budget | Extrapolated from a code folder |
| Unprivileged journal works | Plain-mode catch-up | Wrong kind of account, capped test, no documentation |
| 35.4 then "45 to 50" bytes per entry | Decision 5, 60 budget | Static only; the rest is unbuilt |
| 0.4 to 1.1 µs lookup | Contract rule 8 | Uniform sample, internal ids, linear scan in groups |
| 1.2 to 7.5 times faster | Decision 6 | Does not match the log; weak baseline |
| 270 ms, 34 ms at 10 million | 50 ms budget | Linear scaling; eight-way speed-up on four cores |
| goz 3.9 ms | Budget table | Not in the log |
| 170 to 260 MB of watch memory | Linux design | Estimate from source reading; ten minutes to measure on a real machine |
| Everything at 105 bytes per entry | Architecture §7 table | A long-running process with a window, not a like-for-like index |
| Scale tiers | Whole test plan | "Judgement built on reported cases" |

**Did the prototype measure what the documents say?** Partly [V].
- Bytes per entry of the static arrays: yes. The rows sum to 40.6 MB.
- Entry count: yes, 1,146,499, equal to `find` (Linux log line 5).
- `kernel32` gives 55 entries, equal to plocate, `anything` and EverythingX in the Linux log. That is real cross-tool agreement for one query.
- Search correctness: the spike asserts its two searches agree with each other. Both were written together. That is agreement, not correctness.
- "Engine time" covers finding matching distinct names only. Counting entries, sorting and building paths are timed apart. For `e` sorted by size the true figure is about 47 ms, not 31.
- The lookup claim and the Everything comparison: no, as described in findings 3 and 5.
- The spike's walker swallows errors: `read_dir(dir).ok()?` counts every failure as "unreadable", `rd.flatten()` drops entries that error without counting them, and `Err(_) => (0, 0)` writes zero size and time [V: `main.rs` lines 111–125]. The only code in the repository already shows the silent loss the product exists to prevent.

## 4. Development approach and pipeline

**Is the build order right?** No. See finding 6.

**What to build first to kill the biggest risk.** The biggest risks, in order [J]: nobody wants it; the event contract does not fit real feeds; the delta and merge do not hold at scale; plain mode is too weak. So:
1. The skeleton on two real file systems with an external oracle (contract risk).
2. The agent test with that skeleton, and a week of the owner's own use (demand risk).
3. Delta and merge measured in an extended spike (scale risk).
4. Experiment 3 and repeated plain walks (plain-mode risk).

**Is version one realistic for one person plus agents?** No [J]. Three systems, two or three privilege modes each, a daemon, a seven-request protocol, a CLI, a bridge, an MCP server, eight test trees, six kinds of fault run, fuzzing and ten documents. The limit is not typing speed. It is the owner's attention for the code that must be read by a person: unsafe blocks, system calls, the privileged parser, the contract.

**The thinnest thing for a real user.** For the owner: `kojast search` over his code folder on Windows without admin, refreshed on demand, by the end of week one. For strangers: a static Linux binary of the same, about a month in [J].

**CI plan.** Five jobs on three systems for every change is too much, and the file-event jobs will flake on shared runners without a sync marker.
- Per change: `check` on three systems, and a two-minute churn on three systems.
- Nightly: full churn, fault, kill and corruption runs; fuzzing; the sabotage suite; mutation testing.
- "A short fuzz run is part of CI" finds little. Nightly only.
- The "[to verify]" on Windows runners is very likely fine: hosted Windows runners run as administrator [J, from memory of GitHub's documentation].
- A private repository pays for runner minutes, and macOS costs a multiple. Decide early whether the repository is public; if so, remove the personal data first.

**Dependency policy.** Right in spirit, incomplete in fact [V: `engineering.md` §3 against the features]. The stated features need a regular-expression engine, a TOML parser, a checksum, Unicode case-folding data, a lossless Windows name encoding, a fuzzing harness and a snapshot-test tool. None is listed. "A CLI framework until hand-parsing hurts" is false economy with agents: hand-rolled parsers are where agent bugs hide. Prefer a tiny audited crate. Every new dependency is an owner decision.

**`cargo xtask check` as the single gate.** Good idea, three problems.
- It is not single: churn, eval and fuzz are separate jobs.
- It needs a fast tier (under three minutes) and a full tier. Conductor expects both.
- It must check the other two targets locally: `cargo check --target` for Linux and macOS compiles without a linker and catches broken `cfg` code in seconds [J].

**Lints.** `unwrap_used`, `expect_used` and `panic` are denied [V: `Cargo.toml`]. Indexing, slicing and arithmetic can still panic, and those are the real risk in parsers. Worse, agents forbidden to unwrap will write `.ok()`, `unwrap_or_default()` and `let _ =`. That turns loud failures into silent ones, against principle 1. Add `clippy::indexing_slicing` and `clippy::arithmetic_side_effects` in the parser crates, `clippy::let_underscore_must_use` everywhere, and a grep gate for `.ok()` on I/O results. `missing_docs` on every public item will produce filler comments. Keep almost everything `pub(crate)` and require docs only on the protocol and event types.

**Documentation plan.** Too much paper. Ten documents, three with their own test tooling, before one line of product. Generate instead of check: the protocol page from stored transcripts, the budgets table from the TOML file, the usage page from the CLI's own help. Write `protocol.md` and `index-format.md` after the code exists, from the code.

## 5. Agentic SDLC

**Task sizing.**
- One checkpoint is one behaviour with one acceptance command, at most one session, at most about 400 changed lines.
- A task never changes a test and the code it tests. Tests and oracles land first, shown red.
- A system-call task is one wrapper plus its recorded-trace test.
- A stage is at most five checkpoints and ends in one pull request the owner can read in half an hour.

**What a person must review.**
- The `Source` trait, the event types, protocol meaning, the index file format.
- Every new or changed `unsafe` block and every system call.
- All privileged code, and every pipe or socket access rule.
- Any change to oracles, golden files, budgets, `xtask`, CI workflow files or lint settings.
- Every new dependency.
- Anything ported from another project.

**What can merge without a person.** Changes confined to one crate's internals, with tests added and none removed, all gates green, no protected path touched. Simplest rule for a solo project: agents never merge to `main`; the owner merges each stage.

**Stopping agents weakening tests or budgets.**
- Protected paths. A gate fails if `git diff origin/main` touches `tests/golden/`, the oracle, `eval/budgets.toml`, `xtask/`, `.github/` or the lint tables. `main` is protected on GitHub, so the reference is out of the agent's reach. Changes there arrive only by a pull request the owner merges.
- A ratchet. The number of tests and of property-test cases is stored in a protected file and may only rise. `#[ignore]` count is zero.
- Budgets only tighten automatically. Loosening is an owner edit.
- A sabotage suite. Ten to twenty small patches that each break the product on purpose: drop every thousandth event, ignore `Lost`, treat denied as empty, skip a tombstone at merge, flip a case bit. The churn and model tests must go red on every one. This is Conductor's "prove every gate in both directions", made permanent.
- Mutation testing on the core at stage close. Surviving mutants mean hollow tests.
- Saved failing seeds are never deleted.

**Stopping agents inventing platform behaviour.**
- Signatures come from `windows-sys` and `rustix`, never typed from memory.
- Platform facts are executable. Each behaviour the design relies on becomes a small test that runs on the real system in CI and asserts it: "a recursive watch reports names under an unlistable folder", "the unprivileged journal returns no names", "a rename gives a paired cookie". Code that relies on a fact names the test. A fact with no test may not be relied on.
- The stage document pastes the relevant manual page or vendor page text. The agent does not recall it.
- macOS: facts and recorded traces come from CI runners only. Consent behaviour cannot be tested at all, so it is out of scope until there is a Mac.
- GPL code: "for reading, never copying" cannot be enforced on an agent that has the source in its context. Implementation sessions must not open GPL repositories. The ideas are already in the notes.

**Context per task.** `CLAUDE.md`, one stage document of one or two pages (goal, the contract excerpt, the acceptance commands, the files it may touch, the fact tests that apply), and the handoff. Not `knowledge.md`, not the reports. `CLAUDE.md` today orders every session to read 31.6 KB of mixed fact and stale claim.

**Detecting drift between documents and code.**
- Generate what can be generated.
- One cheap check: every file path, test name and section number mentioned in `docs/` must exist. It would have caught "section 13".
- Each decision row names the test that holds it, or says "not built".
- Delete descriptions of unbuilt things instead of maintaining them.

**When to stop and re-plan.** An experiment misses its threshold. A stage uses twice its sessions. The same gate is red three times. A fact test contradicts the design. The self-audit finds a mismatch in daily use. Conductor "never re-plans", so parking is the correct result; the owner re-plans by hand.

### Should Conductor be the harness?

**Yes, for part of the work, and not yet** [J].

Conductor is a session driver with an independent verdict: it re-runs gates, diffs commits, and counts a checkpoint only when claimed and green [V: skill]. That fits stages whose acceptance is a command: the pure core against the model, parsers against golden bytes, protocol transcripts, the CLI. It does not fit:
- experiments and design, because it cannot re-plan;
- anything needing elevation, because no session can pass the prompt;
- cross-platform truth, because its gates run on one Windows machine;
- judging whether a test means anything.

Do not build a project-specific orchestration harness. Build a project-specific verification harness (the oracle diff, the churn driver, the sabotage suite, the guard, the deterministic eval counters) as `xtask` commands, and point Conductor's gates at them. Start Conductor in week three at the earliest, after the skeleton and harness exist and the experiments have settled the contract and format.

**What the project must provide for Conductor.**
- At least one commit, a pushed branch, and a worktree for the run. Today there is none [V].
- A plan whose stage ids are letters then digits (`K1`, not `K.1`), each stage naming one short stage document. Stage notes must contain no curly braces, so no Rust snippets in notes [V: skill's silent-failure table].
- A custom workflow and templates. The default spawns a second audit session after every delivery [V: skill].
- A fast gate: format, lints, unit and model tests, cross-target `cargo check`, the protected-path guard. Under three minutes.
- A full gate at stage close: Linux tests in Docker, the short churn, the simulation with fixed seeds, golden parser tests, deterministic counters against budgets, the sabotage suite, and a check of the pushed branch's CI result on GitHub for Windows and macOS. Long child processes must be started through `conductor bg start`, or the watchdog kills the session [V: skill].
- Every gate shown red once and green once before launch.
- `ownerGate: true` on: the event contract, the file format, the protocol, any stage with unsafe or system-call code, and the last stage before anything is released.
- `promptExtra` with this project's traps: no elevation, raise an escalation instead; never touch a volume outside the fixture root; never create, resize or delete a change journal; never format or mount disks; do not grow code from `spikes/`; do not open GPL sources; do not edit protected paths; platform claims need a fact test.
- Evidence for each claim is a file the harness wrote, never prose.
- Small sessions. A rolled-over session's gates never run [V: skill]. Keep the read list short.
- A cost cap set after measuring one real session, and the model set through the `{model}` token [V: skill].

**What must never be automated.** Elevation and helper installation. Any write to volume or journal settings. Changes to protected paths. Contract, protocol and format meaning. Merging unsafe or privileged code. Adding dependencies. Porting third-party code. Deleting or skipping a test. Releases, signing and public performance claims. Merges to `main`.

## 6. Golden truth

First write down the claim. For every root that is `Live` with no pending events: the set of (path bytes, kind) equals what a recursive listing as this user returns, except under folders marked unlisted. Size and modified time are equal to the second for files not open for writing. Say whether folder times are in or out. Say what happens to hard-link siblings. Without this, "zero differences" will be redefined by whichever agent meets a red test.

| Level | Ground truth | Who produces it | Kept as |
|---|---|---|---|
| Unit | Standard library behaviour (`contains`, `sort`, `to_lowercase`) and a few dozen hand-written cases for ordering, folding and name round-trips | Owner writes the cases | Protected test file |
| Model | A naive index: a sorted map from path to metadata, under 200 lines | Written from the one-page definition in its own session with no sight of the real index; owner reads every line | Protected source |
| Simulation | Recorded traces of real feeds: the raw inotify, `ReadDirectoryChangesW`, journal and FSEvents bytes, with the operation script and the final listing | A recorder of about 100 lines per platform that only reads and writes bytes; run in CI on real systems | `tests/golden/<platform>/<os build>/`, with a manifest of hashes, tool versions and date |
| Real file system | Three-way: the tree the test driver knows it created; a listing by the system's own tool (`find` on Linux and macOS, `cmd /c dir /s /b /a` or a .NET enumeration on Windows); the index dump | The driver and the OS tool. Never Kojast's own walker | Not stored; computed each run |
| Cross-platform queries | One fixture described as a manifest of paths, loaded as a synthetic index, and one expected-results file | Owner signs the expected file | Protected text file, 100 to 200 cases |
| Cross-tool parity | Only queries whose meaning is the same by construction: plain name substring against `find -iname` and `plocate -b`; entry counts against Everything on a fixture disk | Scripts | Explained differences listed; unexplained must be zero |
| Protocol | Stored request and response lines with volatile fields masked | Generated by running the daemon on the fixture; every change is a diff the owner reads | Protected transcript files |

**Stopping the oracle and the code sharing a bug.**
- Prefer oracles the agent did not write: OS tools, other vendors' parsers, the standard library.
- Where the agent writes the oracle (the model), make it too simple to be wrong, write it apart from the implementation, have the owner read it, and protect it.
- In the real-file-system test, a disagreement between the driver's expected tree and the OS tool is a test bug or a platform surprise. Record it as a fact test. Only a disagreement with the index is a product bug.
- The sabotage suite and mutation testing prove the oracle can see a fault.

**A file system that changes during the comparison.**
- In tests: a private root, changes stopped, then a sync marker (a last file created by the driver; wait until the index reports it), then compare.
- On a live drive it will never be zero. Compare twice with a pause. Count only differences present both times and not touched in between, using modified times or journal records to exclude the rest. Report explained and unexplained counts. Gate on unexplained.
- For parity with Everything, use a fixture virtual disk with nothing else writing to it, not the live system drive.

**Golden data for platform parsers.** Agents must not hand-write these bytes.
- NTFS records: in CI on a Windows runner, create a small virtual disk, run a script that makes the awkward cases (long names, short names, hard links, a sparse file over 4 GiB, a fragmented file that needs extension records, a deleted and reused record, a junction, a symlink, a name with an unpaired 16-bit unit), then copy the raw file table and save the OS tools' own listing beside it. Commit both, with the Windows build number and the script. Cross-check once against an independent parser run as an external tool.
- Journal records: save the raw bytes from the control call beside the text that `fsutil usn readjournal` prints for the same range. Microsoft's own parser is the oracle.
- Structure layouts: from `windows-sys` and `rustix`. Where those lack a structure, cite the vendor page in a comment and rely on the golden bytes.
- Images made by Linux NTFS tools are fuzzing seeds only. They are not what Windows writes.
- Regenerating any golden file is its own workflow and its own owner-reviewed pull request. Files are added under a new directory, never edited in place.

## 7. Benchmarking and evals

**Are the budgets right?** The correctness ones are: churn differences zero, entries lost offline zero. Add: self-audit mismatches zero over a week of real use. The rest need work (finding 9).

**Replace or fix.**
- Memory: private bytes plus the full size of the mapped file. Deterministic, and it cannot be gamed by eviction. Report resident and kernel watch memory beside it.
- Live update: one figure per feed. A polled folder has the poll interval as its figure, stated.
- Bytes written: set a number now from the design (merge size times merges per day) and revise it. "To be set" is not a budget.
- Drop the 10 million time budgets until something has run at 10 million.
- Keep one copy of every budget. Delete the target table in `knowledge.md` §5.

**Noise on a laptop.**
- A preflight that refuses to run when free memory or idle CPU is too low, on battery, or with a build running. The Windows run started with 3.1 GB free.
- Compare old and new binaries interleaved in one session, at least ten runs each. Report the median and the spread. Never a single run.
- State the antivirus setting and the cache state every time.
- Keep the raw output files.

**Catching regressions early without flaky gates.**
- Gate each change on deterministic counters on the CI tree: instruction counts for build, the query set, a merge and applying 10,000 events; allocation count and peak heap from a counting allocator (the spike already has one); bytes written per merge; system calls per walk.
- Record timings on every commit to `main`, plot them, and alert on a sustained shift. Do not gate changes on them.
- The 10 million tree runs at stage close only.

**What to compare, and how often.**
- Windows: Everything 1.5 for entry count, first index, restart, total memory and file size.
- Linux: plocate for index size and query time; `fd` as the live-walk baseline, because that is what a terminal user or an agent would use instead.
- Not goz or `anything`. They were useful to read, not to race.
- At milestones and before any public figure, not per change.

**Keeping it fair.**
- Same tree, same exclusions, entry counts stated.
- Same data per entry: record Everything's settings for size, date and fast sorts.
- Total memory against total memory, and say that Everything's is all private.
- Cold and warm both, labelled.
- Engine time from a timer inside the server, and round-trip time apart. For Everything, time its IPC from a loop inside one process, not by starting `es.exe` each time.

**The agent-facing eval.** There is none; experiment 5 is one sentence. A real one [J]:
- A reproducible tree of about a million files with planted targets.
- Thirty to fifty tasks in four groups: find by partial name across the tree; largest, newest and disk-use questions; negative tasks where the file does not exist, or sits in a denied, unscanned or offline place; traps such as answers over the cap and file names that contain instructions.
- Three arms: shell only; shell plus the Kojast CLI; and later the MCP server.
- Five runs per task per arm, on two models, driven headless.
- Measures: task success checked against exact paths; how often a false "not found" is accepted; tool calls; tokens; time.
- A decision rule written before the run, for example: keep the agent features only if the negative group improves clearly, or tokens fall by a third on the first two groups with no loss of success.
- Rerun when the help text changes. For an agent, the help text is the interface.

## 8. Making sure it works as we go

**What "done" must mean for a step.**
1. Its acceptance command exists and was seen red before the change.
2. It passes on a real file system on at least two systems in CI, not only in simulation.
3. The end-to-end check below still passes.
4. No protected path changed, or the owner approved the change.
5. Its numbers were written by the harness to a results file, with run count and spread.
6. The sabotage suite is still fully red.
7. The owner has run the build on his own machine for a day with the self-audit on, and it found nothing.

`verification.md` §5 has the first, weaker half of this. It also points at the wrong section.

**The walking skeleton, from week one.** On Linux and Windows: index a fixture tree, run a fixed query set, compare with stored answers; then 200 seeded changes with the feed live, a sync marker, and a three-way compare against the driver's tree and the OS tool. Under a minute per system. It never leaves the per-change gate.

**What the tool should carry.** Local only, nothing sent anywhere.
- `kojast health` counters: events by type; `Lost` count and causes; rescans and re-lists; watch-limit hits and the number of polled folders; events dropped for unlisted folders; audit samples and mismatches; merges and bytes written; cursors found invalid; time since the last full comparison; time spent in each root state.
- `kojast verify`: checks the index's own structure (parents exist, order holds) and optionally walks and compares. Run it nightly while dogfooding.
- A small ring log and a `doctor` command that writes a report with names hashed, for bug reports.
- Structure checks after every merge in test builds.

## 9. Avoiding AI slop

**Where it already shows.**
- Documents outrun code about a hundred words to one line, in one day (finding 10).
- Complete-looking tables for things that do not exist: fifteen decisions with "Revisit when" columns, seven crates, ten build steps, eight test trees, fourteen budgets, thirteen claim-and-check pairs, five CI jobs. `verification.md` says of itself: "None of this exists yet."
- Bold precise figures from one run: "**35.4 bytes per entry**", "about 99%", "about 64 s", "170 to 260 MB".
- Labels that launder. A [measured] tag on a single run reads as fact. [claimed] items justify decisions 14 and 15. Decision 12 rests on the absence of a figure.
- Claims that do not match their own log (finding 5), and logs that are tidied transcripts.
- Symmetry for its own sake: "Fixed and swappable", "Shared and platform-specific", the same table in two files.
- Rules with no enforcer: eight "By review" rules on a project with no second reviewer; "Every number links to an eval result"; "Updated in the same change that alters a decision".
- An agent reviewing an agent. The user-needs report corrected the architecture, and the architecture was "revised the same day" to agree. No person or running code stood between them.
- Scope that grows by plausible addition: scope grants, restricted entries, aggregates, change history, a bridge, an MCP server, a 100 million tier.
- Confident platform claims about a system nobody touched.

**Practices that would keep it honest and small.**
- Freeze the documents now. No new paragraph about behaviour beyond the next step. Move everything about steps 4 to 9 into one file named as a sketch, or delete it.
- No performance number in any hand-written document. One generated results page, each figure with run count, spread, machine state and the command.
- A [measured] entry with one run may not justify a decision. Mark such entries "seen once".
- Cap `knowledge.md`. Split it by area, prune it at each stage, and stop making every session read it.
- Keep raw outputs in the repository beside every summary.
- One checkpoint, one purpose, a size cap. Anything in a change that the checkpoint did not ask for is reverted.
- No narrative comments. Doc comments only where a stranger will call the item.
- A fresh-context review session at each owner gate, given only the diff and the stage document, asked one question: which of these tests would still pass if the feature were broken?
- Write kill criteria with dates now, and keep them.
- Make the README state what is unproven.
- Remove the owner's usage data from `knowledge.md` §3 before the repository is public, and never publish the name corpus. Build a publishable synthetic tree for any public claim.
- Commit. A one-day history of "corrected in place" documents with no version control cannot be audited [V: no commits].

## What I would cut

- macOS, until there is a Mac.
- The privileged helper, the elevated session and the "restricted" marking.
- Scope as anything more than a default filter; the scope run.
- `changes`, `subscribe`, `aggregate`; the MCP server; the Everything bridge.
- The 30 and 100 million tiers and every 10 million time budget.
- Case bits and depth-first folder numbers, until measured against simpler baselines.
- The seven-crate split; start with a library and one binary.
- `protocol.md`, `index-format.md`, `usage.md`, `CONTRIBUTING.md` and their checkers, until the code exists.
- The duplicate target table in `knowledge.md` §5 and the "By review" rule list.

## The first two weeks

**Week one, by hand or in interactive sessions, not Conductor.**
1. Commit everything. Move the personal data out. Freeze the documents.
2. Write the one-page definition of "matches the disk".
3. Build the skeleton on Linux (Docker) and Windows without admin: walker, naive index, one-shot `kojast search --json`. The walker counts every error; it swallows none.
4. Build the external oracle and the three-way compare. Put it in CI on Linux and Windows, with macOS as compile and walk only.
5. Feed the naive index from inotify and `ReadDirectoryChangesW`. Add the sync marker and the 200-change churn. Write the first fact tests and record the first traces.
6. Run experiment 3 under a true standard account. Repeat the plain walk five times with this walker.
7. Use it yourself every day.

**Week two.**
1. Run the agent eval with the skeleton CLI. Decide whether the agent features exist.
2. Extend the spike with a delta and a merge. Measure at 2.7 and 10 million synthetic entries. Compare the folder bitmap with depth-first numbers.
3. Add the protected-path guard, the first ten sabotage patches and the deterministic counters.
4. Decide scope and whether to continue. Suggested stop rules: the owner is not using it daily; the agent eval shows no gain and the owner does not want the desktop app; merges at 10 million cost more than is tolerable and no simpler design appears.
5. Only then write the event contract and a Conductor plan for the core, with owner gates.

## What I could not assess

- Anything about macOS. No Mac, and the sources are second-hand.
- Whether the unprivileged journal call is stable or documented. My search found nothing either way.
- The goz 3.9 ms figure and anything else that lived in raw output files not kept in the repository.
- Conductor itself: I read the skill and templates only. I did not run it, read its source or its field log, and I cannot judge its cost on a Rust project.
- The accuracy of the source-reading notes on other tools. I did not open those repositories.
- Real demand. Neither I nor the project has data.
- Several platform statements of my own are from memory and marked [J]: replacing a mapped file on Windows, small files stored inside NTFS records, file-table growth being permanent, hosted Windows runners running as administrator, cross-target `cargo check` without a linker. Each should become a fact test before code relies on it.

## Sources for the two web checks

- Inotify limit is per user, up to 1% of addressable memory, range 8,192 to 1,048,576: [kernel patch thread](https://lore.kernel.org/lkml/20201029194256.7954-1-longman@redhat.com/), [v4 of the patch](https://lkml.rescloud.iu.edu/hypermail/linux/kernel/2011.1/00435.html).
- Unprivileged journal call: no documentation found. The nearest page is for the privileged call: [FSCTL_READ_USN_JOURNAL](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ni-ntifs-fsctl_read_usn_journal).
