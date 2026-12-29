*This is the design proposal of 2026-12-28, kept as history and unchanged below this line.*
*What is built is in `docs/architecture.md`; what is decided is in `docs/decisions.md`.*

# Kojast architecture

Status: proposed on 2026-12-28 and revised the same day after the user-needs research (`reports/Kojast user needs and scale.md`). Nothing here is built except the layout prototype in `spikes/layout`. Facts carry the same marks as `knowledge.md`: **[measured]**, **[code]**, **[claimed]**, **[estimate]**, plus **[to verify]** for things assumed and not yet checked.

## 0. Version one scope

Decided by the owner on 2026-12-28, after the cold review in `reports/Cold review 2026-12-28.md`.

- **Version one is a command-line tool and library for Linux and Windows, without admin rights.** Its first users are the owner and the owner's agents.
- **Deferred until there is evidence for them:** macOS, the privileged helper and the elevated session, the MCP server, the Everything-IPC bridge.
- **Sections below that describe deferred parts are sketches, not commitments.**
- **The build order in section 15 is superseded.** First a walking skeleton on real Linux and Windows file systems, checked against an outside oracle; then a measured delta and merge; then a decision on whether and how to go on.

Faults the review found in this document that are still open:

- Contract rule 3 has no ordering rule: a scan result arriving after a newer delete would bring the file back.
- `DirId`, hard links and a way to know all pending changes have arrived are undefined.
- The delta and the merge are undesigned and unmeasured. The memory figures below are for a static index only.
- Depth-first folder numbering goes wrong after the first folder move and has not been compared with a simpler method.

## 1. What Kojast is

Instant filename search for Windows, Linux and macOS: Everything, on every OS, with an index you can trust.

The weight is on the last clause. The promise is a name search that is complete, current, and explicit about what it cannot see. People and AI agents need the same thing from it: an answer that states its own limits.

Goals, in priority order. When two conflict, the higher one wins.

1. **The index is complete and current, and says so when it is not**, down to the folder: denied, offline, excluded, not yet scanned.
2. **It works well without admin rights.** Plain mode is the main product, not a fallback.
3. **The same behaviour on all three systems**: one query syntax, one command line, one protocol.
4. **People and programs are both first-class users.** Launchers, editors, scripts and AI agents get small, honest, scoped answers.
5. **Speed and memory no worse than Everything.** Better is welcome and is not the point.

Not in the first version: content search, network mounts, in-process plugins, launcher features, fuzzy matching, and commands that change files. Cloud-synced folders such as OneDrive are local folders and are included, without downloading anything.

## 2. Scale to design and test against

No study of files per machine newer than 2009 was found, so these tiers are judgement built on reported cases [estimate].

| Tier | Entries | Promise |
|---|---|---|
| Home PC | 0.3 to 1 million | Instant |
| Developer machine | 1 to 5 million | Instant; every budget applies |
| Power user, NAS | 5 to 30 million | Every budget at 10 million; usable at 30 million |
| File server | 100 million and up | No crash and no silent loss; slower, and says so |

This machine holds 2.68 million entries [measured]. Everything users report 4.7 million, 6.7 million and about 100 million, with freezes during mass changes at the top end [claimed]. What breaks at scale is updating, not matching.

Limits that shape the design:

- **Entry ids are 32-bit** (4.29 billion per index). File ids from the file system are 64-bit.
- **Names are not always valid Unicode.** NTFS names are arbitrary 16-bit sequences and Linux names are arbitrary bytes. Names are stored losslessly as bytes; see section 7.
- **Paths have no fixed maximum** worth relying on: about 32,767 characters on Windows.
- **Comparison rules belong to the volume**, not the OS: case sensitivity and Unicode form differ per file system.
- **Losing change history is ordinary.** The change journal here held 12.5 minutes during compiling [measured].

## 3. The parts

```mermaid
flowchart LR
  subgraph privileged [Optional, privileged]
    helper[kojast-helper<br/>reads the raw file table<br/>and change journal]
  end
  subgraph user [Runs as the user]
    daemon[kojastd<br/>owns the index]
    cli[kojast CLI]
    gui[GUI, later]
    bridge[Everything-IPC bridge<br/>Windows]
    mcp[MCP server<br/>thin, optional]
  end
  other[Launchers, editors,<br/>scripts, agents]
  disk[(index file)]
  helper -- records --> daemon
  daemon <--> disk
  cli -- protocol --> daemon
  gui -- protocol --> daemon
  bridge -- protocol --> daemon
  mcp -- protocol --> daemon
  other -- protocol or CLI --> daemon
```

