# The desktop window beside Everything 1.5: the plan

Written on 2027-01-01, on `phase-4` at `758a2e0`. **A plan: nothing in it is built.** It is read by a reviewer before any code is written.

**What was asked.** The window uses the engine of this phase. Everything's features as a desktop program and as a search are set beside Kojast, and those that our engine can carry are planned and built. The model is Everything 1.5, the latest. When it is done the owner can start to use Kojast in place of Everything for part of the day. The code is arranged by a pattern that is common in Rust, with no class that does everything.

**The owner's word, as the orchestrator passed it on, on 2027-01-01:**

1. **The engine's search forms are built too** (below a folder, endings, size and time, orders by name and time). They are tasks of their own under the phase's rules, and their code starts when W26d2 has landed, since both change `protocol.rs`, `questions.rs` and `blocks/search.rs`.
2. **R16 still holds:** no search form is built before the owner has read the design. That design is the note N1, `reports/Design note, what a question can say.md`, written with this plan. The orchestrator puts its essentials before the owner before the first form is built. The window's own tasks do not wait for that.
3. **Building starts after the review, without waiting for him.** So the first tasks are written to be started as they stand.
4. **The engine stays apart from the window.** It is for the command line, the window, and perhaps an MCP server later. Every form is a feature of the engine for any client; nothing of the window leaks into the engine, and the window decides nothing of the engine's. Section 5, "The boundary", has this as rules, each with a check that can fail.
5. **See it working first, then one round of optimising, and no slop.** The builder of this plan builds the engine's forms too, as product code: test first, the first rule without exception, the lints, the hosted gate, a second reader. What is left out for now is the long measuring. Each form is built the way E1 found fast, with a cheap counting test, and one task at the end measures them all (section 6).

**Marks** are those of the ledger: [measured], [code], [claimed], [estimate]. What is said of Everything 1.5 is [claimed] from voidtools' pages, fetched on 2027-01-01 and listed at the end, unless a row says measured.

**Read with it:** the note N1 (above); `desktop/README.md`; `tracker/found-not-built.md` (the ids F1 to F47); `spikes/query/README.md` (E1); `tracker/phase-4/plan.md`, section 9 (Gate S).

## 1. Where the window stands

The window was built at the close of phase three (`ad59ba8`) and touched once since, for the version number (`8784225`). **Nobody has built or tested it against `phase-4` since:** the product's gate does not build `desktop/`, and no workflow does [code: `.github/workflows/`]. Whether it still compiles against today's `kojast` crate is not known. Task DK1 finds out, first of all.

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
| The engine's process id or memory in `status` | **half:** the version is there, the id and the memory are not | DK1 shows the version; DK-E6 the id |
| An offset or a continuation for a search | open; measured and dropped as designed (F23) | stays "the same question with a larger limit" |
| Orders by name and by time, and both directions | open; measured, "build it" (F21) | DK-E4, then DK26 |
| Matching the path, wildcards, regular expressions, "or" and "not" | open; the experiments EX2 and EX3 have not run; regular expressions wait (O4) | `*.ending` and a folder's path in DK-E2 and DK-E3; the rest after its experiment |
| Filters by ending, size, date and kind; below one folder | open; measured, "build it" (F12 to F20) | DK-E2, DK-E3, DK-E5 |
| More than one root in one engine | open; needs another structure (F44) | not planned; DK24 gives one root at a time |
| The words of a query, or the matched ranges | open | DK-E2 (the answer says how it read the text), then DK25 |
| A kind of refusal that a program can read | **met** by W26d1; the window is stale | DK1 |
| The count of what a scan will find | open; the engine does not know it | not planned |
| A typed client in the library | open: W39 is task 24 of the phase | W39 is pulled before the forms (section 6); DK27 is the window's half |
| Serving a saved index | open: N2, and EX2 has not run | not planned |

**Stale or wrong in the window against today's engine:**

