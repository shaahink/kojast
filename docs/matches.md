# What "the index matches the disk" means

Status: approved by the owner on 2026-12-29; decision 11 and the memory map in decision 6 were added by the run on 2026-12-30 (K131). W3 and W4 implement this page; changing what counts as a difference means changing this page first. Marks: **[measured]** on the owner's Windows 11 machine (NTFS, no admin) or in the Docker image (ext4), output in `tracker/week-1.md` under W1. The fact tests F1 to F8 are in the last section.

## The claim

For a root that is live with no pending changes (defined below), seen as the user running Kojast:

1. The list of (path, kind) in the index equals the list on disk, except below folders that could not be listed.
2. The list of folders that could not be listed is the same on both sides.
3. Size and modified time are equal for every regular file, apart from the three exemptions below (decisions 5, 6 and 11).

**Zero differences** means zero of each: missing, extra or duplicate path, wrong kind, wrong size, wrong time, wrong unlisted folder. The compare prints all these counts and the number of exempt files. It runs once: a red result is never retried.

## Who is compared with whom

- **Driver:** the tree the test created. It knows every path, kind and size, which files it holds open, which names are hard links, and the times it set itself.
- **OS tool:** `find ROOT -mindepth 1 -printf` with NUL-ended records on Linux. On Windows `cmd /u /c dir /s /b /a` for paths, and a PowerShell script using .NET for kind, size, time and unlisted folders, because `dir` cannot give them all.
- **Index:** a dump of every entry, every unlisted folder and the status.

Driver against OS tool is checked first. If they disagree, the run fails as a test or platform surprise. Only a disagreement with the index is a product fault. Dump the index before running the OS tool: on NTFS, asking a file for its size can refresh a stale folder listing [measured].

## What must be equal

| Item | Rule | Checked against |
|---|---|---|
| Path | Relative to the root; the root itself is not an entry. Exact: bytes on Linux, 16-bit units on Windows. No case folding, no Unicode normalising. | Driver, `find`, `dir` |
| Kind | One of file, folder, link, other (pipe, socket, device). | Driver, `find` `%y`, .NET attributes and link type |
| Size, files only | Length in bytes, not space used on disk. | Driver, `find` `%s`, .NET `FileInfo` opened by path |
| Modified time, files only | Whole seconds since 1970 UTC, rounded down (Decision 1). | Driver where it set the time, `find` `%T@`, .NET `LastWriteTimeUtc` by path |

Without `/u`, `dir` turns names it cannot print into `?`; with it, even an unpaired 16-bit unit survives [measured].

**Decision 1: times are equal to the whole second, rounded down.** So that this cannot hide a missed edit, every content edit the driver makes must change the file's size or set its time to a different second. Alternative: compare at full precision, which is stricter but ties the index to storing 100 ns on NTFS and 1 ns on ext4.

**Decision 2: folder modified times are excluded.** Adding or deleting a child changes its parent's time and editing a child does not [measured], so an index would have to re-read the parent after most events. Alternative: include them, which would cost that extra read and a rule for its ordering.

**Decision 3: folder sizes, and size and time of links and of kind "other", are excluded.** They differ by system: a link's size is its target's length on ext4 and 0 on NTFS [measured]. Alternative: compare them per system, which adds rules for values nobody searches.

## Links and junctions

**Decision 4: a symbolic link or junction is one entry of kind link, and nothing below it is an entry.** This holds for broken links, loops, and links to folders outside the root. Alternative: follow them, which gives duplicate paths and needs loop detection.

`find` does not follow links by default. `dir /s` does follow them, and walks a loop until the path is too long [measured]. So the compare runs `dir /s /b /al` too and drops every `dir` line that lies below a listed link. A loop goes in its own small fixture.

## Hard links

**Decision 5: every hard-linked name is its own entry, and all must be present. After a write to the file, size and time must match only for the name last written through; the other names are exempt from both, even if the written name is later deleted.** Both systems report the write under that one name (inotify, `every_kind_of_edit_is_reported_under_the_name_used`; Windows, `a_write_through_one_hard_link_is_reported_under_that_name_only`; F2), and NTFS folder listings show the old size under the other names [measured]. The driver supplies the list of exempt names. Alternative: require all names to match, which needs file ids in the week-one index and a lookup from id to names.

## Files open for writing

**Decision 6: a file the driver holds open for writing must match on path and kind, but is exempt from size and time.** On NTFS the folder listing can lag the real size (`the_listing_of_an_open_file_is_old_until_the_file_is_asked`), and a plain write that nobody looks at can go unreported until the file is closed (`a_write_to_an_open_file_can_go_unreported_until_it_is_closed`). Setting the length or time, or anyone asking about the file, gets it reported while it is open, and then the closing can be silent. Alternative: require the current size, which Windows does not reliably offer without opening each file.

