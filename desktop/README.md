# The Kojast desktop window

A native window to search the names below one folder as you type. It is a client of the engine (`kojast watch`): it holds no index and decides no match. It shows what the engine answers, and says so where it does something itself. Laid out by egui, drawn on the processor by `egui_cpu`: no web view, no browser, no local server, no graphics driver in the process.

It is a workspace of its own, outside the product's workspace and its gate, with the product's lints and one more, a function of at most 60 lines. Its tests: `cargo test` in this folder. On hosted machines `.github/workflows/desktop.yml` runs format, lints and tests on Linux and on Windows for every pull request that changes this folder or `crates/`, and again for each of its commits.

## Build and start

Both programs must be built in release, the engine from the repository's root and the window from this folder. The window's first build takes some minutes (it builds egui and winit); after that seconds.

```
cargo build --release -p kojast
cd desktop
cargo build --release
```

Both land in `target/release/` at the repository's root, side by side, and the window looks for the engine beside itself. From the root:

```
target\release\kojast-desktop.exe C:\Code        Windows, one folder
target\release\kojast-desktop.exe C:\            Windows, the whole drive
target/release/kojast-desktop /srv/projects      Linux
```

Write a drive as `C:\` without quotes: in `"C:\"` Windows takes the backslash and the quote for part of the name. Without a folder the window takes the one of the last time, and the first time it asks for one. `--help` shows the options in the window, since a program without a console has nowhere to print.

| Option | Does |
|---|---|
| `--connect auto` | The default: uses an engine that already serves the folder (`kojast watch --root DIR --serve`), and starts one of its own if none does |
| `--connect own` | An engine of Kojast's own: a new one, which ends with the window, or the one that serves the folder if Kojast started that. Never one that somebody else started: then there is none, and the page says what can be done. More below, "An engine of Kojast's own" |
| `--connect running` | Only uses an engine that already serves the folder |
| `--engine FILE` | The engine's program; without it the one beside the window, else the one on the `PATH` |
| `--settings FILE` | Where what is chosen is kept, in place of the user's own file (below) |
| `--show`, `--toggle`, `--search TEXT`, `--quit` | What the Kojast that runs is asked: to come to the front; to go if it is there; to search for TEXT; to end with its engine. A start with none of them is `--show` |
| `--new-instance` | A window beside the one that runs |
| `--background` | Starts with the window put away. It is what the start at sign-in uses |
| `--script FILE` | Plays key presses, clicks and pictures from a file, to measure or check the window the same way twice; the steps are listed at the top of `src/script.rs`. A script has no step that opens a file, except `key Enter` |
| `--timing-log FILE` | Writes one line for each list and for each time one reached the screen |

**What is kept.** The folder, which engine is used, the view, the order, the width of the name, the window's size and place, and whether the panel is open are there at the next start. A folder is kept whole, whatever way it was named. Two ways to name one folder can still be two folders to a second start, which then ends the engine and starts it anew: on Linux a path with `..` in it, since a link may stand before it, and on Windows another case of letters. A place that is on no screen any more is not used on Windows, and the system chooses one. On Linux the window asks for its old place without a look at the screens; what becomes of it there was not tried. They are in one JSON file, `%APPDATA%\Kojast\settings.json` on Windows and `$XDG_CONFIG_HOME/kojast/settings.json` on Linux (`~/.config` if that is not set), written at most once a second and at the end, through a file beside it and a rename. A field that is missing has its usual value, and one that the window does not know is passed over and stays there as it was written, also inside the order and the place. The file may be changed by hand while Kojast runs: a write reads it again and changes only the fields that were changed in the window since the last one, and what was written by hand takes effect at the next start. If one field was changed in both places, the window's value is kept. If the file is a link it stays one, the file it leads to is written, and on Linux that file keeps its rights. A write that failed is said in a line until one succeeds; it is tried again while the window is used, and at the end. A file that cannot be understood is left as it is, and the window says so in a line; at the start it then has the usual settings and keeps nothing, and while it runs it writes what was chosen once the file is put right. With `--script` nothing is read or kept, unless `--settings` names a file.

