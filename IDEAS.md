# Ideas for later

Things the owner wants looked into at some point. **Nothing here is decided or planned**; the current work is in `TRACKER.md`. An idea leaves this file when it becomes a task, a decision in `docs/decisions.md`, or is dropped with a reason.

Each entry keeps the owner's words, then what already exists on it, so nobody starts from nothing.

## 2026-12-29, from the owner, as they came to mind

- **Security audit.**
  Exists: the rules on privilege and on pipes that only one user can open (`reports/Design proposal 2026-12-28.md` sections 3 and 4); three `unsafe` blocks waiting for the owner's review (`tracker/phase-3.md`, "For the owner"); W16 adds the first pipe and socket. No audit has been done.
- **AI-agent friendly.**
  Exists: agents are named as first-class users (`reports/Design proposal 2026-12-28.md` section 1 and 9; `reports/Research before the build, 2026-12.md` section 5c); answers that say whether they are complete, are cut to a limit and give the total (W11, W12). Not done: the trial with a real agent (experiment 5), scopes, the MCP server.
- **Seamless install on all platforms.**
  Exists: nothing. No package, installer or release yet.
- **Smart update.**
  Exists: nothing on updating the program itself. (If this means the index keeping itself current: that is the live feed, done, and catch-up after downtime, not done.)
- **Keyboard friendly; shortcuts.**
  Exists: the desktop window in `desktop/`, keyboard first; its keys are in `desktop/README.md`. Not done: keys that can be changed, a key that calls the window from anywhere.
- **Integrations.**
  Exists: the design says front ends, launchers and editors are clients of one protocol, with no plugin system (`reports/Design proposal 2026-12-28.md` section 10).
- **Everything import.**
  Exists: a deferred bridge that speaks Everything's IPC so its front ends work unchanged (`reports/Design proposal 2026-12-28.md` section 0 and 15, step 7). Not thought about yet: importing a user's Everything settings, such as its exclusion list, filters and bookmarks.
- **Multi tab?**
  Exists: nothing. A question for the interface.
- **Insights from the data: file and folder sizes, cleaning options and the like.**
  Exists: largest files by size order; the owner's requirement that folder totals come first after the skeleton (`tracker/week-2.md`, "Owner's requirements to carry forward"); the `tidy` view already counts what build and package folders hold (W19), which is most of a "what can I clean" answer.
- **A tool mindset, with scoping.**
  Exists: scope as a rule of the protocol (`reports/Design proposal 2026-12-28.md` section 9); the views of W19. Not built: limiting a client to named roots, "this project" as a scope.
- **Consistency and modularity.**
  Exists: `docs/engineering.md`; the planned split into crates (`reports/Design proposal 2026-12-28.md` section 5), not made yet: the skeleton is one crate.
- **Look for what people complain about in search on every platform, and their wishes for Everything, its bugs and annoying parts.**
  Exists: a first round for Everything (`reports/Research before the build, 2026-12.md` sections 5b and 5d; `reports/Kojast user needs and scale.md`). Not done: the same for Windows Search, Spotlight, and the Linux tools.
- **How it can be more modern, given the rise of AI.**
  Exists: only the agent points above. Open, and worth its own piece of research.

## 2026-12-29, later, from the owner

- **Safety of actions; permissions; areas it must not touch.**
  Exists: the rule that Kojast never changes files for a client, and that commands which change files are not in the first version (`docs/engineering.md` principle 2; `reports/Design proposal 2026-12-28.md` section 1). Not thought about yet: what happens the day it does act (open, move, delete, clean up): asking first, undo, and folders that are never acted on whatever the request.
