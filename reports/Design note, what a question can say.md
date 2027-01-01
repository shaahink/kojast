# Design note: what a question can say

N1 of phase four (`tracker/phase-4/plan.md`, section 9). 2027-01-01, on `phase-4` at `758a2e0`. **A proposal. Nothing of it is built, and no search form is built before the owner has read it** (R16). No cold reader has read it yet. It is written from E1's figures only (`spikes/query/README.md`); what has no figure is marked **draft, not measured**. Marks: [measured], [code], [claimed], [estimate]. Figures are medians in milliseconds for the first 100 rows, `C:\Code` / whole drive (655,755 and 2,750,501 entries). The limit of Gate S is 10 / 20 for every form here.

**In short.** What is typed is the question: one text, read by one parser in the engine, so that `kojast search`, the window and any later client mean the same by it. The answer says how the text was read. What Everything's syntax has and Kojast has not built is refused by name, never guessed. The protocol's number rises to 2, once. Four groups of forms are built: below a folder; endings and kinds; orders by name and time; size and time of change. Each was measured under its limit and adds no byte to an entry [measured, X-EX1-1].

## 1. On the wire

**The request** stays one line whose field `search` holds the text as typed. Added:

| Field | Now | Added |
|---|---|---|
| `sort` | `path`, `size` | the words `name` and `modified` |
| `descending` | not there | `true` or `false`. Without it: the direction one looks for first (the start of the alphabet, the largest, the newest), so `"sort":"size"` alone means what it means today |
| `zone_minutes` | not there | the asker's distance from UTC, for "today". Without it the day is UTC's |

`kojast search` takes the same text, and gets `--sort name|modified` and `--descending`.

**The answer** gets one field, `read`: how the engine took the text.

```
"read": { "words": ["report"], "below": "work\\2026", "endings": ["pdf"], "kind": "file",
          "size": [104857600, null], "modified": [1798761600, null],
          "sort": "modified", "descending": true }
```

`words` are the words looked for in names, split and lowered as the engine does it. `below` is the folder, as the index writes it. Bounds are numbers, bytes and seconds since 1970, so that whoever shows them shows what was applied. A part the text did not name is left out. `kojast search` prints `read` in its text for people and passes it on with `--json`; any client can mark names by `words` without taking the text apart again.

**An error** gets one new `code`, `unsupported`: the text holds something of Everything's syntax that this engine has not built. The words name it, and say that quotes make it plain letters.

**Why one text and not a field for each form.** With fields, each client parses what is typed, and parsers drift apart. A program writes `ext:rs` as easily as a field. *Rejected:* fields only; both.

## 2. Which of Everything's words Kojast takes

Judged by the owner's test: does it help find a file, or know that there is none?

| Typed | Means | E1's figure [measured] | Differs from Everything 1.5 [claimed] |
|---|---|---|---|
| `C:\dir\ words`; `"C:\my dir\" words`; `/srv/dir words` | Below that folder, at any depth. Case is ignored; two folders that differ only in case are both searched | F12: 0.02 to 0.65 / 0.03 to 3.06, by the share of the index the folder holds; another case (F14) up to 0.1 more | Everything matches the text anywhere in a path, so `c:\cod` finds what is below `c:\code`. Kojast wants a whole folder, from the top |
| `ext:rs`; `ext:mp3;flac` | Files whose name ends in a dot and one of these | F15, one ending, looked for as a word first: 0.88 / 2.62. F16, two, the plain way: 2.27 / 9.30 | none known: the counts agreed on the folder both held in full |
| `*.rs` | Names that end so, folders too | the way of F15 | the same for this one shape; any other `*` or `?` is refused |
| `file:`; `folder:` | The kind | F17, only folders: 0.48 / 1.36 | |
| `size:>100mb`; `size:<1kb`; `size:empty` | By size, in units of 1024 | F18: 0.68 / 2.26; on top of a word (F20) 0.2 to 0.4 / 0.6 to 1.6 more | |
| `dm:today`; `dm:yesterday`; `dm:7days`; `dm:2hours` | By time of change | F19: 0.64 / 1.79 and 0.61 / 1.78 | names of months and weekdays, and `lastweek` and its kin, are refused |
| `sort:name`, `sort:dm`, `sort:size`, `sort:path`, with `-ascending` or `-descending` | The order, as the request's fields; the text wins | F21, `e`: by name 4.30 / 11.82, by time 2.31 / 8.78 (limit 25 where every entry matches) | Everything keeps such lists ready [claimed]; Kojast makes one pass that keeps the best rows |

**Draft, not measured.** Each is built by the way its measured neighbour was found fast, with a counting test that is red when it falls back to a slower way, and is measured in the round of optimising (section 6).

| Typed | Why there is no figure |
|---|---|
| `size:1mb..10mb`; the words `tiny` to `gigantic` | E1 tried "larger than", not a range |
| `dm:2026-12-31`, `dm:2026-12`, `dm:>2026-12-01`, ranges | the look is F19's; the reading of dates is new |
| Smallest, oldest, last name first (F37) | F21's pass, kept from the other end [estimate] |
| `audio:` `zip:` `doc:` `exe:` `image:` `video:`, tables of some twenty endings | two endings cost 9.30 on the whole drive the plain way; twenty were not tried, nor the faster way for several |

