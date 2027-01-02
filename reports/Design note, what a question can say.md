# Design note: what a question can say

N1 of phase four (`tracker/phase-4/plan.md`, section 9). 2027-01-01, on `phase-4` at `d5b3433`. **Nothing of it is built yet. The owner read its essentials on 2027-01-01, and it is to be built as written:** R16 is met. A reviewer has read it twice; what they found is taken in. It is written from E1's figures (`spikes/query/README.md`); what has no figure is marked **draft, not measured**. Figures are medians in milliseconds for the first 100 rows, `C:\Code` / whole drive (655,755 and 2,750,501 entries). Gate S's limit is 10 / 20, and 25 on the whole drive where all matches are ordered.

**The essentials, as the owner took them:** one text, one parser in the engine, and the answer says how it was read. A whole folder from the top; `ext:`, `*.ending`, `file:` and `folder:`, `size:`, `dm:` spans, `sort:`. All else is refused by name, for the window and the command line alike, and a name that holds such a sign is found in quotes. The protocol's number rises to 2, once.

**In short.** One text, so that every client means the same by it. Four groups of forms are built: below a folder; endings and kinds; orders by name and time; size and time of change. Each was measured under its limit and adds no byte to an entry [measured, X-EX1-1].

## 1. On the wire

**The request** stays one line whose field `search` holds the text as typed. Its field `sort` gets the words `name` and `modified` beside `path` and `size`. A new field `descending` is `true` or `false`; without it the direction is the one looked for first (the start of the alphabet, the largest, the newest), as `"sort":"size"` means today. `kojast search` gets `--sort name|modified` and `--descending`. No field carries a time zone (section 4).

**The answer** gets one field, `read`: how the engine took the text.

```
"read": { "words": ["report"], "below": "C:\\work\\2026", "endings": ["pdf"], "name_ends": ".pdf", "kind": "file",
          "size": [104857600, null], "modified": [1798761600, null],
          "sort": "modified", "descending": true }
```

- `words`: every word the text named, split and lowered as the engine does it, also one that stands within another (`e readme`) and need not be looked for. Each stands in every row's name, so a client marks names by this list and takes no text apart.
- `below`: the folder in full, as the text named it, with the system's separator and none at its end; for the root, the root as it was given. (Changed 2027-01-02 to what is built, K-DK-C4-1-2: this note had said "as the index writes it", a path relative to the root.) Bounds are numbers, bytes and seconds since 1970: what was applied, not what was typed.
- `sort`, `descending`: the order that was applied. `sort:` in the text beats the request's fields, so a client shows the order from `read`, not the one it asked for.
- `endings`: what `ext:` or a kind such as `audio:` asked for, without the dot; every row is a file. `name_ends`: what `*.pdf` asked for, `.pdf` with its dot, folders too. `kind`: what `file:` or `folder:` asked for, and not said for `ext:` alone. `nothing_fits`: `true` if the terms exclude each other, as in `folder: ext:rs`, and else left out; beside it, a part is left out only when its own terms exclude each other; every other part says what was read. (Added 2027-01-02, as built: K-DK-C4-2-6, K-DK-C4-2-7.)
- A part the text did not name is left out. `kojast search` prints `read` for people and passes it on with `--json`.

**An error** gets two new words of `code`. `unsupported`: the text holds something this engine has not built; the words name it and say that quotes make it plain letters. `not_in_index`: the folder named is not a folder of this index (section 2). It carries the index's state and whether it is whole: during the first scan, or below a folder that was refused, the folder may exist and not be listed yet, and asking again can help.

**Why one text and not a field for each form:** with fields, each client parses what is typed, and parsers drift apart. *Rejected:* fields only; both.

## 2. Which of Everything's words Kojast takes

Judged by the owner's test: does it help find a file, or know that there is none?