- **Guardrails, so that an attacker cannot use it as a tool.**
  Exists: one index per user, never served to another; no network port; a pipe or socket that only its user can open, with the lesson of Everything's pipe that was open to all local users until 2025 (`reports/Design proposal 2026-12-28.md` section 3); clients limited to named roots, with counts that leak nothing (section 9); entries a user could not list themselves marked restricted. Not thought about yet: an index of every file name is exactly what an intruder, or a careless agent, wants first (keys, wallets, password stores, `.env` files). Worth its own design: names that are never shown to a scoped client; a record of who asked what; limits on how much one client can pull; and what an agent with a prompt injected into it could make Kojast reveal.
- **For agents: a small tool for one problem, not a context system with many features.** The owner's liking, and a test for every feature asked for later: does it help find a file, or know that there is none?

## 2026-12-29, evening, from the owner

- **Connect to other sub systems and resources like VPS, Docker, VM etc.**
  Exists: one engine serves one root on one machine to its own user; remote access and several roots in one engine are left out of W16 on purpose (`reports/Design note, asking the running engine.md`, section 9), and there is no network port (`reports/Design proposal 2026-12-28.md` section 3). The Linux engine already runs inside a container for the tests. Known traps: file-change events do not arrive reliably for folders mounted from Windows into a container (`tracker/week-2.md`, "Running on both systems"), and nothing yet marks a network or other mounted folder inside a root as one whose changes may go unseen. Not thought about yet: an engine on the other side (a server over SSH, inside a container or a virtual machine, WSL) that is asked from here with the same one-line protocol; container volumes and virtual disks that are not mounted; one search across several such engines, with each answer saying where it came from and how far it can be trusted.

## From the run of 2026-12-29

- **Steadier measurements.** In order of value for cost: measure the old and the new engine alternately in one session and report the ratio; a frozen tree in place of the live code folder; a machine that does nothing else. Shared cloud machines are noisier than this laptop for timings, so they help with variations (sizes, file systems, cold and warm cache), not with steadiness. Worth building once the compact index is tuned against Everything's 15 ms, where a wobble of a fifth hides real effects.

## 2026-12-30, from the owner, during the second run of phase three

- **"Once we sorted out edge cases and had solid engine with compact index and good performant test cases we can go for a specific round of deeper optimisation."**
  Exists: the records of W21's command and `bench/targets.toml`, which say where the product stands; the timings of the blocks by themselves. Seen so far as worth a look: the first scan (a walk on several threads), searches in the `tidy` view (the slowest kind), what the engine holds beside the entries (W27), eight clients at once (X16), names that are not ASCII (X17). In the list for the next phase.
- **"Would it make sense that to later turn this tool into a general scoped performant cross platform filetool for agents? Or a tool on top of that for same idea either."**
  Exists: agents as first-class users in the design; answers that say whether they are complete, are cut to a limit and give the total; the marker an engine keeps, from which "what changed since I last looked" could be answered. Search below a folder is built too. Not built: the saved index for a start without a scan (W31), macOS, an MCP server, the trial with a real agent. The orchestrator's view, asked for: a layer on top, not a wider engine; contents of files stay with tools made for that.
- **"Later we need to test with hard drive too external .. that's interesting one. Both slow and fast ones."**
  Exists: nothing measured on any drive but one NVMe SSD. Known to matter: a disk that turns scans far more slowly, so the saved index (W31) weighs more there; a removable drive comes and goes while the engine runs (W30, folders the engine cannot follow); exFAT and FAT keep times and report changes otherwise than NTFS, which needs fact tests of its own in `docs/platform-facts.md`.