The exemption ends at close: after the next marker the file must match fully. The final compare of a churn run is made with every handle closed, so it has no open-file exemptions.

On Linux a shared memory map that can be written keeps its file open, also after the descriptor is closed: the time of change moves with the write, nothing is reported, and the closing comes when the last map is gone. Only then does this exemption end (`a_change_through_a_map_is_reported_when_the_map_is_gone` [measured], ext4).

**Decision 11: on Linux, a file on overlayfs that was changed through a shared memory map after the descriptor it was mapped from was closed is exempt from the time of change, until the next event about the file or the next listing of its folder by the index.** Path, kind and size must match. There the closing is reported with the descriptor, before the change, and nothing after it (`a_change_through_a_map_on_overlayfs_is_not_reported` [measured], kernel 6.6.87.2), so an index cannot know. The state stays `live`. The compare needs no rule for it: it refuses overlayfs (decision 10), and churn maps no file. Alternative: ask for the time of every file again and again, or look for maps in `/proc`, which shows an ordinary user only his own programs and a map only while it is there; both cost a pass over everything and still leave a gap.

## Folders that could not be listed

**Decision 7: such a folder is an entry like any other, is in the index's unlisted list, and has no entries below it in the index.** An entry below it counts as extra, even if a feed reported the name. Alternative: ignore whatever is below, which would hide names the user cannot list and leftovers from before access was lost. Could not be listed means refused by access. After any other error the folder is named with its reason, and entries below it may be stale.

A name that cannot be one name on this system, as `a:b` from a disk that Linux wrote is on Windows, is no entry, nor is anything below it. Met in a listing, it is named in `failed_entries`, so the answer is `partial`. An event about one, as `a:b` on Windows, has its folder listed again, and so it is named too. So is one with a backslash, `a\b`, unless there is a folder `a` beside it: then it cannot be told from `b` in that folder, and the answer can say `complete` until the folder that holds it is listed again (X-W45-2). The compare has no rule for such names: no fixture can hold one.

- Driver, OS tool and index must run as the same user. The Docker image runs as root, which can read everything, so tests with unreadable folders run all three under `setpriv` as an ordinary user.
- `find` names the folder on stderr and exits 1. `dir /s` skips it silently and exits 0 [measured], so on Windows the unlisted list comes from the .NET script's access errors.

## "Live with no pending changes"

All of these hold, in this order:

1. The driver has stopped and closed its handles, apart from any it lists as open.
2. The driver creates a new, empty marker file in the root, `.kojast-sync-N`, with N never reused.
3. The index has applied the marker's create event **from the feed**. Finding it in a folder listing does not count, since older events may still be queued.
4. After that, the index reports status `live` and zero pending work: no unapplied events, and no folder waiting to be listed or re-listed.

**Decision 8: "quiet" is proven by the marker plus zero pending work, never by waiting for silence.** If a feed overflows, the marker may be lost (F5); once the index is live again, the driver writes a new one. No quiet state within 30 seconds is a failure, and no compare is run. Alternative: wait until nothing has happened for a while, which is simpler but passes or fails by luck. This relies on each feed delivering events in order across folders, F1 (`events_arrive_in_order_across_folders` on Linux, `changes_between_two_reads_are_kept_in_order_across_folders` on Windows, `changes_by_several_threads_at_once_come_in_order_before_a_later_one` on both).

**Decision 9: markers are ordinary entries.** They stay on disk, and driver, OS tool and index must all list them. Alternative: hide them, which puts a test-only exception in the product.

## Where it runs

**Decision 10: Linux fixtures live on an anonymous Docker volume mounted under `/tmp`** (`docker run -v /tmp/kojast ...`), which is ext4. Plain `/tmp` in the image is overlayfs [measured]. Alternative: plain `/tmp`, which needs no option but does not test ext4.

**Out of scope for week one:** live drives that other programs are changing, network and mounted file systems inside the root, cloud placeholder files, folders that can be listed but not entered, alternate data streams, short (8.3) names, and created or accessed times.

## What a search matches

The text of a question is read by one parser, in the engine, for every client (`crates/kojast-core/src/question.rs`; the design is `reports/Design note, what a question can say.md`). **The answer says how the text was read,** in its field `read`, and `kojast search` prints it after the rows.

**Terms.** A text is split at spaces into terms. A term that begins with a double quote goes on to the next one, spaces included, or to the end if it is not closed. A quote elsewhere is an ordinary letter, and between quotes it is written twice.