| Typed | Means | E1's figure [measured] | Differs from Everything 1.5 [claimed] |
|---|---|---|---|
| `c:\dir words`, `c:\dir\ words`, `"c:\my dir" words`, `/srv/dir words` | Below that folder, at any depth. Case is ignored; two folders that differ only in case are both searched | F12: 0.02 to 0.65 / 0.03 to 3.06, by the folder's share of the index; another case (F14) up to 0.1 more | Everything matches the text anywhere in a path, so `c:\cod` finds what is below `c:\code`. Kojast wants a whole folder, from the top |
| `ext:rs`, `ext:.rs`, `ext:mp3;flac` | Files whose name ends in a dot and one of these; a leading `.` or `*.` is passed over, as in 1.5 | F15, one ending, looked for as a word first: 0.88 / 2.62. F16, two, the plain way: 2.27 / 9.30 | `ext:mp*` and `ext:` alone (no ending), which 1.5 takes, are refused |
| `*.rs` | Names that end so, folders too. `read` has it as `name_ends` (as built 2027-01-02, K-DK-C4-2-6) | the way of F15 | any other `*` or `?` is refused |
| `file:`, `folder:` | The kind | F17, only folders: 0.48 / 1.36 | |
| `size:>100mb`, `size:<1kb`, `size:empty` | By size, in units of 1024 | F18: 0.68 / 2.26; on top of a word (F20) 0.2 to 0.4 / 0.6 to 1.6 more | |
| `dm:7days`, `dm:2hours` | Changed within that span, counted back from now | F19: 0.64 / 1.79 and 0.61 / 1.78 | names of months and weekdays, `lastweek` and its kin are refused |
| `sort:name`, `sort:dm`, `sort:size`, `sort:path`, with `-ascending` or `-descending` | The order | F21, `e`: by name 4.30 / 11.82, by time 2.31 / 8.78 | Everything keeps such lists ready [claimed]; Kojast makes one pass that keeps the best rows |

**Terms narrow each other,** also two of one form: `audio: *.mp3` are the audio files that end in `.mp3`, `ext:mp3 ext:flac` is nothing, and `read` says so. (Added 2027-01-02, as built: K-DK-C4-2-7.)

**Three rules of reading, each a red test first:**