- `answers.rs`: `is_too_large` and its comment (above); the head comment names W39 as a task of phase three.
- `desktop/README.md`: the row on refusals; the line counts of the modules.
- `link.rs`: the comment on `PATIENCE` gives the engine's deadlines as they were before W26d1. To be checked against `questions.rs` when DK1 builds.
- A served engine is asked through `kojast::ask`, which makes a connection for each question and can leave a thread waiting after a deadline [code: the comment on `ask`: "for programs that end soon"]. A window that stays for weeks is not such a program. W39's client is the repair; until then it is a risk (section 8).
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
| Below one folder | `C:\dir\ words` | no | (c) | F12, F22: 0.02 to 0.65 / 0.03 to 3.06 ms, limit 10 / 20 [measured] | DK-E2 |
| That folder typed in another case | yes | no | (c) | F14: up to 0.1 ms more [measured] | DK-E2 |
| Below several folders | `<"C:\a\" \| "C:\b\"> e` | no | (c) | F13: 0.43 / 0.65 ms [measured]; needs "or" to be written | after EX2 |
| A word of the path anywhere | a term with `\`; `path:`; Match Path | no: names only | (c) | F25: not measured; limit 20 / 40 | after EX2 |
| One ending, several endings | `ext:rs`, `ext:mp3;flac` | no | (c) | F15: 0.88 / 2.62 ms; F16: 2.27 / 9.30 ms; limit 10 / 20 [measured] | DK-E3 |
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
| Any order for any number of matches | "fast sorts" kept for name, path, size, time | no | (c) | F21: `e` by name 4.30 / 11.82 ms, by time 2.31 / 8.78 ms, first 100 rows, limit 10 / 20 [measured]; the other direction is F37, not measured | DK-E4, DK26 |
| Every match in order, to scroll through millions | yes | rows come as one scrolls, up to 100,000 | (c) | F23: 165 / 804 ms by name [measured], dropped as designed | not planned |
| A second order, natural order of numbers, folders first | Shift+click; options | no | (c) | not measured | not planned |
| The ending as a column | yes | no | (b) | read from the name | DK16 |
| Columns shown, hidden, made wider, put in order, and kept | yes | the line between name and folder can be dragged; nothing is kept | (b) | settings | DK6, DK16 |
| Keys for the orders | Ctrl+1 to Ctrl+9 | no | (b) | the table of keys | DK13 |
| Type as the system names it; time of making and last use; attributes | columns | no | (c) | F38, F39; the type is a call to the shell for each row | not planned |
| Any property as a column; columns with a formula | 1.5 | no | (d) | | |
| Thumbnails | three sizes | no | (d) | decoders for pictures in the window's process | |

### The list of results

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Open; show in its folder | Enter, double click; Ctrl+Enter | the same | (a) | never done by a hand yet | checked in DK12 |
| Enter in the search box | goes to the row opened most often | does nothing until a row is picked | (b) | Enter with no row picked opens the first | DK13 |
| Copy the whole path | Ctrl+Shift+C | Ctrl+C; the name on Ctrl+Shift+C | (a) | the keys as Everything has them | DK13 |
| Copy the file itself, to paste in the file manager | Ctrl+C | no | (b) | the clipboard's list of files, a system call | DK15 |
| Cut, paste, copy to, move to | yes | no | (b) | | not planned |
| Several rows picked | Shift, Ctrl, Ctrl+A, Space | one row | (b) | the model holds a set | DK14 |
| The matched text is marked | yes, in every column in 1.5 | in the name, worked out by the window from the engine's written rules | (a) | from the engine's own reading | DK25 |
| The picked row stays when the list is renewed | the selection is cleared on a new search | kept by its path | (a) | | |
| Properties | Alt+Enter | no | (b) | one call to the shell | DK15 |
| Open with | in the menu | no | (b) | one call to the shell | DK15 |
| A menu on the right button | the file manager's own, with other programs' additions | five items of its own | (a) | more items of its own | DK15 |
| The file manager's own menu | yes | no | (b) | loads other programs' code into the window | not planned |
| Rename | F2; many at once; a renamer in 1.5 | no | (b) | one at a time | DK17 |
| Delete | Del to the bin, Shift+Del for good | no | (b) | to the bin only | DK17 |
| Undo of what was done to files | Ctrl+Z in 1.5 | no | (b) | the bin is the undo | not planned |
| Drag a row into another program | yes | no | (b) | objects of the system's own kind, written by hand or a large crate | not planned |
| Jump to a name by typing in the list | yes | no | (d) | the keyboard is always the search box's, by design | |
| The bar at the bottom: how many; the size of what is picked | yes | how many; the state of the index | (b) | a sum over the picked rows | DK14 |
| Copy the paths of the picked rows as text | Ctrl+Shift+C | one row | (b) | | DK14 |

### What one keeps: bookmarks, filters, history

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Bookmarks: a search with its order and view | Ctrl+D; a sidebar in 1.5 | no | (b) | settings | DK19 |
| A bar of filters, each with a short word and a key | yes; several at once in 1.5 | `All` and `Tidy` | (b) | the bar and one's own filters now; the built-in ones need DK-E3 | DK20 |
| Search history | off by default; Alt+Down; back and forward | no | (b) | a bounded list in the settings | DK18 |
| What the window shows when it comes up | "Home": last or fixed | an empty box | (b) | settings | DK8 |
| A form to build a search; a menu of functions | Advanced Search | a page of help | (b) | | not planned |
| Tabs, several windows, sessions | 1.5 | one window | (b) | each holds rows | not planned |
| Find in the results | Ctrl+F in 1.5 | no | (b) | | not planned |
| A tree of folders beside the list | 1.5 | no | (c) | a scope (DK-E2); "search below this folder" in the menu gives the use | DK25 |
| A preview beside the list | Alt+P: pictures, documents, sound | no | (d) | decoders and other programs' code in the window's process | |

### The index, and what is shown of it

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Live changes without rights | yes, 0.37 to 0.91 s [measured] | 0.02 to 0.05 s [measured] (F7) | (a) | | |
| Whether the index is whole and current | not said: after a restart it shows an old index as current [measured, X131] | `complete` or `partial`, five states, reasons, the folders it cannot read by name (F11) | (a) | | |
| Progress of the first listing | a bar | entries and entries a second | (a) | a share needs a count the engine does not have | |
| Memory and processor of the program | not shown | both processes, with their most | (a) | for an engine found serving: its id | DK-E6 |
| Start from a saved index | 0.7 s for the whole drive, old and not saying so [measured] | scans at each start, 18.5 s [measured] | (c) | F26: EX2 (E4) has not run | after N2 |
| Read the index again now | Rescan, Force Rebuild | F5 asks again; losses are recovered by the engine | (b) | "start the engine again" in the panel | DK7 |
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
| Stays when its window is closed | "Run in background", a tray icon | closing ends the window and its engine | (b) | hide in place of close; a tray icon | DK8 |
| The engine goes on while no window is open | one process | only an engine somebody else started with `--serve` | (b) | the window starts its engine with `--serve` | DK7 |
| A key from anywhere | show, toggle, new window | no | (b) | one system call and a thread | DK9 |
| There after sign-in | "Start on system startup", to the tray | no | (b) | one value in the user's own part of the registry; a file on Linux | DK11 |
| One instance; a second start shows the first and hands it its arguments | yes | each start is another window and, for another root, another engine | (b) | | DK10 |
| What it had is there again | settings, the last search if wanted | nothing is kept | (b) | a settings file | DK6 |
| A service, or running with rights | to read the file system's table as a plain user | none, by design | (d) | | |

### Options, look, export

| What | Everything 1.5 | Kojast today | Kind | What it takes | Task |
|---|---|---|---|---|---|
| Dark and light | follows the system, or forced | follows the system, never pictured in light | (a) | forced, and pictured | DK22 |
| Size of text | Ctrl+=, Ctrl+-, Ctrl+0 | fixed | (b) | | DK22 |
| Keys can be changed | Options, Keyboard | fixed | (b) | the table of keys read from the settings | DK13 |
| A page of options | over twenty pages | none | (b) | one page, the few that matter each day | DK23 |
| Export the list | CSV, TXT, EFU; in 1.5 also TSV, JSON, HTML, M3U | `kojast search --json` at the command line | (b) | CSV, TSV, TXT, JSON from the window | DK21 |
| Colours by kind of file, fonts, rows in two colours | options | fixed | (b) | | not planned |
| Always on top, full screen | yes | no | (b) | | DK22 |
| Servers over HTTP and FTP, Everything Server, plugins, its SDK | 1.5: plugins | a pipe or socket for the same user (F8) | (d) | | |

**The counts:** 97 rows. (a) 18: Kojast has it. (b) 37: 29 with a task of the window, 8 not planned. (c) 31: 12 with a task of this plan, 6 that wait for an experiment or for the note N2, 13 not planned. (d) 11.

## 3. What "in place of Everything, each day" means

A day: the owner signs in and does not start anything. At some moment a file is wanted. A key brings the window up, the name is typed, Enter opens the file, the window goes away. That happens some dozens of times. Nothing else of Kojast is seen, and in the evening its memory is what it was in the morning.

**Without these the owner is back with Everything within a day:**

| # | What | Delivered by |
|---|---|---|
| 1 | It is there after sign-in, with nothing to start | DK11 |
| 2 | A key from anywhere brings it up, the search box has the keyboard, and the last text is selected so that typing replaces it | DK9, DK8 |
| 3 | The whole drive is searched, and the folder is remembered | DK6; the engine as it is |
| 4 | Enter opens the first row; Esc puts the window away | DK8 |
| 5 | Closing the window does not end the engine, and the next time it is up at once with a live index | DK7, DK8 |
| 6 | One Kojast, however often it is started | DK10 |
| 7 | Memory stays flat, for the window and the engine, and is shown | DK12; the panel as it is |
| 8 | It says when it cannot do what was typed, so that Everything is opened on purpose and not after a wrong answer | as today, and by the engine itself from DK-E2 |

**Milestone 1, "there all day":** tasks DK6 to DK12, on top of the clean-up DK1 to DK5. It needs nothing new from the engine. After it Kojast finds a file by words of its name on the whole drive and opens it, all day, from a key.

**What milestone 1 does not give,** and what the owner will still open Everything for: `c:\code *.cs`, endings, sizes and dates, an order by date over a whole drive, "not". The first four come with **milestone E**, the engine's forms DK-E2 to DK-E5, one after another, each usable from the command line and in the window on the day it lands. "Or", "not" and a word of the path wait for the experiment EX2.

**The order:** the clean-up; milestone 1, working from sign-in to an opened file; the forms; one round of optimising them against measurements. Then milestone 2, the list (several rows, the shell's verbs, columns, rename and delete), and milestone 3, what one keeps (history, bookmarks, filters, export, options). While the forms wait for W26d2 or for the owner's reading of N1, the window's next tasks are built.

**What it costs in memory each day** [measured, `TRACKER.md`, `tracker/phase-3/desktop.md`]: the engine 243 MiB for 2.77 million entries, the window 10 to 16 MB. Everything 1.5 holds 226 MiB for the same drive. The first scan after sign-in takes 18.5 s on a quiet machine, and longer while the machine is busy signing in; until it is over the window says "First scan" and answers with what it has. A start from a saved index (F26) would take that away and is not in this plan.

## 4. The design of the code

### The pattern

**Today** the window is one struct, `Window` in `window.rs`, that is the whole program: it holds the channels to the engine's thread, everything chosen, everything the engine said, the state of the list, the timings and the script player, and it implements the frame. The files under `window/` draw, and most of them take `&mut Window` and change it while they draw: 9 of its 17 drawing functions do, in 18 places [code]. This is how egui's own examples begin, and it is where a small egui program ends up. One part is already otherwise: `table.rs` changes nothing and returns what the person did (`Done`), and the thread that talks to the engine takes wishes and sends news over two channels.

**It should follow the Elm architecture: a model, messages, one update function, views.** It is the pattern Rust's interface libraries are built on or recommend:

- **iced** is built on it and names its four parts so: state, messages, update logic, view logic (`https://book.iced.rs/architecture.html`). Relm4 follows it for GTK.
- **Ratatui**, which draws anew each frame as egui does, documents it as a pattern for its programs (`https://ratatui.rs/concepts/application-patterns/the-elm-architecture/`).
- **egui** keeps no state for the program: "it is responsibility of the egui user to store the state" (`https://docs.rs/egui/latest/egui/`), and lets another thread wake the interface (`Context::request_repaint`). The largest egui program, Rerun's viewer, has its views send commands that one place carries out (`UICommand` and `UICommandSender`, `https://docs.rs/re_ui/latest/re_ui/enum.UICommand.html`).
- Its source: `https://guide.elm-lang.org/architecture/`.