**Words.** A term is a word unless a rule below makes it something else. An entry matches if its name, not its folder, contains every word, in any order, ignoring case. `read.words` has every word in lower case, the longest first, counted in bytes of UTF-8, and none twice, also one that stands within another and is not looked for by itself (`e readme`). Each of them stands in the name of every row, so a client marks names by this list and takes no text apart. More than 64 words, not counting those within another, are refused.

**What is no word is refused by name and never looked for as letters.** The error has the `code` `unsupported`. Words, a folder, endings and kinds are built so far (2027-01-02, DK-E3): the other forms that the design takes are told apart from the rest, so that the task which builds one turns its refusal into an answer and into a part of `read`. The rules are tried in this order:

| A term that | Is | Today |
|---|---|---|
| begins as a full path: with `/`, with two backslashes, or with a letter of `a` to `z` in either case, a colon and a separator; and, without quotes, that is such a letter and a colon alone (`c:`) | a folder: what is below it. Quotes keep its spaces, and it is still a folder | built, see below; a second one in the same text is refused: "below several folders is not built" |
| without quotes, begins with a letter, goes on with letters, digits or hyphens, and then has a colon | a word with a colon. The design takes `ext:`, `file:`, `folder:`, `size:`, `dm:`, `sort:` and the kinds `audio:`, `zip:`, `doc:`, `exe:`, `image:`, `video:` | `ext:`, `file:`, `folder:` and the kinds are built, see below. Any other is refused and named, whatever the word: `size:`, `regex:`, `nosuchword:`. No list of the words that other programs know is kept |
| without quotes, is `*.` and an ending that has no sign and no separator | names that end so | built, see below |
| without quotes, holds one of the signs `!`, `*`, `?`, `<`, `>` or the upright bar | "not", any letters, any letter, a group, "or" | refused; the first sign of the term is named |
| without quotes, holds a backslash or `/` and is no full path (`src/main`) | a part of a path | refused |

**Below a folder.** `c:\code report`, `"c:\my dir" report` and `/srv/dir report` find what is below that folder, at any depth; the folder itself is not below itself. With or without a closing separator it is the same, and the root as the folder is the whole index. Case is ignored name by name, as for words, so of folders that differ only in case all are searched.

