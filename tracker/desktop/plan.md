# The desktop window beside Everything 1.5: the plan

Written on 2027-01-01, on `phase-4` at `d5b3433`. **A plan: nothing in it is built.** A reviewer read it twice before any code was written (pull request 138: "sound after these changes", then "start"); this is the plan with those changes, the owner's answers and the owner's word on chunks taken in.

**What was asked.** The window uses the engine of this phase. Everything's features as a desktop program and as a search are set beside Kojast, and those that our engine can carry are planned and built. The model is Everything 1.5, the latest. When it is done the owner can start to use Kojast in place of Everything for part of the day. The code is arranged by a pattern that is common in Rust, with no class that does everything.

**The owner's word, as the orchestrator passed it on, on 2027-01-01:**

1. **The engine's search forms are built too** (below a folder, endings, size and time, orders by name and time). They are tasks of their own under the phase's rules, and their code starts when W26d2 has landed, since both change `protocol.rs`, `questions.rs` and `blocks/search.rs`.
2. **R16 is met:** no search form is built before the owner has read the design. That design is the note N1, `reports/Design note, what a question can say.md`, written with this plan. The owner read its essentials on 2027-01-01, and it is built as written.
3. **Building starts after the review, without waiting for him.** So the first tasks are written to be started as they stand.
4. **The engine stays apart from the window.** It is for the command line, the window, and perhaps an MCP server later. Every form is a feature of the engine for any client; nothing of the window leaks into the engine, and the window decides nothing of the engine's. Section 5, "The boundary", has this as rules, each with a check that can fail.
5. **See it working first, then one round of optimising, and no slop.** The builder of this plan builds the engine's forms too, as product code: test first, the first rule without exception, the lints, the hosted gate, a second reader. What is left out for now is the long measuring. Each form is built the way E1 found fast, with a cheap counting test, and one task at the end measures them all (section 6).
6. **Six chunks, not a pull request for each task.** One agent builds a whole chunk and hands in one pull request, with one hosted gate and one second reader; the tasks are the checklist inside it, one commit each, and each chunk is built by a fresh agent from this plan alone. Quality is not to drop (section 7).
7. **The owner's answers** to the questions of the first draft are in section 9, and each is in its task.

**Marks** are those of the ledger: [measured], [code], [claimed], [estimate]. What is said of Everything 1.5 is [claimed] from voidtools' pages, fetched on 2027-01-01 and listed at the end, unless a row says measured.

**Read with it:** the note N1 (above); `desktop/README.md`; `tracker/found-not-built.md` (the ids F1 to F47); `spikes/query/README.md` (E1); `tracker/phase-4/plan.md`, section 9 (Gate S).

## 1. Where the window stands

The window was built at the close of phase three (`ad59ba8`) and touched once since, for the version number (`8784225`). **Nobody has built or tested it against `phase-4` since:** the product's gate does not build `desktop/`, and no workflow does [code: `.github/workflows/`]. Whether it still compiles against today's `kojast` crate is not known. Task DK1a finds out, first of all.

**What the engine offers today and the window does not use:**

| The engine has | Since | The window today |
|---|---|---|
| A `code` on two errors, `too_large` and `busy` (`docs/architecture.md`, section 7) | W26d1 | Reads the words "the answer would be larger than" (`is_too_large` in `answers.rs`), and the comment there says the protocol has only the words. `busy` is not told apart: it is shown as a search the engine refused, and is not asked again |
| Its version in the first line, in its file and in `status` | V1, V1-2 | Reads neither; shows no version. `docs/versions.md` names this as not built |
| `--serve` together with its own input: one engine that a program asks over a pipe of its own, that others can ask too, and that goes on when its input ends | phase three | Starts its own engine without `--serve`, so that engine ends with the window and nobody else can ask it |
| The roots that engines already serve (`NotAnswered::WhichRoot`, `NoEngine { served }`) | phase three | Asks for a folder to be typed |
| The root as the system resolves it (`resolved` in the first line) | phase three | Not read |

**The thirteen wants of `desktop/README.md`:** one is met, one half, eleven are open.

| Wanted | State on `phase-4` | Where it goes in this plan |
|---|---|---|
| The engine's own time for an answer | open | not planned: diagnostics |
| The length and the start of the first scan in `status` | open | DK-E6 |
| The engine's process id or memory in `status` | **half:** the version is there, the id and the memory are not | DK1a shows the version; DK-E6 the id |
| An offset or a continuation for a search | open; measured and dropped as designed (F23) | stays "the same question with a larger limit" |
| Orders by name and by time, and both directions | open; measured, "build it" (F21) | DK-E4, then DK26 |
| Matching the path, wildcards, regular expressions, "or" and "not" | open; the experiments EX2 and EX3 have not run; regular expressions wait (O4) | `*.ending` and a folder's path in DK-E2b and DK-E3; the rest after its experiment (the owner's answer 8) |
| Filters by ending, size, date and kind; below one folder | open; measured, "build it" (F12 to F20) | DK-E2b, DK-E3, DK-E5 |
| More than one root in one engine | open; needs another structure (F44) | not planned; DK24 gives one root at a time |
| The words of a query, or the matched ranges | open | DK-E2a (the answer says how it read the text), then DK25 |
| A kind of refusal that a program can read | **met** by W26d1; the window is stale | DK1a |
| The count of what a scan will find | open; the engine does not know it | not planned |
| A typed client in the library | open: W39 is task 24 of the phase | W39 is pulled before the forms and made wider (section 6); DK27 is the window's half |
| Serving a saved index | open: N2, and EX2 has not run | not planned |

**Stale or wrong in the window against today's engine:**

- `answers.rs`: `is_too_large` and its comment (above); the head comment names W39 as a task of phase three.
- `desktop/README.md`: the row on refusals; the line counts of the modules.
- `link.rs`: the comment on `PATIENCE` gives the engine's deadlines as they were before W26d1. To be checked against `questions.rs` when DK1a builds.
- A served engine is asked through `kojast::ask`, which makes a connection for each question and can leave a thread waiting after a deadline [code: the comment on `ask`: "for programs that end soon"]. A window that stays for weeks is not such a program. W39's client is the repair; until then it is a risk (section 8).
- `worker.rs` writes the line that asks for the status by hand, and no command of the command line asks for the status: what the window asks there, nothing else can (section 5, B5).
- The window has never been linked or run on Linux, and nobody has opened a file from it by hand (`tracker/phase-3/desktop.md`, "Not done").
- **In flight:** W26d2 keeps the bytes of an answer, so the window needs no change for it. W42a may change what `ask` accepts; the window follows through the library.

## 2. Everything 1.5 beside Kojast

Everything 1.5 is build 1.5.0.1427b of 22 December 2026, a beta; the stable line is 1.4.1.1032.

**The kinds:** **(a)** Kojast has it. **(b)** The window can do it with the engine as it is on `phase-4`. **(c)** It needs a named addition to the engine or the protocol. **(d)** Nothing to do with our engine, or not wanted. "Not planned" with (b) or (c) means it could be done and is left out, with the reason in section 8.