"MVP" and "MVVM" are not it: they need widgets that live on and are bound to fields, which egui does not have, and they are not common in Rust.

**In this window it means four kinds of code, and no piece is two of them:**

| Kind | Where | Is | May not |
|---|---|---|---|
| The model | `model.rs`, `model/` | Plain data: what is chosen, what the engine said, what is picked, the settings | Hold a channel, a thread, a file or an `egui::Ui` |
| The update | `update.rs`, `update/` | `update(&mut Model, Message, now) -> Vec<Effect>`: every decision of the window | Do input or output, read a clock, draw |
| The views | `view/` | Functions that read `&Model`, draw, and return messages | Change the model, ask the engine, call the system |
| The shell and the system | `app.rs`, `engine/`, `platform/`, `script/` | The one type that implements `egui_cpu::App`; the thread that talks to the engine; tray, key, files, shell. They turn keys, news and ticks into messages and carry out effects | Decide anything |

A text field wants a `&mut String` in egui. The view gives it a copy and returns `Message::TextChanged` when it differs; a frame is drawn only when something happened, so the copy costs nothing that counts.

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
| `answers.rs`: the first line, the status, an answer, how far it can be trusted, the states (335 lines) | `protocol.rs`: `Hello`, `Report`, `Reply`, `Trust`, `State`; the library gives out the types and keeps their fields to itself | W39 gives a typed client (DK27) |
| `answers::PROTOCOL` | `kojast::PROTOCOL`, which the library gives out; a test in `xtask` compares the two texts | DK1 |
| `is_too_large`, by the error's words | `Refusal::code` | DK1 |
| The line that asks for the status, written by hand in `worker.rs` | `Request::line`, kept to the library | W39, DK27 |
| `query::words`, `parts`, `quoted`, `lower`: how a text is taken apart | `Wanted::new` and `words.rs` in the core | the answer says how it read the text (DK-E2, DK25) |
| `query::hints` and its table of Everything's functions: what the engine does not do | nothing yet | the engine refuses what it has not built (DK-E2, DK25) |
| `listing::arranged`, `settle`, and the asking for every match in `worker.rs`: orders the engine lacks | `Sort` has path and size | DK-E4, DK26 |

**What is sound and stays:** the modules that decide without input or output and have their tests (`query.rs`, `listing.rs`, `pace.rs`, `health.rs`, `figures.rs`, `format.rs`, `says.rs`, `script.rs`): 1,330 lines and 56 of the 85 tests. The worker's channels. The script player and the pictures, which become the views' test.

### The rules the new code keeps

1. **A file has at most 400 lines outside its tests;** the tests of a file over 250 lines stand beside it in `tests.rs`. A test in `desktop/tests/rules.rs` counts.
2. **A function has at most 60 lines:** `clippy::too_many_lines` is denied, with the threshold in `desktop/clippy.toml`.
3. **The four kinds are kept apart,** and the same test reads the files for it: nothing under `model/` or `update/` names `egui::Ui`, `egui::Context`, `std::fs`, `std::process`, `std::net`, a channel or `Instant::now`; nothing under `view/` takes `&mut Model` or names `Wish`; only `app.rs` implements `egui_cpu::App`.
4. **Every message has a test of `update` that opens no window,** written first and seen red.
5. **Every key is a row of one table** (`keys.rs`): the key, the message, the words for the help page. No key is read anywhere else.
6. **The window decides nothing the engine decides** (section 5). It applies no filter and fakes no form (K154 stands). A line of `update` that depends on what the engine can do reads it from the engine's answer, never from a version number.
7. **Everything the model holds has a stated bound:** rows 100,000, and the first page only while the window is hidden; history 500; timings 200; a note one. The rules test reads the table of bounds in `model.rs`.
8. **`unsafe` only in files named `windows_calls.rs`,** behind safe functions, each call with its reason, as in the product.
9. **No new crate** without a row in the README's table that gives its reason, its licence and what it costs in the window's memory and in build time, both measured.
10. **A state of the window that is designed has a picture** that a script takes on a made-up tree, and the hosted run compares it.

**New crates in this plan: none.** Tray, key, registry, shell verbs and the clipboard's list of files are calls of `windows-sys`, which the window has already; each needs one more feature of that crate and adds no crate to the lock file. The settings are JSON by `serde_json`, which is there. What was weighed and left: `tray-icon` with `global-hotkey` (MIT or Apache-2.0; on Linux they bring GTK and want its loop on the main thread, which winit has); `image`, for a preview; `drag`, for dragging out. On Linux the tray and the key from anywhere are not built: a second start with `--toggle` shows the first window, and the desktop's own settings bind a key to that.

## 5. The boundary

The engine is a product of its own. It is asked by the command line, by the window, and perhaps by an MCP server later. The window is one client among several. These rules hold for every task of this plan, the engine's and the window's, and each has a check that can fail.