**The engine stays.** The window starts its engine as `kojast watch --root DIR --serve`, so `kojast search` and other programs can ask it too. It is noted in `engines.json` beside the settings as soon as it is started: its folder, its process, when that process began, and its version and protocol once it has said them. A window takes the engine that serves a folder for Kojast's own only if the number of the process that the engine names is in that file, and a living process has that number and that beginning. An engine that cannot be asked, or is of another protocol, names no number to this window: it is taken for Kojast's own if the file names an engine of that folder that still runs, and only a process that the file names is then ended. Windows that change the file at once do so one after the other, by a lock on `engines.json.lock`, which the system takes back when its holder ends. **Quit** (Ctrl+Shift+Q, or the button in the panel) ends the window and the engine that Kojast started; one that somebody else started goes on, and the panel says so. An engine of another protocol is replaced if it is Kojast's own, else a page names both versions. An engine that ended is started again after 1, 2, 4, 8 and 16 seconds, five times in ten minutes at most. With `--connect own`, and for a script without `--settings`, an engine that the window starts is started the same way, and the window ends it when it closes.

**What ends an engine.** Only one that Kojast started is ever ended, and it goes on through everything but these:

- Quit, in the window or in the icon's menu, and `--quit` from another start. Where no window runs, `--quit` ends every engine that `engines.json` names and that still runs, and says which. That can fail: it ends with 1 if an engine still runs after it, or if it could not find out whether a window runs (then it ends nothing), and says so; else with 0. Where a window runs, 0 says only that the window was told. A window started with `--new-instance` does not count as one that runs: `--quit` does not end it, but may end the engine that it uses, and the window then starts one again.
- Another folder, or another way to use an engine, chosen in the window: the engine of the one before ends, also if it was still starting. The window draws on meanwhile, and a folder that is chosen before that engine has ended calls off the look for the one between.
- "Start the engine again" in the panel: the new one takes its place.
- Another protocol: a window that needs another version of it replaces the engine that it finds.
- No answer. An engine of Kojast's own that runs by `engines.json` and does not answer may be on its way in another window, or hang. A window that finds it so waits for it for 20 seconds, as long as the window that started it does, and the page says that it waits for an engine of another window, until that one has ended. If the engine answers by then, it is used. If nobody serves the folder by then, the engine is ended, no other is started, and the page says that it does not answer. If it holds the folder and cannot be asked, it is ended and another is started. With `--connect own` it is the same; with `--connect running` the window waits as long, but ends and starts nothing. The whole wait can be longer. An engine that hangs while it holds the folder is ended after 26 seconds at the most, since a question to it takes up to 3 seconds before the 20 and again at their end. An engine that another window starts during the wait has 20 seconds of its own. Where the window that started an engine gives up first, a second one that waited for it starts one of its own and waits up to 20 seconds more for that, and the first may then wait as long again for the second's. Another folder or Quit ends the wait at once; closing the window during it takes up to 3 seconds. An engine that somebody else started is not ended: after 3 seconds without an answer the page names the folder and what went wrong, and no second one is started, since it could not serve the folder beside the first.
- A start that went wrong: an engine that was just started and is of another protocol, or has not answered within 20 seconds.
- A start again by itself: where the window took its engine for ended, the process is ended, if it still runs, before the next one is started.
- The end of the window, for an engine that it started and that is not to stay (`--connect own`, a script without `--settings`).

**Putting it away.** Esc puts the window away, whatever the box holds (it first closes the help or a menu, if one is open), and so does a file that has opened (a switch in the panel). On Windows there is an icon beside the clock: closing the window then hides it (a switch too), a click on the icon shows it again with its text selected, and its menu has the state of the index and Quit. **Ctrl+Alt+Space** shows the window from anywhere, and puts it away when it is in front; another key is `key_from_anywhere` in the settings, and an empty text is none. A key that another program holds is said in a line of the window.

**At sign-in.** The switch is in the index panel and in the icon's menu, and is off until you choose it. On Windows it is the value `Kojast` under your own `Software\Microsoft\Windows\CurrentVersion\Run`, on Linux the file `autostart/kojast.desktop` in your own settings folder; neither needs a right that you have not. It starts the Kojast of your usual settings. On Linux bring the window back with `--toggle`.

**One Kojast.** A second start hands what it was asked for to the one that runs, and ends; a Kojast with another `--settings` file is another one. Linux has no such icon and no such key: give `kojast-desktop --toggle` a key in the settings of your desktop. There closing the window ends it, unless the switch in the panel says otherwise, and on Wayland, where no program can show a window again that it has hidden, putting it away makes it small. Closing, hiding and the end of the window leave the engine, and a later window finds it.