| Part | Runs as | Does | Never does |
|---|---|---|---|
| `kojastd` | the user | Holds the index, runs the file-system sources, answers queries | Runs elevated |
| `kojast-helper` | admin or root, optional | Reads what only admin can read and streams records to that user's daemon | Holds an index, parses queries, writes to disk, opens a network port |
| `kojast` | the user | Command line: search, changes, why, stats, health | Touches the index file directly |
| Clients | the user | Anything that speaks the protocol or runs the command line | Change files through Kojast |

The daemon is per user, so one user's index is never served to another.

**What a user is shown.** The earlier draft said a user without the helper sees only what they can read. That is false on Windows: a recursive watch reported names from folders the user could not list, 174 of 180 events under `C:\Windows` [measured]. The rules are therefore explicit:

- The daemon keeps an entry only if the folder holding it was listed by a walk as this user, or came from the helper.
- A change event for a folder the daemon could not list is dropped. Otherwise the index would differ from a fresh walk depending on timing.
- Entries that came only from the helper, in folders the user could not list themselves, are marked restricted. They are left out of answers unless the user turns them on, and are never given to a scoped client.

Every pipe and socket has an explicit access rule naming the one user it serves. Everything's service pipe was open to all local users until a 2025 fix (CVE-2025-12683) [claimed].

## 4. Privilege modes

| Mode | Needs | Scan | Live updates | Catch-up after downtime |
|---|---|---|---|---|
| **Plain** (default) | Nothing | Parallel folder walk | Watches | Windows: the unprivileged journal names changed folders, which are re-listed. Elsewhere: compare folder times |
| **Installed helper** | One-time install | Windows: raw file table | Windows: change journal. Linux: whole-filesystem notification | From the journal position where one exists |
| **Elevated session** | An admin prompt each session | Same as helper | Same | Same |

What plain mode can really do, per system:

- **Windows.** A non-elevated walk of the system drive reached 2,656,154 entries, about 99% of Everything's count, and was refused at 105 folders. It took 149 s [measured, one machine, one run]. One recursive watch covers a drive. The unprivileged journal call returns file and parent ids without names [measured, undocumented], which is enough to know which folders to re-list.
- **Linux.** One watch per folder. The default limit depends on memory and is well below 1,048,576 on ordinary laptops; the 144,741 folders of the test tree may not fit on an 8 to 16 GB machine [estimate]. Those watches would hold roughly 170 to 260 MB of kernel memory, four to six times the index [estimate]. When the limit is reached, the unwatched folders are re-walked on a timer and the state says so. A warm walk of the whole tree took 1.13 s [measured], so periodic re-walking is a workable fallback.
- **macOS.** Change events are open to ordinary users within Unix permissions. The gate is user consent for protected folders. macOS 27.3 steers users away from Full Disk Access toward per-folder grants [claimed], and background daemons normally cannot hold per-folder grants [claimed]. The index probably has to run under a signed app's identity [to verify on a Mac]. A root helper adds little.

Other rules:

- **Prefer the installed helper to the elevated session.** Windows' Administrator Protection asks for approval at every elevation, under a separate account [claimed].
- Kojast never creates or resizes the NTFS change journal without asking.
- The crawl opts out of downloading cloud-only files before its first call.

## 5. Workspace layout

| Crate | Kind | Holds | May depend on |
|---|---|---|---|
| `kojast-core` | library | Index, query engine, index file format, the event types | Small pure crates only |
| `kojast-fs` | library | Sources: `walk` (all systems), `linux`, `windows`, `macos`, and `sim` for tests | `kojast-core`, OS bindings |
| `kojast-proto` | library | Wire types and a small client | `serde` |
| `kojastd` | binary | Wires sources, index and protocol together | All of the above |
| `kojast` | binary | Command line | `kojast-proto` |
| `kojast-helper` | binary | The privileged reader | `kojast-fs` |
| `xtask` | binary | Project commands: check, churn, eval | Anything |

