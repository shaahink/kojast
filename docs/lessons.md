# Lessons

What was learned from other tools and from building this one: one or two sentences each, then the source. A lesson that a later result overturns is corrected in place, with the date and what stood there. How the systems behave is in `docs/platform-facts.md`, figures are in `bench/RESULTS.md`, decisions in `docs/decisions.md`.

**Marks,** used in all documents: **[measured]** run on our machine; **[code]** read from a tool's source, not run; **[claimed]** said by a vendor or author, not checked; **[estimate]** arithmetic or judgement.

**Sources** in short: *trials* are the tool trials of 2026-12-28, `research_notes/Hands-on tool trials/`, with their figures in `bench/RESULTS.md`, "Before the records"; *experiment 1* and *2* are `reports/Compact index experiment.md` and `reports/Compact index experiment 2.md`; *the note* is `reports/Design note, the blocks in the product.md`; K, D, C and the like with a number are in `docs/decisions.md` and `tracker/phase-3/findings.md`.

## Index layout and memory

- Never store a path for each entry; a folder rename then touches one entry [code: goz, Kerything]. The blocks keep a depth in place of a parent link, and move a folder with 178,411 entries below it in 0.2 ms [measured]. Source: trials; experiment 1.
- Keep entries in path order, in blocks changed in place. (Corrected 2026-12-30: was "number entries in name order", which made a matched name a range of ids in the first prototype; that layout was never built for changes.) Source: K31, P10.
- Keep each entry's name in its block. (Corrected 2026-12-30: was "intern names, search the distinct ones, then fan out" [code: goz, Lertaro].) Each distinct name once takes less, but every change would need a table of names with counts; it is the next step if memory matters more. Source: experiment 1; K31.
- Keep the bytes of a name without loss, since a name can be invalid Unicode. (Corrected 2026-12-30: was "store names as UTF-8".) Source: K20; `a_name_need_not_be_unicode_and_is_listed_unchanged`.
- Store names in lower case with one bit for each capital, and no second copy: searching a lower-cased copy was up to 8 times faster in single runs. (Corrected 2026-12-30: was "not built"; the blocks do it.) A name with a capital that is not ASCII is still kept twice, about 10 bytes per entry on a tree of such names. Source: the first prototype; experiment 2; K64.
- Finding an entry by folder and name needs no hash table: a search in sorted data took 0.4 to 1.1 microseconds in the first prototype [measured]. Source: `bench/RESULTS.md`, "Our own layout prototype".
- Use columns, not an object per entry: one allocation and 8-byte pointers for each is what puts FSearch at about 104 bytes [code]. Source: trials.
- Keep per-entry links small: goz spends 24 of its 57 fixed bytes on links most entries do not need [code]. Source: trials.
- 32-bit sizes and times with a small table for the rest are enough: 4 files in 1.1 million are over 4 GiB [measured; idea from anything]. Source: trials.
- Do not grow buffers by doubling: anything's reported index memory doubled from 58.7 to 117.3 MB after four file changes [measured]. Source: trials.
- **Do not pack the index after the first scan:** it raises private memory by 4.6 to 9.8 bytes per entry when the index was filled in the order of a scan (1.8 to 10.4 over every order of filling that was tried) and hardly makes questions faster. It was expected to lower it. Source: experiment 2; K60.
- What the structures count is not what the process holds: after long use the heap keeps 1.5 to 1.8 times as much, so decide by private memory. "Return large freed blocks to the system" [code: goz] was not tried here. Source: experiment 2; K61.
- One fixed buffer per block costs 13 to 32% more memory after 500,000 changes, not less. Source: experiment 2; K63.
- The index is not the whole engine: about 28 bytes per entry stand beside it on Windows. (Corrected 2026-12-30: was 14.5 to 16.) Source: D1.

## Scan and live changes

- Arm the feed before the scan and keep events until the scan ends. anything gets this wrong [measured]; FSearch gets it right for each folder [code]. Source: trials.
- An overflow of the feed must start a new listing by itself [code: EverythingX does; FSearch ignores it]. Source: trials.
- A rule about the names in a folder says nothing about events on the folder itself, and a bounded hand-over makes an old window wide: two faults of W14. Source: `tracker/week-2.md`, W14.
- Details from the folder's listing are enough, on Windows too: an old listing is always followed by an event. This and eight listers took the first scan from 38 to 46 s down to 8.2 s [measured]. Source: `tracker/week-2.md`, W14; K27.
- Apply a folder's listing as one change: the whole drive fills in 4.0 s, name by name in 14.0 s [measured]. Source: experiment 2.

### Windows, the raw volume

Version one needs no admin rights and uses none of this (K5).