**Not taken, and refused with `unsupported`:**

| Typed | Why |
|---|---|
| `a \| b`, `!a`, `< >`; a word of the path anywhere (`src\main`, `path:`); several folders at once | F24, F25: draft, not measured (EX2). F13, several folders, is measured (0.43 / 0.65) and needs "or" to be written |
| `*` and `?` elsewhere | F27: draft, not measured (EX3) |
| `case:` `ww:` `wfn:` `startwith:` `endwith:` `len:` `depth:` `empty:` | F30 to F35: the data is held, nothing is measured, no experiment is planned |
| `regex:` | the owner's word (O4, issue 70) |
| `dc:` `da:` `attrib:` | F38, F39: bytes more for each entry, and the must of 80 is missed at 90 |
| `dupe:`, `content:`, properties, every other function of Everything | another structure, or files must be opened (F41, F42, F47) |

**What "refused" changes.** Today `*`, `|`, `!` and `ext:` are looked for as those letters. A name can hold `!` on Windows, and any of them on Linux. After this note such a sign outside quotes is an error that names it, and `"!important"` in quotes finds the letters. *Why:* "no name holds *.cs" is true and misleads; and when "not" is built later, `!a` turns from an error into an answer, never from one answer into another. *Rejected:* letters as today, by which every later form would change what an old text means and raise the number again.

## 3. An old client and a new engine

**The number rises to 2 in the first task that builds a form, and only there** (`docs/versions.md`: a new field and a new word in a request, which an engine of protocol 1 refuses; and a text that changes its meaning, as `ext:rs` does).

| The two sides | What happens |
|---|---|
| One of protocol 1, the other of 2 | Neither asks the other. Each names both versions and both numbers, and says to start the engine again from the same build (built: V1, V1-2). Nothing is misread |
| Both of 2, the engine built before a later form | The engine refuses the form with `unsupported`, or the new word of `sort` as a request it does not understand. The client shows the refusal |
| Both of 2, the client built before a later form | The client sends the text and shows `read`. It needs no change to be right |

So the later forms raise nothing, and "at most once between two releases" holds. **No client learns from a version what an engine can do:** it reads the answer.

## 4. What each form brings with it

In the task that builds it [estimate, lines]: the naive way in the map, which the blocks are compared with (`index/map.rs`, `model.rs`; 30 to 50); a test that asks through the program `kojast search` (40); the form among the fixed questions of `cargo xtask compare` and the churn (20); one deliberate fault that the gate shows red, such as a folder's end one entry early or an ending matched in the middle of a name (10); a counting test that the fast way was taken (20). Nothing of `spikes/query` is copied: each function comes with its test. E1's own check is the model: a naive matcher over full paths, 2,000 random questions, four faults each seen [measured].

## 5. Not decided

1. **What `complete` means below a folder.** Proposed for the first task: the answer keeps the trust of the whole index. It can say `partial` for a problem elsewhere; it never says `complete` wrongly. Counting only the problems below the folder is more useful and is not sized here.
2. **Whose midnight "today" is.** Proposed: the asker's, by `zone_minutes`; without it UTC's, and `read` shows the seconds either way. How `kojast search` learns its zone on Linux without a new dependency is open; until then it is UTC there and its text says so. E1 took UTC.
3. **A folder the index does not have,** or one outside the root. Proposed: no rows, and `read` says that the folder is missing, so that "no such folder" is not taken for "nothing in it".
4. **Rows from a place onward.** Measured and dropped as designed (F23): every match in order costs 165 / 804 by name. More rows stay the same question with a larger limit.
5. **A second, structured form of the request** for programs that build a question: left until a program asks for it.
6. **`e` also finds `é`** (K105, E6) changes what `words` are and is not touched here.

## 6. How and in what order they are built

By the owner's word of 2027-01-01:

- **Each form is the engine's, for any client.** It can be asked with `kojast search` in the task that adds it, and is documented and tested there. No field, default, limit or wording is there for the window's sake.
- **Seen working first, measured after.** The forms are built as product code, test first, by the way E1 found fast, under the phase's rules (a red test pushed alone, a second reader, the full gate), without a quiet-machine session for each. A last task measures them all with `tools/measure.ps1` against the limits above, and repairs what is over.
- **Never left for later:** a form that cannot be answered exactly is refused, or `read` says what was done.

| # | Task | Builds | Rows of the ledger |
|---|---|---|---|
| 1 | DK-E2 | The parser, `read`, `unsupported`, protocol 2; below a folder | F12, F14, F22 |
| 2 | DK-E3 | Endings, `*.ending`, files or folders; the tables of endings | F15, F16, F17 |
| 3 | DK-E4 | Orders by name and by time, both directions | F21, F37 |
| 4 | DK-E5 | Size and time of change | F18, F19, F20 |
| 5 | DK-O1 | The round of optimising: every form in the bench, on both trees and on Linux | |

Their code starts when W26d2 has landed and the owner has read this note. The tasks, their counting tests and what the window does with each: `tracker/desktop/plan.md`, sections 5 to 7.