| # | Rule | The check that fails when it is broken |
|---|---|---|
| B1 | **The window uses the `kojast` crate and nothing behind it:** what the library gives out of its client and its protocol. Not `kojast-core`, not a file of the engine read by its path | `desktop/tests/rules.rs`: `desktop/Cargo.toml` has one dependency by path, `kojast`; no file under `desktop/src` names `kojast_core` or a path into `crates/` |
| B2 | **The product does not know the window.** No dependency, member, type, option or comment in the engine's crates rests on `desktop/` | The same test reads the product's side: the root manifest has no member `desktop`, and nothing under `crates/` names it. Today it is so [code] |
| B3 | **A form is the engine's, for any client.** It is defined in the protocol and the library, can be asked with `kojast search` in the task that adds it, and is documented and tested there | The task's red test asks through the program `kojast search` (as `crates/kojast/tests/serve.rs` does) and is pushed alone. The pull request of an engine task changes no path under `desktop/`: the landing looks at the names of its files |
| B4 | **Nothing is in the engine because of how the window draws or pages:** no type, field, default, limit or wording | The second reader of each engine task is asked of every new public name, field, default and limit: which client other than the window uses it, and which command-line test reads it. A field of an answer that `kojast search` neither prints nor passes on with `--json` fails |
| B5 | **The window gets nothing the command line cannot ask.** Every line it sends is one `kojast search` could send | A test in `desktop/`: the line of each kind of question equals the one the library makes for the same `Query` (today `kojast::request`, then W39's client) |
| B6 | **The window parses no question.** It sends the text as typed and shows how the engine read it. It splits no words, knows no function of Everything, applies no filter and gives no order of its own | After DK25 and DK26 the rules test finds no `words`, `parts`, `hints`, no table of function names and no `arranged` under `desktop/src`. Until then those are the named exceptions, and the list only shrinks |
| B7 | **The window reads the protocol through one layer,** the typed client of the library (W39), which the command line uses too | After DK27: nothing under `desktop/src` reads a line of the engine or derives `Deserialize` for a type of the protocol. Until then one file does, `engine/answers.rs`, and the rules test allows no second |
| B8 | **The window holds no index and decides no match.** What it does to what the engine sent is drawing: which bytes of a name to mark, given the words the engine names | A test: every mark is a place where one of the engine's words stands in the name; a list never holds a row the engine did not send |

**What breaks it today.** From the engine towards the window: nothing; no file under `crates/` names the window [code]. From the window towards the engine, five things, each with the task that ends it:

| Today | Rule | Ends with |
|---|---|---|
| `desktop/src/answers.rs` writes the protocol's types a second time, 335 lines, because the library has no typed client | B7 | W39, DK27 |
| `answers::PROTOCOL` is a copy of the number, and `xtask/tests/packages.rs` reads the window's source to compare the two: so a change of the protocol must edit the window | B2, B3 | DK1: the window takes `kojast::PROTOCOL`, and that test goes |
| `is_too_large` reads the engine's words for people | B7 | DK1 |
| `desktop/src/query.rs` takes the text apart as the core does (`words`, `parts`, `quoted`, `lower`) and keeps a table of Everything's functions (`hints`) | B6 | DK-E2, DK25 |
| `listing.rs` and `worker.rs` give orders the engine lacks, over every match, and say so on the screen (K154) | B6 | DK-E4, DK26 |

**What becomes of `query.rs`.** Once the engine says how it read a text (the field `read`, DK-E2), DK25 removes `words`, `parts`, `quoted`, `lower`, `hints` and the table. `marks` stays: it is drawing, and gets the engine's words. `one_line` and `more_rows` stay: what to send and how many rows to ask for are the client's own. `Want::line` already calls the library and becomes a call of W39's client. Between DK-E2 and DK25 the window must not say of a text what is no longer true, so from DK1 on the line "looked for as plain letters" is shown only for an answer that carries no `read`.

**One thing the product's checks keep knowing of `desktop/`:** its version number, which `the_repository_has_one_version` compares by the versions scheme (`docs/versions.md`). It is a number of the repository, not a part of the engine.

## 6. The engine's forms

**The design is the note N1,** `reports/Design note, what a question can say.md`: what a question says on the wire, which of Everything's words Kojast takes and which it refuses, what an old window and a new engine do with each other, each form's measured figure and limit, and what is not decided. It is not repeated here. In one paragraph: the text as typed is the question, read by one parser in `kojast-core`; the answer says how it was read, in a field `read`; what is not built is refused with the code `unsupported` and never guessed; the protocol's number rises to 2 once, in DK-E2.

**How they are built,** by the owner's word of 2027-01-01:

- **As product code, by the builder of this plan,** each a task of its own under the phase's rules: a test pushed alone and seen red on the hosted machines, the lints, the full gate on both systems, a second reader (each changes the protocol or the index), a notes file. Nothing of it is in a pull request of the window (B3).
- **The first rule, without exception:** an answer never says `complete` and `live` when it is wrong or cut. A form the engine cannot answer exactly is refused, or the answer says what it did in `read`. Nothing is approximated in silence.
- **From the command line first.** Each form has its test through `kojast search`, its line in the usage text and its paragraph in `docs/matches.md` and `docs/architecture.md`, in the same task.
- **The checks learn it in the same task:** the naive search of the map (`index/map.rs`, `model.rs`), the fixed questions of `cargo xtask compare`, and one deliberate fault that the gate shows red.
- **The way E1 found fast, not a naive pass:** the end of a folder by binary search over the blocks (F22); an ending looked for as a word first and then checked (F15); kind, size and time read from their columns (F17 to F19); an order as one pass that keeps the best rows (F21). Nothing is copied from `spikes/query`: each function comes with its test.
- **No long measuring in these tasks:** no quiet-machine session and no comparison record for each. This sets aside, for DK-E2 to DK-E5 only, the phase's rule that the figure comes before the next engine task. In its place each task has a **cheap counting test** that is red when the form falls back to the slow way, and the panel of the window shows the round trip of every search, which is the rough figure one sees while using it. **DK-O1, at the end, measures them all.**

| Task | Gives | Unlocks in the window | Its counting test | What DK-O1 measures, and the limit |
|---|---|---|---|---|
| W39 | The typed client in the library, used by `kojast search` too. The phase's own task, pulled before the forms because B7 rests on it | DK27 | | |
| DK-E2 | The parser, `read`, `unsupported`, protocol 2, **below a folder** | DK25: what was typed shown as the engine read it; "search below this folder" | A search below a folder that holds a hundredth of a made-up index looks at no block outside that folder's stretch; its end is found without a walk of the depths | F12's questions: below the largest folder, a tenth, a hundredth, a thousandth, each with `e`, `readme` and nothing. E1: 0.02 to 0.65 / 0.03 to 3.06 ms. Limit 10 / 20 |
| DK-E3 | **Endings, `*.ending`, files or folders;** the tables of endings (`audio:` and its kin) | DK20: the built-in filters | For one ending, names are compared only where the ending was found as a word; no path is built for an entry that is not a row | `ext:rs`, `ext:mp3;flac`, `test ext:rs`, only folders, and a table of twenty endings, which E1 did not try. E1: 0.88 / 2.62, 2.27 / 9.30, 0.48 / 1.36 ms. Limit 10 / 20 |
| DK-E4 | **Orders by name and by time, both directions** | DK26: every column orders any number of rows | For a limit of 100 on a made-up index where every entry matches, at most 100 rows are made and no list of all matches is kept | `readme`, `e` and everything, by name and by time, both directions; the other direction (F37) was not measured. E1: 4.30 / 11.82 and 2.31 / 8.78 ms for `e`. Limit 10 / 20, and 25 where every entry matches |
| DK-E5 | **Size and time of change** | filters such as "changed today" in DK20 | A filter reads its column and builds no path for an entry it drops | over 100 MB, a range, changed today, the last seven days, each alone and with `e`; a range was not tried in E1. E1: 0.68 / 2.26 and 0.64 / 1.79 ms; 0.2 to 1.6 more on a word. Limit 10 / 20 |
| DK-E6 | `status` names the engine's process and when its scan began and ended. For any client: `kojast search` prints them with the status | memory of an engine that was found serving | | none: three fields |
| DK-O1 | **The round of optimising.** The forms' questions join the bench and its musts (`xtask/src/bench.rs`, `bench/targets.toml`); then sessions by `tools/measure.ps1` on both real trees and on Linux, on a quiet machine, with Everything beside them; a table reference / E1 / now for each form; each form over its limit is repaired, or is a finding with its figure and its own task | | | every row above |

## 7. The tasks

**Sizes** are expected new or changed lines, a first guess doubled as in the phase's plan (R19); a task that reaches twice its size stops at a green state and names the rest as `<id>-2`. **Every window task:** its own branch from the head of `phase-4`, one pull request, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` in `desktop/`, green on the hosted run of DK1; behaviour comes test-first; the README is kept true in the same pull request; decisions go into `tracker/desktop/notes/<task>.md`. Builds on the owner's machine go through `tools/slot.ps1`, and the hosted run is used in their place wherever it can be.

**The two tracks.** The window's tasks start at once and never wait for the engine. The engine's tasks start when W26d2 has landed and the owner has read N1. DK25, DK26 and DK27 are the only window tasks that wait for an engine task.

### The clean-up, before anything is added

| Id | The owner gets | Size | Needs |
|---|---|---|---|
| DK1 | A window that is built and tested on hosted machines and is true to today's engine | 310 | |
| DK2 | The engine's side of the window in small files | 120, and 2,150 moved | DK1 |
| DK3 | A model, messages and one update, with tests that open no window | 700, half of them tests | DK2 |
| DK4 | Views that read the model and return messages | 500 | DK3 |
| DK5 | The rules of sections 4 and 5, checked | 250 | DK4 |

**DK1. Built and tested on hosted machines, and true to today's engine.**

- **Files:** new `.github/workflows/desktop.yml`; `desktop/src/answers.rs`, `worker.rs`, `link.rs`, `window/panel.rs`, `window/bars.rs`, `script.rs`, `window/player.rs`; new `desktop/tests/pictures.rs` and `desktop/tests/pictures/`; `desktop/README.md`. **And two files outside `desktop/`,** to end a coupling (section 5): `xtask/tests/packages.rs` loses `the_desktop_speaks_the_protocol_of_the_engine`, and `docs/versions.md` its line on that test and its "known debt". The orchestrator says whether that part needs a reader of its own.
- **Do:** (1) The workflow: for a pull request that changes `desktop/**`, `crates/**` or itself, on Windows and on Linux: the three commands above in `desktop/`, then `cargo build --release -p kojast` at the root and the picture test. It is a new file and touches nothing of `ci.yml`. (2) Whatever does not build or pass against `phase-4` is repaired, and named in the notes. (3) `answers.rs` takes the protocol's number from the library (`kojast::PROTOCOL`) and reads `code` and `version`; "too large" is told by its code; a `busy` answer is asked again, three times at most, and then said. The line "looked for as plain letters" is shown only for an answer that carries no `read` of its own, so that it cannot lie when the engine learns a form. (4) The panel shows the window's version and the engine's version and protocol. (5) A script step `steady`: what differs from run to run is drawn as a fixed word (timings, memory, processor, process ids, the root's path) and times are shown in UTC. (6) The picture test makes a tree of made-up names in a temporary folder, plays one script for each of six states (no folder, a list, no match, the panel, the help, `Tidy` with hidden rows) and compares each picture with the one recorded.
- **Tested, first and red:** `a_refusal_is_told_by_its_code_whatever_its_words`, `a_busy_answer_is_asked_again_and_then_said`, `the_version_of_the_first_line_is_kept`, `an_answer_that_says_how_it_was_read_gets_no_line_about_plain_letters`, `a_steady_picture_is_the_same_twice`.
- **Done when:** both hosted jobs are green; six pictures are recorded for each system that can open a window; the README's row on refusals is true.
- **Not known, found out here:** whether the hosted machines draw the same pixels every time, and whether the Linux one can open a window at all (section 8). If pixels differ between machines, the job builds the base commit too and compares the two.