- **"Build index from remote data sources like github or public file trees so user can quickly search and or assess without cloning or browsing .. this is a bit random so not sure but logs it for later."**
  Exists: nothing. The index is built from listings and does not care where a listing comes from: the boundary of W23b takes rows and listings, not a disk. Not thought about: where a listing of a remote tree comes from (an API, an archive's table of contents), how fresh it is said to be, and that such an index has no live feed, so its answers could never say `live`.
- **"Log it so between phases we update GitHub readme, short description, documentation, agentic SDLC, benchmarking, helper scripts, filetree, so it becomes more organised and maintainable as it grows."**
  Exists: `README.md`; the documents named in `CLAUDE.md`, each with one job; `TRACKER.md` and the plan of each phase, which are how the agents work; `bench/` with the records and `bench/RESULTS.md` made from them; `tools/gate.ps1` and `tools/measure.ps1`. Not tidy: the repository's short description and topics on GitHub; older scripts and raw logs in `bench/` from before the records; a quick look at speed that is still a script outside the repository (K123); `reports/`, of which `reports/README.md` says which still hold; no one page that says how a phase is run with agents (the rules are spread over `TRACKER.md`, the plan and `docs/engineering.md`); no map of the file tree for a newcomer. A pass between phases, after the owner merges one and before the next is planned, is in the list for the next phase.
- **"For ideas and later need to have logging and diagnostics too."**
  Exists: what an answer and `status` say about the index (complete or partial, live or behind, with reasons, counts of folders refused and unwatched and of events lost); error lines on the screen; `--record-feed`, which writes the raw change feed to a file; the times the engine keeps of its own turns (`timing`). Not built: a log file, levels, a way to ask a running engine what it has been doing, counters over time, anything to send with a bug report that holds no file names.
- **"I'm thinking this application later will hold around 300 MB on my machine ... So later will think see if indexing can be smarter or on demand or other approaches for similar problems. Don't have many ideas on this yet."**
  Exists: the first look at the engine on the blocks holds about 240 MB for the whole drive of 2.8 million entries, about 86 bytes an entry, of which the entries themselves are about 42; the rest is what the engine holds beside them (W27) and what the allocator keeps. Everything was measured at about 110 bytes an entry as a whole program. In the list for the next phase already: each distinct name stored once. Not thought through, the orchestrator's list for a start: folders that tools make (`node_modules`, build output) are a large share of the entries and could be counted but not held, or held only when asked for; roots the user chooses in place of the whole drive; the saved index mapped from the file, so that the system pages out what is not asked for; blocks that are seldom searched kept packed more tightly.

## 2026-12-30, evening, from the owner, while the switch was measured

His word on all of this file: "Remember btw ideas to be looked and core parts to be considered when planning next phases."

- **"We have to use latest version of everything after this phase."**
  Exists: the sessions of 2026-12-30 ran against Everything 1.4.1.1032, which the records name. Not looked at: what the newer line (1.5) does differently, and whether its way of being asked by a program is the same.
- **"We can try later with disabling everything service as that's optional and see how it goes."**
  Exists: nothing measured. Known: the service is what lets Everything read the volume's own table and its change journal without the program itself running as administrator. Without it and without administrator rights it would have to list folders as Kojast does, which would be the like-for-like comparison of the first scan.
- **"We need to think whether having service at all? I'm more for no myself... Unless for specific and optional cases."**
  Exists: Kojast has no service and asks for no rights: it runs as the user and reads folders as any program does (`reports/Design proposal 2026-12-28.md`, sections 3 and 4). What only a helper with rights could give: the first scan from the volume's table (seconds, not half a minute) and the journal for catching up after the engine was off; the journal was measured once (`bench/RESULTS.md`, "The change journal on this machine").
- **"Maybe we can use hashing or similar relevant techniques for when we rewalk to skip some parts be faster? Idk."**
  Exists: the engine lists a folder again when the feed names it or after a loss, and then lists everything below. Not built: starting from a saved index (W31) and checking it against the disk. The orchestrator's note, for the planning: the cheap sign is a folder's time of change, which the systems set when a name directly in it is made, removed or renamed: one question for each folder in place of a listing of all its names (144,740 folders for 1,146,498 entries on the Linux corpus), and a folder whose time is the saved one is not listed. It does not see a file that only grew, so sizes need the feed or a slower pass. A hash of a listing does not save the listing, which is the cost; it would serve trees that are compared across machines.
- **"Need later to think about good throughput for multi agent scenarios or batch operators checks searches etc."**
  Exists: one owner thread applies changes and makes every answer, so many questions at once wait for each other and hold up the changes; the session of the switch showed it (about 8,800 questions answered during one burst, and the index right later than with the map). Planned in this phase: answers off the owner thread (W26c), judged with eight clients at once (X16, K79). Not thought about: many questions in one request, a batch that is answered from one snapshot, a client that says how much of the machine it may use.
- **"Also UI sorting and filtering."**
  Exists: order by path or by size, the views `all` and `tidy`, a limit; order by time is in the list for the next phase (W29). Not built: order by name, by time, by kind, descending; filters by kind, size, time or ending; changing the order of an answer that a front end already shows without asking for all rows again.

## 2026-12-30, night, from the owner, after the switch was merged

- **"I thought about something that everything does which I fear we cannot support :( I think everything isn't just filename search. It checks in file path or certain file type in a path or multiple path."**
  Exists: a search looks at names only, for parts of them, words as "and", quoted phrases, any case, and below one folder that is typed as a full path. Not built, and what Everything has (its pages "Searching" and "Search Syntax"): a match on the whole path (`path:`, or a word with a separator in it); endings (`ext:mp3;flac`); below several folders joined by "or"; "or" (`|`), "not" (`!`) and groups; `*` and `?`; regular expressions; only files or only folders; size and time as ranges; whole words and exact case. The orchestrator's note, for the planning: nothing in the compact index stands against these. The entries lie in the order of their paths, so everything below one folder is one stretch of the index and a search there looks at less, not more; an ending, a kind, a size or a time is a look at what each entry already holds; a match on the path can be decided once for a folder and holds for all below it. What costs design: the form of the question in the protocol, so that a front end and a typed search mean the same; and regular expressions, where the rule on dependencies decides between a small matcher of our own and a crate.
- **"Update the rust desktop app and include some of everything features that the engine can support in it as well so I can test performance... I treat it as a poc for the desktop application. Will design it properly later."**
  Exists: the try-out window of the first phase in `spikes/ui`. Under way as its own task at the close of phase three: a native window over the live engine with indicators of the index, and a list of what it needed from the engine and could not have, which is input for the next phase.
- **"Tree snapshot (idea)."**
  Two words, so what he means is still to be asked; the orchestrator's readings are marked as such. Exists: `kojast index` writes the whole tree to one file with the time it was taken, and `kojast search --saved` searches that file with no engine running, so a snapshot of a tree at one moment can already be made and searched. Inside the engine, since W26c, an answer is made from a snapshot of the index that was published last. Not built, and what the idea could mean: keeping several named snapshots of one tree and asking what was added, removed, moved or grew between two of them; starting the engine from a snapshot and catching up (W31); writing a tree out for another program or a person to read (a listing as text or JSON); handing a snapshot to another machine or an agent to search a tree it cannot reach. The entries lie in the order of their paths, so two snapshots can be compared in one pass over both.
- **What the change logs of Everything say, read on 2026-12-30 for the entry "latest version" above.**
  The stable line: 1.4.1.1032 of January 2026 is the newest and is what the sessions ran against; since 2023 it has had fixes of security and of the installer only. The 1.5 line is a beta (build 1427 of December 2026), installs over 1.4 unless it is run as a portable copy under an instance name of its own, and needs administrator rights for its indexing. What it has that bears on Kojast, each a claim of its author until measured: a search while the saved index is still being brought up to date after a start; a rescan that skips a folder whose time of change is the same; one indexing thread for each drive; FAT, exFAT and network drives, read again each day; file contents and properties in the index; `**` across folders and a function that applies `.gitignore`; orders by any property; a server that shares an index with other machines; "up to 100 times faster" on further letters of a search, with no conditions given. Not done: a session with 1.4, 1.5 and Kojast side by side, which is for the start of the next phase and needs the owner once for the rights.