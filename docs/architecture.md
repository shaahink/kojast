# Kojast architecture

What is built, as of phase three (2026-12-30). Why it is so is in `docs/decisions.md`. The design of 2026-12-28, most of which is not built, is `reports/Design proposal 2026-12-28.md`; "the proposal" below means that file. Marks are those of `docs/lessons.md`.

## 1. What Kojast is

Instant filename search for Windows, Linux and macOS: Everything, on every OS, with an index you can trust.

The weight is on the last clause. The promise is a name search that is complete, current, and explicit about what it cannot see. People and AI agents need the same thing from it: an answer that states its own limits.

Goals, in priority order. When two conflict, the higher one wins.

1. **The index is complete and current, and says so when it is not**, down to the folder: denied, offline, excluded, not yet scanned.
2. **It works well without admin rights.** Plain mode is the main product, not a fallback.
3. **The same behaviour on all three systems**: one query syntax, one command line, one protocol.
4. **People and programs are both first-class users.** Launchers, editors, scripts and AI agents get small, honest, scoped answers.
5. **Speed and memory no worse than Everything.** Better is welcome and is not the point.

These are goals. What an answer can say today is in section 6.

## 2. Version one scope

- **Version one is a command-line tool and library for Linux and Windows, without admin rights.** Its first users are the owner and the owner's agents. A desktop window over the engine exists beside it (section 11).
- **Deferred until there is evidence for them:** macOS, the privileged helper and the elevated session, the MCP server, the Everything-IPC bridge.
- **Not in the first version:** content search, network mounts, in-process plugins, launcher features, fuzzy matching, and commands that change files.

## 3. The parts

Three crates. `kojast` is the product, a library and a program. `kojast-core` is the part of it that decides and touches nothing: the index, the search in it, the view and the live rules. It has no `unsafe`, no input or output, no threads, and no dependency on a system; `kojast` gives it what it needs, and other programs use `kojast` only. `xtask` holds the checks (`docs/verification.md`) and depends on neither: the oracle must share no code with what it judges.

The program has three commands:

- `kojast index` walks a folder once and saves the index to a file.
- `kojast watch` indexes a folder in memory, follows its changes and answers questions. This is the engine.
- `kojast search` asks a running engine, or searches a saved file.

The modules of `crates/kojast-core/src`:

| Module | Does |
|---|---|
| `entry.rs` | What the index knows of one path, and what is said of one that could not be read |
| `index.rs`, `index/` | **The one door to the entries:** the type `Index`. Nothing outside knows how they are kept: in the blocks. In shadow mode, a build for the checks, in the blocks and in a sorted map (`map.rs`, with the search that looks at every entry, and what `tidy` hides in it), which are compared after each change (`shadow.rs`); tests and timings can also hold the map alone. An entry without its folder, or with a name longer than a block, is a `Misfit`, which ends the engine (K74, K88); a name that cannot be one here never gets so far (section 5) |
| `question.rs` | How the text of a question is read: its terms, which of them are words, which ask for an ending or a kind, and what is refused by name because it is not built (`docs/matches.md`, "What a search matches"). What it read is `HowRead`, the field `read` of an answer |
| `kinds.rs` | The table of endings behind `audio:`, `zip:`, `doc:`, `exe:`, `image:` and `video:`; a test holds the list in `docs/matches.md` to it |
| `search.rs`, `words.rs` | What a search is for (`Wanted`), which names match, which of the words are looked for, how a search is stopped, and the trait `Threads`: who does its shares. Knows nothing of the protocol |
| `view.rs` | What a view hides, with the table of the rules |
| `live.rs` | The rules about what is newer than what, and the types of what a feed, a look and a listing can say. Data in, decisions out |
| `fault.rs` | The deliberate faults in those rules, all off |
| `problems.rs` | The lists of paths with problems: a tree whose nodes are shared with the snapshots, so a change copies some twenty of them and not the list (K146) |
| `exact_path.rs` | How a path is written in JSON without loss |
| `blocks.rs`, `blocks/` | **The compact index:** blocks of entries in path order, changed in place. The engine, `kojast index` and `kojast search --saved` hold their entries in it (section 10) |
| `keys.rs` | What is below a folder, in anything sorted by path |
| `model.rs` | Test support: the map as what the blocks are checked against. It stays when the map leaves the product (W26d) |