Rules that keep the split honest:

- **`kojast-core` makes no OS calls.** No files, sockets, clocks or threads of its own; the caller passes them in. That is what makes it testable by simulation.
- **`cfg(target_os)` appears in two places only:** the module list of `kojast-fs`, and the function in `kojast-fs` that picks a source for a root.
- **Parsers are pure and compile everywhere.** Decoding a file-table record or a journal record is a function from bytes to a value. The NTFS parsers are therefore tested and fuzzed on Linux CI.
- **Clients depend on `kojast-proto` only**, or on nothing at all and speak JSON.

## 6. The one contract: sources feed events to the index

Everything platform-specific sits behind one trait. A sketch, not final code:

```rust
/// A place entries come from, for one root: a walk, a raw volume read, a change feed.
pub trait Source {
    /// Start watching, then scan, then keep reporting changes until stopped.
    /// `resume` is the cursor this source last handed out, if one was saved.
    fn run(self, resume: Option<Cursor>, out: &mut dyn EventSink) -> Result<(), SourceError>;
}

pub enum Event {
    /// Create or replace the entry `name` inside folder `dir`.
    Upsert { dir: DirId, name: Name, meta: Meta },
    Remove { dir: DirId, name: Name },
    Move   { from: (DirId, Name), to: (DirId, Name) },
    /// The children of `dir` have now been reported once.
    Listed { dir: DirId },
    /// `dir` could not be listed, and why: denied, offline, excluded.
    Unlisted { dir: DirId, why: Reason },
    /// Something directly inside `dir` changed; its names must be read again.
    Relist { dir: DirId },
    /// Changes anywhere under `dir` may have been missed. The source does not guess.
    Lost { dir: DirId },
    /// Everything before this point is applied; safe to save with this cursor.
    Checkpoint(Cursor),
}
```

The rules of the contract:

1. **A scan is a stream of ordinary events.** There is one code path into the index, used by first scan, rescan and live updates alike.
2. **Watch first, scan second.** A source starts its change feed before it reads the first folder. `anything` reports ready before its watches exist and loses files created in the gap [measured].
3. **Events are idempotent.** The same `Upsert` twice, or a scan result arriving after a newer live event, leaves the index correct.
4. **`Lost` is mandatory.** Queue overflow, journal wrap, "must rescan" from FSEvents: each becomes a `Lost` and that folder tree is rescanned. Cardinal logs such a request and moves on [code].
5. **Feeds differ in what they know.** Some give folder and name; the unprivileged Windows journal gives only the folder. `Relist` covers the second kind.
6. **Unreachable never means empty.** A root that goes offline produces `Unlisted`, and its entries stay, labelled offline. Everything users lose entries when a share drops [claimed].
7. **The cursor belongs to the source.** It is advanced only after the changes before it are applied.
8. **Entries are addressed by folder and name.** The prototype finds one in 0.4 to 1.1 microseconds with no extra map [measured].

**A source is chosen per root, by what the volume supports**, not per operating system. One Windows machine can hold an NTFS drive with a journal, an exFAT stick without one, and a synced cloud folder. Inside `kojast-fs`, a source is assembled from a scan method and a change feed:

| Volume | Scan | Change feed | Cursor |
|---|---|---|---|
| Any, plain mode | Parallel walk | Watches, plus a timed re-walk of anything unwatched | Windows NTFS: unprivileged journal position. Otherwise none |
| NTFS with helper | Raw `$MFT`, one reader feeding parallel parsers | Change journal | Journal id and position, checked against `FirstUsn` |
| Linux with helper | Parallel `getdents64` and `statx` | Whole-filesystem fanotify | None: compare folder times at start |
| macOS | `getattrlistbulk`, falling back to `readdir` | FSEvents | Event id together with the volume's journal UUID |
| Removable or without a journal | Parallel walk | Watches while mounted | None; entries kept and labelled when unmounted |

## 7. The index

**Base plus delta.**

- The **base** is an immutable file, memory-mapped. It holds every entry as of the last merge.
- The **delta** is a small in-memory set of entries added or changed since, plus a bitmap of base entries that are gone.
- A query searches both and merges the results.
- When the delta passes a threshold, a new base is built in the background, written to a temporary file, synced, renamed over the old one and swapped in.