- **By which root.** A folder is told by the root as the engine was given it, or as the system resolves it (on Windows with the `\\?\` in front or without it), and by no other spelling: one through another link, a short name (`PROGRA~1`), a mapped drive or `..` is not in the index. A saved index knows only the root as it was given.
- **`read.below`** is the folder as the text named it, with the system's separator and none at its end, and for the root the root as it was given. A client leaves the folder out of what it marks: only `read.words` stand in the names.
- **A folder that the index does not have is an error and never an empty answer:** "the index of ROOT has no folder X", with the `code` `not_in_index`. That is also said of a file, and of a folder outside the root. Whether it is on the disk the engine does not know. The error has the index's `state` and `status` as an answer has them: while the `status` is `partial`, as during the first scan or beside a folder that was refused, the folder can still be there, and asking again can help. A saved index says the same of itself: whether the walk that made it could read everything.
- **The `status` of an answer stays that of the whole index:** it can say `partial` for a problem elsewhere.

**Endings.** An ending is what a name has after a dot, to its end. Case is ignored as for words.

| A text | Finds | `read` |
|---|---|---|
| `ext:rs` | files whose name ends in `.rs`, and no folder, link or other entry | `"endings":["rs"]` |
| `ext:mp3;flac` | files that end in one of them | `"endings":["flac","mp3"]` |
| `*.rs` | every entry whose name ends in `.rs`, a folder as well as a file | `"name_ends":".rs"` |
| `audio:` and the other kinds | what `ext:` with the whole table below finds | `"endings":[...]`, the whole table |
| `file:`, `folder:` | files alone, folders alone; a link is neither | `"kind":"file"`, `"kind":"folder"` |

- **A dot, or a star and a dot, before an ending is passed over:** `ext:.rs` and `ext:*.rs` are `ext:rs`. `read.endings` has each ending once, in lower case, without the dot and in order.
- **Only the end of the name counts:** `main.rs.bak`, `main.rsx` and `mainrs` do not end in `.rs`. A name that is nothing else (`.rs`) does, and `y.tar.gz` ends in `gz` and in `tar.gz`.
- **Each part narrows the rest:** `song audio: /srv/music` finds what holds `song`, is an audio file and is below that folder. A second term of the same form narrows too: `audio: *.mp3` finds the audio files that end in `.mp3`, `ext:gz ext:tar.gz` what ends in `.tar.gz`, and `file: file:` is `file:`. `ext:mp3;flac` in one term is "one of them"; `ext:mp3 ext:flac` in two is "both", which no name is.
- **Terms that exclude each other find nothing, and that is an answer and no error.** `read` then has `"nothing_fits":true`: no entry of any index can match. Of the parts beside it, a part is left out only when its own terms exclude each other; every other part says what was read. So `ext:mp3 ext:flac`, `*.mp3 *.flac` and `file: folder:` are read as `{"nothing_fits":true}`; `folder: ext:rs` has its `kind` and its `endings` too, and `audio: *.rs` its `endings`, the whole table, and its `name_ends`.
- **`read` says what the text asked for:** of `ext:rs` it names no `kind`, though every row is a file. None of these parts is in `read.words`, so a client marks an ending by `endings` or `name_ends`.
- **What is typed otherwise is refused, and the error says what to write:** `ext:` without an ending, also within a list (`ext:mp3;`); a sign or a separator in one (`ext:mp*`); a quotation mark behind `ext:` (`ext:"a b"`), where it would be a letter and the space would end the term; something right behind the colon of a kind (`folder:src`, for which it is `folder: src`). In `*.a"b` the quotation mark stays a letter, as inside any term that does not begin with one: a name on Linux can hold it.
- **The tables are Kojast's own** and follow no standard. An ending is in one at the most, and one that as often means something else is in none (`ts`, `iso`).

| Kind | Endings (`crates/kojast-core/src/kinds.rs`) |
|---|---|
| `audio:` | aac, aif, aiff, amr, ape, au, flac, m4a, m4b, mid, midi, mka, mp2, mp3, oga, ogg, opus, wav, wma |
| `doc:` | csv, doc, docm, docx, dot, dotx, epub, htm, html, odp, ods, odt, pdf, potx, pps, ppsx, ppt, pptm, pptx, rtf, txt, xls, xlsb, xlsm, xlsx |
| `exe:` | appimage, bat, cmd, com, exe, msi, msix, msp, scr |
| `image:` | avif, bmp, cr2, dng, gif, heic, heif, ico, jfif, jpeg, jpg, jxl, nef, png, psd, svg, tga, tif, tiff, webp |
| `video:` | 3gp, asf, avi, flv, m2ts, m4v, mkv, mov, mp4, mpeg, mpg, mts, ogv, vob, webm, wmv |
| `zip:` | 7z, arj, bz2, cab, gz, jar, lz, lz4, lzh, lzma, rar, tar, tbz2, tgz, txz, xz, z, zip, zst |

Of all the rules:

- **Because of the order,** what follows a word with a colon may hold a sign: `size:>1mb` names `size:`, and `regex:a|b` names `regex:`. Behind `ext:` a sign is refused with the whole term.
- **A colon alone makes no rule.** `12:30`, `a_b:c` and `.ext:rs` are words: no word of letters, digits and hyphens stands before the colon from the start of the term. A letter is one of any script.
- **In quotes each of these is plain letters,** so a name that holds a sign is found: `"!important"`, `"a|b"`, `"ext:rs"`, `"*.txt"`. The one exception is a full path, which quotes do not make letters.
- **A refusal shows what was typed, with some letters escaped,** the same as in the line `read as:`. Those are what a terminal acts on or does not show (`\u{1b}`, `\u{202e}`), and also some that it does show: a mark that stands on another letter, so an accent typed as a letter of its own (`/e\u{301}`) or a vowel mark of Thai, and a space of another kind than the ordinary one. A backslash and a double quote stay as they were typed, where `read as:` writes `\\` and `\"`. The search itself takes every letter as it was typed.
- **The rules are the same on every system.** Linux allows a colon, a backslash and every sign in a name; such a name is found in quotes, unless what is typed begins as a full path.
- **Why refused and not looked for:** before protocol 2 each of these was looked for as its letters, and "no name holds `*.cs`" was true and misled. When a form is built, its text turns from an error into an answer, never from one answer into another.

## Fact tests for W5

- **F1** The marker's event arrives after every earlier change, across folders (inotify; `ReadDirectoryChangesW`).
- **F2** A write through one hard link is reported under that name only, and the NTFS listing of the other name stays old.
- **F3** After the last handle closes, the file's final size and time are readable by the time a later marker arrives.
- **F4** Adding or deleting a child changes the parent folder's time; editing a child does not.
- **F5** What each feed reports on overflow, and that a marker written after recovery arrives.
- **F6** `dir /s` enters links and junctions, and `dir /s /b /al` lists them all; `find` does not enter them.
- **F7** `dir /s` is silent about an unreadable folder; the .NET script and `find` report it.
- **F8** `cmd /u` output keeps every 16-bit unit of a name, and paths over 260 units are listed (seen with `LongPathsEnabled=1` only).