The modules of `crates/kojast/src`:

| Module | Does |
|---|---|
| `main.rs` | The command line: reads arguments, calls the library, prints |
| `walk.rs` | The walk of `kojast index`: 8 threads, no links followed, no changes followed |
| `store.rs` | The saved file: writing the index and reading it back. `SavedIndex` is what a walk gives and the file holds: the entries, the root, the time, and what could not be read |
| `watch.rs` | Puts an engine together: opens the feed, starts the threads, and joins the modules below |
| `engine.rs` | The loop that owns the index: takes messages, does the input and output that `live.rs` asks for, publishes snapshots |
| `snapshot.rs` | The snapshot last published with the count of what is not in it, under one lock; and the look at the root, under a second |
| `questions.rs` | Makes an answer from that snapshot, on the thread of whoever asks |
| `protocol.rs` | What an engine and a client say to each other, as types for both: the first line, the requests, the answers, how far they can be trusted, the errors; and how each becomes a line |
| `console.rs` | The conversation on the engine's own standard input and output |
| `lister.rs` | The threads that list folders for the engine. One that panics ends the engine with an error that names the folder |
| `feed.rs`, `feed/` | The change feed, one file per system: inotify on Linux, `ReadDirectoryChangesW` on Windows, "not built" elsewhere |
| `misleading.rs` | Which characters of a name could mislead a reader of a terminal, and JSON with those escaped |
| `answer.rs` | What was found together with how far it can be trusted, and the answer as text for people |
| `serve.rs` | What an engine does for other programs |
| `client.rs`, `client/` | The client's side of `serve.rs`, for any program: a client that is kept and connects for each question, a builder for the question, answers read by methods, and why there is none. `client/reach.rs` finds the engine and talks to it, on the thread that asks |
| `channel.rs`, `serve/` | What both sides need from the system: a pipe on Windows, a socket on Linux, "not built" elsewhere |
| `shadow.rs` | Shadow mode, in builds for `cargo xtask` only: has the engine hold both indexes and ends it when they differ (`docs/verification.md`, section 2) |
| `threads.rs` | Starting a thread that nobody waits for |
| `error.rs` | The library's one error type |
| `pool.rs` | A few threads of our own that do the shares of one search at a time: the second `Threads` (K75, K92, K93). It is here because the core starts no threads |

Who uses whom; `core` is `kojast-core`, which uses nothing of `kojast`. Each line uses only what stands in lines below it, so there is no circle:

```
main      uses watch, client, answer, walk, store
watch     uses serve, console, engine, questions, snapshot, lister, feed, protocol, channel, walk, threads, core
serve     uses client, questions, protocol, channel, threads
client    uses protocol, channel, walk, core
console   uses questions, protocol, threads
questions uses engine (its messages), snapshot, answer, protocol, pool, shadow, core
engine    uses snapshot, lister, feed, pool, shadow, walk, core
snapshot  uses protocol, core
shadow    uses protocol, pool, core
lister    uses walk, threads, core
answer    uses protocol, core
protocol  uses core
walk      uses core
feed      uses core
channel   uses serve/
store     uses core
pool      uses threads, core
```

In the core, `live` uses `index`, `index` uses `search` and `view`, and so does `blocks`; `keys` serves `live` and `index`. Left out: `error.rs` and `misleading.rs`, which use none of these. The library names no option of the command line: `main.rs` has those words and gives them to it.

`unsafe` is in two files, `feed/windows_calls.rs` and `serve/windows_calls.rs`, behind safe functions.

## 4. The engine's threads

**One thread owns the index.** It is the one that called `watch`. It alone applies changes, and it answers nothing. What has changed reaches it as messages through one channel, in the order they were sent:

| Thread | How many | Does |
|---|---|---|
| Owner | 1 | Applies events and listings, and publishes a snapshot when nothing waits for it, otherwise every 20 ms. Packs the index, a step at a time, when nothing waits for it |
| Feed reader | 1 | Waits for the system's next batch of changes and passes it on |
| Listers | up to 8, fewer on a smaller machine | List folders. At most 64 finished listings wait to be taken |
| Searchers | one fewer than listers | Do the shares of the searches together with the threads that ask, which wait for them (`pool.rs`) |
| Own input and output | 2; none with `--serve` at a terminal | One reads commands from standard input and makes the answers, one writes them to standard output |
| Clients | 8 with `--serve` | Each serves one other program at a time, with deadlines, and makes its answer |
| Complaints | 1 with `--serve` | Says on standard error what broke, once |

**Whoever asks makes the answer,** from the snapshot last published, so a question waits for no change and no change for a question. What keeps such an answer honest (`snapshot.rs`):

- A batch of the feed is counted as unapplied before it is sent to the owner. The count goes down only in the hold of the lock in which a snapshot that has the batch is stored, and an answer takes both in one hold (K65). So an answer about a snapshot that lacks a known change says `behind`.
- Before each answer the asking thread looks at the root, under a second lock that covers the look, the count and the message to the owner (K66). Nobody can see "no news" while another thread has the news and has not counted it.
- What is promised begins with the count: a question that looked at the root before news of a change came back from the system can still be answered `live` in the moment before the change is counted. A `live` answer holds as of the moment its state was read (`taken_at`), not the moment it arrives: up to 5 seconds can pass before its first byte is sent, and then as long as it takes to make and read the rows, of which the waiting for a client is 10 seconds at the most. A change that becomes known meanwhile is not in it. All its rows are of that one moment too.
- A large answer that had to wait for its turn (section 7) begins again when it has it: it looks at the root, reads the state and searches anew. So the wait, of up to 5 seconds, does not make it older. To read only the count again would not do: the change can be applied by then, and the rows found before lack it.
- A look that fails with an error that says nothing about the root is kept under the lock of the count, inside the hold of the look. From that moment every answer names the root in `unwatched_folders` with the system's reason, until a look succeeds. Each answer looks, so that is the next one after the cause has passed.
- The cause of such a failure, as a folder above the root that may not be entered, makes looks at names below the root fail too, and no event says that it has passed. So if anything can have been looked at since the last look at the root that succeeded, and something is named as a problem or still waits, the look that succeeds again counts as a touch of the root: the root is listed and what failed is asked for again. A folder whose watch failed for a reason that may pass is read again with all below it. One below the root that has no watch for good, because the system's watches have run out or its file system does not report every change, is left as it is, named. After each failure of a name, a listing or a watch the owner looks at the root itself, so it also finds a cause that has passed before anybody asked: if that look succeeds, what failed is asked for again, once for each failure (rule 7 of `live.rs`). What fails again then stands, named, until an event other than an edit is about it, or a look above it fails and succeeds again. So if a second outage falls exactly on that one new try, and is over before the look that follows it, what it hid stays named, and the answers `partial`. If an edit of a name makes the listing that is its new try skip it, and the look at it failed again, one more listing follows. If that one is skipped too, the name stays named: without that limit a program that goes on writing to a refused file would keep the index `behind`.
- `taken_at` is the last moment at which the index was live, kept when the first change after it is counted.

While changes wait to be applied, a search has the thread that asks and no other, so that the owner has processors left (K142). A panic or a failed share on the thread that asks ends the engine (K143), and so does a panic of the thread that reads the feed: nobody else would see changes.

## 5. Events are hints

An event is a reason to look at the disk, never a fact. What goes into the index is what is on the disk when the event is applied. The seven rules, among them that a folder is watched before it is listed and that a listing loses to any later event, name by name, are the opening comment of `crates/kojast-core/src/live.rs`, with the fact test for each platform behaviour they rely on. They are not copied here.