Each merge rewrites the base: about 95 MB at 2.7 million entries [estimate]. One user uninstalled Everything over a large file being rewritten regularly [claimed]. Merges are therefore rare and bytes written per day is a budget.

**Base layout, as measured by the prototype.**

- Entries are numbered in name order, so entries sharing a name are neighbours.
- Each distinct name is stored once, in sort order, separated by a zero byte.
- Per entry: parent (4 bytes), size (4, with an overflow map for the rare file over 4 GiB), modified time (4), flags (1).
- Two extra orders for instant sorting: by size and by time (4 bytes each).

| Tree | Entries | Kojast prototype | Everything on the same tree |
|---|---|---|---|
| The recreated Windows tree on Linux | 1,146,499 | 40.6 MB, **35.4 bytes per entry** | 120.9 MB, 105 bytes per entry in memory; 45 MB, 39 bytes per entry as its saved file |
| The code folder on Windows | 629,186 | 19.1 MB, 30.3 bytes per entry | not measured |

All [measured] in `bench/results/layout-spike-2026-12-28.log`, single runs. This is not a like-for-like comparison: the prototype is a static array with no live updates, and it lands close to Everything's own static saved file. Everything's in-memory figure is a long-running process that handles updates. What a live Kojast index costs is unmeasured; 45 to 50 is a guess [estimate].

**Names are bytes.** On Linux and macOS a name is stored as the file system gives it. On Windows it is stored in a lossless encoding of its 16-bit units (WTF-8), which equals UTF-8 for every valid name. The protocol sends a display string, and adds the exact bytes when the two differ.

**Folders and scope.** Numbering by name scatters a folder's contents across the index, yet "everything under this folder" is the commonest question an agent asks and the basis of folder sizes. Candidate design, not yet measured [estimate]:

- Folders are also numbered in depth-first order. An entry's parent field holds that folder number.
- Each folder records where its subtree ends. "Is this entry under folder F?" becomes a range test on one field, with no walk up the tree.
- A running total of sizes in that order gives any folder's total size by one subtraction.
- A preset such as "ignore `node_modules`" is a set of folder ranges, applied at query time.

This is experiment 1 in section 14.

**Search.**

- Substring search runs over the distinct names as one long byte string. A zero byte at each end of the needle gives "starts with" and "ends with" [measured to work].
- Searching a lower-cased name store was up to 8 times faster than the prototype's own case-insensitive search over the original bytes, with no gain on two of seven queries [measured, single runs, against a hand-written baseline]. Plan: store names lower-cased plus one bit per byte for the original case, about 1.4 bytes per entry [estimate]. Names with non-ASCII letters keep an original copy; that is 0.03% here [measured] and would be most names on a machine using a non-Latin script, so it needs its own test tree.
- One thread took 31 ms for the worst query, the letter `e`, on 1.15 million entries [measured]. That scales to about 270 ms at 10 million [estimate], so names are searched in parallel chunks, each checking a generation number so a newer keystroke cancels an older search.
- The default query is a few fragments in any order, all required. That matches how people search: about 1.6 words, operators rare [claimed, 2003 to 2006 studies]. Globs, regular expressions and path terms are exact and are what agents use.
- Results stay as entry ids. Paths are built only for the rows a client asks for.

**Change history.** A merge renumbers entries and drops deletions, so "what changed since" cannot be read from the index. The daemon keeps a short, bounded log of applied changes with sequence numbers. A request older than the log gets an explicit "history lost" answer, as Watchman does [claimed].

## 8. The daemon

- **Threads and channels, no async runtime.** There are a handful of connections and a few long-lived workers.
- **One writer.** A single thread applies events to the delta. Queries read a shared base and take a short read lock on the delta.
- **State is per root and per folder.** A root is `Scanning`, `Live`, `CatchingUp`, `Degraded` with a reason, or `Offline`. A folder may be `denied` or `excluded`. An answer reports the state of every root it touched.
- **`why`.** Given a path, the daemon answers: indexed; excluded by this rule; permission denied at this folder; volume offline; not yet scanned; or not found on disk either. This is the trust claim made testable in a user's first minute.
- **Self-audit.** A low-priority task re-reads a rotating sample of folders and compares them with the index. A mismatch is counted, repaired by a scoped rescan and shown by `kojast health`. Its disk reads count against the idle budget.
- **A saved index is checked before use**: version, checksums and structure. A bad file means a rebuild, never a crash and never wrong results.
- **A volume asked to eject is released.** Blocked ejection is a recurring complaint about Everything [claimed].