**DK2. The engine's side in small files.** Nothing changes in behaviour; lines move.

- **Files:** `worker.rs` becomes `engine.rs` (the types `Wish`, `News`, `List`, `Seen`, `Asked`, `Cause`), `engine/worker.rs` (the loop, with the gathering of wishes and the renewing as functions of their own), `engine/fetch.rs` (one list: the asking, the asking for every match, the arranging), `engine/status.rs`, `engine/timing_log.rs`, `engine/tests.rs`. `link.rs` becomes `engine/link.rs` (the choice), `engine/link/own.rs`, `engine/link/served.rs`, `engine/link/talk.rs`. `answers.rs` becomes `engine/answers.rs`.
- **Tested:** the 85 tests as they are, with only their `use` lines changed; the six pictures equal.
- **Done when:** no file under `engine/` has over 400 lines outside tests and no function over 60.

**DK3. A model, messages and one update.**

- **Files:** new `model.rs` (with `model/search.rs`, `model/results.rs`, `model/engine.rs` if it passes 250 lines), `message.rs` (`Message`, `Effect`), `update.rs`, `update/search.rs`, `update/results.rs`, `update/news.rs`, `update/tests.rs`, `keys.rs`; `window.rs` shrinks.
- **Do:** Every field of `Window` that is chosen, said by the engine or about the list moves into `Model`. `take_news`, `take_status`, `take_list`, `move_by`, `choose`, `toggle_panel`, `ask_for_more`, the ladder of Esc and the choice in `act` become arms of `update`. What they did to the outside becomes an `Effect`: ask the engine, open, show in folder, copy, set the title, close, take a picture, draw again after a time. `Window` keeps the channels and carries the effects out. The views still reach the model through the window; DK4 changes them.
- **Tested, first and red, without a window:** one test at least for each message, among them `escape_closes_the_help_then_empties_the_box_then_closes_the_panel`, `a_step_down_with_no_row_picked_picks_the_first`, `a_list_that_a_key_asked_for_is_read_from_its_top`, `a_renewed_list_keeps_the_picked_row_by_its_path`, `more_rows_are_wished_once_for_a_list`, `a_column_chosen_twice_turns_its_order`, `an_engine_that_ended_leaves_no_rows_and_no_state`, `every_key_has_its_line_in_the_help_and_no_key_is_bound_twice`.
- **Done when:** `Window` has no field of the three kinds; the six pictures are equal.

**DK4. Views read the model and return messages.**

- **Files:** `window/bars.rs`, `middle.rs`, `panel.rs`, `table.rs`, `look.rs` become `view/top.rs`, `view/status_bar.rs`, `view/help.rs`, `view/pages.rs`, `view/list.rs`, `view/panel.rs`, `view/panel/index.rs`, `view/panel/problems.rs`, `view/panel/memory.rs`, `view/panel/timings.rs`, `view/look.rs`. `window.rs` becomes `app.rs`. `window/open.rs` becomes `platform/open.rs`; `script.rs`, `window/player.rs`, `window/picture.rs` become `script.rs`, `script/player.rs`, `script/picture.rs`. The script's commands become messages.
- **Tested:** the six pictures equal; the tests of DK3 untouched.
- **Done when:** every function under `view/` has the form `fn(&Model, &mut Ui, &mut Vec<Message>)`; `app.rs` has under 250 lines and is the only file with a channel's end and `egui_cpu::App`; the README's table of modules is rewritten.

**DK5. The rules, checked.**