1. **A folder.** A term that begins as a full path (`c:\`, `\\server\share\`, `/`) names a folder, with or without a closing separator: `c:\code *.cs` and `c:\code\ *.cs` ask the same. Quotes around it keep its spaces and it is still a folder: the one case where quotes do not make plain letters. It is compared, case ignored, with the root as it was given and as the system resolves it (`watching` and `resolved` in the engine's first line; on Windows the second also without its `\\?\`), and with no other spelling. A saved index knows only the root as it was given. (Both added 2027-01-02, as built: K-DK-C4-1-3, K-DK-C4-1-4.) A path through a link, a short name or a mapped letter, a folder outside the root, a file, and a folder that is not there all get the error `not_in_index`: "the index of ROOT has no folder X". It never says "missing", which the engine does not know.
2. **A word and a colon.** An unquoted term that begins with a letter, goes on with letters, digits or hyphens and then has a colon (`regex:`, `date-modified:`, `sha256:`), and is not built, is refused with `unsupported` and named, whether Everything knows the word or not. A drive (`c:`, `c:\dir`) is the one exception. So no list of Everything's hundreds of functions is kept, and none is searched as letters by accident.
3. **A sign.** `|`, `!`, `<`, `>`, `*` and `?` outside quotes are refused, but for `*.ending`. So is a term with a separator that is no full path (`src\main`): a word of the path.

**Draft, not measured.** Each is built the way its measured neighbour was found fast, and measured in the round of optimising.

| Typed | Why there is no figure |
|---|---|
| `size:1mb..10mb`; the words `tiny` to `gigantic` | E1 tried "larger than", not a range |
| `dm:today`, `dm:yesterday`, `dm:2026-12-31`, `dm:2026-12`, ranges | the look is F19's; the reading of days is new, and whose day it is: section 4 |
| Smallest, oldest, last name first (F37) | F21's pass, kept from the other end [estimate] |
| `audio:` `zip:` `doc:` `exe:` `image:` `video:`, tables of some twenty endings (built 2027-01-02: files with an ending of the table, which is Kojast's own and is listed in `docs/matches.md`; `read.endings` has it) | two endings cost 9.30 the plain way; twenty were not tried |
| An order for more than the first 100 rows | E1 timed 100. Every match in order by name is 165 / 804 (F23) |

**Not taken, and refused:** "or", "not", groups, a word of the path, several folders at once (F13, F24, F25: their experiment is scheduled for when the forms have landed, and "not" is built first). `*` and `?` elsewhere (F27, EX3). `case:`, `ww:`, `wfn:`, `startwith:`, `len:`, `depth:`, `empty:` (F30 to F35: held, not measured). `regex:` (the owner's word, O4). `dc:`, `da:`, `attrib:` (F38, F39: bytes more for each entry). `dupe:`, `content:`, properties (F41, F42, F47).

**What "refused" changes.** Today `*`, `|`, `!` and `ext:` are looked for as those letters, and a name can hold them. After this note `"!important"` in quotes finds the letters. *Why:* "no name holds *.cs" is true and misleads; and when "not" is built later, `!a` turns from an error into an answer, never from one answer into another.

## 3. An old client and a new engine

**The number rises to 2 in the first task that builds a form, and only there** (`docs/versions.md`: a text that changes its meaning, and new words in a request).

| The two sides | What happens |
|---|---|
| One of protocol 1, the other of 2 | Neither asks the other. Each names both versions and both numbers (built: V1, V1-2). Nothing is misread |
| Both of 2, the engine older than a form | It refuses the form with `unsupported`, or the new word of `sort` as a request it does not understand |
| Both of 2, the client older than a form | It sends the text and shows `read`. It needs no change to be right |

The later forms raise nothing **as long as no release lies between them:** after a release, a new field or a new word of `sort` in a request raises the number again (`docs/versions.md`). No client learns from a version what an engine can do: it reads the answer.

## 4. Left open by the figures

1. **What `complete` means below a folder.** Built so: the answer keeps the trust of the whole index. It can say `partial` for a problem elsewhere; it never says `complete` wrongly.
2. **Whose day "today" is: accepted by the owner as proposed.** One distance from UTC for all dates is an hour off across a change of the clocks. Instead: the day of the engine's machine, by the system's rule for the date in question, read at each question, since an engine runs for weeks. A day begins at its first instant where midnight is skipped. The asker is the same user on the same machine, so the window and `kojast search` mean the same. Windows has the call in a crate the engine has [claimed; a fact test first]. On Linux it means reading the zone's file, which is not sized: until it is, named days are refused there, by name. Spans counted back from now need no zone.
3. **Orders beyond the first 100 rows.** They are answered exactly and promise no time until they are measured at 1,000, 10,000 and 100,000 rows. Rows from a place onward stay dropped (F23): more rows are the same question with a larger limit.
4. **Left as they are:** a second, structured form of the request, until a program asks for one; and `e` also finds `é` (K105, E6), which changes what `words` are.

## 5. How they are built

Each form is the engine's, for any client: asked with `kojast search`, documented and tested there, in the task that adds it. They are built under the phase's rules, the way E1 found fast, and measured together in one round at the end. Expected lines outside tests: the parser, `read`, `unsupported` and protocol 2, 350 (DK-E2a); below a folder 300 (DK-E2b; F12, F14, F22); endings and kinds 350 (DK-E3; F15 to F17); orders 300 (DK-E4; F21, F37); size and time 450 (DK-E5; F18 to F20). The tasks, their tests and what the window does with each: `tracker/desktop/plan.md`, sections 6 and 7.