## 9. Protocol

- Transport: a Unix domain socket, or a named pipe on Windows, restricted to the one user.
- Encoding: one JSON object per line, with a version handshake.

Every answer is small, honest and resumable. These are requirements from the first version of the protocol, because adding them later breaks clients.

| Property | Rule |
|---|---|
| Status | `complete`, `truncated` or `partial`, with reasons: scanning, denied, excluded, offline, timed out. An empty answer always says which |
| Size | A default cap of 100 rows. More rows by an opaque continuation token |
| Summary first | Total count; when over the cap, counts by top folder and by extension |
| Freshness | An "as of" sequence number, and an option to wait until pending changes are applied |
| Scope | A client may be limited to named roots. The limit is applied before counting, so counts leak nothing |
| Ignore rules | Chosen per query; hidden matches are counted and reported |
| Safe output | Control and direction-changing characters in names are escaped; links and junctions are labelled |

Requests: `query`, `changes` (since a sequence number), `aggregate` (count, total size, largest, newest, tree to a depth; by folder or type), `why`, `stats`, `health`, `subscribe`.

**For agents:** the command line with `--json` comes first; an MCP server with three to five tools is a thin optional client. MCP does not page tool results [claimed], so the continuation token is part of Kojast's own answer. Scope defaults to the current project, and a person grants more. This is a guardrail and is described as one: an agent with an unrestricted shell can walk the disk itself. None of the agent requirements has been tested with an agent yet; that is experiment 5.

A CLI round trip costs 80 to 100 ms on this machine for Everything's `es.exe` before any searching [measured], so process start is measured from the first version.

## 10. Extending Kojast: no plugin system

**Decision: the first version has no in-process plugins.** Three extension points cover the known needs:

| To add | Do this | Where it runs |
|---|---|---|
| A front end, launcher or editor integration, an agent tool, content search, previews, actions | Write a client of the protocol | Its own process, as the user |
| A new file system or change feed | Add a scan method or feed in `kojast-fs` | In the daemon or helper, compiled in |
| Different roots, ignore presets | Configuration | |

Why:

- A plugin API is a promise that is expensive to keep and freezes internals early.
- Plugins loaded into a privileged process are a security hole. Lertaro loads them inside its SYSTEM service [code].
- What users ask Everything for most is reach: its command-line and file-dialog threads have about 1.5 million views each [claimed]. Reach is clients.

Revisit when two real requests cannot be met by a protocol client.

## 11. Fixed and swappable

Abstraction stays at this level. A part is swappable only where the evidence shows real variation.

| Fixed: one implementation, no interface | Swappable: variation is proven |
|---|---|
| The event stream and how events are applied | Scan method, per volume |
| Index layout and search engine, private inside the core | Change feed, chosen separately from the scan |
| Query meaning, answer status, visibility rules | Name comparison rules, per volume |
| Index file format: versioned, rebuilt when it changes | Front ends, as separate processes |
| Protocol meaning | How the helper is installed and trusted |

There is one public trait, `Source`. Scan methods and feeds are combined inside `kojast-fs`; a second public trait is not justified yet.

## 12. Shared and platform-specific

| Shared by all systems | Specific to one |
|---|---|
| Index, query engine, index file format | How a volume is scanned |
| Protocol, daemon, command line | How changes are received |
| Root and folder states, `why`, self-audit | What the cursor is and how it is validated |
| Configuration, ignore presets | How privilege and consent are obtained |
| All tests except the per-platform churn runs | Path conventions: roots, separators, comparison rules per volume |

Platform features, such as Everything-compatible IPC on Windows or a Spotlight-style panel on macOS, are clients and live outside the core.

## 13. Decisions