### The search

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Words, all must be in the name | a space is "and" | the same, any order, 64 words at most (F2) | (a) | | |
| A phrase | `"tax 2026"` | the same (F3) | (a) | | |
| Case is ignored | yes | yes, letter by letter | (a) | | |
| Search as one types | yes | yes: 9 ms from key to screen on 2.8 million entries [measured, `tracker/phase-3/desktop.md`] | (a) | | |
| Leave out what tools make | none; exclude lists by hand | `Tidy`, which counts what it hides (F10) | (a) | | |
| Below one folder | `C:\dir\ words` | no | (c) | F12, F22: 0.02 to 0.65 / 0.03 to 3.06 ms, limit 10 / 20 [measured] | DK-E2b |
| That folder typed in another case | yes | no | (c) | F14: up to 0.1 ms more [measured] | DK-E2b |
| Below several folders | `<"C:\a\" \| "C:\b\"> e` | no | (c) | F13: 0.43 / 0.65 ms [measured]; needs "or" to be written | after EX2 |
| A word of the path anywhere | a term with `\`; `path:`; Match Path | no: names only | (c) | F25: not measured; limit 20 / 40 | after EX2 |
| One ending, several endings | `ext:rs`, `ext:mp3;flac`; also `ext:mp*`, and `ext:` alone for no ending | no | (c) | F15: 0.88 / 2.62 ms; F16: 2.27 / 9.30 ms; limit 10 / 20 [measured] | DK-E3 |
| A name that ends so | `*.rs` (a wildcard must match the whole name) | no | (c) | F15's way: the ending as a word, then a check | DK-E3 |
| Other wildcards | `*`, `?`; in 1.5 `*` stops at `\`, `**` does not | no | (c) | F27: not measured | after EX3 |
| Kinds of file by name | `audio:` `zip:` `doc:` `exe:` `image:` `video:` | no | (c) | tables of endings on F16 | DK-E3 |
| Only folders, only files | `folder:`, `file:` | no | (c) | F17: 0.48 / 1.36 ms [measured] | DK-E3 |
| By size | `size:>100mb`, `size:1mb..10mb`, `size:huge` | no | (c) | F18: 0.68 / 2.26 ms [measured]; a range was not tried | DK-E5 |
| By time of change | `dm:today`, `dm:7days`, `dm:2026-12`, ranges | no | (c) | F19: 0.64 / 1.79 ms [measured]; whose midnight: the note N1 | DK-E5 |
| A filter on top of a word | yes | no | (c) | F20: 0.2 to 0.4 / 0.6 to 1.6 ms more [measured] | DK-E3, DK-E5 |
| "Or", "not", groups | `a \| b`, `!a`, `< >`; "or" binds tighter | no | (c) | F24: not measured; limit 20 / 40 | after EX2 |
| Match case; whole words; whole name; begins with | `case:` `ww:` `wfn:` `startwith:`; the menu's switches; `prefix:` `suffix:` in 1.5 | no | (c) | F30, F34, F35: the data is held, nothing is measured | not planned: an experiment first |
| `e` also finds `é` | yes, with Match Diacritics off | no: accents count | (c) | F29: not measured | after E6 |
| Regular expressions | `regex:`, PCRE | no | (c) | F43; waits by the owner's word (O4) | not planned |
| By time of making or last use; by attributes | `dc:` `da:` `attrib:` | no | (c) | F38, F39: bytes more for each entry, and the must of 80 is missed already | not planned |
| Depth, length of a name, empty folders, children | `depth:` `len:` `empty:` `child:` | no | (c) | F31 to F33: held, not measured | not planned |
| Duplicates | `dupe:`, `distinct:`, from a column's title in 1.5 | no | (c) | F41: another structure | not planned |
| The order typed into the search | `sort:size-ascending` | no | (c) | with the orders | DK-E4 |
| How many rows | `count:20` | a limit in the request (F4) | (a) | | |
| Contents of files; properties of songs and pictures; checksums | `content:`, about 100 properties | no | (d) | files must be opened (F42, F47) | |
| Switches, columns and commands typed into the search box | `columns:`, `/export`, `about:keys` | no | (d) | | |
| Pinyin, soundex, a preprocessor, `/define` | 1.5 | no | (d) | a named search is a filter (DK20) | |

### Orders and columns

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Name, path, size, time of change as columns | yes | yes | (a) | | |
| A click on a title orders, a second turns it | yes | yes; by path and by largest the engine orders; the others the window arranges, and only when it holds every match, at most 100,000 (K154) | (a) | | |
| Any order for any number of matches | "fast sorts" kept for name, path, size, time | no | (c) | F21: `e` by name 4.30 / 11.82 ms, by time 2.31 / 8.78 ms, first 100 rows, limit 10 / 20 [measured]; the other direction is F37, and more than 100 rows, not measured | DK-E4, DK26 |
| Every match in order, to scroll through millions | yes | rows come as one scrolls, up to 100,000 | (c) | F23: 165 / 804 ms by name [measured], dropped as designed | not planned |
| A second order, natural order of numbers, folders first | Shift+click; options | no | (c) | not measured | not planned |
| The ending as a column | yes | no | (b) | read from the name | DK16 |
| Columns shown, hidden, made wider, put in order, and kept | yes | the line between name and folder can be dragged; nothing is kept | (b) | settings | DK6, DK16 |
| Keys for the orders | Ctrl+1 to Ctrl+9 | no | (b) | the table of keys | DK13 |
| Type as the system names it; time of making and last use; attributes | columns | no | (c) | F38, F39; the type is a call to the shell for each row | not planned |
| Run count and date run as columns and orders | yes | no | (c) | the engine would have to hold the counts | not planned |
| Any property as a column; columns with a formula | 1.5 | no | (d) | | |
| Thumbnails | three sizes | no | (d) | decoders for pictures in the window's process | |

### The list of results

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Open; show in its folder | Enter, double click; Ctrl+Enter | the same | (a) | never done by a hand yet | checked in DK12 |
| Enter in the search box | acts on a row without one being picked | does nothing until a row is picked | (b) | Enter with no row picked opens the first, and the window goes away | DK8 |
| The row opened most often is taken first | run history: a count of what was opened from it | no | (b) | the window counts what was opened through it, 2,000 paths at most | DK18 |
| A double click on the folder's column opens the folder | yes | opens the file | (b) | | DK15 |
| Copy the whole path | Ctrl+Shift+C | Ctrl+C; the name on Ctrl+Shift+C | (a) | the keys as Everything has them (the owner's answer 5) | DK13 |
| Copy the file itself, to paste in the file manager | Ctrl+C | no | (b) | the clipboard's list of files, a system call | DK15 |
| Cut, paste, copy to, move to | yes | no | (b) | | not planned |
| Several rows picked | Shift, Ctrl, Ctrl+A, Space | one row | (b) | the model holds a set | DK14 |
| The matched text is marked | yes, in every column in 1.5 | in the name, worked out by the window from the engine's written rules | (a) | from the engine's own reading | DK25 |
| The picked row stays when the list is renewed | the selection is cleared on a new search | kept by its path | (a) | | |
| Properties | Alt+Enter | no | (b) | one call to the shell | DK15 |
| Open with | in the menu | no | (b) | one call to the shell | DK15 |
| A menu on the right button | the file manager's own, with other programs' additions | five items of its own | (a) | more items of its own | DK15 |
| The file manager's own menu | yes | no | (b) | loads other programs' code into the window | not planned |
| Rename | F2; many at once; a renamer in 1.5 | no | (b) | one at a time (the owner's answer 1) | DK17 |
| Delete | Del to the bin, Shift+Del for good | no | (b) | to the bin only, never for good | DK17 |
| Undo of what was done to files | Ctrl+Z in 1.5 | no | (b) | the bin is the undo | not planned |
| Drag a row into another program | yes | no | (b) | objects of the system's own kind, written by hand or a large crate | not planned |
| Jump to a name by typing in the list | yes | no | (d) | the keyboard is always the search box's, by design | |
| The bar at the bottom: how many; the size of what is picked | yes | how many; the state of the index | (b) | a sum over the picked rows | DK14 |
| Copy the paths of the picked rows as text | Ctrl+Shift+C | one row | (b) | | DK14 |

### What one keeps: bookmarks, filters, history

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Bookmarks: a search with its order and view | Ctrl+D; a sidebar in 1.5 | no | (b) | settings | DK19 |
| A bar of filters, each with a short word and a key | yes; several at once in 1.5 | `All` and `Tidy` | (b) | the bar and one's own filters; the built-in ones need DK-E3 and DK-E5 | DK20 |
| Search history | off by default; Alt+Down; back and forward | no | (b) | a bounded list in a file of its own | DK18 |
| The text completes itself from the history | 1.5 | no | (b) | | not planned |
| What the window shows when it comes up | "Home": last or fixed | an empty box | (b) | settings | DK8 |
| A form to build a search; a menu of functions | Advanced Search | a page of help | (b) | | not planned |
| Tabs, several windows, sessions | 1.5 | one window | (b) | each holds rows | not planned |
| Find in the results | Ctrl+F in 1.5 | no | (b) | | not planned |
| A tree of folders beside the list | 1.5 | no | (c) | a scope (DK-E2b); "search below this folder" in the menu gives the use | DK25 |
| A preview beside the list | Alt+P: pictures, documents, sound | no | (d) | decoders and other programs' code in the window's process | |

### The index, and what is shown of it

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Live changes without rights | yes, 0.37 to 0.91 s [measured] | 0.02 to 0.05 s [measured] (F7) | (a) | | |
| Whether the index is whole and current | not said: after a restart it shows an old index as current [measured, X131] | `complete` or `partial`, five states, reasons, the folders it cannot read by name (F11) | (a) | | |
| Progress of the first listing | a bar | entries and entries a second | (a) | a share needs a count the engine does not have | |
| Memory and processor of the program | not shown | both processes, with their most | (a) | for an engine found serving: its id, which `kojast status` prints too | DK-E6 |
| Start from a saved index | 0.7 s for the whole drive, old and not saying so [measured] | scans at each start, 18.5 s [measured] | (c) | F26: EX2 (E4) has not run | after N2 |
| Read the index again now | Rescan, Force Rebuild | F5 asks again; losses are recovered by the engine | (b) | "start the engine again" in the panel; an engine that ended is started again | DK7 |
| A list of what changed | Index Journal in 1.5; `rc:` | no | (c) | a log of changes (`docs/architecture.md`, section 12) | not planned |
| Leave folders out | exclude lists; omissions in 1.5 | `Tidy` only | (c) | a list for the engine | not planned |
| What a folder holds | folder sizes | no | (c) | F36, F40 | not planned |
| Several drives in one list | every fixed volume | one engine, one root | (c) | F44: another structure | not planned |
| Another root | | started again with another folder | (b) | a list of roots, one at a time | DK24 |
| Drives that are unplugged keep their entries | yes | no | (c) | F45 | not planned |
| The file system's own table and journal | with its service or rights | no | (d) | needs rights (F46) | |
| Network drives, phones, lists of files | 1.5 | no | (d) | | |

### Being there all day

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Stays when its window is closed | "Run in background", a tray icon; Esc closes the window | closing ends the window and its engine | (b) | hide in place of close; a tray icon; Esc puts the window away | DK8 |
| The engine goes on while no window is open | one process | only an engine somebody else started with `--serve` | (b) | the window starts its engine with `--serve`, and keeps a record of what it started | DK7 |
| A key from anywhere | show, toggle, new window | no | (b) | one system call and a thread | DK9 |
| There after sign-in | "Start on system startup", to the tray | no | (b) | one value in the user's own part of the registry; a file on Linux | DK11 |
| One instance; a second start shows the first and hands it its arguments | yes | each start is another window and, for another root, another engine | (b) | | DK10 |
| "Search here" on a folder, from the file manager's menu | "Search Everything..." | no | (c) | a scope (DK-E2b); one value in the user's own part of the registry, which starts the window with `--search` | DK25 |
| A link that starts a search | `es:` | no | (b) | | not planned |
| What it had is there again | settings, the last search if wanted | nothing is kept | (b) | a settings file | DK6 |
| A service, or running with rights | to read the file system's table as a plain user | none, by design | (d) | | |

### Options, look, export

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Dark and light | follows the system, or forced | follows the system, never pictured in light | (a) | forced, and pictured | DK22 |
| Size of text | Ctrl+=, Ctrl+-, Ctrl+0 | fixed | (b) | | DK22 |
| Keys can be changed | Options, Keyboard; exit is Ctrl+Shift+Q | fixed | (b) | the table of keys read from the settings | DK13 |
| A page of options | over twenty pages | none | (b) | one page, the few that matter each day | DK23 |
| Export the list | CSV, TXT, EFU; in 1.5 also TSV, JSON, HTML, M3U | `kojast search --json` at the command line | (b) | CSV, TSV, TXT, JSON from the window | DK21 |
| Colours by kind of file, fonts, rows in two colours | options | fixed | (b) | | not planned |
| Always on top, full screen | yes | no | (b) | | DK22 |
| Servers over HTTP and FTP, Everything Server, plugins, its SDK | 1.5: plugins | a pipe or socket for the same user (F8) | (d) | | |

**The counts:** 103 rows. (a) 18: Kojast has it. (b) 41: 31 with a task of the window, 10 not planned. (c) 33: 13 with a task of this plan, 6 that wait for an experiment or for the note N2, 14 not planned. (d) 11.

## 3. What "in place of Everything, each day" means

A day: the owner signs in and does not start anything. At some moment a file is wanted. A key brings the window up, the name is typed, Enter opens the file, the window goes away. That happens some dozens of times. Nothing else of Kojast is seen, and in the evening its memory is what it was in the morning.

**Without these the owner is back with Everything within a day:**

| # | What | Delivered by |
|---|---|---|
| 1 | It is there after sign-in, with nothing to start | DK11 |
| 2 | A key from anywhere brings it up, the search box has the keyboard, and the last text is selected so that typing replaces it | DK9, DK8 |
| 3 | The whole drive is searched, and the folder is remembered | DK6; the engine as it is |
| 4 | Enter opens the first row and the window goes away. Esc puts it away in one press | DK8 |
| 5 | Closing the window ends nothing, and the next time it is up at once with a live index. An engine that ended is started again. Quit ends both | DK8, DK7 |
| 6 | One Kojast, however often it is started | DK10 |
| 7 | Memory stays flat, for the window and the engine, and is shown | DK12; the panel as it is |
| 8 | It says when it cannot do what was typed, so that Everything is opened on purpose and not after a wrong answer | as today, and by the engine itself from DK-E2a |

**Milestone 1, "there all day",** is chunk 2: tasks DK6 to DK12, on top of the clean-up. It needs nothing new from the engine. After it Kojast finds a file by words of its name on the whole drive and opens it, all day, from a key.

**What milestone 1 does not give,** and what the owner will still open Everything for: `c:\code *.cs`, endings, sizes and dates, an order by date over a whole drive, "not". The first four come with the engine's forms (chunks 3 and 4), usable from the command line when chunk 4 lands and in the window with chunk 5. "Or", "not" and a word of the path wait for their experiment, which the owner has scheduled for when chunk 4 has landed; "not" is built first (answer 8).

**The order** is six chunks (section 7): the clean-up; "there all day"; beside those two, the engine's client and the question's form, and then its search forms; the window's list, keys and what the forms unlock; the rest, and one round of optimising against measurements.

**What it costs in memory each day** [measured, `TRACKER.md`, `tracker/phase-3/desktop.md`]: the engine 243 MiB for 2.77 million entries, the window 10 to 16 MB. Everything 1.5 holds 226 MiB for the same drive. The first scan after sign-in takes 18.5 s on a quiet machine, and longer while the machine is busy signing in; until it is over the window says "First scan" and answers with what it has. A start from a saved index (F26) would take that away and is not in this plan.

## 4. The design of the code

**The plan works on the window that exists.** Chunk 1 rearranges it, with its 85 tests and its pictures kept equal; nothing is written anew from an empty folder.

### The pattern

**Today** the window is one struct, `Window` in `window.rs`, that is the whole program: it holds the channels to the engine's thread, everything chosen, everything the engine said, the state of the list, the timings and the script player, and it implements the frame. The files under `window/` draw, and most of them take `&mut Window` and change it while they draw: 9 of its 17 drawing functions do, in 18 places [code]. This is how egui's own examples begin, and it is where a small egui program ends up. One part is already otherwise: `table.rs` changes nothing and returns what the person did (`Done`), and the thread that talks to the engine takes wishes and sends news over two channels.

**It should follow the Elm architecture: a model, messages, one update function, views.** It is the pattern Rust's interface libraries are built on or recommend:

- **iced** is built on it and names its four parts so: state, messages, update logic, view logic (`https://book.iced.rs/architecture.html`). Relm4 follows it for GTK.
- **Ratatui**, which draws anew each frame as egui does, documents it as a pattern for its programs (`https://ratatui.rs/concepts/application-patterns/the-elm-architecture/`).
- **egui** keeps no state for the program: "it is responsibility of the egui user to store the state" (`https://docs.rs/egui/latest/egui/`), and lets another thread wake the interface (`Context::request_repaint`). The largest egui program, Rerun's viewer, has its views send commands that one place carries out (`UICommand` and `UICommandSender`, `https://docs.rs/re_ui/latest/re_ui/enum.UICommand.html`): an example of that one part, not of the whole pattern.
- Its source: `https://guide.elm-lang.org/architecture/`.

"MVP" and "MVVM" are not it: they need widgets that live on and are bound to fields, which egui does not have, and they are not common in Rust.

**In this window it means four kinds of code, and no piece is two of them:**

| Kind | Where | Is | May not |
|---|---|---|---|
| The model | `model.rs`, `model/` | Plain data, **in parts from the first day:** `Search` (the text, the view, the order asked for), `Results` (the rows, what is picked, how far one has scrolled), `Engine` (its state, status, versions, problems, memory), `Screen` (which page and panel are open, the note, what wants the keyboard); later `Settings` and `Kept`. `Model` holds the parts and nothing else | Hold a channel, a thread, a file or an `egui::Ui`. Have a struct with over 12 fields |
| The update | `update.rs`, `update/` | `update(&mut Model, Message, now) -> Vec<Effect>`: every decision of the window. `update.rs` only hands each message to a function under `update/`, and each of those takes the parts it changes by name, never the whole model | Do input or output, read a clock, draw |
| The views | `view/` | Functions that read `&Model`, draw, and return messages | Change the model, ask the engine, call the system |
| The shell and the system | `app.rs`, `engine/`, `platform/`, `script/` | The one type that implements `egui_cpu::App`; the thread that talks to the engine; tray, key, files, shell. They turn keys, news and ticks into messages and carry out effects | Decide anything |

A text field wants a `&mut String` in egui. The view gives it a copy and returns `Message::TextChanged` when it differs. **The views draw before the update runs,** so a frame whose views returned a message asks for one more frame; without that a click would show only at the next event.

### The code today, judged by it

| Where | Lines outside tests | What is wrong |
|---|---|---|
| `window.rs` | 792 | State, keys, decisions, effects, the frame and the script's hook in one type of 42 fields. None of its decisions has a test: which row is picked after a key, what Esc does, what a new list does to the picked row |
| `window/bars.rs`, `middle.rs`, `panel.rs` | 382, 176, 441 | Draw and change the window in the same function; `panel.rs` is over any bound |
| `worker.rs` | 589, and 628 of tests | One function of 128 lines (`run`) and one of 144 (`list`) hold the loop, the choice of what to ask, the asking again for every match, the arranging and the timing log |
| `link.rs` | 412 | Two ways to an engine, the child process, its error output and the choice between them in one file |
| Long functions | | `Window::ui` 117, `Window::new` 104, `Player::play` 127, `table::show` 113, `panel::index` about 130, `bars::bottom` 88 |

**Written twice, here and in the engine's crate:**