- Read the raw `$MFT` with one sequential reader feeding parallel parsers: names, sizes, dates and hard links in one pass [measured: anything; code: Lertaro]. Source: trials.
- Compare the number of entries with Everything's on the same volume before trusting a scanner: anything missed 5.2% [measured]. Everything 1.4 itself leaves out second names of hard links [measured]. Source: trials; `bench/RESULTS.md`, week one.
- Take care of extension records (the size of a fragmented file), update-sequence fix-ups, reused record numbers and hard links [code: Lertaro has faults in the first two]. Source: trials.
- Note the journal's position before the scan and replay from it afterwards [code: goz, anything]. Source: trials.
- Compare a saved position with `FirstUsn`: `LowestValidUsn` is 0 on a live journal and hides that it wrapped [code: Lertaro]. Source: trials.
- Journal records carry no size or date, so ask for them in batches; goz asks one at a time and polls the journal every 50 ms [code]. Source: trials.
- The journal cannot be the only way to catch up: during compiling it held 12.5 minutes of history [measured]. Never enlarge or create it without asking. Source: `bench/RESULTS.md`, "The change journal on this machine".

### Linux

- Walk in parallel with `getdents64` and `statx`: 8 threads are 6.6 times faster cold than one [measured]. Source: trials.
- Without root a watch per folder is needed, 144,741 for the test tree [measured]. The limit follows from the machine's memory since kernel 5.11, so such a tree may not fit on 8 to 16 GB, and the watches would hold about 170 to 260 MB in the kernel [estimate]. Source: `reports/Kojast user needs and scale.md`.
- Past the limit, say so. Kojast answers `degraded`; walking the unwatched folders again on a timer is not built. Source: C21.
- With a root helper, fanotify on a whole file system works [measured: EverythingX]; keep such a helper to two capabilities. Source: trials.
- There is no log of changes that survives a restart. Compare the times of folders and read only the changed ones; that misses new sizes of existing files [estimate, from code read]. Source: trials; `a_folder_has_a_new_time_when_a_child_comes_or_goes_but_not_when_one_is_edited`.
- Reading ext4's own tables is possible [code: Kerything] and was not tried. Source: trials.

### macOS

Read in sources only, nothing run; not in version one.

- Crawl with `getattrlistbulk`, and fall back to `readdir` [code: Lokii]. Source: trials.
- Keep the FSEvents event id together with the volume's journal UUID; neither Cardinal nor Lokii does so fully for the boot volume [code]. Source: trials.
- Move the saved id on only after the changes are applied. Cardinal logs "must rescan" and goes past it, and loses those changes [code]. Source: trials.
- Take care not to start iCloud downloads [code: Lokii]. Source: trials.
- Work without Full Disk Access and mark each refused folder as denied, never as empty. Source: trials.

## Search

- Looking at every name is fast enough: 3.9 ms in goz's engine over 2.68 million entries [measured], and 0.2 to 7.0 ms for the standard questions on the blocks, on two real trees on Windows [measured]. Source: trials; experiment 2.
- With a zero byte between names, "starts with" and "ends with" are ordinary searches for a text [measured to work]. Source: the first prototype.
- Search on several threads, by a small pool of our own: on one thread `e` takes 24.3 ms on the whole drive, on eight about 5. Threads started for each question cost more than a search without a match, and `rayon` is not needed. Source: experiment 2; K46, K79.
- Threads help one client and hardly eight at once, who keep the processors busy already. Source: experiment 2.
- Keep results as small references, and build a path only for a row that is sent [code: goz]. Source: trials; the note, section 1.
- No order by size has to be kept ready: the 100 largest of 2.7 million entries take 3.3 ms in one pass. (Corrected 2026-12-30: was "pre-sort name, size and date orders".) Sorting all matches is what is slow. An order by date was not measured. Source: experiment 2.
- Let a search be stopped for one client, and look for that between blocks; one flag for all reports stopped searches as "0 results" [code: anything]. Source: trials; K69, K76.
- What a text matches must not depend on its length [measured: EverythingX]. Source: trials.
- A mask of the characters in each name is a cheap filter before the search [code: Lertaro, Lokii]; not tried here. Source: trials.
- A new string per name and a copy of the map per search were most of the time of the first engine's search. Source: `tracker/week-2.md`, W13.

## Saving and starting

Saving the compact index is for the next phase (K44).

- Everything starts again in 1.2 to 1.5 s from a file of 93 to 111 MB [measured]. Users feel that daily, not the first index. Source: trials.
- goz saves nothing and pays 48 to 90 s at every start [measured]. Source: trials.
- A mapped base with a small delta starts at once [code: Lokii, Kerything, Lertaro]. (Corrected 2026-12-30: it was the plan for the index itself, and blocks changed in place replaced it.) Source: K31.
- Do not write the whole file again for few changes: Lertaro writes about 190 MB for 4,096 [code]. Source: trials.
- Check a saved index fully before trusting it [code: PierrunoYT]. Source: trials.
- Answer from the old index while a new one is made, then change over [code: FSearch, goz]. Source: trials.

## Rights and security