| # | Decision | Why | Revisit when |
|---|---|---|---|
| 1 | New project, MIT licence | No existing tool is a sound base; GPL code would bind the licence | |
| 2 | Per-user daemon, optional privileged helper | Smallest privileged surface; no cross-user serving | A shared multi-user index is asked for |
| 3 | One `Source` trait; scan and live updates share one path | One path to test; platform code stays thin | |
| 4 | Immutable mapped base plus in-memory delta | Fast start, evictable memory, cheap small updates | Merges cost too much at 10 million entries |
| 5 | Entries numbered in name order, names stored once | 35.4 bytes per entry [measured] | Experiment 1 shows scoped queries are slow |
| 6 | Lower-cased names plus case bits | Up to 8 times faster search in single runs; unproven against a tuned baseline | The non-Latin test tree shows it costs too much |
| 7 | Threads, no async runtime | Simpler; few connections | Hundreds of concurrent clients |
| 8 | JSON-lines protocol with status, cap, token, scope | Any language; honest small answers | Encoding shows up in profiles |
| 9 | No plugin system | Section 10 | Two requests a client cannot meet |
| 10 | Index everything; ignore rules are a query-time filter, off by default | Omission at index time is what hides files; one index serves "project files" and "what is using my disk" | Memory at 10 million entries forces index-time exclusion as an option |
| 11 | Names stored as lossless bytes | Legal names can be invalid Unicode | |
| 12 | Plain mode is the main product; the helper is an accelerator | No reliable figure for who can elevate; managed machines often cannot | |
| 13 | Source chosen per root by volume type | One machine mixes file systems | |
| 14 | Unreachable roots keep their entries, labelled offline | Most-viewed Everything support topic [claimed] | |
| 15 | Command line first for agents; MCP thin and optional | Lower token cost [claimed]; same protocol underneath | |

Decision 10 has a cost: on this machine the full index is 2.68 million entries against 1.15 million with the exclusion list [measured], roughly 120 MB against 52 MB at 45 bytes per entry [estimate].

## 14. Experiments before the format and protocol are frozen

Each is short. If the first or the fourth fails, the design changes materially.

| # | Question | How |
|---|---|---|
| 1 | Are folder-scoped queries, path terms and folder totals fast on the name-ordered layout with depth-first folder numbers? | Extend the prototype; measure at 2.7 and 10 million entries |
| 2 | What does checking folder visibility for a whole drive cost? | Time an access check for every folder on this machine |
| 3 | Does plain-mode catch-up from the unprivileged journal work under a true standard account? | A standard test account; compare with a fresh walk |
| 4 | Can a background process hold per-folder access on macOS 27? | Needs a real Mac; CI machines cannot show the consent prompts |
| 5 | Does the agent interface earn its place? | The same tasks given to an agent with the shell, and with a prototype `kojast` command line |

## 15. Build order

Each step ends with a check that passes or fails. This is the input for the build plan.

| Step | Delivers | Passes when |
|---|---|---|
| 0. Foundations | Workspace, `cargo xtask check`, CI on three systems, licence check | A pull request is checked on Windows, Linux and macOS |
| 1. Core index | Base layout with folder numbering, build from records, queries including scope, one-shot `kojast index` and `kojast search` | Model tests pass; memory and query budgets met at 1.15 and 10 million entries |
| 2. Index file | Save, map, validate | Restart under 1 s; corrupted files rejected |
| 3. Events and delta | Event application, merge, change log, simulated source | Simulation runs find no divergence from the model |
| 4. Plain mode on Linux | Walk, watches, timed re-walk past the watch limit | Churn run ends with zero differences, including with the limit lowered |
| 5. Daemon and protocol | `kojastd`; `kojast` with status, cap, token, scope, `changes`, `why` | Churn run through the protocol; every injected fault reported; offline volume keeps its entries |
| 6. Windows | Plain mode with journal catch-up, then helper with raw read and journal | Entry count matches Everything on the same volume; churn zero |
| 7. Everything-IPC bridge | Existing front ends work against Kojast | EverythingToolbar works unchanged |
| 8. macOS | Bulk crawl, FSEvents, consent handling | Churn zero on CI's Mac runners; consent flow checked on a real Mac |
| 9. Reach | Folder sizes view, MCP server | |

The GUI and its design come after step 5, as a separate track.