| In the window | In the engine | Goes when |
|---|---|---|
| `answers.rs`: the first line, the status, an answer, how far it can be trusted, the states (335 lines) | `protocol.rs`: `Hello`, `Report`, `Reply`, `Trust`, `State`; the library gives out the types and keeps their fields to itself | W39 gives a typed client; DK27 |
| `answers::PROTOCOL` | `kojast::PROTOCOL`, which the library gives out; a test in `xtask` compares the two texts | DK1p, DK1a |
| `is_too_large`, by the error's words | `Refusal::code` | DK1a |
| The line that asks for the status, written by hand in `worker.rs` | `Request::line`, kept to the library | W39, DK27 |
| `query::words`, `parts`, `quoted`, `lower`: how a text is taken apart | `Wanted::new` and `words.rs` in the core | the answer says how it read the text (DK-E2a, DK25) |
| `query::hints` and its table of Everything's functions: what the engine does not do | nothing yet | the engine refuses what it has not built (DK-E2a, DK25) |
| `listing::arranged`, `settle`, and the asking for every match in `worker.rs`: orders the engine lacks | `Sort` has path and size | DK-E4, DK26 |

**What is sound and stays:** the modules that decide without input or output and have their tests (`query.rs`, `listing.rs`, `pace.rs`, `health.rs`, `figures.rs`, `format.rs`, `says.rs`, `script.rs`): 1,330 lines and 56 of the 85 tests. The worker's channels. The script player.

### The rules the new code keeps

All are checked by `desktop/tests/rules.rs` or by a lint **by the end of chunk 1,** and are green in every later commit.

1. **A file has at most 400 lines outside its tests;** the tests of a file over 250 lines stand beside it in `tests.rs`.
2. **A function has at most 60 lines:** `clippy::too_many_lines` is denied, with the threshold in `desktop/clippy.toml`.
3. **No struct has over 12 fields.** The 42 fields of `Window` may not move into one `Model`.
4. **The four kinds are kept apart,** and the test reads the files for it, `model.rs` and `update.rs` among them: nothing of the model or the update names `egui::Ui`, `egui::Context`, `std::fs`, `std::process`, `std::net`, a channel or `Instant::now`; no function under `update/` takes `&mut Model`; nothing under `view/` takes `&mut Model` or names `Wish`; only `app.rs` implements `egui_cpu::App`.
5. **Every message has a test of `update` that opens no window,** written first and seen red.
6. **Every key is a row of one table** (`keys.rs`): the key, the message, the words for the help page. No key is read anywhere else.
7. **The window decides nothing the engine decides** (section 5). It applies no filter and fakes no form (K154 stands). A line of `update` that depends on what the engine can do reads it from the engine's answer, never from a version number.
8. **Everything the model holds has a stated bound:** rows 100,000, and the first page only while the window is hidden; history 500; opened paths 2,000; timings 200; a note one. The rules test reads the table of bounds in `model.rs`.
9. **`unsafe` only in files named `windows_calls.rs`,** behind safe functions, each call with its reason, as in the product.
10. **No new crate** without a row in the README's table that gives its reason, its licence and what it costs in the window's memory and in build time, both measured.
11. **A state of the window that is designed has a picture, drawn without a window.** From DK4 a test builds the model by hand, draws the views into a plain buffer with `egui_cpu`'s `Renderer::render`, with no window, engine or thread, and compares with the recorded picture. One set of pictures, not one for each system.