- **Lost events:** if a feed says that it lost some, the whole root is listed again. Old entries stay until the listings correct them, and the state is `behind` meanwhile.
- **Linux** needs one watch per folder. A folder that cannot be watched, as when the system's limit is reached, is named, and the state is `degraded`.
- **Windows** has one recursive watch on the root. It also reports names in folders this user cannot list; `live.rs` drops them.
- **Linux, a file system that does not report every change** (network folders, `fuse` that is no disk, `/proc` and its like; the list is `NOT_ALL_REPORTED` in `feed/linux.rs`): the folder where it begins is watched and listed like any other, and is named in `unwatched_folders` as "on another file system (kind)", so the answer is `partial` and the state `degraded`. What this computer changes there is seen on most kinds; on `9p`, which WSL uses for the drives of Windows, only what it changes directly in the mounted folder, and nothing if the root is a folder below that. What another computer does is not seen until the folder is listed again. What is below it is not named again. If the root is such a folder, its watch is tried every second, as for any root that is named; while it holds nothing is read again, and after a try that failed the root is named with that error and all is read again once the watch is back. A kind that is not on the list is taken for one that reports. On Windows nothing is marked yet.
- **Linux, what is mounted and unmounted** brings no event to any watch. So the thread that reads the feed also waits for a change of the table of mounts, `/proc/self/mountinfo`, and says it with an empty batch; the feed then compares the table with the last one and has each place read again, with all below it, where something else is mounted now. However often the table changes, it is read once for all that came before the reading, and what comes after its beginning is said again. The rename of a folder above a mount changes the table without a word. So the table is also read, once, before a state is shown for which no listing is awaited, if since the last reading the rename of a folder was heard, or of a file on which something is mounted (another mount namespace can do that; the new name is asked about with one `statx`), events were lost, or a folder got a watch that it did not have. A mounted **file** has a watch of its own, since that of its folder reports none of its changes; if it cannot be watched, or its kind does not report every change, its folder is named in `unwatched_folders`. A mount on the root or above it ends the engine if the root is another folder then. A table that cannot be read ends it too, and without `/proc` it does not start.
- **A renamed or moved folder** is read again with all below it.
- **A folder whose times or access changed** and that is still the same one is listed again by itself, and what could not be read below it is asked for again.
- **An error that is not a refusal**, as when too many files are open, removes nothing. The folder is asked for again up to three times, after 50, 250 and 1000 ms, then named: in `unwatched_folders` if something is known below it, which can be old from then on, else in `failed_entries`. An event about it or a touch above it asks for it once more, a loss in full, and one time the next listing that succeeds. The root is asked for again every second while it is given up, because nothing else can have it asked for. If the error is about the details of one name, what is known of it stays, it is named in `failed_entries`, and its folder is listed again once, a second later.
- **A name that cannot be one name on this system** (on Windows one with a colon or a backslash, which a disk written by another system can hold; anywhere a separator or a NUL), met in a listing, is named in `failed_entries`, and nothing under it is an entry or is listed. The path there has a stand-in: `?` and the character's number in place of each such character, `a?3Ab` for `a:b`; the reason gives the name as the disk does. `lister.rs` does this for a listing, for the engine and `kojast index` alike, before the name is joined to a path. An event about such a name has its folder listed again, which names it, or ends that when it is gone (`feed/windows.rs`; `a_name_that_is_not_one_here_and_comes_by_an_event_is_failed`). One with a backslash, `a\b`, looks like a path in an event: if there is no folder `a`, the nearest folder above it is listed (`a_name_with_a_backslash_that_comes_by_an_event_is_failed`); if there is one, a listing names it later, at the latest when a folder `a` that the feed remembers goes (`a_remembered_folder_hides_no_name_with_a_backslash`; X-W45-2).
- **A file that is made anew under its short name** on Windows is reported with the folders above it in capitals, `D\ALONGN~1` for one in `d`. The feed asks the disk which folder has that name, and then treats the record as any other. Where one of those folders is in one that heeds case, or the disk does not say, the record is taken as it came, and the file can be missed or taken for one in the folder of another case: issue 158. It is taken as it came too if the name leads nowhere any more and the record is not about a removal: what had the name has a record of its own, and a listing of the folder in its place could bring an old size of another file. A removal in capitals has every file of its folder asked and nothing read in depth, as what was made anew is no folder (`feed/windows.rs`, `with_its_folders`; `a_removal_in_capitals_has_no_folder_read_in_depth`, `all_files_are_asked_when_what_was_made_anew_loses_its_short_name`, `a_file_made_anew_that_has_left_has_its_folder_not_listed`, `a_file_saved_anew_through_a_short_path_is_not_lost`, `a_record_is_as_it_came_where_case_is_heeded_or_nobody_can_tell`).
- **If the root goes away,** or another folder has its place, the engine ends with an error. Any other error of the look at the root still ends an engine that is starting, at its first look, and ends nothing in one that runs: the root is named as unwatched until a look succeeds, and only the look is tried again. Nothing is listed when it does, unless something below the root may have failed too (section 4).
- **"Not found" below the root** is believed on Linux only if the root is there. A folder above it can be moved away and back, and no event says so. So the root is opened by its path and compared with the folder it was at the start, and the name, the folder or the watch is tried again through that. If the root is not there it is a failure like any other, whose look at the root ends the engine, or finds the root back and has it asked for again. The root is held open until the next publishing at the most, so one opening does for a tree that is removed. On Windows a folder above an open root cannot be moved, so there "not found" is believed. That is not always right: the root itself can be renamed away and back, and nothing reports it, so what changes in it meanwhile can be taken for removed, and the answers still say `complete` and `live` (#44). A network share that cannot be reached is not "not found".
- **A root that is named and asked for again** stays named with its old reason until it is listed.

What "the index matches the disk" means exactly is in `docs/matches.md`.

## 6. What an answer says

Every answer, live or saved, for people or as JSON, says how far it can be trusted. The types are in `protocol.rs`.

| Field | Values |
|---|---|
| `status` | `complete`: no reason applies; what that promises is the comment on `Trust::status` in `protocol.rs`. `partial`: something may be missing |
| `state` | `scanning`: the first scan is not over. `behind`: events or listings wait. `degraded`: some folders are not watched. `live`: nothing waits. `saved`: from a file, followed by nobody |
| `reasons` | `scanning`, `behind`, `degraded`, `denied` (folders that may not be listed), `failed` (entries whose details could not be read, and folders that could not be listed for another reason and have nothing known below them). Empty exactly when the status is `complete` |
| `pending` | Folders and batches of events that wait |
| `refused_folders`, `failed_entries`, `unwatched_folders` | A count, and the first 10 paths with the system's reason; `--problems N` changes the 10 |
| `taken_at`, `age_seconds` | The last moment at which the index is known to have been right |
| `total`, `truncated`, `limit` | All matches; whether rows were left out; the limit, 100 unless the request names one, 0 for all |
| `view`, `hidden` | The view applied and how many matches it hid. `all` hides nothing. `tidy` hides what tools make: `.git`, `node_modules`, build output, caches (the table is in `view.rs`) |
| `read` | How the engine read the text, since protocol 2: an object with a part for each thing the text named, and none for what it did not name. So far it has six parts. `below` is the folder that was named, as it was typed but with the system's separator and none at its end, and for the root the root as it was given. `words` is every word in lower case, the longest first, counted in bytes of UTF-8, none twice, also one that stands within another. Each stands in the name of every row, so a client marks names by it and takes no text apart. `endings` are those that `ext:` or a kind such as `audio:` asked for, in order and without their dot: every row is a file with one of them. `name_ends` is what `*.rs` asked for, `.rs` with its dot: every row ends so, a folder too. `kind` is `file` or `folder`, if the text has `file:` or `folder:`. `nothing_fits` is `true` if the terms exclude each other, as in `folder: ext:rs`, and else it is not there: no entry of any index can match. Beside it a part is left out only when its own terms exclude each other; every other part says what was read. An empty text gives `{}`. It stands before `results`. `kojast search` prints it after the rows, as `read as: "readme" "e" files ending in ".md" below /srv/dir`, and passes it on with `--json` |

A cut answer can be `complete`: the index has the other rows. The order is by path or by size. What a query matches, and how its text is read, is in `docs/matches.md`: one parser in the core reads it for every client (`question.rs`). A text that holds something that is not built (a sign, a word with a colon such as `size:`, a part of a path, a second folder, a built form that is typed otherwise) is refused by name with the `code` `unsupported` and is never looked for as letters; in quotes it is. A folder is found among the entries by its name, and then only the blocks that hold what is below it are looked at (`blocks/below.rs`). A single ending is looked for among all names as a word is, and only the names that have it are compared at their end; several are compared with the names that the words and the kind left (`keep_endings` in `blocks/block.rs`). The folder is compared with the root as it was given and as the system resolves it, and a saved index knows only the root as it was given. A search with more than 64 words, or one that took 5 seconds before the first byte of its answer, has an error line and no answer (K69, K70). An answer is whole only with the end of its line.

## 7. How another program asks

- **Over standard input:** a program that starts `kojast watch --root DIR` writes a line and reads a line of JSON. The engine ends with its input.
- **Over a channel:** with `kojast watch --root DIR --serve` other programs of the same user can ask, and the engine runs until it is stopped. `kojast search` and `kojast status` are such clients.

The channel is a named pipe on Windows and a Unix socket on Linux, which only the user who started the engine can open. There is no network port. One engine serves one root; a second for the same root is refused. Engines are found through a file per root in a folder of the user's own. One connection carries one question. The engine's first line has the root, the version of the program and the version of the protocol, 2 (`docs/versions.md`); its file and the answer to `status` have both versions too.

Requests, one line each: `status`; `search TEXT`; `{"search":TEXT}` with any of `limit`, `view`, `sort` and `problems`; `{"status":true}` with `problems`. An unknown field is an error. The comment on `watch` in `watch.rs` is the reference for the lines, and `protocol.rs` for the fields; the reasons, the deadlines and the bounds are in `reports/Design note, asking the running engine.md`. The answer to `status` names the engine itself too: the number of its process (`process`), when its first scan began (`scan_began`, in seconds since 1970 UTC) and how long it took until the first state with everything listed (`scan_ms`, in milliseconds; absent while the scan runs). `kojast status` prints the three, and an engine from before they were added says none of them.

**From Rust a program asks through the library's client** (`client.rs`), and writes and reads no line itself; `kojast search` and `kojast status` do. What it asks for beside a typed text, endings or a kind, it gives to the `Question` by a method (`endings`, `only`), which puts the term before the text: behind it, a quotation mark left open would swallow the term. A `Client` is kept and holds no connection: each question makes its own. A `Question` is made by a builder, and what the library gives out cannot be built field by field or matched in full, so a program still compiles when a question or an answer says more (`crates/kojast/tests/closed.md`). What comes back has the engine's first line, the engine's own line of the answer, which `--json` prints unchanged, and the answer read by methods when it is asked for. Why there is no answer is one of: no engine (with the roots that are served), several engines and no root named, an error of the engine with its `code`, the deadline, or what else went wrong. **"No engine" is said only when it is known.** If no root is named and the only engine found still starts (it holds its file and has not filled it), the client waits for it until the deadline, and that is told as the deadline; beside an engine that has said its root, such a file is waited for 2 seconds at the most and is named as passed over. If Windows cannot reach the share that the folder of the engines is on (its errors 53 and 67, which the standard library calls "not found"), the client says that it cannot reach the folder. If no root is named and no engine is found that can be asked, but one of another version, or a file that is not understood or cannot be opened, then that reason is the answer, as something that went wrong (exit code 1 of `kojast search` and `kojast status`; 3 is for "no engine" alone).

**Each question has one deadline for all that it waits for from an engine,** and nothing is left behind when it passes. It may be of any length; one over 49 days is taken as 49 days, since Windows ends a single wait on a pipe after 49.7. The client starts no thread: it finds the engine, connects, reads the first line, sends and reads on the thread that asks, and every wait for the engine ends by the system's own call, on a pipe opened for overlapped use on Windows and on a socket that never waits on Linux (`client/reach.rs`, `serve/`). **Two waits the deadline does not end: a question to the disk about the root, and one about the folder of the engines.** Only a root written as it is on the disk, which is how an engine's file names it (`resolved`; on Windows that is the `\\?\` form, which a person seldom types), is found by that text, and the disk is not asked. Any other root is resolved first, also one written as the engine's user wrote it: such words may go through a link, and an engine answers for the folder it resolved, not for where a link leads today. The folder of the engines is asked whether it is there, listed, and its files are opened; a user's own is on the machine itself, but a program that uses the library may name any. Each of the two takes as long as the system lets it: for a root on a share that does not answer, 21 s with a deadline of 0, and the same for the folder on such a share with a deadline of 1 s [measured, Windows, one machine, by the reader of W39]. Only a thread could give up earlier, and none is started. An engine that takes over a place has the same gap in its 5 seconds (`serve.rs`, `claim`). **A line without its end is never given out:** if the deadline passes while the engine still writes, the part that came is dropped, the connection is closed and the program is told that the time ran out; if the engine ends the connection first, that it ended too early. So no rows can come of a part of an answer.

**An error** is a line with the field `error`, words for people. Four of them also have the field `code`, for programs, which stays when the words change; a client that knows no codes still reads an error. `kojast search --json` and `kojast status --json` pass such an error on: one line of JSON on the error output, `{"error":WORDS,"code":CODE}`, before the line in words, and nothing on the output. It is not always the first line there: a line `kojast: passed over: ...` for each engine that could not be asked comes before it, so a program takes the line that begins with `{`. A code that the program does not know is left out of that line, as the library gives none out (`Refused::line`).

| `code` | Means |
|---|---|
| `too_large` | The answer is over the bound, 32 MB over the channel. Asked again it is the same: ask for less |
| `unsupported` | The text holds something that this engine has not built, and the words name it: a sign, a word with a colon, a part of a path, a second folder, or a built form that is typed otherwise (`ext:`, `folder:src`), and then what to write (`docs/matches.md`). Asked again it is the same. In quotes its letters are looked for, but for a folder. A search of a saved index refuses the same texts with the same words, and has no code to give |
| `not_in_index` | The text names a folder, and the index has no folder of that name below its root. The line has two fields more, `state` and `status`, with the words they have in an answer. Whether the folder is on the disk is not known. Asking again can help while the `status` is `partial`: during the first scan, or beside a folder that was refused, it can be there and not be listed. A search of a saved index gives the same error, with the `state` `saved`; its `status` is that of the walk the index was saved from, and with `--json` it is the one error of a saved index that is a line of JSON |
| `busy` | The answer waited for other large ones, however short the wait, and the 5 seconds a search may take ran out, before its turn came or after. Asking again can help, but not if it takes 5 seconds by itself: a program asks again a few times at the most, and then for less |

**A large answer,** over 256 KB, is counted before it is sent. Every row takes at least 48 bytes, so for a very large one the count of the matches is enough and not one row is made; otherwise the bytes are counted without being kept. Only the engine's own output has no bound, so there nothing is counted. The search, the order by size and the count are done for one large answer at a time, for all clients and the engine's own input together, and the wait counts into the 5 seconds; who asks first is served first. **Then the rows are sent as they are made,** through one buffer of 256 KB, and nothing can be refused any more: an answer that fails now, or whose client took more than 10 seconds to read, ends without the end of its line. By then the turn is given back, so a slow reader holds up nobody. As many are sent at once as there are places for clients, 8, and one on the engine's own output. Each holds its buffer, the state of the index it was asked of, and by size 16 bytes for each row. One asked for with `problems` 0 also holds the whole lists of problems until it is sent: eight slow readers of a list that makes 24.5 MB of answer held 323 MB (X196). A program that started the engine and does not read its output has no deadline and holds these until it reads or ends. Each large answer has a thread of its own, because on Linux the memory a thread has used stays with it (`questions.rs`, `Turns`; `protocol.rs`, `send_line`).

## 8. The saved file

`kojast index` writes one JSON file with a format number, all entries and all problems, and replaces the old one by a rename: one step on Linux, while on Windows whoever reads it at that moment can get an error, never half a file. There is one per user, in the system's cache folder, unless `--index-file` names another; indexing a second root replaces the first. On Linux only the user can read it. A file of another format or one that cannot be read as JSON is an error. The engine neither reads nor writes it.

## 9. What it costs today

A plain walk of the system drive without admin rights takes a median of 21.5 s, five runs, none known to be cold; 105 folders refused [measured, `reports/Research before the build, 2026-12.md` 5d]. The engine's figures are in `bench/RESULTS.md`.

## 10. The compact index

The design is `reports/Design note, the blocks in the product.md` (`docs/decisions.md`, K31, K60 to K83), and its words are:

The index is a list of blocks in path order, each with some hundred entries in columns. An entry has a depth and no parent: its parent is the nearest entry before it that is one less deep, so all below a folder is one run. A change rewrites one block. A search goes over the names, side by side in lower case; a path is built only for a row that is sent. A copy of the list is a snapshot, which questions read while changes go on. Nothing outside the module `index` of `kojast-core` knows how entries are kept.

- **The engine answers from the blocks,** and a saved file, whose format has not changed, is read into them.
- **During the first scan** each listing is one change of the blocks. When every folder was listed once, or could not be, the depths of all entries are checked, and only then is the scan over: a wrong depth is a wrong path, so it is an error that ends the engine, and no answer has said `complete` by then (`live.rs`, `see_if_scanned`; K125).
- **Packing:** when the owner has nothing else to do, it asks whether the index is loose: it holds more than 1.3 times what it would if packed, or was changed as often as it has entries (K61). Then it writes 32 blocks anew, takes what has come meanwhile, and goes on when it is idle again. A question waits for none of it. An engine that is never idle is not packed; that costs memory, never a right answer (K124).
- **Not built yet:** answers written as they are made, so an answer for all rows is still made whole in memory (W26d2).

The blocks are checked against the map in the tests of the core and, in shadow mode, in the running engine (`docs/verification.md`, section 2).

## 11. The desktop window

`desktop/` holds a native window over the engine, a workspace of its own that depends on the library and that the product's gate does not build. It is a client: it holds no index and decides no match.

- **It asks like any other program** (section 7): an engine that already serves the folder, over the channel, or else one that it starts itself, which serves too and is asked the same way (`kojast::Client`). That one goes on without the window, unless it was started with `--connect own` or by a script without settings: then the window ends it.
- **One thread talks to the engine** and the window never waits for it. A new answer replaces the list whole; more rows are the same question with a larger limit.
- **What the window does itself, it says:** the orders the engine lacks, only over every match; the length of the first scan, memory and timings, measured from outside.
- **It asks `status` at a pace** that follows the state and how much of the window is seen, and draws nothing while nothing changes.
- **Drawn on the processor** (`egui`, `egui_cpu`), without a graphics driver, web view or local server.

What it shows, its keys and what it lacks from the engine: `desktop/README.md`. Its decisions: K150 to K159.

## 12. Not built, kept as proposal

Sketches, not commitments. The section is that of the proposal.

- The privileged helper and the elevated session (3, 4)
- The unprivileged change journal, for catching up after downtime (4)
- The timed walk of folders that are not watched (4)
- macOS: it compiles; the walk and the search of a saved file run on CI, the feed and the channel do not exist (4)
- The seven crates (5)
- The `Source` trait and its events, and a source chosen by volume (6)
- Base, delta and merge: replaced, see section 10 (7)
- Folder totals (7)
- A log of changes, and `changes` (7, 9)
- `why`, and the index checking itself against the disk (8)
- An offline root that keeps its entries (6, 13)
- The continuation token, scopes for clients, `aggregate`, `subscribe`, `health` (9)
- The MCP server (9)
- The Everything bridge (3, 12, 15)

To be built, by K252: a search by ending, by size and by date, and in order of name and time. The search below a folder is built (section 6).