- **Files:** new `desktop/clippy.toml`, `desktop/tests/rules.rs` (the rules of section 4, and B1, B2, B5 to B8 of section 5 with their named exceptions); `desktop/Cargo.toml` (the lint); what still breaks a rule (`Player::play`, `script::step`); `desktop/README.md` gets "How the code is arranged"; the line on the window in `docs/engineering.md`.
- **Tested:** each rule is shown to see its fault once, in the notes: a file of 401 lines, a view that takes `&mut Model`, a second `impl egui_cpu::App`, a `use kojast_core`, a second file that reads a line of the engine.
- **Done when:** the rules test is green; the list of exceptions is empty for section 4 and holds only the three named in section 5 (`engine/answers.rs`, `query.rs`, `listing.rs`), each with the task that removes it.

### Milestone 1: there all day

| Id | The owner gets | Size | Needs |
|---|---|---|---|
| DK6 | What was chosen is there at the next start | 300 | DK5 |
| DK7 | An engine that stays, and that `kojast search` and agents can ask too | 250 | DK5 |
| DK8 | Closing hides; a tray icon; Esc puts the window away; Enter opens the first row | 400 | DK6 |
| DK9 | A key from anywhere | 200 | DK8 |
| DK10 | One Kojast | 250 | DK8 |
| DK11 | There after sign-in | 200 | DK6, DK8 |
| DK12 | The long run, measured, and the first day's list for a hand | 120 | DK7 to DK11 |

**DK6. Settings.** *Files:* new `settings.rs`, `platform/folders.rs`, `update/settings.rs`; `model.rs`, `app.rs`, `args.rs` (`--settings FILE`; the root of the settings when none is named). One JSON file in the user's own settings folder (`%APPDATA%\Kojast\` on Windows, `$XDG_CONFIG_HOME/kojast/` on Linux), written through a temporary file and a rename, at most once a second and at the end. It keeps the root, how to connect, the view, the order, the widths, the window's size and place, and whether the panel is open. *Tested first:* what is written is read back the same; a field it does not know is passed over; a file that is broken gives the defaults, a line that says so, and is left as it is; a script never touches the real file. *Done when:* a second start shows the window as it was left.

**DK7. An engine that stays.** *Files:* `engine/link.rs`, `engine/link/own.rs`, `view/pages.rs`, `view/panel.rs`, `update/news.rs`. The window starts its engine as `kojast watch --root DIR --serve` and asks it over the child's own input, as today; other programs reach it over the channel. Hiding or closing the window ends nothing. "Quit" ends an engine that this process started, by the handle it holds; an engine that was found serving is never ended by the window, and the tray says so. The first page lists the roots that engines already serve. The panel gets "start the engine again". *Tested first, 20 times in a row on each system, with the real library on a thread:* an engine started so answers over its input and over the channel; when the window lets go without "Quit" it still answers over the channel; a second start for the same root takes the one that serves. *Done when:* `kojast search` finds the window's engine.

**DK8. Hide, the tray, Esc and Enter.** *Files:* new `platform/tray.rs`, `platform/tray/windows_calls.rs`, `platform/tray/none.rs`, `update/window.rs`; `message.rs`, `keys.rs`, `app.rs`, `desktop/Cargo.toml` (features of `windows-sys`). On Windows a thread of its own with a window that is never shown holds the icon and its menu: Show, the state of the index in a line, Quit. A request to close is cancelled and the window hidden, if the settings say "stay in the tray". Hidden, the model lets go of all rows but the first page and asks `status` every 30 s. Shown, the box has the keyboard and its text is selected, and the list is asked again. Esc on an empty box hides. Enter with no row picked opens the first. On Linux there is no tray: closing closes, unless the engine stays (DK7). *Tested first:* in `update`: a close with the tray hides and cancels; without it ends; hiding lets go of rows beyond 200; showing selects the text; Esc walks its ladder to "hide". On the hosted Windows machine: the icon is added and removed without a fault. *Done when:* both; and by hand in DK12.

**DK9. A key from anywhere.** *Files:* new `platform/hotkey.rs` (a text such as `Ctrl+Alt+Space` into the system's numbers); `platform/tray/windows_calls.rs` (the key is registered on the tray's thread); `settings.rs`; `update/window.rs` (toggle: in front, hide; else show and take the keyboard). A key that another program holds is said in a line of the window and in the tray, never passed over. *Tested first:* the texts of keys; toggle in `update`; a fact test on the hosted Windows machine, `a_key_that_is_held_is_refused_the_second_time`. *Done when:* the fact test is green; by hand in DK12, that the window comes to the front and has the keyboard.

**DK10. One Kojast.** *Files:* new `platform/instance.rs`, `platform/instance/windows_calls.rs`, `platform/instance/unix.rs`; `args.rs` (`--show`, `--toggle`, `--search TEXT`, and `--new-instance` for scripts and tests); `main.rs`. A second start hands its arguments to the first and ends with code 0. On Windows a named object of the session and a message to the tray's window; on Linux a socket in the user's runtime folder. *Tested first:* on each hosted system, with the built program: a second start ends within 2 s and the first gets "show". *Done when:* green; on Linux `--toggle` is what the desktop's own shortcut runs, and the README says how.

**DK11. There after sign-in.** *Files:* new `platform/autostart.rs`, `platform/autostart/windows_calls.rs`, `platform/autostart/linux.rs`; `args.rs` (`--background`: hidden, the root of the settings, the engine started at once); the tray's menu gets the switch. On Windows one value under the user's own `Software\Microsoft\Windows\CurrentVersion\Run`; on Linux a file in the user's `autostart` folder. No rights are asked for: if a prompt appears, the task stops. *Tested first:* the line that is stored takes a path with a space and comes back the same; on Linux the file is written and removed in a temporary settings folder; on the hosted Windows machine only, a value under a name of the test's own is written, read and removed. *Done when:* green.

**DK12. The long run, and a hand.** *Files:* new `desktop/soak/day.script`; a job `soak` in `desktop.yml`, started by hand; `tracker/desktop/notes/DK12.md`. Two hours on the hosted Windows machine: 2,000 rounds of show, type, page, hide, with the window's and the engine's private memory read each minute by process id. *Done when:* after minute 10 the window stays within 1 MB; if not, the cause is named and is the next task. Then one round on the owner's machine when it is quiet, all figures in one go: memory hidden and shown, key to screen after the key from anywhere, with Everything 1.5's window beside it as the reference. And a list of eight lines for the owner's first day, each a thing no script can see: the key brings the window in front of a full-screen program, Enter opens a file, the tray survives a restart of the shell.

### Milestone E: the engine's forms, and their round of optimising

After milestone 1 in the order of work; built while milestones 2 and 3 wait. What each gives, its counting test and what is measured later are in section 6.

