# Changelog

What changed for a user of Kojast. The form is that of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). There is no release yet. The top section is the phase in the making; 0.1.0 names what phase three delivered (`docs/versions.md`); the sections below it are the phases before versions, with the tracker archive that has the details named beside each.

## Unreleased: phase four

Protocol 2, saved file format 1.

### Added

- `kojast --version` prints the version and the protocol's number, and an engine names its version in its first line. The program of a build for a check names its features there too. What the numbers mean: `docs/versions.md`. <!-- L-V1-1 -->
- The errors for an answer that is too large, and for one that waited for others too long, have a field `code`: `too_large`, `busy`. <!-- L-W26d1-2 -->
- The answer to `status` ends with the engine's `version` and `protocol`. When a program and an engine speak different protocols, the message names the version and the protocol of both. <!-- L-V1-2-1 -->
- The desktop window keeps its folder, view, order, size and place, and its engine stays when it closes, so the next start is on a live index. <!-- L-DK-C2-1 -->
- On Windows an icon beside the clock and Ctrl+Alt+Space bring the window back from anywhere; a second start is handed to the first; it can start at sign-in. <!-- L-DK-C2-2 -->
- `kojast status [--root DIR] [--json] [--problems N]` asks the running engine how its index stands: the state, the entries, what may be missing and why, and which program answers: its version, its process, and when its first scan began and how long it took. <!-- L-DK-C3-1 -->
- A typed client in the library (`Client`, `Question`, `Answered`, `Unanswered`), which `kojast search` and `kojast status` use. A program that asks through it writes and reads no line itself. <!-- L-DK-C3-2 -->
- A full path in a search (`C:\dir`, `/dir`, in quotes if it has a space) lists only what is below that folder. One that the index does not have is an error with the code `not_in_index`, which says how the index stands, of a saved index too. <!-- L-DK-C4-1-1 -->

### Changed

- Two builds at a time on the build machine and none during a session: `tools/slot.ps1`, `tools/window.ps1`. No change to the product. <!-- L-T1-1 -->
- The gate: a fault in churn that none of the gate's three seeds can miss, a floor for the changes that race the first scan, one build for each form in a step, its whole output and the step times kept, and a count of the tests that did not run. <!-- L-T3-1 -->
- CI: a push to `main` or a phase branch runs the full gate and is never cancelled; a pull request of documents alone takes under a minute; long runs are started by hand, each alone. <!-- L-T4-1 -->
- `kojast index` names a folder that could not be listed for another reason than a refusal under the failed entries, no longer under the refused folders. <!-- L-W30a-2 -->
- On Windows a listed file whose name holds a colon, such as `12:30.log`, was an entry that a search found and is now a failed name: a search does not find it, and the answer is `partial`. <!-- L-W30a-3 -->
- On Windows an engine does not start if its folder cannot be listed for a reason that is neither a refusal nor that it is gone, and says why. Before, it started and named the folder as a problem. <!-- L-W30b-4 -->
- Answers over 256 KB are made one at a time. One that had to wait and is not made within 5 seconds is an error with the code `busy`. <!-- L-W26d1-3 -->
- On Linux, an index of a whole system that includes `/proc` or `/sys` is `partial`, as these do not report their changes. <!-- L-W30c-3 -->
- On Linux, folders in `unwatched_folders` because the limit of watches is reached, or because their file system does not report every change, are no longer tried again when a folder above them is touched. After you raise the limit, start the engine again: that is the sure way. They are also tried again after the system has lost events, and when the folder itself is touched or a folder above it is replaced. <!-- L-W30d-4 -->
- The lock for builds ends a command that runs too long and gives its place back; a measuring window that is ended from outside leaves no mark. No change to the product. <!-- L-T2-2-1 -->
- On Linux, `kojast watch` needs `/proc`. Where `/proc/self/mountinfo` cannot be opened, as in a bare chroot, it does not start and says so. <!-- L-W30m-3 -->
- The rows of a large answer are sent as they are made, so an answer with every row no longer takes its own size in memory. If something fails on the way the line has no end: a line without its newline is not an answer. <!-- L-W26d2-1 -->
- The 5 seconds of a search count until the first byte of its answer. So a very large answer on the engine's own output is no longer refused because its rows take long to write. <!-- L-W26d2-2 -->
- The desktop window says what the engine's refusal means by its code, keeps the list while a search is refused, and shows the versions of both programs. <!-- L-DK-C1-1 -->
- A question that gives up at its deadline leaves no thread behind; it is told as "no answer from the engine", with what was waited for. <!-- L-DK-C3-3 -->
- Protocol 2. A search text is read by one parser in the engine, and the answer says how, in its new field `read` (`kojast search` prints `read as: ...` after the rows). A sign outside quotes (`|`, `!`, `<`, `>`, `*`, `?`), a word with a colon (`ext:rs`) and a part of a path are refused by name with the code `unsupported` until each is built, and no longer looked for as letters; in double quotes they are letters still. A full path names a folder, see under Added. `kojast search --json` and `kojast status --json` pass an error of the engine on as a line of JSON with its `code`. <!-- L-DK-C3-4 -->
- The engine that the desktop window starts with `--connect own`, or for a script without `--settings`, serves like any other, so `kojast search` can ask it. The window ends it when it closes. <!-- L-DK-C3b-1-1 -->
- What the library gives out can no longer be built field by field or matched in full outside it, so a later field, kind, order, view, state or reason stops no program compiling. A `Query` is made by `Query::new` or by a `Question`. <!-- L-W39-2-2 -->
- A desktop window that finds an engine of Kojast's own still starting in another window waits for it as long as that window does, 20 seconds, says so, and uses it. One that hangs is therefore ended after up to 26 seconds, where it was 3.