- Every privileged service reviewed gives every file name to any local user: Everything by design, goz, anything, Kerything, EverythingX [code]. Filtering by the caller's rights is an open gap. Source: trials.
- anything's service also tests the content of files for any user [code]; search in content must run as the user. Source: trials.
- Keep a privileged part tiny and read-only; Lertaro loads plugins inside its SYSTEM service [code]. Source: trials; K18.
- If there is an elevated mode, let it be for one session: "portable" builds that install a service cause recurring faults of rights [code: Lertaro]. Source: trials.
- A client checks who owns the pipe before trusting it [code: goz]. Kojast does. Source: trials; `the_owner_of_a_pipe_can_be_asked_by_its_client`.

## Window and product

- Lertaro's fast adoption (about 1,600 stars in five months) seems to come from integration, not speed: search in file dialogs, launcher functions, ranked fuzzy matching, pinyin [code, inference]. Most issues cited in its code are about use and integration [code]. Source: trials.
- A native list that asks for rows in blocks stays small: goz's window holds 5 to 6 MB [claimed]. Source: trials.
- Never send a whole result across a webview's boundary; ask for a window of rows [code: Cardinal]. Source: trials.
- Speaking Everything's own protocol lets front ends such as EverythingToolbar work unchanged [code: Lertaro]. Source: trials.

## Measuring

- **Divide by one unit.** Memory in MiB less memory in millions of bytes gave about half of what the engine holds beside its entries. Store bytes. Source: D1, D2.
- Quote what the raw file holds, and take figures from records only: a table once gave a run that no file had. Source: D3, R20.
- Compare private bytes per entry, on the same volume, with the number of entries said. Source: trials.
- Time the engine apart from its client. A client that stays open gets an answer from Everything in 6 to 35 ms, a run of `es.exe` takes 80 ms and more [measured]; the `es.exe` in the path here is Chocolatey's launcher, which alone adds about 90 ms. Source: `bench/RESULTS.md`; `tracker/phase-3/w21.md`.
- `es.exe` 1.1.0.9 has no switch for the number of results and prints its help on an unknown one; the SDK's library gives the total with any query. Source: `bench/windows/everything_ipc.py`.
- Output is slow: a million paths took 112 s to a console and 8 s to a file [measured]. Write through one large buffer. Source: trials; `tracker/week-2.md`, W13.
- Build numbers into the tool from the start: Kojast's `status` gives its counts. Source: trials.
- A scan time means nothing without the state of the file cache: the whole drive took 58.9 s, and 29.3 s two minutes later [measured]. Source: `bench/RESULTS.md`, W20.
- The same search on unchanged code gave 259 to 323 ms in four runs, so a difference under a fifth between two runs is noise. Source: `bench/RESULTS.md`, week one.
- Heavy builds churn the disk and wrap the journal, and Docker's machine keeps gigabytes after a gate; measure without them. Source: `tracker/week-2.md`; `tools/measure.ps1` checks and frees.
- A long measurement must not hang on the session that started it: the program that runs the session ended its background commands when memory ran short, and a measuring window with them. Start it through the system's management service, with its log in a file, and wait for its end file. Source: phase four, 2027-01-02, X222.
- Tools that read the raw volume need admin, and `sudo` is disabled here: put all such work behind one prompt. Source: `bench/windows/elevated_bench.ps1`.

## Checking

- A reader who is asked to build a failing sequence finds what green tests do not: two faults stood through 60 churn seeds on two systems and the worker's own argument. Source: `tracker/week-2.md`, W14.
- A test that changes a tree during a scan needs folders that take long to list. With small ones a build in which listings wrongly win over later events stayed green for 60 seeds; with 12 folders of 300 files, 12 of 30 went red [one series each, `cargo xtask churn`]. Source: `tracker/week-1.md`.
- A cold reader of a whole part sees what the readers of its tasks do not: the three high faults of Mark 6 all lie in what the window carries from one search or folder to the next. One was new (#227); the other two (#226) had in part been filed by the tasks' readers and builders, as medium and low (#201, #202). Source: phase four, 2027-01-01, X219.
- A reader in a cloud session runs Linux only, so code that only Windows compiles is read there and not run. Such a task needs a reader on a Windows machine. Source: phase four, 2027-01-01, both readers of Mark 6.
- The log of a cloud session cuts what it shows: a message that comes with a command does not appear, and of what a command prints there are 400 characters. A long comment comes whole if the session is a kept one and a second run asks it to write the comment to a file and print it in pieces of 380 characters, one command each. Source: phase four, 2027-01-01, pull request 219.
- A repair brings faults of its own. Of DK-F5b and DK-F4 the readers said "broken" at the first look, each time for a fault that the change had brought in, with every test and hosted check green; the second look is as needed as the first. Source: phase four, 2027-01-02, X224.
- A check that takes a refusal for an empty answer cannot see an engine that refuses everything: churn said MATCH of one that knew no folder but its root. Count the refusals, and judge them where a refusal can only be wrong, when the index is quiet. Source: phase four, 2027-01-02, DK-C4-1 (K-DK-C4-1-7).
- Agents that share one temp folder give their scripts a folder each: one ran another's script of the same name. It changed nothing. Source: phase four, 2027-01-02, the notes of DK-F4.