**The long run.** `soak/` has a day's use as a script, and the job `soak` of `.github/workflows/desktop.yml` plays it for two hours on a hosted Windows machine and reads the memory each minute. It passes if the window made at least 2,000 rounds and its private memory stayed within 1 MB after minute 10; a run that was cut short, or whose engine was not found, is not judged and fails. It does not measure the icon, the key from anywhere, the settings file or an engine that serves others, since a script has none of them. It runs when the newest commit of a pull request changes that folder: write the date and the reason into `soak/run.txt`.

**Pictures of six states.** `scripts/no-folder.script` and `scripts/six-states.script` take six pictures of the window: without a folder, with a list, with no match, with the index panel, with the help, and in the tidy view. They are played on a tree of made-up names that `tests/same_pictures.rs` makes. The step `steady` draws what differs from run to run as one fixed word (what something took, memory, processor time, the number of a process, the versions, the paths of the machine) and times in UTC, and it keeps the pointer of the system out of the window, so that the pictures of two runs are the same pixel by pixel; the same file compares two folders of them. Neither is part of a usual `cargo test`, since the first opens a window: how to run them is at the top of that file.

**The recorded pictures.** `tests/pictures/` holds a picture of each of the six states, and the test `each_designed_state_draws_its_recorded_picture` (`src/view/tests.rs`) draws each state again and compares pixel by pixel. It opens no window and starts no engine: it makes the model of a state by hand, from answers as an engine writes them about a tree of made-up names, and draws the views into a plain buffer. So it is part of every `cargo test`, on Linux and on Windows, and it is the test of the views; the scripts above stay for what only a real window shows. Five of the pictures are the same pixels on both systems and are compared on both. The list's is recorded twice, `2-list-backslash.png` and `2-list-slash.png`: its bottom bar shows the whole path of the picked row, which the view joins with the separator of the system, so each of the two is compared only where that separator is the system's. A picture that changed on purpose is recorded again with `KOJAST_RECORD_PICTURES=tests/pictures cargo test each_designed_state` (the variable names the folder to write into), on Windows and on Linux for the list's, and is looked at before it is committed.

**An engine that is not to stay** (`--connect own`, a script without `--settings`) is ended by the window that started it when that closes. **A window that is ended from outside cannot do that, and leaves its engine running.** With `--connect own` it is in `engines.json`, so it is known as Kojast's own: `--quit` ends it where no window runs, and a later window uses it, also with `--connect own`, and ends it with Quit. A script without `--settings` has no such file: nothing notes its engine, and it has to be ended by hand. So has one whose window was ended in the moment between the start of its process and its entry in the file.

**An engine of Kojast's own** (`--connect own`) is the one that serves the folder if Kojast started it, in an earlier window or in one that still runs, and else a new one. One that was there is used and not ended, since another window may use it. A line above the list and the index panel then say that the window uses an engine that another window of Kojast started, and this follows:

- The folder is not scanned anew, and the engine can be an older build than `--engine` names. The panel has the version that it says, and not whether that is the version of the program `--engine` names.
- It goes on when this window closes. If another window started it with `--connect own`, it ends with that one, and this window then starts one.
- Quit in this window ends it, as it ends any engine of Kojast's own, also for another window that uses it.
- For a new one, end it first: `--quit` with the same `--settings` and no window running, or "Start the engine again" in the index panel. **Who measures with a script, `--connect own` and `--settings` runs `--quit` first,** or the figures may be those of an engine that has long been running.

An engine that somebody else started is neither used so nor ended. The same holds without a record, as for a script without `--settings`: nobody can know there whose an engine is, so beside another one `--connect own` has none. Of two windows without a record that start at the same moment one has an engine and the other has none, whatever `--connect` says, and its page says so; one that starts later with `--connect auto` uses the first's.

**No engine without a place to serve in.** The window asks every engine over the channel, its own too, so where an engine cannot serve there is none, and the page says why:

- There is no folder for it. On Linux that is a folder named by `XDG_RUNTIME_DIR`, or `/run/user/UID` where that is not set or is no whole path, and it has to be there; on Windows `LOCALAPPDATA` has to name one.
- The engine refuses. On Windows it does with the rights of an administrator that your other programs do not have: start Kojast without them. On Linux it does if others can enter that folder.

An engine that somebody else started stays, and the window cannot show its memory.

## What it searches