### Removed

- `ask`, `Asked`, `NotAnswered`, `request` and `error_in` of the library; a program asks through `Client`. <!-- L-W39-2-1 -->

### Fixed

- On Windows one name with a colon or a backslash, as a disk written by Linux can hold, no longer ends `kojast index` and `kojast watch`. It is named under the failed entries and the rest is indexed (#37). Not tried on such a disk. <!-- L-W30a-1 -->
- A look at the indexed folder that fails for a passing error of the disk no longer ends a running engine. Such an error still ends it when the changes are read, and at the first look, when it starts. The folder is named in `unwatched_folders` with the reason until a look at it succeeds, and in most cases what failed below it meanwhile is then asked for again. Where it is not, it stays named and the answer `partial` (#45). <!-- L-W30b-1 -->
- The indexed folder stays named as a problem while it is tried again (#57). <!-- L-W30b-2 -->
- If the thread that reads the changes fails, the engine ends with an error that says so. Before, answers stayed `complete` (#42). <!-- L-W30b-3 -->
- A question whose answer is far over the 32 MB limit is refused at once, before its rows are gathered (#51). <!-- L-W26d1-1 -->
- A large answer that waited for others could say `live` and lack a change that the engine knew by then (#102). <!-- L-W26d1-2-1 -->
- What could not be read or watched while a folder above the indexed one was shut, or a disk failed for a moment, is in most cases asked for again also if that had passed before anybody noticed. It is tried once more for each failure: what fails again stays named and the answers `partial`, until something happens to it. Before, it could stay so after any such outage (#45). <!-- L-W30b-2-1 -->
- On Linux, when a folder above the indexed one was renamed away and back, with nothing put in its place, while nobody asked, answers could say `complete` with entries missing (#99), or a folder could stay unwatched without being named (#103). Now the engine ends and says that the root was gone, or goes on with everything. <!-- L-W30b-3-1 -->
- On Windows the errors for a network share that cannot be reached (53 and 67) no longer count as "the folder is gone": the answers are `partial`, and the folder is named under `failed_entries`, or under `unwatched_folders` if it is the root or something below it is known. If the share of the indexed folder itself drops, the engine still ends (#118). No real share was tried. <!-- L-W30b-3-2 -->
- On Linux, a folder on a network drive or another file system that does not report every change is named under the unwatched folders with its kind, and the answer is `partial`. Before, changes made by another computer were missed while the answer said `complete` (#35, which stays open for Windows). <!-- L-W30c-1 -->
- On Linux, when the system's limit of watches is reached, the reason says so and names the setting, no longer "No space left on device" (#65). <!-- L-W30c-2 -->
- On Linux, when the system's watches have run out, a change of the times or rights of a high folder no longer makes the engine read again every folder that has no watch (#49). <!-- L-W30d-1 -->
- A file that goes on failing no longer keeps the first scan from ending. The state is then `behind` and not `scanning`, and the file is named in `failed_entries` (#50). <!-- L-W30d-2 -->
- A file that could not be read for a moment, while a folder above it was read again, is looked at once more. Before, it could stay named, and the answers `partial`, after it could be read (#58). <!-- L-W30d-3 -->
- On Linux, what is mounted on a folder below the root, or unmounted, while `kojast watch` runs is found at once. Before, the answer kept what was there and said `complete` (#34). <!-- L-W30m-1 -->
- On Linux, a single file that is mounted into a watched folder, as containers do, is followed. If its file system does not report every change, or it cannot be watched, its folder is named under the unwatched folders and the answer is `partial`. Before, it kept its old size under `complete` (#112). <!-- L-W30m-2 -->
- On Linux, folders on Lustre, BeeGFS and the older shared folders of VMware (`vmhgfs`) are named as on another file system that does not report every change (#119, which stays open for others). <!-- L-W30m-4 -->
- The sort of a very large answer by size ends when the 5 seconds are over (#47). <!-- L-W26d2-3 -->
- On Windows, changes made through a short name that was set by hand while Kojast runs are followed (#36). <!-- L-W45-1 -->
- On Windows, lost changes that the system reports by an error have the folder read again and no longer end Kojast (#46). Not seen on a real drive. <!-- L-W45-2 -->
- On Windows, a name such as `a:b` that appears while Kojast runs is named under the failed entries, and no longer when it is gone (#37, in part). Not tried on such a disk. <!-- L-W45-3 -->
- On Windows, a file whose short name is taken away no longer keeps an old size in Kojast, but in the order under Known. <!-- L-W45-6 -->
- On Windows, a name with a backslash, such as `a\b` from a disk written by Linux, that appears while Kojast runs is named under the failed entries (#37). Not tried on such a disk. <!-- L-W45-2-1 --> <!-- L-W45-5 -->
- On Windows the window no longer freezes while the menu of the icon beside the clock is open, and the icon's thread ends at once when Kojast quits (#190). The quit of the whole program with the menu open is still to be tried by hand (#178). <!-- L-DK-F2-1 -->
- In the desktop window, scrolling the rows that stay after a refused search no longer asks for the refused text, and the line above them says what is earlier: the text, the view or the order. <!-- L-DK-F1-1 -->
- The window's help says that signs such as `*` are refused outside quotes and are plain letters in them. <!-- L-DK-F1-2 -->
- On Windows, a file that a program saves through a short path (with a name such as `ALONGN~1` in it), by deleting or renaming the old one and making it anew, is no longer missing from the index (#128), but for folders that are set to heed case (#158). <!-- L-W45-4-1 -->
- `kojast search` and `kojast status` say "no engine is running" only when that is known, but for the cases under Known (#230). While the only engine is still starting they wait for it, up to their 30 seconds, and then say so (#181); beside an engine of another version, or a file that cannot be read, they say that, with exit code 1 and no longer 3. <!-- L-W39-3-1 -->
- In the library, `Client` takes a deadline of any length; `Duration::MAX` was a panic (#182). <!-- L-W39-3-2 -->
- On Windows, if the folder in which engines are found is on a share that cannot be reached, that is said, and no longer "no engine is running" (#172). <!-- L-W39-3-3 -->
- What is written into the window's `settings.json` by hand while Kojast runs is kept, and so is a field it does not know; a settings file that is a link stays one; and settings that could not be written are tried again (#193). <!-- L-DK-F3a-1 -->
- On Windows, when a file that was written through its short name (such as `ALONGN~1`) loses that name, another file in the folder that is losing its own no longer keeps an old size (#204). <!-- L-W45-5a-1 -->
- After another folder is chosen in the window, an answer still on its way from the folder before is no longer shown as the new folder's, and no row opens in the old folder (#227). <!-- L-DK-F5a-1 -->
- A window started with `--connect own` has an engine also where Kojast had already started one for the folder: it uses that one and says so (#218). <!-- L-DK-F4-1 -->
- Quit in the window ends only the engine that the window asks; a process that was noted for the same folder is no longer taken for it (#228). <!-- L-DK-F4-2 -->
- An engine whose window was ended while it started, or that started at the same moment as another, is known later as Kojast's own (#218, #191). <!-- L-DK-F4-3 -->
- The window goes on saying that a search got no answer until one comes, and no longer says "No more rows" of another search or folder (#226). <!-- L-DK-F5b-1 -->
- A list of another search is shown from its top, also when it comes late, by F5 or by itself (#202). <!-- L-DK-F5b-2 -->

### Known

Faults and limits that a user can meet on this branch today. A number with # is the issue's on GitHub; one with X is a row of `tracker/phase-4/findings.md`.

- On Linux, the first `status` after events were lost can say `live` once, before the engine has read of the loss (X133).
- On Linux, if another folder has the path of the indexed one for a moment, and something changes in the real one meanwhile, the index can keep wrong entries or miss some, and folders can stay unwatched, while answers say `complete` and `live` (#115). <!-- L-W30b-3-3 -->
- On Windows, if the indexed folder itself is renamed away and back while nobody asks, a file or folder that changes in it meanwhile can go missing, and the answer still says `complete` and `live` (#44).
- On Windows, `kojast index` can replace a good saved index with a nearly empty one, which says `partial`, if the network share that it reads stops answering (#118).
- On Linux, a folder on a file system that does not report every change, but whose kind Kojast does not know, such as GPFS or the shared folders of Parallels, is not named: changes made by another computer are missed, and the answer still says `complete` and `live` (#119).
- `kojast index` can miss a folder that is moved inside the indexed one while it runs, with all in it, and the saved index still says `complete` (#41).
- The view `tidy` goes by the system and not by the drive in whether upper and lower case count, so on some drives it hides a folder of the user's own or shows one that a tool made (#40).
- A file with several names (hard links) that is written through one of them keeps its old size and time under the others, and the answer still says `complete` and `live` (#38).
- On Linux, if what is mounted on a folder is unmounted and another folder of the same name is mounted there while the engine is busy, before it has read the table of mounts once, the change can be missed and the answer still says `complete` (#122). <!-- L-W30m-5 -->
- On Linux, a device, a pipe or a socket that is mounted over a file, as containers do with `/dev/null`, is found with its kind, but its time of change is as it was last listed, and the answer still says `complete` and `live`. Its size is never given, as for every device (#132). <!-- L-W30m-3-1 -->
- On Windows, a change made through a short name that was set by hand is still missed if the name was set before Kojast started, outside the watched folder, or among changes that the system lost; the answer then says `complete` (#141). <!-- L-W45-4 -->
- On Windows, a file can still keep an old size, and the answer then says `complete`, if its short name was taken away and the program that did it kept the file open for longer (#142, #144), if the name went to another file in between (#143), or if a program deletes a file in a folder above and keeps it open meanwhile (#206). <!-- L-W45-7 -->
- On Windows, a file that a program saves through a short path can still be missing or keep an old size in rarer cases, and the answer then says `complete`: in a folder that is set to heed case (#158), if the program goes on writing through the handle with which it made and renamed the file (#157), or if the disk fails for a moment when its folder is looked up (#170). <!-- L-W45-8 -->
- On Windows, a name such as `a\b` that appears beside a folder `a` while Kojast runs is not named, and the answer says `complete` until the folder that holds both is listed again (#154). <!-- L-W45-2-2 -->
- On Windows, after a file is renamed, deleted or saved through its short name in a folder of 30,000 files, answers are `behind` for about 1.6 seconds (#237).
- On Windows, while many folders a second are made, used and removed in a folder with tens of thousands of files, answers stay `behind` and the engine uses most of one processor core (#153). <!-- L-W45-2-3 -->
- A file made a moment ago can be missing from an answer that says `complete`, until the system has reported it: `complete` means that all the system has reported is in the index (#164).
- On Windows, a program that renames a folder at the moment Kojast looks inside it can get "Access is denied". A second try works (#54).
- On Linux, Kojast takes one watch for each folder and sets itself no limit. The system's limit counts for all programs of one user together, so editors and build tools may find none left (#164). Not tried.
- On Linux, the names in a folder that can be listed but not entered are not found by a search. They are named under the failed entries, and the answer is `partial` (#164).
- Two engines can serve one folder, or `kojast search` may not find the engine that runs, if two shells name different folders in `XDG_RUNTIME_DIR` or `LOCALAPPDATA`, if the system removes that folder when you sign out, or if one folder is mounted in two places (#164). Not tried.
- If a part of the engine that lists folders fails, a program that asks sees only "the engine ended the connection too early". The engine's own output names the folder and the cause (#164). No case is known.
- Drives with exFAT or FAT, Linux folders that are set to ignore case, and Windows without long paths were never tried (#164).
- A desktop window that is ended from outside leaves running an engine that should have ended with it. A later window uses it, also with `--connect own`, and then does not scan anew; `--quit` ends it. After a script without `--settings` it has to be ended by hand (#211). <!-- L-DK-C3b-1-2 -->
- The desktop window has no engine where an engine cannot serve: without a folder of the user's own for it, or on Windows with an administrator's rights. The page says why. <!-- L-DK-C3b-1-3 -->
- If the window's file `engines.json` holds an entry that Kojast does not understand, or another program keeps it locked while an engine starts, that engine is not known as Kojast's own: `--quit` leaves it running and `--connect own` does not use it (#191, #255).
- In the desktop window, "No more rows" can stay above a list that is whole, and a list can load two steps of rows at once (#249).
- If an engine starts while `kojast search` or `kojast status` waits for another one that is still starting, they can say "no engine is running", or name one that has just ended (#230). Ask again.

## 0.1.0, 2026-12-31

Protocol 1, saved file format 1.

### Added

- **A desktop window**, in `desktop/`, built on its own (`desktop/README.md`): it searches the names below a folder as you type, over `kojast watch`, with the orders by path and by size, the tidy view, opening a file, showing it in its folder and copying its path. It shows the state of the index and what is wrong with it, how long each answer took, and the memory of the engine and of itself. It searches what the engine searches, names only, and says so where a text asks for more. It replaces the try-out window of `spikes/ui`.

### Fixed

- A file name with characters that change direction, are invisible or control a terminal can no longer be shown as another name. The text output quotes and escapes it; JSON has them as `\uXXXX`, with the same value.
- `kojast index` no longer counts a folder or file that was deleted while it ran as a problem, which made the index `partial`. If the root itself goes away meanwhile it is an error, and no index is saved.
- `kojast watch` no longer names a folder in `unwatched_folders` that it had already given up by the time the system refused to watch it.
- A name that could not be read, and was named for it, is forgotten altogether once a listing of its folder lacks it. It could stay in `unwatched_folders` and keep the answer `partial`.

### Changed

- **A search of the engine takes 1 to 7 milliseconds where it took 70 to 1,000, its first scan half the time, and it holds a third of the memory on Windows and half on Linux.** `kojast watch` holds the index in a new, compact form. Answers, their order and the saved file are the same as before. The figures, with the program Everything beside them, are in `tracker/phase-3/gate-b.md`.
- `kojast index` and `kojast search --saved` use the same form and do not gain by it: `kojast index` takes about a sixth longer, and a search of a saved file a little longer, since the file is read into that form first.
- An answer with every row of a large search (`--limit 0`) takes a fifth to a half longer than before: 0.4 s for 200,000 rows. With a limit it takes milliseconds.
- **Questions to `kojast watch` no longer hold up the changes.** Asked without pause, the index is right 5.9 s after 20,000 new files on Windows, where it was 6.6 s in phase two; asked now and then, after 4.1 s. What is left of the difference is the processor that such a program takes. Several programs are answered at the same time, not one after the other: with eight at once half the answers come in half the time, but the slowest of a hundred takes up to twice as long as before.
- An answer of `kojast watch` can lack a change of the last 20 milliseconds or so while many changes come. It says `behind` then, as it does for every change that is known and not yet in the index.
- A name of more than 60,000 bytes, or an entry in more than 65,535 folders, is an error that ends `kojast watch` and `kojast index`, and a saved index with one is refused. No system has such names; a file changed by hand can.
- **An error that is not a refusal no longer counts as one.** If a folder cannot be read for another reason than missing access (a passing input or output error, a path that is too long), what the index held below it stays, the folder is named in `unwatched_folders` and the answer is `partial`. If the details of one name cannot be read, the name stays and is named in `failed_entries`. Both were `denied` before, and the entries were removed. The engine asks again by itself.
- A change of a folder's own times or rights no longer makes `kojast watch` read everything below it again: the folder is listed by itself, and only what differs is read.
- `kojast watch` ends with an error if one of its listing threads fails; it went on with a folder that was never listed.
- For programs that use the library: `Index::save`, `load`, `status` and `status_text` and `Query::request` are the functions `save`, `load`, `status`, `status_text` and `request` of `kojast`. The types keep their names there, though some come from the new crate `kojast-core`, which is not for use by itself.
- A search with more than 64 words, not counting those within another, is an error. So is one that the engine has worked on for 5 seconds, with the writing of its rows; the engine goes on. So an answer with every row of a very large tree can now be that error: all of a system drive by size, 528 MB, took 7.5 s and is refused, and by path it takes 5 s, at the limit.
- A saved index in which a path is without its folder is refused, as one with a path twice was. Only a file made or changed by hand can be so. `kojast watch` and `kojast index` end with an error if they ever list such a path.
- For programs that use the library: what `walk` and `load` give is `SavedIndex`. Its `entries` is an `Index`, no longer a map: `rows()` gives the entries, `Index::from_rows` makes one. `search` can fail, and the results of an `Answer` are read with `results.rows()`.
- If one listing gives `kojast watch` the same name twice, only the last counts. Before, both were taken in turn.
- `kojast watch` lists the folders of a listing in the order of their names, not in the order the system gave them. So an answer during the first scan can hold other entries than before, and when the system's watches run out, other folders can be the ones in `unwatched_folders`.
- `kojast search --json` is an error if the engine's reply is not a line of JSON.

### Known

The open bugs, these among them, are the issues of the repository on GitHub (label `bug`); the number is the issue's.

- On Linux, a file that is changed through a shared memory map keeps its old time of change in the index while it is mapped, and the answer still says `complete`: the system reports the change only when the map is gone. On overlayfs, the file system inside containers, it never does if the descriptor was closed before the change: the old time stays until something else happens to the file, or its folder is listed again (`docs/matches.md`, decisions 6 and 11). So it was before this phase.
- On Linux, a file system mounted over a folder that is watched brings no event: what it holds is not in the index until the folder is listed again, and the answer still says `complete` (#34; repaired since, see phase four above). The same holds for a network drive below the folder (#35). Repaired since on Linux for the kinds of file system that Kojast knows, see phase four above; on Windows it still holds.
- On Windows, a name of one letter, a colon and more, such as `a:b`, or a name with a backslash in it, which only a disk written by another system can hold, now ends `kojast index` and `kojast watch` with an error; before, it was kept under a wrong path (#37; `tracker/phase-3/findings.md`, X25). Repaired since for a name met in a listing, see phase four above; one that comes only by an event is still missed.
- On Windows, a change made through a short name that was set by hand (`fsutil file setshortname`) is missed, and the answer still says `complete` (#36; `tracker/phase-3/findings.md`, X29). Repaired since for a name that is set while the engine runs, see phase four above.
- Programs that ask `kojast watch --serve` for every row of a very large tree at the same time make it hold all those answers at once: eight took 1.3 GB over 2.8 million entries, where one took 0.3 (#51; `tracker/phase-3/findings.md`, X72). Repaired since for the making of answers, see phase four above; those that are made are still held until they are read, up to 10 seconds.
- A folder below the root that was given up after such an error, and that gets no event afterwards, stays named until the engine is started again (#48).

## Phase two, 2026-12-29 (`tracker/week-2.md`)

### Added

- `kojast watch --serve`: other programs of the same user can ask the engine, over a pipe on Windows and a socket on Linux.
- `kojast search --root DIR` says which engine to ask. Exit code 3 says that none is running.
- Every answer has `total`, `truncated` and `limit`; `--limit N` changes the limit.
- `--view tidy` hides what tools make (`.git`, `node_modules`, build output, caches) and counts what it hid.
- `--problems N` says how many refused, failed or unwatched paths an answer names.
- `kojast watch` takes a request as a line of JSON.

### Changed

- **`kojast search QUERY` asks the running engine.** The saved index is read only with `--saved` or `--index-file`.
- **An answer has at most 100 rows** unless the request says otherwise.
- **A space in a query means "and".** Double quotes keep a text with its spaces.
- Answers of `watch` say `status`, `state`, `reasons` and `pending`, and are `complete` only if the index is live.
- In JSON, `refused`, `failed` and `unwatched` are now `refused_folders`, `failed_entries` and `unwatched_folders`: a count and the first ten paths.
- An option given twice is an error. `--record-feed` refuses a file inside the root.
- On `C:\Code` (about 640,000 entries): the first scan of `watch` takes 5.8 s, where it took 46; a search without a match 61 ms, where it took 259.

### Fixed

- On Windows, a folder that could be listed again could stay marked as refused, with what is in it missing.
- A first scan that never ended if the last folder it waited for was deleted.

### Known

- An engine that is asked without pause is right again only 6.6 to 7.2 s after a burst of 20,000 files.
- Asking the engine for all rows over its own input takes 326 MB at the peak, about twice what it holds at rest.

## Phase one, 2026-12-28 to 29 (`tracker/week-1.md`)

### Added

- `kojast index --root DIR` walks a folder and saves an index. Folders that refuse and entries that cannot be read are counted and named.
- `kojast search QUERY` searches the saved index by part of the name, in any case, with `--json` and `--sort size`.
- `kojast watch --root DIR` keeps an index in memory true while the disk changes, on Linux and Windows without admin rights, and answers lines on its input.