**New crates in this plan: none** (the coordinator's answer to question 6: our own system calls). Tray, key, registry, shell verbs and the clipboard's list of files are calls of `windows-sys`, which the window has already; each needs one more feature of that crate and adds no crate to the lock file. The settings are JSON by `serde_json`, which is there. What was weighed and left: `tray-icon` with `global-hotkey` (MIT or Apache-2.0; on Linux they bring GTK and want its loop on the main thread, which winit has); `image`, for a preview; `drag`, for dragging out; `egui_cpu`'s feature `test_render`, which brings `egui_kittest` where its plain `Renderer` does. On Linux the tray and the key from anywhere are not built: a second start with `--toggle` shows the first window, and the desktop's own settings bind a key to that.

## 5. The boundary

The engine is a product of its own. It is asked by the command line, by the window, and perhaps by an MCP server later. The window is one client among several. These rules hold for every task of this plan, the engine's and the window's, and each has a check that can fail.

| # | Rule | The check that fails when it is broken |
|---|---|---|
| B1 | **The window uses the `kojast` crate and nothing behind it:** what the library gives out of its client and its protocol. Not `kojast-core`, not a file of the engine read by its path | `desktop/tests/rules.rs`: `desktop/Cargo.toml` has one dependency by path, `kojast`; no file under `desktop/src` names `kojast_core` or a path into `crates/` |
| B2 | **The product does not know the window.** No dependency, member, type, option or comment in the engine's crates rests on `desktop/` | The same test reads the product's side: the root manifest has no member `desktop`, and nothing under `crates/` names it. Today it is so [code] |
| B3 | **A form is the engine's, for any client, and the engine can grow without breaking one.** A form is defined in the protocol and the library, asked with `kojast search` or `kojast status` in the task that adds it, and documented and tested there. What the library gives its clients is built and read so that a new field, order, code or state stops no client compiling: a question is made by a builder and an answer is read by methods (W39), and once the window has moved to them, what the library gives out can no longer be built field by field or matched in full (W39-2) | The task's red test asks through the program. **By commit:** a commit of an engine task changes no path under `desktop/`, and a commit of a window task none under `crates/` or `xtask/`; the landing lists each commit's files, and every commit of a chunk is checked on a hosted machine (section 7). `crates/kojast/tests/client.rs` is compiled as a crate outside the library and uses the client only. The window's hosted check runs on every change under `crates/`: if an engine commit turns it red, the fault is in what the library gives out and is repaired there, never in the window |
| B4 | **Nothing is in the engine because of how the window draws or pages:** no type, field, default, limit or wording | The second reader of each engine chunk is asked of every new public name, field, default and limit: which client other than the window uses it, and which command-line test reads it. A field of an answer that neither `kojast search` nor `kojast status` prints, or passes on with `--json`, fails |
| B5 | **The window sends nothing the command line cannot.** Every line it sends is one the library's client makes, and each kind of line has a command that sends it: `kojast search`, and `kojast status` from W39 | Until DK27: a test in `desktop/` holds the search line equal to the one `kojast::request` makes for the same question, and the status line written by hand is a named exception. After DK27 the rules test finds no line of the protocol written under `desktop/src` and no call of `kojast::request` |
| B6 | **The window parses no question.** It sends the text as typed and shows how the engine read it. It splits no words, knows no function of Everything, applies no filter and gives no order of its own | After DK25 and DK26 the rules test finds no `words`, `parts`, `hints`, no table of function names and no `arranged` under `desktop/src`. Until then those are the named exceptions |
| B7 | **The window reads the protocol through one layer,** the typed client of the library (W39), which the command line uses too. It asks its own engine over the channel, like any client | After DK27: nothing under `desktop/src` reads a line of the engine, derives `Deserialize` for a type of the protocol, or holds the input or output of the engine's process for asking. Until then one file reads lines, `engine/answers.rs`, and the rules test allows no second |
| B8 | **The window holds no index and decides no match.** What it does to what the engine sent is drawing: which bytes of a name to mark, given the words the engine names | A test: every mark is a place where one of the engine's words stands in the name; a list never holds a row the engine did not send |

**The named exceptions** are one list in `desktop/tests/rules.rs`, each with the task that removes it, and the list only shrinks: `engine/answers.rs` and the hand-written status line (DK27, both gone since `381b897`); `query.rs` (DK25); `listing.rs` and the asking for every match (DK26).

**What breaks the boundary today.** From the engine towards the window: nothing; no file under `crates/` names the window [code]. From the window towards the engine, six things, each with the task that ends it:

| Today | Rule | Ends with |
|---|---|---|
| `desktop/src/answers.rs` writes the protocol's types a second time, 335 lines, because the library has no typed client | B7 | W39, DK27 |
| `answers::PROTOCOL` is a copy of the number, and `xtask/tests/packages.rs` reads the window's source to compare the two: so a change of the protocol must edit the window | B2, B3 | DK1p, DK1a |
| `is_too_large` reads the engine's words for people | B7 | DK1a |
| `worker.rs` writes the line that asks for the status by hand, since `Request::line` is private to the library; and no command of the command line asks for the status at all | B5 | W39 (`Client::status`, `kojast status`), DK27 |
| `desktop/src/query.rs` takes the text apart as the core does (`words`, `parts`, `quoted`, `lower`) and keeps a table of Everything's functions (`hints`) | B6 | DK-E2a, DK25 |
| `listing.rs` and `worker.rs` give orders the engine lacks, over every match, and say so on the screen (K154) | B6 | DK-E4, DK26 |

One more thing would break it tomorrow: the window builds `kojast::Query` field by field (`query.rs`), and that struct has public fields and no constructor. A form that adds a field would stop the window compiling, and B3 forbids the engine's task to repair the window. So W39 gives the builder, DK27 moves the window onto it, and W39-2 then closes the old way, **before** any task adds a field: W39 is in chunk 3, and DK27 and W39-2 are the task DK-C3b after it (K289); a form of chunk 4 that adds a field waits for DK-C3b. W39 itself puts no `#[non_exhaustive]` on what the window still builds or matches in full (`Query`; `Kind`, which `window/look.rs` matches), or its own commit would turn the window red. Until W39-2 no engine commit adds a field to `kojast::Query` or a case to an enum the window matches.

**What becomes of `query.rs`.** Once the engine says how it read a text (the field `read`, DK-E2a), DK25 removes `words`, `parts`, `quoted` and `lower`; `hints` and the table went with DK-F1 (K295). `marks` stays: it is drawing, and gets the engine's words. `one_line` and `more_rows` stay: what to send and how many rows to ask for are the client's own. `Want::line` already calls the library and becomes a call of W39's builder in DK27. Between DK-E2a and DK25 the window must not say of a text what is no longer true, so from DK1a on the line "looked for as plain letters" is shown only for an answer that carries no `read`, and an error whose `code` the window does not know is shown by its words, with the last list left on the screen and named as the earlier text's: `c:\co`, `ext:` and `size:` are all refused on the way to a good question, and the list must not flicker away at each key.

**One thing the product's checks keep knowing of `desktop/`:** its version number, which `the_repository_has_one_version` compares by the versions scheme (`docs/versions.md`). It is a number of the repository, not a part of the engine.

## 6. The engine's forms

**The design is the note N1,** `reports/Design note, what a question can say.md`: what a question says on the wire, the three rules of reading, which of Everything's words Kojast takes and which it refuses, what an old window and a new engine do with each other, each form's measured figure and limit, and what is not decided. **The owner read its essentials on 2027-01-01, and it is built as written** (R16 is met). It is not repeated here. In one paragraph: the text as typed is the question, read by one parser in `kojast-core`; the answer says how it was read, in a field `read`; what is not built is refused with the code `unsupported` and never guessed (the owner's answer to question 7); a folder the index does not have is the error `not_in_index`, which carries the index's state, not an empty answer; the protocol's number rises to 2 once, in DK-E2a.

**How they are built,** by the owner's word of 2027-01-01:

- **As product code, in two chunks** (3 and 4 of section 7), each one pull request under the phase's rules in the chunk's form: the red tests pushed first on a branch of their own and read, the lints, the full gate on both systems, a second reader, notes for the fold.
- **The first rule, without exception:** an answer never says `complete` and `live` when it is wrong or cut. A form the engine cannot answer exactly is refused, or the answer says what it did in `read`. Nothing is approximated in silence.
- **From the command line first.** Each form has its test through `kojast search`, its line in the usage text and its paragraph in `docs/matches.md` and `docs/architecture.md`, in the same commit.
- **The checks learn it in the same commit:** the naive search of the map (`index/map.rs`, `model.rs`), the fixed questions of `cargo xtask compare`, and one deliberate fault that the gate shows red.
- **The way E1 found fast, not a naive pass:** the end of a folder by binary search over the blocks (F22); an ending looked for as a word first and then checked (F15); kind, size and time read from their columns (F17 to F19); an order as one pass that keeps the best rows (F21). Nothing is copied from `spikes/query`: each function comes with its test.
- **No long measuring:** no quiet-machine session and no comparison record for a form. In its place each form has a **cheap counting test** that is red when the form falls back to the slow way, and DK-O1 measures them all at the end.
- **What is kept: the quick look for today's searches** (K123). These tasks rewrite the pass every plain search takes. So each engine chunk runs `pwsh tools/quick-look.ps1 -Builds <the chunk's start>,<its last commit> -Root <a tree>` once, on its last commit, about three minutes, for the plain searches of today; the medians go into the chunk's notes, and worse by more than a fifth is not merged until the cause is named.

| Task | Chunk | Gives | Unlocks in the window | Its counting test | What DK-O1 measures, and the limit |
|---|---|---|---|---|---|
| W39 | 3 | **The typed client** in the library, which `kojast search` uses too: an object that is kept and connects for each question (the engine answers one question for each connection), the engine's first line, `search`, `status` with the number of problems wanted, errors by `code`, deadlines that leave no thread behind, a builder for the question. And the command **`kojast status [--json]`,** the command line's way to ask what the window asks. W39-2, after DK27, closes the old way of building a question | DK27 | | today's searches, through the client |
| DK-E6 | 3 | `status` names the engine's process and when its scan began and ended; `kojast status` prints them | memory of an engine that was found serving | | none: three fields |
| DK-E2a | 3 | **The parser, `read`, `unsupported`, protocol 2.** No form yet: a folder, an ending, a size are read and refused by name | DK25: what was typed shown as the engine read it | | today's searches with the parser before them |
| DK-E2b | 4 | **Done** (`b836184`). **Below a folder,** and the error `not_in_index` with the index's state | DK25: "search below this folder" | A search below a folder that holds a hundredth of a made-up index looks at no block outside that folder's stretch; its end is found without a walk of the depths | F12's questions: below the largest folder, a tenth, a hundredth, a thousandth, each with `e`, `readme` and nothing. E1: 0.02 to 0.65 / 0.03 to 3.06 ms. Limit 10 / 20 |
| DK-E3 | 4 | **Endings, `*.ending`, files or folders;** the tables of endings (`audio:` and its kin) | DK20: the built-in filters | For one ending, names are compared only where the ending was found as a word; no path is built for an entry that is not a row | `ext:rs`, `ext:mp3;flac`, `test ext:rs`, only folders, and a table of twenty endings, which E1 did not try. E1: 0.88 / 2.62, 2.27 / 9.30, 0.48 / 1.36 ms. Limit 10 / 20 |
| DK-E4 | 4 | **Orders by name and by time, both directions,** for any limit | DK26: every column orders any number of rows | For a limit of 100 on a made-up index where every entry matches, at most 100 rows are made and no list of all matches is kept | `readme`, `e` and everything, by name and by time, both directions (the other direction, F37, was not measured), for the first 100 rows and for 1,000, 10,000 and 100,000. E1: 4.30 / 11.82 and 2.31 / 8.78 ms for `e` and 100 rows. Limit 10 / 20, and 25 on the whole drive where all matches are ordered; none beyond 100 rows until measured |
| DK-E5 | 4 | **Size and time of change** | filters such as "changed this week" in DK20 | A filter reads its column and builds no path for an entry it drops | over 100 MB, a range, the last seven days, today, each alone and with `e`; a range was not tried in E1. E1: 0.68 / 2.26 and 0.64 / 1.79 ms; 0.2 to 1.6 more on a word. Limit 10 / 20 |
| DK-O1 | 6 | **The round of optimising.** The forms' questions and today's plain searches join the bench and its musts (`xtask/src/bench.rs`, `bench/targets.toml`); then sessions by `tools/measure.ps1` on both real trees and on Linux, on a quiet machine, with Everything beside them; a table reference / E1 / now for each form; each form over its limit is repaired, or is a finding with its figure and its own task. The window's figures of DK12 are taken in the same sessions | | | every row above |

**An order for more than the first 100 rows.** E1 timed 100. DK-E4's pass keeps as many rows as the limit says and is exact for any limit; with no limit it is every match in order, which E1 measured at 165 / 804 ms by name (F23) and which is bounded in bytes by `too_large` like any answer. Nothing promises a time beyond 100 rows until DK-O1 has measured it. Until then the window asks for an ordered list as it asks for any list: the first page, and more only as one scrolls (DK26), so only who scrolls far pays, and the panel shows each round trip.

## 7. The chunks and their tasks

**By the owner's decision of 2027-01-01 the plan is built in six chunks.** The tasks keep their ids and are the checklist inside a chunk. One agent builds a whole chunk and hands in one pull request, with one hosted gate and one second reader. The worry is time: a gate and a reader for each of 39 tasks take long. Quality is not to drop.

**Each chunk is built by a fresh agent from this plan alone.** What such an agent needs is in "For every chunk" and in its own chunk below.

### For every chunk

- **Its id, its branch, its commits.** A chunk has an id that the phase's landing script takes as a task's: `DK-C1` to `DK-C6`, on the branch `task/dk-c1` to `task/dk-c6`, from the head of `phase-4`. There is one commit for each task of the checklist, in the order given. Its title begins with the chunk's id and then names its task: `DK-C1: DK2, the files moved apart`. A finding is repaired in a new commit, `DK-C1: DK2-fix, ...`, never by rewriting a pushed one: the reader sees what changed, and a finding does not cost the whole chunk.
- **How it lands.** As the phase's tasks do (`TRACKER.md`; `tools/land.ps1 -Task DK-C1`): one pull request into `phase-4`, one hosted gate, one second reader, and one squashed commit on `phase-4`. The commit for each task stays in the pull request and on the branch, which is kept, so that one task can be read or taken back later.
- **Each commit is green, and a hosted machine says so.** Before each commit the agent runs `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` in `desktop/` for a window task, and the product's quick gate (`cargo xtask check --quick`; `docs/verification.md`) for an engine task. On the hosted side, from DK1a on, a job of `desktop.yml` runs the window's three commands on every commit of a pull request, oldest first, and names the first that fails. `ci.yml` is left alone: it sees only the head, and a newer push cancels an older run. So an engine chunk pushes each task's commit alone, lets the hosted quick gate end on it before the next push, and names that run in its notes beside the task.
- **Tests first, and seen red by somebody else.** A window task writes its tests first and sees them red. Its notes name one test and the line of code that test guards; the chunk's reader takes that line out and sees the test go red, once for each task. An engine chunk keeps the phase's red rule so: its red tests go first, alone, onto a branch of their own (`task/dk-c3-red`, `task/dk-c4-red`; `tools/red.ps1`), where the orchestrator reads the hosted run red. That branch is never merged. Each task's commit on the chunk's branch then brings its own tests from there together with its code.
- **The rule checks** of sections 4 and 5 exist by the end of chunk 1 and are green in every later commit.
- **Sizes and the check point.** A window chunk's size is new or changed lines, tests included. An engine chunk's is lines outside tests, as the phase's plan counts; with tests the phase's tasks of this kind came to two to five times that (W26d1 +1,209 for 300, W30c +673 for 200, W30m +1,645 for 310). Each chunk names a commit as its check point. There the agent counts, the same way, what the chunk has grown to; past twice what was expected by then, it stops at that green commit and tells the orchestrator, who says whether the rest becomes a chunk of its own (R19 in the chunk's form). **In chunks 3 and 4 a reader reads the chunk at its check point,** since all later commits rest on that one, and the next commit is pushed only when what they found is repaired.
- **Where the files are.** In a window task a file named without a folder of the repository is under `desktop/src` (`view/list.rs` is `desktop/src/view/list.rs`). In an engine task it is under `crates/kojast/src`, and a file of the core, of `xtask` or of `docs/` is named in full or said to be the core's. After DK2 and DK4 the window's files have the new names, which the later tasks use.
- **What the agent reads:** `CLAUDE.md`; `TRACKER.md` (the rules for every task); sections 4 and 5 of this plan and its own chunk below; `desktop/README.md`; the notes of the chunks named under "Builds on". An engine chunk adds N1, section 6, `docs/versions.md`, `docs/architecture.md` sections 6 and 7, `docs/matches.md` and `docs/verification.md`.
- **What it writes: two files.** `tracker/phase-4/notes/DK-C<n>.md` is what the landing script and the fold read: it begins with the block of the template (`tools/notes-template.md`; the phase's plan, "The notes file"), has forty lines at most, and holds the rows of decisions. `tracker/desktop/notes/chunk-<n>.md` is for whoever builds next. At its head, "for the next chunk": what is where now, what a newcomer would get wrong, what was left undone. Then for each task: what was decided and why; what differs from this plan; the names of its tests; for a window task the one test and the line it guards; for an engine task the hosted run of its commit; what moved.
- **The machine.** Builds on the owner's machine go through `tools/slot.ps1`, and the hosted run is used in their place wherever it can be. No quiet-machine measuring before DK-O1; the two quick looks of section 6 are the exception.
- **The repository is public.** Tests and pictures use trees of made-up names. Before every push: `tools/outgoing.ps1`, exit code 0.

### The lanes, and what may overlap

| Chunk | Id | Lane | Starts when | Expected | Check point |
|---|---|---|---|---|---|
| 1. The clean-up | DK-C1 | window | now; DK1p first, as a small task of its own | 1,990, and 2,150 moved | the end of DK3: 1,190 by then |
| 2. There all day | DK-C2 | window | chunk 1 has landed | 1,970 | the end of DK9: 1,350 |
| 3. The engine: the typed client and the question's form | DK-C3 | engine | W26d2 has landed | 1,080 outside tests | the end of W39: 600; a reader reads it there |
| The window onto the client: DK27 and W39-2 (K289), in three tasks (K297) | DK-C3b-1, DK-C3b-2, W39-2 | engine | chunks 2 and 3 have landed | DK27's 150, and W39-2's 30. DK27 landed with 579 added and 992 removed (K299) | none |
| 4. The engine: the search forms | DK-C4 | engine | chunk 3 has landed; DK-E4 needs DK-C3b | 1,400 outside tests; each form is a task and a landing of its own. DK-E2b landed with 498 added and 130 removed | the end of DK-E2b: 300; a reader has read it there (`b836184`) |
| 5. The window: the list, keys, columns, filters, and what the forms unlock | DK-C5 | window | chunk 2 has landed; its last tasks need chunk 4 | 2,200, and 480 removed | the end of DK15: 870 |
| 6. The rest, and the one round of optimising | DK-C6 | both | chunks 4 and 5 have landed | 1,500, and DK-O1's 200 with its repairs | the end of DK21: 800 |

- **One chunk at a time in each lane.** The window's chunks (1, 2, 5) run one after another. The engine's (3, 4) run beside them. Chunk 6 is last.
- **May overlap:** the engine's commits of chunk 3 with chunks 1 and 2; chunk 4 with chunk 5. By B3 a window commit and an engine commit share no file of code.
- **DK7 before DK27, always.** DK7 (chunk 2) gives the record of the engines Kojast started. DK27 makes every engine one that serves; without the record, a window ended from outside would leave an engine that no later window may end. So DK27 and W39-2 are a task of their own, DK-C3b, cut from the head of `phase-4` with chunks 2 and 3 in it (K289). Both have landed (`73517f8`, `381b897`, `1ed83ed`).
- **Chunk 4 starts only when chunk 3 has landed.** A form that adds a field to what a question holds, DK-E4, also waits for DK-C3b (section 5; risk 15).
- **Shared documents:** `docs/versions.md` is changed by DK1p, before all, then by DK1a (its two lines on the window) and by W39 and DK-E2a. DK-E6 and the seat of W45 both change `engine.rs`: the orchestrator says when W45's tasks are closed.
- **If chunk 4 has not landed** when chunk 5 reaches its last tasks (the built-in filters of DK20, DK25, DK26), chunk 5 is handed in without them and they become the first commits of chunk 6.
- **The window's hosted check also runs for a change under `crates/**`,** so an engine chunk sees it on each of its commits. It is not a required check of `phase-4` until it has been green ten times, and it never needs a secret (the coordinator's conditions).

### Before chunk 1: DK1p, the product's check stops reading the window's source

A task of the product, under the phase's rules: the branch `task/dk1p`, its own pull request, the hosted gate, a short look by a reader, its notes in `tracker/phase-4/notes/DK1p.md`. 20 lines. Built by the agent of chunk 1 as its first act; chunk 1's own pull request cannot be green before it has landed, since DK1a removes what that check reads.

- **Files:** `xtask/tests/packages.rs` loses `the_desktop_speaks_the_protocol_of_the_engine`, which reads `desktop/src/answers.rs` by its path (and `protocol_in`, if nothing else uses it). `docs/versions.md`: the row of the protocol no longer says "repeated in `desktop/src/answers.rs`".
- **What takes the place of the removed check:** the window has no number of its own. From DK1a it uses `kojast::PROTOCOL`, and the hosted `desktop.yml` builds it against the `crates/` of the same commit, so its number is the engine's by construction. **What fails if the window does not take it from the library:** `the_window_has_no_protocol_number_of_its_own` in `desktop/tests/rules.rs` (DK1a), which reads every file under `desktop/src` and is red on a constant of that name or a protocol compared with a written number; and `an_engine_of_another_protocol_is_refused_with_both_numbers`, which asks with `kojast::PROTOCOL + 1`.
- **The gap:** between DK1p and DK1a nothing compares the two numbers. The number is 1, and the first task that changes it is DK-E2a, in chunk 3, which lands after chunks 1 and 2.
- **Done when:** the gate is green, and the reader has seen that no other test reads the window's source (`the_repository_has_one_version` reads `desktop/Cargo.toml`, and stays).

### Chunk 1 (DK-C1): the clean-up

**Builds on:** DK1p. **Read also:** `tracker/phase-3/desktop.md`; all of `desktop/src` (7,675 lines); sections 1 and 4 for what is stale and what is wrong. **Gives the owner:** the same window as today, built and tested on hosted machines, true to today's engine, in code that the later chunks can add to without one file growing.

| Id | The owner gets | Size |
|---|---|---|
| DK1a | A window that is built and tested on hosted machines and is true to today's engine | 220 |
| DK1b | Pictures of six states, the same before and after each step of the clean-up | 150 |
| DK2 | The engine's side of the window in small files | 120, and 2,150 moved |
| DK3 | A model in parts, messages and one update, with tests that open no window | 700, half of them tests |
| DK4 | Views that read the model and return messages; pictures drawn without a window | 550 |
| DK5 | The rules of sections 4 and 5, checked | 250 |

**DK1a. Built and tested on hosted machines, and true to today's engine.**

- **Files:** new `.github/workflows/desktop.yml`; `desktop/src/answers.rs`, `worker.rs`, `link.rs`, `window/panel.rs`, `window/bars.rs`; new `desktop/tests/rules.rs`, with its first rule; `desktop/README.md`; in `docs/versions.md` the two lines on the window (what it shows of versions; the "known debt" of `is_too_large`).
- **Do:** (1) The workflow: for a pull request that changes `desktop/**`, `crates/**` or itself, on Windows and on Linux: the three commands in `desktop/`, and `cargo build --release -p kojast` at the root for the tests that start an engine. A second job, on Linux, runs the three commands on every commit of the pull request, oldest first, and names the first that fails ("For every chunk"). The workflow reads the repository and nothing else: no secret, no permission to write. It is a new file and touches nothing of `ci.yml`. The chunk's reader looks at it by name. (2) Whatever does not build or pass against `phase-4` is repaired, and named in the notes. (3) The window takes the protocol's number from the library and reads `code` and `version`. "Too large" is told by its code. A `busy` answer is asked again, three times at most, and then said. An error whose code the window does not know is shown by its words. A search that was refused leaves the last list on the screen, named as the rows of the earlier text, and only an answer replaces it: tomorrow's engine refuses `c:\co` and `ext:` on the way to a good question, and the list must not flicker away at each key. The line "looked for as plain letters" is shown only for an answer that carries no `read`. (4) The panel shows the window's version and the engine's version and protocol.
- **Tests first:** `a_refusal_is_told_by_its_code_whatever_its_words`, `a_busy_answer_is_asked_again_and_then_said`, `an_error_with_a_code_it_does_not_know_is_shown_by_its_words`, `a_refused_search_keeps_the_last_list_and_names_it_as_the_earlier_texts`, `the_version_of_the_first_line_is_kept`, `an_answer_that_says_how_it_was_read_gets_no_line_about_plain_letters`, `an_engine_of_another_protocol_is_refused_with_both_numbers`, `the_window_has_no_protocol_number_of_its_own`.
- **Done when:** the hosted jobs are green on both systems and for every commit; the README's row on refusals is true.

**DK1b. Pictures of six states, by the script.** The safety net of DK2 to DK4. No picture is recorded in the repository here, and nothing is built for each system (rule 11 comes with DK4).

- **Files:** `desktop/src/script.rs`, `window/player.rs` (a step `steady`); new `desktop/scripts/six-states.script`; new `desktop/tests/same_pictures.rs`; a step in `desktop.yml`.
- **Do:** `steady` draws what differs from run to run as a fixed word (timings, memory, processor, process ids, the root's path) and shows times in UTC. The script plays six states on a tree of made-up names that the test makes in a temporary folder (no folder, a list, no match, the panel, the help, `Tidy` with hidden rows) and writes six pictures. `same_pictures` is given two folders and compares them pixel by pixel. **Its use:** before and after each of DK2, DK3 and DK4 the agent plays the script at the commit before and at its own, on one machine, and compares. The hosted Windows job does the same between DK1b's own commit and each later one, if that machine opens a window: `phase-4` has no `steady` step and no script, so the pull request's base cannot be the other side, and DK2's commit writes the id of DK1b's commit into the step. If the machine opens no window, the notes say so and the comparison on the agent's machine stands. **The step is for chunk 1 only:** DK5's commit takes it out, since later chunks change the pictures on purpose.
- **Tests first:** `steady_draws_a_fixed_word_for_what_changes`; `two_folders_with_one_differing_pixel_are_told_apart`.
- **Done when:** two plays at one commit give six equal pictures.

**DK2. The engine's side in small files.** Nothing changes in behaviour; lines move.

- **Files:** `worker.rs` becomes `engine.rs` (the types `Wish`, `News`, `List`, `Seen`, `Asked`, `Cause`), `engine/worker.rs` (the loop, with the gathering of wishes and the renewing as functions of their own), `engine/fetch.rs` (one list: the asking, the asking for every match, the arranging), `engine/status.rs` (with the hand-written status line), `engine/timing_log.rs`, `engine/tests.rs`. `link.rs` becomes `engine/link.rs` (the choice), `engine/link/own.rs`, `engine/link/served.rs`, `engine/link/talk.rs`. `answers.rs` becomes `engine/answers.rs`.
- **Tests:** the tests as they are, with only their `use` lines changed; the six pictures equal.
- **Done when:** no file under `engine/` has over 400 lines outside tests and no function over 60.

**DK3. A model in parts, messages and one update.**

- **Files:** new `model.rs` (`Model`, which holds the parts, and the table of bounds), `model/search.rs`, `model/results.rs`, `model/engine.rs`, `model/screen.rs`; `message.rs` (`Message`, `Effect`); `update.rs` (hands on; under 100 lines), `update/search.rs`, `update/results.rs`, `update/news.rs`, `update/screen.rs`, `update/tests.rs`; `keys.rs`; `desktop/tests/rules.rs` (rule 3, and that no function under `update/` takes `&mut Model`); `window.rs` shrinks.
- **Do:** Every field of `Window` that is chosen, said by the engine or about the list moves into the part it belongs to (section 4). `take_news`, `take_status`, `take_list`, `move_by`, `choose`, `toggle_panel`, `ask_for_more`, the ladder of Esc and the choice in `act` become functions under `update/`, each taking its parts by name. What they did to the outside becomes an `Effect`: ask the engine, open, show in folder, copy, set the title, close, take a picture, draw again after a time. `Window` keeps the channels and carries the effects out. The views still reach the model through the window; DK4 changes them. Behaviour stays as it is today, Esc's ladder too; DK8 changes it.
- **Tests first, without a window:** one at least for each message, among them `escape_closes_the_help_then_empties_the_box_then_closes_the_panel`, `a_step_down_with_no_row_picked_picks_the_first`, `a_list_that_a_key_asked_for_is_read_from_its_top`, `a_renewed_list_keeps_the_picked_row_by_its_path`, `more_rows_are_wished_once_for_a_list`, `a_column_chosen_twice_turns_its_order`, `an_engine_that_ended_leaves_no_rows_and_no_state`, `every_key_has_its_line_in_the_help_and_no_key_is_bound_twice`; and `no_struct_has_over_twelve_fields`, seen red once on `Window` as it is.
- **Done when:** `Window` has no field of the three kinds; the six pictures are equal. **The check point of the chunk.**

**DK4. Views read the model and return messages.**

- **Files:** `window/bars.rs`, `middle.rs`, `panel.rs`, `table.rs`, `look.rs` become `view/top.rs`, `view/status_bar.rs`, `view/help.rs`, `view/pages.rs`, `view/list.rs`, `view/panel.rs`, `view/panel/index.rs`, `view/panel/problems.rs`, `view/panel/memory.rs`, `view/panel/timings.rs`, `view/look.rs`. `window.rs` becomes `app.rs`. `window/open.rs` becomes `platform/open.rs`; `script.rs`, `window/player.rs`, `window/picture.rs` become `script.rs`, `script/player.rs`, `script/picture.rs`. New `view/tests.rs` and `desktop/tests/pictures/`.
- **Do:** Each view becomes `fn(&Model, &mut Ui, &mut Vec<Message>)`. The script's commands become messages. A frame whose views returned messages runs the update and asks for one more frame. **Pictures without a window:** a test builds a model by hand for each of the six states, draws the views into a plain buffer with `egui_cpu`'s `Renderer::render` and compares with one recorded picture. It needs no window, engine or thread, so it runs on both hosted systems. If the two systems do not draw the same pixels, it compares on Linux only and the README says so. From here this test is the views' test, and the script of DK1b stays for what only a real window shows.
- **Tests first:** `a_click_is_seen_in_the_frame_after_it`, `each_designed_state_draws_its_recorded_picture`; the tests of DK3 untouched; the six pictures of the script equal before and after.
- **A rough figure, for the notes:** key to screen from the timing log before and after this task, with the same script. Worse by more than a fifth is not handed in until the cause is named.
- **Done when:** every function under `view/` has that form; `app.rs` has under 250 lines and is the only file with a channel's end and `egui_cpu::App`; the README's table of modules is rewritten.

**DK5. The rules, checked.**

- **Files:** new `desktop/clippy.toml`; `desktop/tests/rules.rs` complete (the rules of section 4; B1, B2, B5 to B8 of section 5 with the named exceptions); `desktop/Cargo.toml` (the lint); `desktop.yml` (the step of DK1b goes); what still breaks a rule (`Player::play`, `script::step`); `desktop/README.md` gets "How the code is arranged"; the line on the window in `docs/engineering.md`.
- **Tests:** each rule is shown to see its fault once, in the notes: a file of 401 lines, a struct of 13 fields, a view that takes `&mut Model`, a second `impl egui_cpu::App`, a `use kojast_core`, a second file that reads a line of the engine.
- **Done when:** the rules test is green; the exceptions are those named in section 5, each with its task.

**Chunk 1 writes** (`tracker/desktop/notes/chunk-1.md`), for chunk 2: where each old file went; how a message, an effect, a key and a picture are added, in five lines each; whether a hosted machine opens a window and whether the two systems draw the same pixels; what did not build against `phase-4`; the rough figure of DK4.

### Chunk 2 (DK-C2): there all day (milestone 1)

**Builds on:** chunk 1 (`tracker/desktop/notes/chunk-1.md`). **Read also:** section 3; the owner's answers 2, 3 and 5 (section 9); `crates/kojast/src/watch.rs` and `serve.rs` for what ends an engine and how one is found. **Gives the owner:** the day of section 3. **Order:** as the table.

| Id | The owner gets | Size |
|---|---|---|
| DK6 | What was chosen is there at the next start | 300 |
| DK7 | An engine that stays, that others can ask, that Kojast can end and that comes back; Quit | 400 |
| DK8 | Closing hides; a tray icon; Esc puts the window away at once; Enter opens the first row and the window goes | 450 |
| DK9 | A key from anywhere | 200 |
| DK10 | One Kojast | 250 |
| DK11 | There after sign-in | 200 |
| DK12 | The long run, measured on a hosted machine, and the first day's list for a hand | 170 |

**DK6. Settings.** *Files:* new `settings.rs`, `model/settings.rs`, `platform/folders.rs`, `update/settings.rs`; `model.rs`, `app.rs`, `args.rs` (`--settings FILE`; the root of the settings when none is named). One JSON file in the user's own settings folder (`%APPDATA%\Kojast\` on Windows, `$XDG_CONFIG_HOME/kojast/` on Linux), written through a temporary file and a rename, at most once a second and at the end. It keeps the root, how to connect, the view, the order, the widths, the window's size and place, and whether the panel is open. *Tests first:* what is written is read back the same; a field it does not know is passed over; a file that is broken gives the defaults, a line that says so, and is left as it is; a script never touches the real file. *Done when:* a second start shows the window as it was left.

**DK7. An engine that stays, that Kojast can end, and that comes back.**

- *Files:* `engine/link.rs`, `engine/link/own.rs`; new `engine/link/started.rs` (the record); new `platform/process.rs`, `platform/process/windows_calls.rs`, `platform/process/unix.rs` (is a process of this id alive, when did it start, end it); `model/engine.rs`, `update/news.rs`, new `update/window.rs`, `keys.rs`, `view/pages.rs`, `view/panel.rs`.
- **It stays and can be asked.** The window starts its engine as `kojast watch --root DIR --serve` and goes on asking it as it does today; `kojast search` and agents reach it over the channel. The first page lists the roots that engines already serve.
- **A record of what Kojast started.** In the settings' folder (DK6), for each root: the engine's process id, that process's start time, its version and protocol. An engine found serving is **Kojast's own** when the record names it and a living process has that id and that start time; a process id alone is never trusted.
- **What a window does with an engine it finds:** Kojast's own, same protocol: it is used, and Quit ends it. Kojast's own, another protocol (after an update): it is ended by its id, a new one is started, and a line says so. Not Kojast's (started from a command line), same protocol: it is used and never ended, and the panel says "not started by Kojast: Quit leaves it running". Not Kojast's, another protocol: a page names both versions and says where to end it, at once, without five seconds of waiting for a failure.
- **Quit** is Ctrl+Shift+Q (Everything 1.5's key) and a button in the panel. It ends the window and the engine Kojast started (the owner's answer 2). Closing the window still ends both, until DK8 changes what closing means.
- **An engine that ended** (its feed broke, its root went, it was ended from outside) is started again: after 1 s, then 2, 4 and so on up to 60 s, and five starts in ten minutes at most. Then the page shows the engine's last words and a button. The panel gets "start the engine again". *Left:* the window learns of the end only at its next question, up to 30 s later (issue 167).
- *Tests first:* in `update`, as decisions without a process: `an_engine_that_ended_is_started_again_after_a_growing_pause`, `after_five_starts_in_ten_minutes_it_stops_and_says_so`, `quit_ends_the_engine_this_window_started`, `quit_ends_an_engine_an_earlier_window_started`, `quit_leaves_an_engine_kojast_did_not_start`, `an_engine_of_another_protocol_that_kojast_started_is_replaced`, `an_engine_of_another_protocol_that_kojast_did_not_start_is_named_at_once`, `a_record_whose_process_started_at_another_time_is_not_ours`. With the real library on a thread, 20 times in a row on each system: the engine answers over the channel while the window asks it; a second start for the same root takes the one that serves.
- *Done when:* `kojast search` finds the window's engine; a window whose process was ended from outside is followed by one whose Quit ends the engine.

**DK8. Hide, the tray, Esc and Enter.** *Files:* new `platform/tray.rs`, `platform/tray/windows_calls.rs`, `platform/tray/none.rs`; `update/window.rs`, `message.rs`, `keys.rs`, `settings.rs`, `view/panel.rs`, `app.rs`, `desktop/Cargo.toml` (features of `windows-sys`).

- **The tray,** on Windows: a thread of its own holds the icon and its menu (Show, the state of the index in a line, Quit). Its window is a hidden top-level one, not a message-only one, so that it hears the shell start again and adds the icon anew.
- **Closing:** with "stay in the tray" (the default on Windows) a request to close is cancelled and the window hidden, and nothing ends. Hidden, the model lets go of all rows but the first page and asks `status` every 30 s; an engine that ended is started again while hidden too, and the tray says so. Shown, the box has the keyboard, its text is selected, and the list is asked again.
- **Esc** closes what lies on top (the help, a page, a menu). With nothing on top it puts the window away at once, whatever the box holds: one press on an ordinary day, as Everything 1.5 does.
- **Enter** with no row picked opens the first. While the list on the screen is that of an earlier text (DK1a), Enter with no row picked opens nothing. After a file has opened, the window is put away (a setting, on by default). An open that failed keeps the window and says why.
- **Quit** is now in the tray's menu too, and the tray says when the engine is not Kojast's own. Closing or hiding never ends an engine; only Quit does.
- **Linux** has no tray. "Put away" minimises until DK10 gives `--toggle`, then hides where the system can (not on Wayland, where it stays minimised). Quit is the key and the button.
- *Tests first, in `update`:* `a_close_with_the_tray_hides_and_cancels`, `a_close_without_it_ends`, `hiding_lets_go_of_rows_beyond_the_first_page`, `showing_selects_the_text_and_asks_again`, `escape_closes_a_page_first_and_otherwise_puts_the_window_away`, `escape_with_text_in_the_box_puts_the_window_away_in_one_press`, `enter_with_no_row_picked_opens_the_first`, `a_file_that_opened_puts_the_window_away`, `a_file_that_did_not_open_keeps_the_window_and_says_why`, `enter_opens_nothing_while_the_list_is_of_an_earlier_text`, `an_engine_that_ended_while_hidden_is_started_again`. On the hosted Windows machine: the icon is added and removed without a fault.
- *Done when:* green; and by hand in DK12.

**DK9. A key from anywhere.** *Files:* new `platform/hotkey.rs` (a text such as `Ctrl+Alt+Space` into the system's numbers); `platform/tray/windows_calls.rs` (the key is registered on the tray's thread); `settings.rs`; `update/window.rs` (toggle: in front, put away; else show and take the keyboard). The key is Ctrl+Alt+Space and can be changed in the settings (the owner's answer 3). A key that another program holds is said in a line of the window and in the tray, never passed over. *Tests first:* the texts of keys; toggle in `update`; a fact test on the hosted Windows machine, `a_key_that_is_held_is_refused_the_second_time`. *Done when:* the fact test is green; by hand in DK12, that the window comes to the front and has the keyboard. **The check point of the chunk.**

**DK10. One Kojast.** *Files:* new `platform/instance.rs`, `platform/instance/windows_calls.rs`, `platform/instance/unix.rs`; `args.rs` (`--show`, `--toggle`, `--search TEXT`, and `--new-instance` for scripts and tests); `main.rs`. A second start hands its arguments to the first and ends with code 0. On Windows a named object of the session and a message to the tray's window; on Linux a socket in the user's runtime folder. *Tests first:* on each hosted system, with the built program: a second start ends within 2 s and the first gets "show". *Done when:* green; on Linux `--toggle` is what the desktop's own shortcut runs, and the README says how.

**DK11. There after sign-in.** *Files:* new `platform/autostart.rs`, `platform/autostart/windows_calls.rs`, `platform/autostart/linux.rs`; `args.rs` (`--background`: hidden, the root of the settings, the engine started at once); the tray's menu and the panel get the switch. On Windows one value under the user's own `Software\Microsoft\Windows\CurrentVersion\Run`; on Linux a file in the user's `autostart` folder. No rights are asked for: if a prompt appears, the task stops. *Tests first:* the line that is stored takes a path with a space and comes back the same; on Linux the file is written and removed in a temporary settings folder; on the hosted Windows machine only, a value under a name of the test's own is written, read and removed. *Done when:* green.

**DK12. The long run, and a hand.** *Files:* new `desktop/soak/day.script`, `desktop/soak/run.txt`; `script.rs`, `script/player.rs` (steps `hide`, `show`, `repeat`); a job `soak` in `desktop.yml`; the notes.

- **How it is started.** GitHub starts a workflow by hand only when its file is on `main`, and no task touches `main`. So the job runs in a pull request whose newest commit changes `desktop/soak/**`: to run it again, one writes a date and a reason into `desktop/soak/run.txt`. A repair elsewhere does not start it. It has a time limit of 150 minutes and needs no secret. The chunk's reader looks at this change of the workflow.
- **What it does:** two hours on the hosted Windows machine: 2,000 rounds of show, type, page, put away, with the window's and the engine's private memory read each minute by process id.
- *Done when:* after minute 10 the window stays within 1 MB; if not, the cause is named and is repaired before the chunk is handed in, or is a finding with its figure. **It is a finding:** 1.14 MB, the cause not known (X208, issue 159), and the task DK12-2 looks for it.
- **For a hand:** a list of ten lines for the owner's first day, each a thing no script can see: the key brings the window in front of a full-screen program and the box has the keyboard; Enter opens a file; the tray survives a restart of the shell; after sleep and resume the key still works and the index is live or the engine was started again; after sign-out and sign-in it is there.
- **Not here:** the figures on the owner's machine (memory hidden and shown, key to screen after the key from anywhere, Everything 1.5 beside it). They are taken in DK-O1's sessions, in one quiet round with the rest. Taken already, on 2027-01-02: the memory over two hours of hide and show, which moved by 0.73 MB (issue 159).

**Chunk 2 writes** (`tracker/desktop/notes/chunk-2.md`), for chunk 5 and for DK27: the settings' fields and how one is added; the record's file and the function that says whether an engine is Kojast's own; the tray's and the instance's messages; what the hosted machines could and could not check; the soak's figures.

### Chunk 3 (DK-C3): the engine, its typed client and the question's form

**Builds on:** W26d2 (its notes: what it changed in `protocol.rs`, `questions.rs`, `console.rs`, `blocks/search.rs`); DK-C3b: chunks 1 to 3 (their notes). **Read also:** the phase's entry for W39; in `crates/kojast/src`: `ask.rs`, `protocol.rs`, `questions.rs`, `answer.rs`, `main.rs`, `serve.rs` and `serve/`; `crates/kojast/tests/serve.rs`; in `crates/kojast-core/src`: `words.rs`, `search.rs`. **Gives the owner:** nothing to see in the window yet. At the command line, `kojast status`; and a sign that is not built is refused by name where today it is searched as letters. **Order:** W39, DK-E6, DK-E2a, and the chunk lands; then DK27 and W39-2 as the task DK-C3b (K289).

| Id | Gives | Size |
|---|---|---|
| DK-E1 | N1 read. **Done:** a reviewer read it twice, and the owner read its essentials on 2027-01-01: it is built as written | |
| W39 | The typed client, used by `kojast search`; the command `kojast status` | 600 |
| DK-E6 | `status` names the engine's process and the scan's times | 100 |
| DK-E2a | The parser, `read`, `unsupported`, protocol 2 | 350 |
| DK27 | The window reads and writes no line itself: `engine/answers.rs` is removed | 150, and 335 removed |
| W39-2 | What the library gives out can no longer be built field by field or matched in full | 30 |

**The red tests go first, onto `task/dk-c3-red`,** and the orchestrator reads that hosted run before code is pushed:

- Through the program, and so written before any code: `kojast status` prints the state, the entries and the version, and the same with `--json`; it names the engine's process and the scan's times (DK-E6); `a_sign_that_is_not_built_is_refused_and_named` (`a|b`, `!a`, `regex:x`, `ext:rs`, `date-modified:x`, `sha256:x`, and a word with a colon that Everything does not know); `the_same_sign_in_quotes_is_searched_as_letters`; `an_answer_says_how_it_was_read`, with `e readme` listing both words; `the_first_line_says_protocol_2`.
- **Cannot be written before their types exist:** the client's own tests in `crates/kojast/tests/client.rs`. They are on the red branch together with the client's signatures, whose bodies answer with an error "not built", so that the hosted run shows each test red by its name and not one failure to compile.
- DK27's tests are the window's, written first and seen red by the agent, and by the reader as for any window task.

**W39. The typed client.** The phase's task 24, and this plan's by the coordinator's word. It is wider here than its entry there (`Client::connect`, `Client::search`), because the window must be able to do through it all it does today.

- *Files:* new `crates/kojast/src/client.rs` (and `client/` beyond 250 lines); `ask.rs` (what is left of it calls the client); `serve/windows.rs`, `serve/windows_calls.rs`, `serve/linux.rs`, `serve/none.rs` (the client's end of the channel, with a deadline); `lib.rs`; `protocol.rs`; `main.rs` (`search` through the client; the command `status`; the usage); `answer.rs` (the status for people); `crates/kojast/tests/client.rs`, `tests/serve.rs`; `docs/architecture.md` section 7, `docs/versions.md` (a command now asks for the status).
- **What it gives:** a client object that is kept, and that **connects for each question:** the engine answers one question for each connection and then closes it, with eight places in all [code: `serve.rs`], and that is not changed. The engine's first line (`watching`, `resolved`, the protocol, the version); `search`; `status`, with the number of problems wanted; an error by its `code`; a deadline for each question that leaves no thread behind, which needs the system's own calls for the client's end (a plain file on Windows, a socket on Linux); a builder for the question, and answers read by methods. It works over the pipe or socket only: the window asks its own engine over the channel too (B7), so no second way over a process's input is built.
- **Not here:** `#[non_exhaustive]` on anything the window still builds or matches in full (`Query`, `Kind`). That is W39-2, after DK27.
- *The reader, at the check point, is asked:* what is there for the window alone (B4); a deadline that passes while the engine writes; an engine that ends in the middle of an answer; nine clients at once; the pipe on Windows and the socket on Linux alike.
- *Done when:* `kojast search` and `kojast status` go through the client; the new tests pass 20 times in a row on both systems. **The check point of the chunk.**

**DK-E6. `status` names the process and the scan's times.** *Files:* `protocol.rs` (`Report`), `engine.rs`, `answer.rs`, `client.rs`, `tests/serve.rs`, `docs/architecture.md` section 7. Three fields of an answer: the engine's process id, when its first scan began, how long it took. `kojast status` prints them, so they are no field for the window alone. A new field of an answer raises no number (`docs/versions.md`). *Done when:* its red test is green.

**DK-E2a. The parser, `read`, `unsupported`, protocol 2.**

- *Files:* new `crates/kojast-core/src/question.rs` (the terms of a text); `words.rs`, `search.rs` in the core; `protocol.rs` (the number 2, `read`, the code), `questions.rs`, `answer.rs` (`read` for people and as JSON), `client.rs`, `main.rs` (the usage) in `kojast`; `tests/serve.rs`, `tests/watch.rs`; the fixed questions of `xtask`; `docs/architecture.md` sections 6 and 7, `docs/matches.md`, `docs/versions.md`.
- **Do:** N1's rules of reading 2 and 3 in full. Rule 1 and the forms are read and refused by name ("below a folder is not built"), so that chunk 4 only turns refusals into answers. `read.words` as N1 has it. **It must leave the window's hosted check green at its own commit:** it adds a field of an answer and a code, which the window of chunk 1 passes over and shows by its words while it keeps its last list (DK1a), and it does not change `kojast::Query` or `kojast::request`.
- *A deliberate fault, seen red:* a sign inside quotes is refused; and a word is listed in `read` that does not stand in a row's name.
- *The reader is asked:* a quoted sign; a name with a colon on Linux; the 64 words; whether a mark by `read.words` can ever be false; what exists here only for the window.
- *Done when:* the full gate on both systems; the usage and the three documents say it; **the quick look** (section 6), on this commit, is in the notes.

**DK27. The window onto the client.** In DK-C3b, on `phase-4` with chunks 1 to 3 in it ("DK7 before DK27"). **Done,** in two parts: DK-C3b-1 (`73517f8`) and DK-C3b-2 (`381b897`), with the changes of K298. The round trip below was not measured: it is owed to the quiet round (issue 176).

- *Files, all under `desktop/`:* `src/engine/answers.rs` removed; `engine/status.rs`, `engine/fetch.rs`, `engine/link.rs`, `engine/link/own.rs`, `engine/link/served.rs`, `engine/link/talk.rs` (one way to any engine: the client, over the channel); `query.rs` (`Want::line` becomes the builder); `model/engine.rs` (the library's types); `view/look.rs` and wherever an enum of the library is matched (each gets a fallback); `update/news.rs`, `view/top.rs` (the two points below); `tests/rules.rs` (the exceptions of B5 and B7 go; no `Query` built field by field); `README.md`.
- **Do:** The window asks its own engine, which serves since DK7, as it asks a found one. The input of the engine's process is no longer used for asking. The count of deadlines in the panel (risk 1) goes, with its cause.
- *Tests first:* the window's tests with the real library on a thread, as they are; `the_window_writes_no_line_of_the_protocol`; `a_question_is_made_by_the_builder`.
- *A rough figure, for the notes:* the round trip from the timing log before and after: a connection for each question is new for the window's own engine. Worse by more than a fifth is not handed in until the cause is named.
- *Done when:* green on the window's hosted check; 335 lines are gone; after "more rows" got no answer the thread goes back to the limit before, so that F5 and each renewal do not ask the same long question again; and after a question without an answer the rows on the screen are named as those of the earlier text, as after a refusal. Each of the two with its test first. What else issue 201 has, and issue 202, a list that comes by F5 or a renewal and is not shown from its top, went with the task DK-F5b (`f5b5780`), and what that leaves is in issue 249. The readers' points in issue 218 are done by DK-F4 (`07e2db0`); the engine's own figure of the first scan, issue 214, is DK-F4-2, and issue 221 is DK-F4-3.

**W39-2. The old way is closed.** **Done** (`1ed83ed`, pull request 216). *Files:* `crates/kojast-core/src/search.rs`, `crates/kojast/src/lib.rs`, `protocol.rs`. What the library gives its clients gets `#[non_exhaustive]`, or is no longer given out where only the engine should build it; which of the two for each type is decided here, with the reader. *Test:* a file of `crates/kojast/tests/` that builds a question field by field does not compile any more; the window's hosted check stays green. *Done when:* both.

**Chunk 3 writes** (`tracker/desktop/notes/chunk-3.md`), for chunk 4: how a term is added to the parser and to `read`, as a list of the places; where the fixed questions and the deliberate faults live; what the client gives out; the medians of the quick look.

### Chunk 4 (DK-C4): the engine's search forms

**Builds on:** chunk 3 (`tracker/desktop/notes/chunk-3.md`). **Read also:** `spikes/query/README.md` (E1: how each was fast); `crates/kojast-core/src/blocks.rs`, `blocks/search.rs`, `blocks/block.rs`, `index/map.rs`, `model.rs`. **Gives the owner:** `c:\code *.cs`, endings and kinds, orders by name and date, sizes and dates, from the command line on the day it lands. **Order:** DK-E2b, DK-E3, DK-E4, DK-E5.

| Id | Gives | Size |
|---|---|---|
| DK-E2b | Below a folder; the error `not_in_index` | 300; done with 498 |
| DK-E3 | Endings, `*.ending`, kinds, files or folders | 350 |
| DK-E4 | Orders by name and time, both directions, for any limit | 300 |
| DK-E5 | Size and time of change | 450 |

**The red tests go first, onto `task/dk-c4-red`:** all of them. After chunk 3 each of these texts is refused by name, so every test below can be written through `kojast search` before any code, and is red because it is refused. Each form's commit then brings its own.

**For each form, in its commit:** its part of `question.rs` and of `read`; the fast way in `blocks/search.rs`; the naive way in the map; its fixed questions in `xtask` and one deliberate fault seen red; its counting test (section 6); its line in the usage and its paragraphs in `docs/matches.md` and `docs/architecture.md`; new methods of the client's builder, never a public field (B3).

- **DK-E2b.** **Done** as DK-C4-1 (`b836184`, pull request 248); `read.below` is the folder in full (K-DK-C4-1-2), and what is left is issue 252. *Also:* `blocks.rs` (a folder's stretch, its end by binary search); `protocol.rs` (`not_in_index`, `read.below`). The error `not_in_index` carries the index's state and whether it is whole: during the first scan, or below a folder that was refused, the folder may exist and not be listed yet, and `docs/architecture.md` says that asking again can help. *Red:* `below_a_folder_with_and_without_a_closing_separator_is_the_same`, `two_folders_that_differ_only_in_case_are_both_searched`, `a_folder_the_index_does_not_have_is_an_error_and_not_an_empty_answer`, `a_folder_asked_for_while_the_scan_runs_is_an_error_that_says_the_index_is_not_whole`, `a_folder_is_compared_with_the_root_as_given_and_as_resolved`, `a_full_path_in_quotes_is_a_folder`, `the_root_itself_as_the_folder_is_the_whole_index`, each against the naive search. *Fault:* a folder's end one entry early. *The reader is asked:* a folder renamed between the reading of the text and the search; a folder that is named as a problem, and what the trust then says (N1, section 4); a path outside the root; a drive letter alone. **The check point of the chunk,** where a reader reads it.
- **DK-E3.** *Also:* a filter beside `blocks/block.rs`; new `crates/kojast-core/src/kinds.rs` (the tables of endings, each listed in `docs/matches.md`). *Red:* `ext:` on names where the ending also stands in the middle; `ext:.rs` and `ext:*.rs` read as `ext:rs`; `ext:mp*` and `ext:` alone refused; `*.rs` finds folders too; `folder:` alone; `audio:` equal to its table by the naive search. *Fault:* an ending matched in the middle of a name.
- **DK-E4.** *Also:* `Sort` in `search.rs` (name, modified); `protocol.rs` (`descending`, the two words of `sort`); `main.rs` (`--sort`, `--descending`). *Red:* the first 100 of a made-up tree by name and by time in both directions, against a full sort; names that are equal but for case; the first 1,000 equal to those of a full sort; no limit gives every match in order; `sort:` in the text beats the option, and `read` says which order was applied. *Fault:* the last row that fits is dropped. *In `docs/versions.md`:* a new field and new words of a request under protocol 2, with no release between: no rise; after a release they would raise it.
- **DK-E5.** *Also:* the filter; new `crates/kojast/src/zone.rs` and `zone/windows_calls.rs` (the bounds of a local day by the system's rule for that date; a fact test and its row in `docs/platform-facts.md`). The rule is read at each question, since an engine runs for weeks and a zone's rules change. A day begins at its first instant where midnight is skipped. The core stays without a clock: "now" and a day's bounds are handed to it. On Linux named days are refused by name until the zone's file is read (N1, section 4); spans counted back from now work everywhere. *Red:* a size at each bound and in a range; an entry without a size; `dm:7days` on a tree whose times the test sets; `dm:today` with a made-up rule across a change of the clocks, and on a day whose midnight is skipped; `dm:today` refused on Linux. *Fault:* a bound off by one second. *The reader is asked:* the second before midnight; a clock set back; a time in the future.
- **Done when,** for the chunk: the full gate on both systems; each command-line test, counting test and fault seen red once; the new tests 20 times in a row where threads are touched; the ledger's rows (F12 to F22, F37) named in the notes for the fold; **the quick look for plain searches, once, on the last commit.**

**Chunk 4 writes** (`tracker/desktop/notes/chunk-4.md`), for chunks 5 and 6: what `read` holds for each form, with one example each; the texts a built-in filter sends; what an order costs in the counting tests; what DK-O1 should look at first.

### Chunk 5 (DK-C5): the window's list, keys, columns and filters, and what the forms unlock

**Builds on:** chunk 2; for its last tasks chunks 3 and 4 (the notes of each). **Read also:** N1, for DK20, DK25 and DK26; the owner's answers 1 and 5; the map's tables "The list of results" and "Orders and columns" (section 2). **Gives the owner:** milestone 2, and the forms in the window. **Order:** first what chunk 2 left, issue 160, each point with its test first; then as the table.

| Id | The owner gets | Files, under `desktop/src` | Tests first | Size |
|---|---|---|---|---|
| DK13 | Everything's keys where they fit: Ctrl+Shift+C copies the path, Ctrl+C the path too until DK15 makes it the file, Ctrl+1 to Ctrl+6 the orders the window may give, Alt+Home. Keys that can be changed in the settings | `keys.rs`, `settings.rs`, `view/help.rs` | the table: no key twice, each in the help; a changed key in `update`; a key bound twice in the settings is refused with a line | 200 |
| DK14 | Several rows picked (Shift, Ctrl, Ctrl+A); what is done is done to all; their count and size in the bar; their paths copied | `model/results.rs`, `update/results.rs`, `view/list.rs`, `view/status_bar.rs` | `update`: Shift and Ctrl with arrows and clicks; a renewed list keeps the set by paths; a picture | 350 |
| DK15 | Properties (Alt+Enter), open with, the file itself on the clipboard (Ctrl+C, the owner's answer 5), a double click on the folder's column opens the folder; the menu built from one table of verbs | new `platform/shell.rs`, `platform/shell/windows_calls.rs`; `view/list.rs`, `keys.rs` | the table in `update`; on the hosted Windows machine the clipboard holds the list of files | 320 |
| DK16 | Columns shown, hidden, made wider and kept; the ending as a column | `model/results.rs`, `view/list.rs`, `settings.rs` | widths as today's `shares`; a picture for each set of columns | 300 |
| DK17 | Rename with F2; delete to the bin with Del, never for good (the owner's answer 1). Where the bin cannot take a file, the delete is refused and says so | `platform/shell.rs`, `update/results.rs`, `view/list.rs` | in a temporary folder: a rename is seen in the list through the engine's feed; a delete lands in the bin on the hosted machine; no path in the code deletes for good | 300 |
| DK20 | A bar of filters: one's own named texts, each with a short word and a key. A filter adds its text to what is sent, and the line under the box shows what was sent. The built-in ones (Audio, Video, Pictures, Documents, Folders, Changed this week) are texts for the engine and come when chunk 4 has landed | new `model/kept.rs`, `update/kept.rs`; `view/top.rs`, `settings.rs` | `update`: a filter's text is sent before the typed one; a picture | 280 |
| DK25 | What was typed is shown as the engine read it: the folder, the endings, the bounds, the order. Marks by the engine's words. The arrow in a column's title follows `read`; when `sort:` in the text won over a click, a line says so. While one types towards a good question (`c:\co`, `ext:`, `size:`), the refusals `unsupported` and `not_in_index` leave the last list in place, and the line under the box says what is not yet a question. "Search below this folder" in a row's menu; and a switch that puts "Search in Kojast" into the file manager's menu of a folder, by one value in the user's own part of the registry. `query::words`, `parts`, `quoted` and `lower` are removed (`hints` went with DK-F1, K295) | `query.rs`, `update/search.rs`, `view/top.rs`, `view/list.rs`, `platform/shell.rs`, `tests/rules.rs` | `update`: the line under the box from a `read`; `every_mark_is_one_of_the_engines_words`; `a_folder_half_typed_keeps_the_last_list`; the switch writes and removes its value under a name of the test's own | 300, and 230 removed |
| DK26 | Any column orders any number of rows, by the engine; rows come as one scrolls. `listing::arranged`, `settle` and the asking for every match are removed | `listing.rs`, `engine/fetch.rs`, `update/results.rs`, `tests/rules.rs` | `update`: a column chosen asks the engine and arranges nothing; `a_list_never_holds_a_row_the_engine_did_not_send` | 150, and 250 removed |

**The check point of the chunk** is the end of DK15. **Done when,** for each task: its tests are green, a new state has its picture (rule 11), a new key is a row of `keys.rs` and so in the help, and the README says what was added. **Done when,** for the chunk: the window's hosted check; a picture for each new state; the rules test with no exception left (if chunk 4 had landed). DK14 and DK16 add to each row that is drawn: the rough figure from the timing log before and after each goes into the notes, and worse by more than a fifth is not handed in until the cause is named.

**Chunk 5 writes** (`tracker/desktop/notes/chunk-5.md`), for chunk 6: what `model/kept.rs` holds, for the bookmarks; the table of verbs; which of its last three tasks were left for chunk 6, if any.

### Chunk 6 (DK-C6): the rest, and the one round of optimising

**Builds on:** chunks 4 and 5 (the notes of each). **Read also:** `docs/verification.md` and `bench/` for DK-O1; `tools/measure.ps1`. **Gives the owner:** what one keeps, and figures for every form. **Order:** the window's tasks as the table, then DK-O1.

| Id | The owner gets | Files, under `desktop/src` but for DK-O1 | Tests first | Size |
|---|---|---|---|---|
| DK18 | Search history: Alt+Down, back and forward, 500 at most. And what was opened through Kojast is counted, 2,000 paths at most: Enter with no row picked takes the row opened most often among those shown, else the first. A switch keeps neither, and one empties both | new `model/history.rs`, `update/history.rs`; `view/top.rs`, `settings.rs` (a file of its own beside the settings) | `update`: what counts as a search that was made; both bounds; the most-opened row | 350 |
| DK19 | Bookmarks: Ctrl+D, a menu, rename and remove; a bookmark keeps the text, the order and the view | `model/kept.rs`, `update/kept.rs`; new `view/kept.rs` | `update`; a picture | 250 |
| DK21 | The list written to a file: CSV, TSV, TXT, JSON; every match, or a line that says how many there were | new `platform/export.rs`, `update/export.rs` | the four forms on made-up rows; a name with a comma, a quote, a line break | 200 |
| DK22 | Light or dark by the system or by choice; size of text; always on top; full screen on F11 | `view/look.rs`, `settings.rs`, `keys.rs` | pictures in both | 150 |
| DK23 | One page of options for what the settings hold, the keys among them | new `view/options.rs`; `update/settings.rs` | `update`; a picture | 300 |
| DK24 | A list of roots, one at a time, each with its engine kept or let go (the owner's answer 4: one drive is enough, so it stays here) | `model/engine.rs`, `update/news.rs`, `view/top.rs` | with two made-up roots and the real library | 250 |
| DK-O1 | Every form measured on a quiet machine, and repaired where over its limit | the questions and musts of the bench (`xtask/src/bench.rs`, `bench/targets.toml`); then whatever in `blocks/search.rs` the figures point to | each repair with its test, first and red | 200, and the repairs |

- **The check point** is the end of DK21. **Done when,** for each window task: as in chunk 5.
- **DK-O1 is the engine's, under the phase's rules:** the bench's questions are a measuring script and get a reader; they are pushed first. **Then the chunk pauses:** the sessions are the orchestrator's, in one quiet round with `tools/measure.ps1` on both real trees and on Linux, with Everything 1.5 beside them, and with the window's figures that DK12 left (memory hidden and shown; key to screen after the key from anywhere). The figures of the experiment for "or", "not" and a word of the path are taken in the same round (the owner's answer 8); the experiment itself is the phase's task 14, in its own seat, and not this chunk's. Then the repairs follow as commits.
- **If the quiet round is days away,** the orchestrator may take the window's six commits as a pull request of their own: nothing in them waits for a figure.
- **Chunk 6 writes** `tracker/desktop/notes/chunk-6.md`: what is left of the map of section 2, and each finding of the round with its figure.
- **Done when:** `bench/RESULTS.md` has a row for each form and for today's plain searches on both trees and on Linux, with E1's figure beside it, and rows for orders of 1,000, 10,000 and 100,000; each is under its limit, or is named as missed with its cause and a task.

### In all

28 tasks of the window, 7,810 lines expected, tests included. 11 of the engine (DK1p, DK-E1, W39, W39-2, DK-E2a, DK-E2b, DK-E3, DK-E4, DK-E5, DK-E6, DK-O1): 2,700 lines outside tests, a reading that is done, and the repairs that DK-O1 finds. So 39 tasks in six chunks and one small task before them, 10,510 lines, with 2,150 moved and about 815 removed. The window has 7,675 lines today. Of the 39, DK27 and W39-2 come after chunk 3 as DK-C3b (K289), in three tasks (K297). Not in the count: the repairs made beside the chunks after Mark 5, DK-F1, DK-F2, DK-F3a, DK-F5a, DK-F5b and the first piece of DK-F4, and DK-F4-2, DK-F4-3, DK-F3b and issue 249, which are to come (K294, K297; X219).

**Moved against the coordinator's list of chunks, each with its reason:** DK27 waits for chunk 2, so that DK7's record exists before every engine serves, and so is a task after chunk 3 (DK-C3b). DK20 (the filters) is in chunk 5 as asked and so comes before DK19 (the bookmarks, chunk 6); it makes the file both use. DK24 stays in chunk 6 by the owner's answer 4. The quiet round of DK12 moved into DK-O1.

## 8. What is not planned, and the risks

**Not planned.** Every row of section 2 that says "not planned" has its reason here.

| What | Why |
|---|---|
| The file manager's own menu, a preview, thumbnails | Each loads other programs' code or decoders into the window's process: memory that grows, and faults that are not ours. The owner judges the window by its memory over weeks |
| Dragging a row out | It needs objects of the system's own kind, written by hand in some 300 lines of `unsafe`, or a crate that brings the whole of `windows`. Asked for again, it is a task of its own with its cost measured |
| Tabs, several windows, sessions, find in the results, a form to build a search | Each window or tab holds rows. One window, and history and bookmarks for what tabs are used for |
| Cut, paste, copy to, move to, many files renamed at once, undo, delete for good | Work of a file manager. Rename and delete to the bin are built (the owner's answer 1); the bin is the undo |
| Several drives in one list; unplugged drives; a start from a saved index and serving one; a list of changes; folder sizes; one's own list of folders to leave out | Each is another structure in the engine or an experiment that has not run (F26, F36, F40, F44, F45; N2). The ledger has them |
| "Or", "not", groups, a word of the path, several folders at once, wildcards, accents | No figure yet. The experiment for "or", "not" and a word of the path is scheduled for when chunk 4 has landed, and "not" is built first (the owner's answer 8). EX3 and E6 have not run. All are refused by name until built |
| Match case, whole words, whole name, begins with; depth, length of a name, empty folders, children | The data is held and nothing is measured (F30 to F35); no experiment of the phase covers them. Each needs its figure before a task |
| Regular expressions | The owner's word (O4, issue 70) |
| Times of making and last use, attributes; the type as the system names it | Bytes more for each entry (F38, F39), and the must of 80 bytes is missed at 90 already. The type is a call to the shell for every row drawn |
| Duplicates | Another structure (F41): every name compared with every other |
| A second order, the natural order of numbers, folders first | An order is the engine's (B6), and E1 measured one key only. Each is an experiment first |
| Every match in order, to scroll through millions | Measured and dropped as designed (F23): 165 / 804 ms. More rows are the same question with a larger limit, up to 100,000 |
| Run count and date run as columns and orders | To order every match by them the engine would have to hold the counts. The window counts what was opened through it and uses that for Enter only (DK18) |
| The text completing itself from the history | It fights with a search that answers at each key. The list of history gives the use (DK18) |
| A link that starts a search (`es:`) | It lets any page or document start the program with a text. The file manager's menu on a folder gives the use (DK25) |
| The engine's own time for an answer; the count of what a scan will find | The first is diagnostics, and the panel shows the round trip. The second the engine does not know before it has scanned |
| Colours by kind of file, fonts, twenty pages of options | Not what a day needs |

**Risks:**

1. **Memory over weeks.** Measured so far: 11 minutes, 15.2 to 16.1 MB (`tracker/phase-3/desktop.md`). Not measured: days, and hide and show thousands of times. *The plan:* every collection has a bound (rule 8); hidden, the window holds one page; DK12 measures two hours, and the owner's own week is the real test. Since DK27 every engine is asked through the library's client, which leaves no thread behind after a deadline.
2. **The engine's memory is the larger part:** 243 MiB on the whole drive, and on Windows the process shows about three times what the program holds after many changes [measured, ledger, part 3]. Not the window's to repair (W27b, W40). The panel shows it, which is how it will be seen.
3. **Drawing on the processor with large lists.** The table lays out only the rows in view, and only what changed is drawn: 9 to 12 ms from key to screen [measured]. The clean-up changes when a frame is drawn, and several picked rows and more columns add to each row. *The plan:* the timing log is read before and after DK4, DK14 and DK16; worse by more than a fifth is not handed in until the cause is named.
4. **`egui_cpu` is a young crate at 0.1.** The plan leans on what it documents: a frame while hidden, a close that can be cancelled, a `Renderer` that draws into a plain buffer. It cannot hide a window on Wayland [code: `can_hide`]; there the window is minimised. Going back to another way of drawing is `main.rs` and `app.rs`, which DK4 makes smaller.
5. **Coming to the front.** Windows lets a program take the keyboard only in some cases; after its own registered key it does [claimed, not checked]. If it does not, the window blinks in the taskbar and the key is useless. DK12's list has it checked by a hand before the chunk is called done.
6. **A second instance, and two engines.** Without DK10 two windows for two roots are two engines and twice the memory. Scripts and tests pass `--new-instance`, or the first test would take the owner's running Kojast for its own.
7. **An engine that stays.** The protocol has no request that ends a serving engine, and none is planned. So Kojast ends only what its record shows it started (DK7), by the process's id and start time together. What it did not start it names and leaves. If the record is lost, an engine stays until sign-out or until it is ended by hand, and the panel says which process it is.
8. **Start at sign-in without rights.** A value in the user's own part of the registry needs none [claimed; the hosted test of DK11 shows it]. A managed machine can forbid it; then the switch says that it could not be set.
9. **A hosted machine may not open a window.** From DK4 the pictures need none. What still needs one (the script of DK1b, the tray, the key, one instance, the soak) runs on the hosted Windows machine if it opens a window; DK1b finds out and says so, and what cannot run there is on DK12's list for a hand.
10. **Each pull request of the window runs the product's gate,** because `ci.yml` counts `desktop/*` as code, though the gate does not build it. With chunks it is a handful of runs, not 28. `ci.yml` is left alone by this plan: the change is a task of the pipeline, on T2-3's list (the coordinator's word).
11. **The forms land without their figures.** One could be slow by an order and be used for days before DK-O1. *The plan:* each is built the way E1 measured, each has a counting test that is red when it falls back to the slow way, the quick look guards today's searches, and the window shows the round trip of every search. What is never left for later is the first rule.
12. **Building may show N1 wrong in a detail.** The owner has read its essentials and it is built as written. What a task finds wrong is changed in the note in the same commit and said to the orchestrator. The window's part does not move: it sends the text and shows what the engine says of it.
13. **The protocol rises to 2 under a running Kojast.** After an update, an engine of protocol 1 may still hold the root. DK7 replaces one that Kojast started and names one it did not. Since DK1a the window takes the number from the library, so it cannot fall behind its own build.
14. **A chunk is a large pull request.** A reader may tire, and a fault found late sits under later commits. *The plan:* one commit for each task, each checked on a hosted machine; repairs as new commits; the rule checks from chunk 1 on, which catch the drift a reader would miss; a check point in each chunk, with a reader there in chunks 3 and 4; the engine's red tests read before its code; and one window test of each task seen red by the reader.
15. **Chunk 3 would have waited for chunk 2 at its end** (DK7 before DK27). So DK27 and W39-2 were cut out as a small task of their own, DK-C3b (K289), and chunk 4 can start without them: of its four forms only DK-E4 adds to what a question holds, and it is then built last.
16. **N1's length.** It is asked to be three pages; it has about 1,950 words, with the readings the reviewer asked for. Whether that prints on three pages was not measured.

## 9. Questions for the owner

### Answered on 2027-01-01

| # | Question | The answer | Where it is in the plan |
|---|---|---|---|
| 1 | May the window change files: rename, and delete to the bin? | **Yes,** in milestone 2, to the bin only and never for good | DK17 |
| 2 | When Kojast is quit from the tray, does the engine end? | **Yes.** Closing or hiding the window never ends it | DK8, DK7 |
| 3 | Which key from anywhere? | **Ctrl+Alt+Space,** changed in the settings; if another program holds it, the window says so | DK9 |
| 4 | Is a second drive searched each day? | **No, one drive is enough.** The list of roots stays where it is | DK24, in chunk 6 |
| 5 | Everything's keys, where Kojast has others today | **Everything's:** Ctrl+C copies the file, Ctrl+Shift+C the path, Esc puts the window away | DK8, DK13, DK15 |
| 6 | Tray and key by our own system calls, or by two crates? | **Our own,** no new crate (the coordinator) | section 4 |
| 7 | A sign of Everything's that Kojast has not built | **An error that names it,** for the window and the command line alike; such a name is found in quotes | N1; DK-E2a |
| 8 | "Or", "not" and a word of the path wait for an experiment (the phase's task 14: E2) that nobody had scheduled | **It is scheduled:** it runs when chunk 4 has landed, its figures are taken in DK-O1's quiet round, and "not" is built first | chunk 6; section 8 |
| 9 | From N1: named days (`dm:today`, a date) on Linux | **Accepted:** they work on Windows and are refused by name on Linux for now; spans such as `dm:7days` work everywhere | N1, section 4; DK-E5 |
| N1 | The design note, in its essentials | **Read by the owner; it is built as written:** one text, one parser in the engine, the answer says how it was read; a whole folder from the top; `ext:`, `*.ending`, `file:` and `folder:`, `size:`, `dm:` spans, `sort:`; all else refused by name; the protocol's number to 2, once. R16 is met | section 6; chunks 3 and 4 |

**The coordinator decided:**

- The change outside `desktop/` is a task of its own (DK1p). `desktop.yml` is allowed with a reader's look, is not a required check until it has been green ten times, and never needs a secret. `ci.yml` is left alone. W39 is this plan's, before the forms and after W26d2.
- A chunk lands as a task of the phase: the ids `DK-C1` to `DK-C6`, the branches `task/dk-c1` and so on, every commit's title beginning with the chunk's id, one squashed commit on `phase-4`, the branch kept.
- The red tests of chunks 3 and 4 go onto branches of their own; every commit of a chunk is checked on a hosted machine; a reader reads chunks 3 and 4 at their check points; in the window's chunks a reader sees one test of each task go red.

### Open

None.

## Sources

Everything 1.5, all of voidtools, fetched on 2027-01-01:

- The version and what is new: `https://www.voidtools.com/everything-1.5/`, `https://www.voidtools.com/downloads/`, `https://www.voidtools.com/Changes.txt`, `https://www.voidtools.com/forum/viewtopic.php?t=9787`.
- The search: `https://www.voidtools.com/support/everything/searching/`, `.../search_syntax/`, `.../search_modifiers/`, `.../search_functions/`; `https://www.voidtools.com/forum/viewtopic.php?t=9795`, `?t=10176`, `?t=10860`.
- The list, the keys, the commands: `https://www.voidtools.com/support/everything/results/`, `.../using_everything/`, `.../keyboard_shortcuts/`, `.../run_history/`; `https://www.voidtools.com/forum/viewtopic.php?t=10628` (the keys of 1.5), `?t=13987`, `?t=14491`, `?t=9798`.
- Bookmarks, filters, history, options, instances: `https://www.voidtools.com/support/everything/search_history/`, `.../options/`, `.../ini/`, `.../multiple_instances/`; `https://www.voidtools.com/forum/viewtopic.php?t=9789`.
- The indexes: `https://www.voidtools.com/support/everything/indexes/`, `.../folder_indexing/`, `.../index_journal/`, `.../result_omissions/`; `https://www.voidtools.com/forum/viewtopic.php?t=9796`.
- **Not settled from the pages:** whether 1.5 still takes `pic:`, `lastweek` and `last7days`; its default keys for the menu's switches. The running program would settle them; it was not opened for this plan.

Measured by this repository: `spikes/everything15/README.md`, `spikes/query/README.md`, `tracker/found-not-built.md`, `TRACKER.md` (Mark 1), `tracker/phase-3/desktop.md`.