Names only, as the engine does: every word must be in the name, in any order and any case; a phrase in quotes is searched with its spaces. `All` shows every entry, `Tidy` the engine's tidy view, which leaves out what tools keep for themselves and counts what it leaves out. The engine orders by path, and by size with the largest first. The other orders (name, modified, smallest first, path backwards) are arranged by the window, and only when it holds every match (at most 100,000); else the list stays by path and a line says why. The first 200 rows are loaded and more come as you scroll, by asking the same question with a larger limit.

A full path (`C:\dir`, `/dir`), in quotes if it has a space, lists what is below that folder; of one that the index does not have the engine says so. Wildcards, a part of a path, `ext:` and the like, `|` and `!` are not in the engine: outside quotes it refuses such a text and names what it has not built, and the window shows its words under the search box. In quotes each of these is plain letters, so `"a|b"` finds a name that holds the sign; only a full path is a folder in quotes too. The rules are in `docs/matches.md`, "What a search matches". How the engine read a text it says with each answer (the field `read`), which the window does not use yet.

**A search the engine refuses** is shown by the engine's words. The rows of the earlier text stay on the screen, named as those of the earlier text, and only an answer takes their place. What the window does about a refusal it reads from the engine's `code`, never from the words: `too_large` ends the asking for more rows, and `busy` is asked again, three times at most, before it is said. A code the window does not know is an error like any other.

**The rows that stay are a still picture** of the search before the refused one. Scrolling them asks the engine for nothing and the line above them promises no more, and they are not renewed when files change. A refused text is not asked again by itself, F5 or a key does that; but one that the engine was too `busy` for is, when the index changes, since that passes, and its list then takes the place of the earlier rows. The line says whose rows they are: those of the earlier text, or, where the text is the same, of the earlier view or in the earlier order. If the same search was asked again and refused, the rows are its own, only older, and they are scrolled and renewed as ever. If it was the next rows of a list that were refused, or went without an answer, the line promises no more of them until the list is made again.

**A search without an answer** is said in a line, with the reason, until a list comes, another failure of a search takes its place, or another folder is chosen. Neither a `status` that the engine answers nor the wish for more rows takes the line away. The rows before it stay as after a refusal, and where there are none the page says that the search was not answered. F5 or a key asks again. That an earlier search was refused or went without an answer is not shown if it comes late, when something else is typed or chosen: that is still waited for. That no more rows can be had is said of one list: it stays, and the question is not asked again, while F5 or a change of the index has the same list made again, also when that fails. It goes with a list that a key asked for, or that is of another search or folder. A list of another search than the one before it is shown from its top, whatever asked for it.

## The keys

| Key | Does |
|---|---|
| typing | Searches; the keyboard is always the search box's |
| Up, Down, PgUp, PgDn | Pick a row |
| Ctrl+Home, Ctrl+End | The first and the last loaded row |
| Enter, Ctrl+Enter | Open; show in its folder |
| Ctrl+C, Ctrl+Shift+C | Copy the path; copy the name |
| Esc, F5 | Close the page, or put the window away; ask again |
| Ctrl+Alt+Space | From anywhere, on Windows: show the window, or put it away. Another key: `key_from_anywhere` in the settings |
| Ctrl+T, Ctrl+I, F1 | All or tidy; the index panel; help |

A right click on a row offers the same. A click on a column's title orders by it; the line between the titles of name and folder can be dragged.

## What each indicator means

**Under the search box.** How many names match, how many of them are loaded, how many the tidy view hides, and the order with who gave it. At the right, of the last search that a key asked for: `engine`, from the question being written to the first byte of the answer, as the window sees it; and `key to screen`, from the frame that read the key to the frame after the one that drew the rows. The engine does not say how long it took itself. What the system's compositor and the display add after a frame is handed over (up to one refresh) is not seen from the window.

**Amber lines under it**, only when there is something to say: that the list is partial, with the engine's reasons as sentences and counts, taken from the list's own answer; that the engine has not answered for some seconds; that the engine refused the search, and whose rows are still shown; that a search went without an answer; that the engine gave no status, which is asked for again by itself; that no more rows can be had; that the order chosen could not be given; with `--connect own`, that the engine is one that another window of Kojast started.

**The bar at the bottom.** The state of the index as the last `status` gave it, with `complete` or `partial`, the number of entries, entries a second during the first scan, what waits, and losses of events; then the private memory of the engine and of the window. A click opens the index panel.