| Id | Gives | Size | Needs |
|---|---|---|---|
| DK-E1 | N1 read: by a cold reader, who tries to make it false, and by the owner, through the orchestrator. What they change is changed in the note and here. No code | a document | this plan |
| W39 | The typed client, in the library, used by `kojast search` (the phase's task 24, 300 lines there) | 300 | W26d2 |
| DK-E2 | The parser, `read`, `unsupported`, protocol 2, below a folder | 500 | DK-E1, W26d2; W39 if it has landed |
| DK-E3 | Endings, `*.ending`, kinds, files or folders | 350 | DK-E2 |
| DK-E4 | Orders by name and time, both directions | 300 | DK-E2 |
| DK-E5 | Size and time of change | 400 | DK-E3 |
| DK-E6 | `status` names the process and the scan's times | 100 | W26d2 |
| DK-O1 | The forms measured on a quiet machine, and repaired where over their limit | 200 for the bench, and the repairs | DK-E2 to DK-E5 |

- **DK-E2 owns:** new `crates/kojast-core/src/question.rs` (the terms of a text); `words.rs`, `search.rs`, `blocks.rs`, `blocks/search.rs`, `index/map.rs`, `model.rs` in the core; `protocol.rs`, `questions.rs`, `answer.rs` (`read` for people and as JSON), `main.rs` (the usage) in `kojast`; `crates/kojast/tests/serve.rs` and `tests/watch.rs`; the fixed questions of `xtask`; `docs/architecture.md` sections 6 and 7, `docs/matches.md`, `docs/versions.md`. Nothing under `desktop/`: the window takes the number from the library since DK1. *Red first, alone:* through `kojast search`, a made-up tree with two folders that differ only in case and a question below one of them, against the naive search. *Reader:* a folder that is renamed between the reading of the text and the search; a folder named as a problem; a path outside the root; a quoted sign; what exists here only for the window (B4).
- **DK-E3, DK-E5 own:** `question.rs`, `blocks/search.rs`, a filter beside `blocks/block.rs`, `index/map.rs`, `answer.rs`, the usage, the tests and the two documents. *Red first:* through `kojast search`, `ext:` on names where the ending also stands in the middle; a size at each bound. *Reader for DK-E5:* the second before midnight in a zone that is not UTC; a clock set back; an entry without a size.
- **DK-E4 owns:** `Sort` in `search.rs`, `blocks/search.rs`, `protocol.rs`, `main.rs` (`--sort`, `--descending`). *Red first:* through `kojast search`, the first 100 of a made-up tree by name and by time in both directions, against a full sort; names that are equal but for case.
- **Done when,** for each form: the full gate on both systems; the command-line test, the counting test and the deliberate fault, each seen red once; the new tests 20 times in a row where threads are touched; the usage and the two documents say it; the ledger's rows are named in the notes for the fold.
- **DK-O1 owns:** the questions and musts of the bench (`xtask/src/bench.rs`, `bench/targets.toml`; a measuring script, so with a reader), then whatever in `blocks/search.rs` the figures point to. The sessions are the orchestrator's, in one quiet window. *Done when:* `bench/RESULTS.md` has a row for each form on both trees and on Linux, with E1's figure beside it; each is under its limit, or is named as missed with its cause and a task.

### Milestone 2: the list

| Id | The owner gets | Files, in short | Tested | Size | Needs |
|---|---|---|---|---|---|
| DK13 | Everything's keys where they fit (Ctrl+Shift+C the path, Ctrl+1 to Ctrl+6 the orders, Alt+Home, Ctrl+Q, F11), and keys that can be changed in the settings | `keys.rs`, `settings.rs`, `view/help.rs` | the table: no key twice, each in the help; a changed key in `update` | 200 | DK8 |
| DK14 | Several rows picked; what is done is done to all; their count and size in the bar; their paths copied | `model/results.rs`, `update/results.rs`, `view/list.rs`, `view/status_bar.rs` | `update`: Shift and Ctrl with arrows and clicks, Ctrl+A, a renewed list keeps the set by paths | 350 | DK13 |
| DK15 | Properties, open with, the file itself on the clipboard, a menu built from one table of verbs | new `platform/shell.rs`, `platform/shell/windows_calls.rs`; `view/list.rs` | the table in `update`; on the hosted Windows machine the clipboard holds the list of files | 300 | DK14 |
| DK16 | Columns shown, hidden, made wider and kept; the ending as a column | `model.rs`, `view/list.rs`, `settings.rs` | widths as today's `shares`; a picture for each set of columns | 300 | DK6 |
| DK17 | Rename with F2; delete to the bin with Del. **Only if the owner says yes (question 1)** | `platform/shell.rs`, `update/results.rs`, `view/list.rs` | in a temporary folder: a rename is seen in the list through the engine's feed; a delete lands in the bin on the hosted machine | 300 | DK15 |

### Milestone 3: what one keeps

| Id | The owner gets | Files, in short | Tested | Size | Needs |
|---|---|---|---|---|---|
| DK18 | Search history: Alt+Down, back and forward, 500 at most, a switch to keep none | `model/search.rs`, `update/search.rs`, `view/top.rs`, `settings.rs` | `update`: what counts as a search that was made; the bound | 250 | DK6 |
| DK19 | Bookmarks: Ctrl+D, a menu, rename and remove | new `model/kept.rs`, `update/kept.rs`, `view/kept.rs` | `update`; a picture | 300 | DK6 |
| DK20 | A bar of filters: one's own named searches; the built-in ones as DK-E3 and DK-E5 land | `model/kept.rs`, `view/top.rs` | a filter adds its text to what is sent, and the line under the box shows what was sent | 250 | DK19 |
| DK21 | The list written to a file: CSV, TSV, TXT, JSON; every match, or a line that says how many there were | new `platform/export.rs`, `update/export.rs` | the four forms on made-up rows; a name with a comma, a quote, a line break | 200 | DK14 |
| DK22 | Light or dark by the system or by choice; size of text; always on top; full screen | `view/look.rs`, `settings.rs` | pictures in both | 150 | DK6 |
| DK23 | One page of options for what the settings hold, the keys among them | new `view/options.rs`, `update/settings.rs` | `update`; a picture | 300 | DK13, DK22 |
| DK24 | A list of roots, one at a time, each with its engine kept or let go | `model/engine.rs`, `update/news.rs`, `view/top.rs` | with two made-up roots and the real library | 250 | DK7 |

### The window takes what the engine gives

| Id | The owner gets | Size | Needs |
|---|---|---|---|
| DK25 | What was typed is shown as the engine read it; marks by the engine's words; "search below this folder" in the menu. `query::words`, `parts` and `hints` are removed | 250, and 230 removed | DK-E2, DK5 |
| DK26 | Any column orders any number of rows. `listing::arranged`, `settle` and the asking for every match are removed | 150, and 250 removed | DK-E4, DK5 |
| DK27 | The window reads no line itself: `engine/answers.rs` is removed | 150, and 335 removed | W39 |

**In all:** 27 tasks of the window, 7,300 lines expected; 7 of the engine (DK-E1 to DK-E6 and DK-O1), 1,850 lines, a note, and the repairs that DK-O1 finds; and W39, which is the phase's, 300. So 34 tasks and 9,150 lines, with 2,150 moved and about 815 removed. The window has 7,675 lines today.

**The order.** DK1 to DK5, one after the other. Then DK6 to DK12: milestone 1, working from sign-in to an opened file. Then the engine: W39, DK-E2 with DK25 straight after it, DK-E3, DK-E4 with DK26, DK-E5, DK-E6, each form usable on the day it lands; then DK-O1. Then milestones 2 and 3, in the order of their tables. **If the engine cannot start yet** when milestone 1 is done (W26d2 not landed, or N1 not read), the builder goes on with milestone 2 and comes back to the engine at the next task's end.

## 8. What is not planned, and the risks

**Not planned:**

| What | Why |
|---|---|
| The file manager's own menu, a preview, thumbnails | Each loads other programs' code or decoders into the window's process: memory that grows, and faults that are not ours. The owner judges the window by its memory over weeks |
| Dragging a row out | It needs objects of the system's own kind, written by hand in some 300 lines of `unsafe`, or a crate that brings the whole of `windows`. Asked for again, it is a task of its own with its cost measured |
| Tabs, several windows, sessions, find in the results, a form to build a search | Each window or tab holds rows. One window, and history and bookmarks for what tabs are used for |
| Cut, paste, copy to, move to, many files renamed at once, undo | Work of a file manager. Rename and delete are asked of the owner (question 1) |
| Several drives in one list; unplugged drives; a start from a saved index; a list of changes; folder sizes; one's own list of folders to leave out | Each is another structure in the engine or an experiment that has not run (F26, F36, F40, F44, F45). The ledger has them |
| "Or", "not", a word of the path, wildcards, case, whole words, accents, regular expressions | No figure yet (EX2, EX3, E6), or the owner's word (O4). They are refused by name until built |
| Colours by kind of file, fonts, twenty pages of options | Not what a day needs |

**Risks:**

1. **Memory over weeks.** Measured so far: 11 minutes, 15.2 to 16.1 MB (`tracker/phase-3/desktop.md`). Not measured: days, and hide and show thousands of times. *The plan:* every collection has a bound (rule 7); hidden, the window holds one page; DK12 measures two hours, and the owner's own week is the real test. An engine found serving is asked through `kojast::ask`, which can leave a thread behind after a deadline: until W39, the window counts such deadlines and shows the count in the panel.
2. **The engine's memory is the larger part:** 243 MiB on the whole drive, and on Windows the process shows about three times what the program holds after many changes [measured, ledger, part 3]. Not the window's to repair (W27b, W40). The panel shows it, which is how it will be seen.
3. **Drawing on the processor with large lists.** The table lays out only the rows in view, and only what changed is drawn: 9 to 12 ms from key to screen [measured]. Several picked rows and more columns add to each row. *The plan:* the timing log is read before and after DK14 and DK16; worse by more than a fifth is not merged until the cause is named.
4. **`egui_cpu` is a young crate at 0.1.** The plan leans on what it documents: a frame while hidden, a close that can be cancelled. It cannot hide a window on Wayland [code: `can_hide`]; there the window is minimised. Going back to another way of drawing is `main.rs` and `app.rs`, which DK4 makes smaller.
5. **Coming to the front.** Windows lets a program take the keyboard only in some cases; after its own registered key it does [claimed]. If it does not, the window blinks in the taskbar and the key is useless. DK9 has it checked by a hand before DK11 lands.
6. **A second instance, and two engines.** Without DK10 two windows for two roots are two engines and twice the memory. Scripts and tests pass `--new-instance`, or the first test would take the owner's running Kojast for its own.
7. **An engine that stays.** It is a child of the window's process, which lives from sign-in to sign-out; if the window is ended from outside, the engine stays and serves, and the next window finds it. It is ended only by "Quit", by signing out, or by hand. There is no request that asks a serving engine to end, and none is planned: it would be a new command in the protocol.
8. **Start at sign-in without rights.** A value in the user's own part of the registry needs none [claimed; the hosted test of DK11 shows it]. A managed machine can forbid it; then the switch says that it could not be set.
9. **The hosted machines may not open a window,** or may not draw the same pixels twice. Then the pictures are compared inside one job between the base and the head, or on Windows only, and the Linux window stays unverified, as it is today. DK1 finds out and says which.
10. **Each pull request of the window runs the product's full gate,** because `ci.yml` counts `desktop/*` as code, though the gate does not build it. It costs hosted time for each of 27 tasks. To change it is a task of the pipeline and the orchestrator's to decide.
11. **The forms land without their figures.** One could be slow by an order and be used for days before DK-O1. *The plan:* each is built the way E1 measured, each has a counting test that is red when it falls back to the slow way, and the window shows the round trip of every search, so a slow form is seen by whoever uses it. What is never left for later is the first rule: a form that cannot be answered exactly is refused.
12. **N1 may be turned over by its cold reader or by the owner.** Then DK-E2 follows the note as changed. The window's part does not move: it sends the text and shows what the engine says of it.
13. **The protocol changes under the window** (DK-E2, and W39 changes how it is read). Since DK1 the window takes the number from the library, so it cannot fall behind; what it shows of a new field waits for DK25, and until then it shows no line that could be false (section 5).

## 9. Questions for the owner

Only those that change the plan. Without an answer the recommendation is built, and each can be reversed by one task.

| # | Question | Recommended |
|---|---|---|
| 1 | May the window change files: rename, and delete to the bin? Everything does both. Until now nothing of Kojast changes a file | **Yes, both, in milestone 2,** to the bin only and never for good. Without it DK17 is dropped |
| 2 | When Kojast is quit from the tray, does the engine end? | **Yes:** its 243 MiB are given back, and a start scans again in 18.5 s. Closing or hiding the window never ends it. A switch keeps it running for those who ask it from the command line |
| 3 | Which key from anywhere? Everything sets none by itself | **Ctrl+Alt+Space,** changed in the settings; if another program holds it, the window says so |
| 4 | Is a second drive searched each day? | If yes, DK24 (a list of roots, one at a time) moves before milestone 2. Several drives in one list is the engine's F44 and is not in this plan |
| 5 | Everything's keys, where Kojast has others today: Ctrl+C copies the file and Ctrl+Shift+C the path; Esc puts the window away | **Everything's,** since the hands know them. Ctrl+C copies the path until DK15 can copy the file |
| 6 | Tray and key by some 200 lines of our own system calls, or by two crates? | **Our own:** no crate more, and nothing of GTK on Linux, where both are left to the desktop's own shortcut with `--toggle` |
| 7 | From N1: a sign of Everything's that Kojast has not built (`\|`, `!`, `*` beyond `*.ending`, a function such as `regex:`) is an error that names it, where today it is searched as letters. A name with such a sign is then found in quotes | **An error:** a wrong-looking "nothing found" is worse than a refusal, and a form built later then changes no old answer. The note has the other way and why it was left |

## Sources

Everything 1.5, all of voidtools, fetched on 2027-01-01:

- The version and what is new: `https://www.voidtools.com/everything-1.5/`, `https://www.voidtools.com/downloads/`, `https://www.voidtools.com/Changes.txt`, `https://www.voidtools.com/forum/viewtopic.php?t=9787`.
- The search: `https://www.voidtools.com/support/everything/searching/`, `.../search_syntax/`, `.../search_modifiers/`, `.../search_functions/`; `https://www.voidtools.com/forum/viewtopic.php?t=9795`, `?t=10176`, `?t=10860`.
- The list, the keys, the commands: `https://www.voidtools.com/support/everything/results/`, `.../using_everything/`, `.../keyboard_shortcuts/`, `.../run_history/`; `https://www.voidtools.com/forum/viewtopic.php?t=10628` (the keys of 1.5), `?t=13987`, `?t=14491`, `?t=9798`.
- Bookmarks, filters, history, options, instances: `https://www.voidtools.com/support/everything/search_history/`, `.../options/`, `.../ini/`, `.../multiple_instances/`; `https://www.voidtools.com/forum/viewtopic.php?t=9789`.
- The indexes: `https://www.voidtools.com/support/everything/indexes/`, `.../folder_indexing/`, `.../index_journal/`, `.../result_omissions/`; `https://www.voidtools.com/forum/viewtopic.php?t=9796`.
- **Not settled from the pages:** whether 1.5 still takes `pic:`, `lastweek` and `last7days`; its default keys for the menu's switches. The running program would settle them; it was not opened for this plan.

Measured by this repository: `spikes/everything15/README.md`, `spikes/query/README.md`, `tracker/found-not-built.md`, `TRACKER.md` (Mark 1), `tracker/phase-3/desktop.md`.