| State | Means |
|---|---|
| First scan | The engine reads the folders for the first time; answers miss what it has not reached. The list is renewed as the index grows, and the moment the scan is over |
| Catching up | Changes wait to be applied; an answer can be older than the disk |
| Degraded | Some folders cannot be watched |
| Live | Every change the system reported is in the index |
| Saved | Loaded from a file and followed by nobody. No engine serves such an index today, so the window never shows it |

`partial` with `Live` is the usual state of a whole drive for an ordinary user: the folders the system refused are counted, and named in the panel. On a drive where much changes, `Catching up` with a count of losses is usual too: when the system drops events the engine lists the whole folder again, and says so until it is done.

**The index panel** (Ctrl+I). Which engine answers and whose it is, with the window's version, the engine's version and the version of the protocol. The state with its meaning and each reason. Entries, what waits, events applied, events lost and how long the last recovery took. How long the first scan took, as the engine says it, whoever started it; while it scans the line is "not over", and where it gives no figure, as one from before it had it, "the engine does not say it". The paths something is wrong with, in three lists, the first 200 of each and all on request. Memory of both processes (private, with the most it was, and in real memory), the engine's bytes for each entry, and how much of one processor each used between the last two answers to `status`. The timing of the last search in its parts, and fastest, median and slowest of the last 200.

Measured by the window, not said by the engine, and marked so on hover: the time to recover from lost events (no finer than the questions), all memory and processor figures (read from the system), all timings.

**How often `status` is asked:** every 250 ms during the first scan, every 500 ms while catching up, else every 2 s in front, 10 s behind other windows, 30 s when nothing of the window is seen. It asks for one path of each problem list, 200 while the panel is open. A list is renewed by itself when the status shows that the index changed, at most once a second and at most a twentieth of the time.

**An idle window** draws nothing: no frame without a key, a pointer, or news from the engine, and the cursor does not blink.

## What the window needs from the engine and does not have

Each is something the window wanted and the engine does not offer in protocol 2. None is faked. What the engine has and the window does not use yet is in the second table.

| Wanted | Why | Today |
|---|---|---|
| The engine's own time for an answer | To tell the engine's work from the way there and back | The window shows its own round trip and says so |
| The engine's memory in `status` | Memory of an engine that somebody else started | Shown for an engine that Kojast started, in this window or in an earlier one: the window reads it from the system. The engine names its process (`process`), by which the window knows whether it is Kojast's own, and not its memory |
| An offset or a continuation for a search | To load the next rows without asking for the first again | More rows are the same question with ten times the limit, up to 100,000 |
| Orders by name and by time, and both directions | Everything has them | Arranged by the window when it holds every match; else refused with a line that says why |
| Matching the path, wildcards, regular expressions, "or" and "not" | Everything's search | Not offered; the engine refuses it, and the window shows the engine's words |
| Filters by extension, size, date and kind | Everything's search | Not offered |
| More than one root in one engine | A machine has several drives | One window, one root |
| The matched ranges of a name | To mark what matched exactly as the engine matched it | The window marks the places of the words itself (`src/query.rs`) |
| The count of what a scan will find | A share done for the first scan | Entries so far and entries a second; no bar |
| Serving a saved index | To open a saved index in the window | No way: the state `saved` never reaches a window |

| The engine has | Today in the window | Until |
|---|---|---|
| The start of the first scan in `status` (`scan_began`) | Not shown | no task yet |
| The words of a search (`read.words`) | The window splits the text itself by the engine's documented rules (`src/query.rs`) | DK25 |

## How the code is arranged

By the Elm architecture: a model, messages, one update, views (`tracker/desktop/plan.md`, section 4). There are four kinds of code, and no piece is two of them:

| Kind | Where, under `src/` | Is | May not |
|---|---|---|---|
| The model | `model.rs`, `model/` | Plain data in five parts: `Search`, `Results`, `Engine`, `Screen`, `Settings` | Hold a channel, a thread, a file or anything of egui |
| The update | `update.rs`, `update/`, with `message.rs` | `update(&mut Model, Message, now) -> Vec<Effect>`: every decision of the window. A function under `update/` takes the parts it changes by name | Do input or output, read a clock, draw |
| The views | `view.rs`, `view/` | `fn(&Model, &mut Ui, &mut Vec<Message>)`: they read, draw, and say what the person did | Change the model, ask the engine |
| The shell and the system | `app.rs`, `engine/`, `platform/`, `process/`, `script/` | The one `egui_cpu::App`, the thread that talks to the engine, and what is asked of the system. They turn keys, news and frames into messages and carry out effects | Decide anything |

In a frame (`App::frame`) the news and the keys go to the update as messages, `view::draw` draws the model, and what the views said goes to the update, which asks for one more frame. The table of modules is at the top of `src/main.rs`. How a message, an effect, a key and a picture are added: `tracker/desktop/notes/chunk-1.md`, "How to add".

**The rules, each with what fails when it is broken.** `tests/rules.rs` reads the files, and shows each of its rules a made-up fault.

| Rule | Fails |
|---|---|
| A file has at most 400 lines outside its tests; one of over 250 lines has its tests beside it, in `tests.rs` | `no_file_is_long_and_a_long_one_has_its_tests_beside_it` |
| A function has at most 60 lines, and none is let off | the lint `clippy::too_many_lines`, with `clippy.toml`; `the_kinds_of_code_are_kept_apart` |
| No struct has over 12 fields | `no_struct_has_over_twelve_fields` |
| The four kinds are kept apart, by whatever name a part of the model goes in a view; a view reads nothing of the system; no key is read outside `keys.rs`; the update decides nothing by a version number; `unsafe` only in files named `windows_calls.rs` | `the_kinds_of_code_are_kept_apart` |
| Every message has a test of `update` | `every_message_is_named_in_a_test_of_the_update` |
| Whatever the model holds many of has a row in the table of bounds at the top of `model.rs` | `what_the_model_holds_many_of_has_a_row_in_the_table_of_bounds` |
| A crate has its row in the table below; the one crate taken by its path is `kojast`; the product does not know the window | `the_manifests_keep_the_window_and_the_product_apart` |
| The window has no protocol number of its own, writes and reads no line of it, holds neither end of the engine's lines, and takes no question apart. All it asks goes through the library's client. A line taken apart by hand, with no word of the protocol, is not seen: that needs a parser | `the_window_has_no_protocol_number_of_its_own`, `the_window_writes_no_line_of_the_protocol`, `the_kinds_of_code_are_kept_apart` |
| A question is made by the library's builder, and asks for what is typed and chosen | `a_question_is_made_by_the_builder`, `a_question_asks_for_what_is_wanted` (`src/query/tests.rs`) |
| A mark is a place where a word of the search stands in the name; a list holds the rows the engine sent | `every_place_of_every_word_is_marked_once` (`src/query/tests.rs`), `rows_as_sent_keep_their_order` (`src/listing/tests.rs`) |
| A designed state has a recorded picture | `each_designed_state_draws_its_recorded_picture` (`src/view/tests.rs`) |

**Where a channel's end may be:** the shell (`app.rs`, and `app/outside.rs` since the one file would have over 400 lines), the engine's thread (`engine.rs`, where its two channels are made, and `engine/worker.rs`), and the icon's thread, which hands back its window once (`platform/tray/windows_calls.rs`). The rules test names these files.

**The named exceptions,** each with the task of the plan that takes it away. They are in `tests/rules.rs`, which is red when one is needed no more:

| Exception | Until |
|---|---|
| `query.rs` takes the text apart as the engine does | DK25, when the window takes the words from the engine (`read.words`) |
| `listing.rs` gives the orders the engine lacks, and `engine/fetch.rs` asks for every match to do so | DK26, when the engine has those orders |

## The crates, each with its reason

| Crate | For |
|---|---|
| `egui` | The widgets and their layout |
| `egui_cpu` | Draws on the processor, only what changed, and shows it in a winit window. It took the place of `eframe` with OpenGL, whose graphics driver held most of the window's memory (finding X81) |
| `egui_extras` | The table that lays out only the rows in view |
| `egui_system_font_provider` | A font of the system for a name in a script the built-in fonts lack; the fonts are listed when the first such name is shown |
| `kojast` | The client that asks every engine, and the types of its answers |
| `serde`, `serde_json` | The settings and the record of engines are JSON |
| `chrono` | The local time of "modified" |
| `png` | The pictures a script takes |
| `windows-sys` | Windows only: memory and processor time of a process by its handle |

No crate under the GPL or the AGPL. `self_cell`, which the text layout brings, is offered under Apache-2.0 or GPL-2.0; it is taken under Apache-2.0.
