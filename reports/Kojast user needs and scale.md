# Ground Kojast in trust, not speed

Kojast should be built around one promise: a name search that is complete, current, and explicit about what it cannot see. Design for 1–5 million entries as the normal case, make 10 million comfortable, keep 30 million usable, and make 100 million degrade in a controlled way. Treat running without admin rights as the main product: on this machine an ordinary user's walk reached about 99% of the entries Everything indexes, but it took 149 seconds, and the current plan sets no budget for that. Users praise Everything for instant, live, complete results. They abandon search tools over silent gaps, wiped indexes, disk and memory use, and lag. Agents need the same trust plus small answers, scoping and a "what changed" query, none of which the proposed protocol has. The core design (per-user daemon, one event path, mapped base plus delta, no plugins) survives the evidence. About a dozen specific statements in the design documents do not, and the most urgent concern name encoding, permission filtering, offline volumes, Linux watch limits, how memory is measured, and macOS access. No source measures how many people would switch, and no agent requirement here has been tested with a real agent.

**How to read the evidence.** A linked claim is sourced. A dagger (†) means the researchers saw the figure only in a search summary and never opened the page, so check it before quoting it publicly. **Measured** means this project ran it, usually once, on one laptop. **Inference** means reasoning, either the researchers' or mine. Forum and Hacker News quotes come from enthusiasts, and Reddit could not be retrieved, so they show what people care about, not how many people care.

## Design for 10 million entries and survive 100 million

No population study of files per machine newer than 2009 was found. That year, Microsoft employees' PCs averaged [225,000 files and 36,000 folders per file system](https://www.usenix.org/legacy/event/fast11/tech/full_papers/Meyer.pdf). Today's floor is higher, since voidtools puts a fresh Windows 11 install at [about 250,000 files](https://www.voidtools.com/faq/). This laptop holds [2.68 million entries](../docs/knowledge.md) (**measured**). Everything users report [4.7 million](https://www.voidtools.com/forum/viewtopic.php?t=8318), [6.7 million](https://www.voidtools.com/forum/viewtopic.php?t=16639) and, at the extreme, [about 100 million](https://www.voidtools.com/forum/viewtopic.php?t=15122).

The tiers below are judgement built on those points, not percentiles. The memory columns are arithmetic.

| Tier | Entries | Kojast at 45–50 bytes (estimate) | At the 60-byte budget | Everything at about 100 bytes | What Kojast should promise |
|---|---|---|---|---|---|
| Home PC | 0.3–1M | up to 50 MB | up to 60 MB | up to 100 MB | Everything instant |
| Developer machine | 1–5M | 45–250 MB | 60–300 MB | 100–500 MB | Everything instant; all budgets apply |
| Power user, NAS | 5–30M | 225 MB–1.5 GB | 300 MB–1.8 GB | 0.5–3 GB | Full budgets at 10M; usable at 30M |
| File server | 100M+ | 4.5–5 GB | 6 GB | 10 GB | No crash or silent loss; slower, and says so |

**What breaks at scale is updating, not matching.** The 100-million-file user reported [freezes during mass changes and long periods when search was unavailable](https://www.voidtools.com/forum/viewtopic.php?t=15122). The 6.7-million-item user hit [10–11 GB of RAM and a frozen system](https://www.voidtools.com/forum/viewtopic.php?t=16639) with content indexing on, against 250–1,500 MB without it. Microsoft says its own indexer may have problems above [400,000 items and may fail beyond 1 million](https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/windows-search-performance-issues).

Query time still needs work above today's test size. The prototype took [31 ms on one thread for the letter `e`](../docs/knowledge.md) across 1.15 million entries (**measured**). Scaled linearly, that is about 270 ms at 10 million, or roughly 34 ms with perfect use of eight threads (**inference**). Parallel search is therefore a requirement.

### The limits that apply

| Limit | Value | Consequence for Kojast |
|---|---|---|
| Files per NTFS volume | [2³²−1](https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-server-2003/cc780559(v=ws.10))†, theoretical | 32-bit entry numbers are sufficient |
| 4 GiB of distinct names | At the measured 11 bytes per entry, about 390M entries (**inference**) | The accepted limit is safe |
| File IDs | XFS inode numbers [can exceed 32 bits](https://docs.kernel.org/admin-guide/xfs.html)† | Store file IDs as 64-bit |
| Path length | About [32,767 characters on Windows](https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation), not 260 | No fixed path buffers |
| Name encoding | NTFS names are [opaque 16-bit sequences](https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation); Linux names are arbitrary bytes (general knowledge) | "Stored in UTF-8" cannot hold every legal name |
| Case and Unicode form | Default APFS is [case-insensitive and normalisation-insensitive](https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/APFS_Guide/FAQ/FAQ.html) | Comparison rules belong to the volume, not the OS |
| Linux folder watches | [1% of low memory divided by the cost per watch, capped at 1,048,576](https://github.com/torvalds/linux/blob/v5.11/fs/notify/inotify/inotify_user.c) (kernel 5.11 and later) | See the next section |

Change bursts have no reliable published rates. On this machine the 32 MB change journal held [only 12.5 minutes of history during compiling](../docs/knowledge.md) (**measured**), while another developer's machine held [about 2 hours 20 minutes](https://github.com/duplicati/duplicati/pull/7719)†. A lost history is an ordinary event, not an error case.

## Without elevation Kojast sees most files, but not for free

There is no trustworthy figure for how many people can elevate. The first account on [Windows](https://learn.microsoft.com/en-us/windows/security/identity-protection/access-control/local-accounts) and on [macOS](https://support.apple.com/guide/platform-support/sup72e8c67c3/web)† is an administrator, so most owners of personal machines can. Many people on managed machines cannot, and surveys disagree too much to quote a share. Unprivileged mode is therefore the baseline.

| | Ordinary user can | Ordinary user cannot | What elevation adds |
|---|---|---|---|
| **Windows** | Walk readable folders; watch a whole drive live; read an ID-only change journal | Read the raw file table or journal records that carry names; list other users' and protected folders | A scan in seconds, named journal records, full coverage |
| **macOS** | Walk and receive change events within Unix permissions | Read Desktop, Documents, Downloads, iCloud, removable or network volumes without consent | A root helper adds little; user consent is the real gate |
| **Linux** | Walk readable folders; set one watch per folder | Watch a whole filesystem; read other users' private homes | Whole-filesystem notification, no per-folder watches |

### Windows: plain mode is more capable than the design assumes

A non-elevated walk of the system drive found [2,294,076 files and 362,078 folders in 149 seconds and was refused at 105 folders](../research_notes/Kojast%20user%20needs%20and%20scale/permissions_realities.md) (**measured**). That totals 2.66 million, about 1% below Everything's count. The two counts were taken at different times, and each refusal hides a whole subtree, so 99% is indicative only.

Two more experiments change the design (**measured**, on one Windows 11 build, using an account that may be a filtered administrator):

The undocumented unprivileged journal call works for an ordinary user, but **none of 204,600 records carried a file name**. It returns only file and parent-folder IDs. That is enough to find which folders changed while Kojast was off and re-list just those.

A recursive watch on a parent folder **reported the name of a file created in a subfolder the user could not list**. On `C:\Windows`, 174 of 180 events came from such folders. This answers an open question in `architecture.md`, and it means an unfiltered plain-mode daemon can collect names its user is not allowed to see.

Elevation is also becoming more tiresome. Windows' Administrator Protection requires [explicit approval for every elevation, under a separate hidden account](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/administrator-protection/). It is off by default at home and on by default under Microsoft's new security baselines. A one-time signed helper install suits this better than a prompt per session (**inference**).

### macOS: Apple is narrowing the door Kojast planned to use

Apple announced in October 2026 that Full Disk Access would need ["very explicit user action"](https://developer.apple.com/news/?id=p6zjojqw). As shipped in macOS 27.3, adding an app triggers [a series of warnings that steer users to per-folder grants](https://eclecticlight.co/2026/12/16/how-macos-golden-gate-27-3-has-changed-privacy-settings/). The exemptions Apple offers cover [disk-backup apps and accessibility tools](https://developer.apple.com/news/?id=oqng0zjk), and file search is not named.

There is a trap here for the daemon. Background daemons [normally cannot receive per-folder grants](https://eclecticlight.co/2026/04/07/privacy-protected-folders/), only Full Disk Access. On macOS the index probably has to run under a signed app's identity (**inference**, needs a Mac to test). The planned bulk crawl call can also [trigger iCloud downloads](https://developer.apple.com/documentation/technotes/tn3150-getting-ready-for-data-less-files.md) unless the process opts out first.

### Linux: the watch limit is lower and dearer than recorded

`knowledge.md` calls 1,048,576 watches the "usual" limit. That was the Docker test machine's setting. By the kernel's formula, the 144,741 folders in the test tree need [roughly 17–25 GB of RAM](../research_notes/Kojast%20user%20needs%20and%20scale/permissions_realities.md) before the default limit covers them (**inference** from the source code and an estimated 1.2–1.8 KB per watch). Typical 8–16 GB laptops can hit the limit on a tree this size.

Those watches would also hold about **170–260 MB of kernel memory, four to six times the prototype's 40.6 MB index**. That memory does not appear in the daemon's own figures. At this tree's 12.6% share of folders, no tree above about 8.3 million entries fits under the hard cap at all. Whole-filesystem watching avoids this but [needs `CAP_SYS_ADMIN`](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html).

plocate offers the model for privacy: a user sees a file [only if `find` would list it for them](https://plocate.sesse.net/).

## Users love instant and complete, and leave over broken trust

Praise for Everything is unusually consistent. People describe results ["as fast as I can type"](https://news.ycombinator.com/item?id=16299749), and ["a truly live index"](https://news.ycombinator.com/item?id=41384279) with "perfect results ordering (no cute prediction about what you might want)". Many say it changed their habits: ["I hardly ever navigate to a file anymore."](https://news.ycombinator.com/item?id=26101387)

The criticism clusters outside the fast path that NTFS provides.

| Theme | Evidence | Lesson for Kojast |
|---|---|---|
| Offline and network volumes | "Keep offline volumes in the index" is the support board's most-viewed help topic, [about 863,000 views](https://www.voidtools.com/forum/viewtopic.php?t=4296); a dropped VPN made a share [look empty, and its entries were removed](https://www.voidtools.com/forum/viewtopic.php?t=16984) | Unreachable must never mean empty |
| Blocked ejection | ["The only way I can eject my external HDD is to close everything"](https://www.voidtools.com/forum/viewtopic.php?t=16957) | Release handles when a volume is asked to leave |
| Disk writes | One user uninstalled because [a several-hundred-MB file was regularly rewritten](https://news.ycombinator.com/item?id=46939259) | Budget bytes written |
| Memory | [Multiple GB with all drives indexed](https://news.ycombinator.com/item?id=41386306), so it runs only on demand | Count all memory, honestly |
| Privacy | Everything's documentation says [any local user can list all NTFS names](https://www.voidtools.com/support/everything/everything_service/) through its service | Filter by what the user can list |
| Security | [CVE-2025-12683](https://cveawg.mitre.org/api/cve/CVE-2025-12683): the service pipe gave every local user full control | Explicit access rules on every pipe and socket |
| Content search | [Not indexed by default, and slow](https://www.voidtools.com/faq/) | Say clearly that Kojast searches names |

Requests point toward **reach** more than cleverness. The two largest integration threads are the [command-line tool](https://www.voidtools.com/forum/viewtopic.php?t=5762) and [jumping file dialogs to a folder](https://www.voidtools.com/forum/viewtopic.php?t=9881), at about 1.5 million views each. Tags, archive search and dark mode follow. View counts accumulate over years, so read them as relative interest. Fuzzy matching divides people: some [want it](https://news.ycombinator.com/item?id=18843520), while others say its results ["might as well be random"](https://news.ycombinator.com/item?id=12714040).

On Windows, most alternatives act as front ends or companions to Everything. On macOS and Linux the need is still open. FSearch's top requests are [drag and drop](https://github.com/cboxdoerfer/fsearch/issues/11) and [live monitoring](https://github.com/cboxdoerfer/fsearch/issues/26) (the latter arrived in [July 2026](https://github.com/cboxdoerfer/fsearch/releases)). Mac users say on-demand tools [never quite feel like Everything](https://news.ycombinator.com/item?id=49963035).

Openness matters for trust. After a certificate abuse incident in May 2025, Everything's developer promised to [open-source it, giving "Trust" as the reason](https://www.voidtools.com/forum/viewtopic.php?p=75328). The main program had not been published when the earlier research checked this month.

## People navigate first, and every platform's search failed quietly

### Search is the fallback, so it has to rescue people

In studies of ordinary users, search accounts for a small share of file retrievals. People estimated [4–15%, against 56–68% for navigating folders](https://cris.openu.ac.il/iw/publications/improved-search-engines-and-navigation-preference-in-personal-inf-2/)†. A small group of "hyper-searchers" [searched about half the time](https://e-space.mmu.ac.uk/627576/1/10-1108_AJIM-08-2020-0250-1.pdf)†. Most of this work dates from 2003–2015, and none of it studies instant filename search. Everything's users probably resemble the second group (**inference**).

Navigation usually works. In one study [94% of recently used files were found, in 14.8 seconds on average](https://www.tau.ac.il/education/muse/publications/101.pdf). Kojast's opening is the remainder: "I have no idea where it is", wrong-folder near misses, and several files with the same name.

The query evidence comes from Microsoft employees in 2002–2006, mostly searching email, but it is direct. [Queries averaged 1.6 words, 48% used a clickable filter, and only 7.5% used typed operators](https://www.cs.odu.edu/~sampath/courses/w17/cs599/papers/SISCore-SIGIR2003-Final.pdf). Users strongly preferred sorting by date. In a follow-up tool, [only 30% of opened items were in the top three results](https://www.microsoft.com/en-us/research/wp-content/uploads/2006/04/phlat-color-camera-readyv0.31.pdf), and an index that lagged behind moves and renames drew complaints.

This implies a default of a few word fragments in any order, all required, with the folder path always visible, date sort one key away, smooth deep scrolling and "reveal in folder". Fuzzy matching and open history should be optional and rank below literal matches (**inference**).

The owner's own history fits: light use, with search-as-you-type, size sorting and a taskbar front end in use, and regex switched off (**measured**; details kept outside the repository).

### Four platform attempts, one recurring failure

Most platform history below was read through search summaries or a summarising fetcher, so verify wording before quoting it.

| Attempt | Approach | Documented downside |
|---|---|---|
| **Windows Search** | Contents and properties, [limited default folders](https://support.microsoft.com/windows/indexing-in-windows-faq-da061c83-af6b-095c-0f7a-4dfecda4d15a), word-prefix matching | Missing results; a rebuild can take [up to 24 hours](https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/windows-search-performance-issues); Bing faults [broke local search in 2020](https://www.theregister.co.uk/2020/02/05/windows_10_binged/) and [again in 2026](https://www.ghacks.net/2026/04/09/microsoft-fixes-broken-windows-11-start-menu-search-caused-by-faulty-bing-server-update/) |
| **Spotlight** | Per-volume database fed by file-type importers | Silent failure: text files starting with certain letters [went unindexed by content from 2018 until macOS 27](https://eclecticlight.co/2026/09/17/spotlight-indexing-bug-fixed-in-golden-gate/); system and package contents [excluded](https://apps.tempel.org/FindAnyFile/manual.php) |
| **`locate`, plocate** | Names only, rebuilt [daily](https://techearl.com/find-vs-locate-vs-mlocate) | Fast and private, but new files are invisible until the next run |
| **Baloo (KDE)** | Live content index | [Heavy memory use and writes](https://bugs.kde.org/show_bug.cgi?id=404057); ignores changes [once watches run out](https://bbs.archlinux.org/viewtopic.php?id=235557); unstable device IDs [caused full reindexing](https://bugs.kde.org/show_bug.cgi?id=402154) |
| **LocalSearch, formerly Tracker (GNOME)** | Indexed standard folders only | [Slow crawling everywhere else](https://discourse.gnome.org/t/a-more-comprehensive-localsearch-index-for-gnome-50/32030); a wider index was proposed for GNOME 50, and whether it shipped is unverified |
| **Launchers** | Mostly borrow the system index | Inherit its gaps, which is why Raycast [built its own indexer](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast) |

The pattern repeats. Indexing contents costs so much that vendors shrink the scope, and then a file that exists cannot be found and nothing explains why (**inference**). A names-only index is cheap enough to cover everything and can be checked against the disk.

The incumbents are moving, however. In 2026 Microsoft began rolling out [two-character matching and tested substring search](https://www.windowslatest.com/2026/06/01/microsoft-is-killing-windows-11-searchs-biggest-annoyance-lets-you-find-files-with-just-2-characters/). Raycast now reads the NTFS file table directly and runs on both Mac and Windows. "Faster than the built-in search" is a claim with an expiry date.

## Agents need small, honest answers more than fast ones

Coding agents mostly search the live disk. Codex's prompt tells the model to [prefer `rg` and `rg --files`](https://github.com/openai/codex/blob/main/codex-rs/core/gpt_5_codex_prompt.md). Claude Code uses built-in search tools on Windows and [`find` and `grep` through the shell elsewhere](https://code.claude.com/docs/en/tools-reference). Agent makers reject [indexes that go stale or chunk code badly](https://cline.bot/blog/why-cline-doesnt-index-your-codebase-and-why-thats-a-good-thing). They do adopt exact, fresh, local ones when scanning gets slow: Cursor built one after seeing [`rg` calls exceed 15 seconds](https://cursor.com/blog/fast-regex-search) in large repositories.

In one study of 300 runs, reading and searching took [56% of tool turns and 46.5% of the main agent's tokens](https://arxiv.org/html/2606.14066v1). No source isolates finding files by name, so Kojast cannot claim that saving.

**The dangerous failure is a false "nothing found".** With a 107 GB ignored directory present, Claude Code's file search returned ["No files found" instead of a timeout](https://github.com/anthropics/claude-code/issues/16043). In another report, a search over 1.3 million files [timed out at 20 seconds](https://github.com/anthropics/claude-code/issues/22379). An agent that believes a false empty answer acts on it.

Paging is no cure either. In the 2024 SWE-agent tests, [summarised search solved 18.0% of tasks, no search tool 15.7%, and page-by-page search 12.0%](https://arxiv.org/html/2405.15793v3).

### What a local index must offer

The table is a proposal derived from the evidence. **None of it has been tested with an agent.**

| Need | What Kojast should provide | In the proposed protocol? |
|---|---|---|
| Unambiguous emptiness | Status of complete, truncated or partial, with reasons: building, denied, excluded, offline, timed out | Partly: one state for the whole index |
| Summary first | Total count, then counts by folder and extension when results exceed the cap | Count only |
| Small answers | Default cap of 50–100 rows and an opaque continuation token | Offset only; no default cap |
| Freshness | An "as of" stamp, and an option to wait for pending changes | State only |
| Change awareness | `changes --since TOKEN`, with an explicit "history lost, start again" signal | No; `subscribe` only |
| Scope | Limited to granted roots, applied **before** counting | No |
| Ignore rules | Chosen per query, with hidden matches counted | No; exclusions apply at index time |
| Aggregates | Count, size, largest, newest and tree, by folder or type | No |
| Safe output | Control characters escaped in names, links and junctions labelled, no delete or move commands | JSON escapes basic control characters, not invisible or direction-changing ones; the rest is unspecified |

Change tracking has good precedent. Watchman returns [a clock with every query and flags when the history is no longer valid](https://meta.github.io/watchman/docs/cmd/query). None of the agent file tools reviewed offers it.

**Ship the command line first**, then a thin MCP server (the standard way to give agents tools) with three to five commands. Vendor tests put MCP at [4 to 32 times the tokens of a command line](https://openrouter.ai/blog/insights/mcp-vs-cli-vs-skills/)†, though those servers were large. MCP also [does not page tool results](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/pagination), so the token has to be part of Kojast's own answer.

Safety is part of the interface. File names have already [carried instructions into Copilot Chat and led to script execution](https://www.tenable.com/security/research/tra-2025-53). Local MCP servers [run outside Claude Code's sandbox](https://code.claude.com/docs/en/sandbox-reference), so a machine-wide index widens what an agent can see. Default to the current project and require a person to grant more. State plainly that this is a guardrail: an agent with an unrestricted shell can walk the disk itself.

Expect no visible gain inside a small repository. fff, a popular index built for agents, [beat the shell with one model and lost with another](https://github.com/dmtrKovalenko/fff) in its own benchmark. The strongest cases are machine-wide questions, very large trees, disk use, and what changed since the last look (**inference**).

## What would convince someone to switch

An Everything user on Windows already has a free tool that works. Kojast will not win that person on speed, and `knowledge.md` is right to say so. The realistic offer is the same tool on their other machines, and answers Everything does not give. This table is **inference** from the evidence above.

| Who | The problem to solve | What must be true on day one |
|---|---|---|
| Everything user on Windows | "I lose it when I change machine"; closed source; names visible to all users | Matches Everything's entry count, feels as instant, takes the same basic syntax, works with an existing toolbar |
| Linux user | Stale `locate`, or a rescan at launch | Live updates, no wait at start, drag and drop, a clear warning when watches run out |
| Mac user | Spotlight silently misses files | Finds hidden, system and package files; shows which folders lack permission |
| Person with external, NAS or cloud files | Entries vanish or drives will not eject | Offline entries kept and labelled; cloud files listed without being downloaded |
| Coding agent | False empties, flooded context, re-walking the disk | Honest status, counts first, scope, changes since last time |
| Launcher or editor author | Fragile integration with someone else's tool | Stable, documented, versioned protocol |

The feature that serves all six is an answer to **"why can't I find this file?"** A command such as `kojast why PATH` would reply: indexed, excluded by this rule, permission denied, volume offline, or not yet scanned. The notes describe no existing tool that offers this, though nobody searched for one specifically. It turns the trust claim into something a user can test in the first minute.

## What to change in the design

### Keep the core, and hold abstraction at its current level

The evidence supports the main structure. A per-user daemon avoids serving one user's index to another. Mandatory `Lost` events match how every platform really behaves. Refusing plugins and content search avoids the cost that sank other indexers. The rule in `engineering.md` of no trait with one implementation should stand.

Choose fixed or swappable by asking whether the evidence shows real variation.

| Fixed: one implementation, no interface | Swappable: variation is proven |
|---|---|
| Event stream and how events are applied | Scan method, **chosen per volume** |
| Index layout and search engine, private behind the core's own functions | Change feed, chosen separately from the scan |
| Query meaning, answer status and permission filtering | Name comparison rules, per volume |
| Index file format, versioned and rebuilt when it changes | Front ends, as separate processes |
| Protocol meaning | How the helper is installed and trusted |

One adjustment matters. The design picks a source in one function by operating system, but the real choice is **per volume**. One Windows machine can hold NTFS (journal), exFAT (no journal) and a network share (watching depends on the server). Keep the single public `Source` trait, and combine scan and feed functions inside `kojast-fs`. A second public trait is not justified yet.

### Where the evidence contradicts or weakens the documents

| Document says | Evidence | Change |
|---|---|---|
| Names are stored in UTF-8 (`architecture.md` §6) | Legal Windows and Linux names can be invalid Unicode | Store a lossless byte form; define how the protocol shows such names. **Decide before the file format** |
| A user without the helper sees only what they can read (§2) | **False on Windows**: live watching reported names from unlistable folders (**measured**) | Check the parent folder is listable before storing or showing an entry |
| The per-user design closes the privacy gap (§2) | The helper reads every name on the volume and streams it to an ordinary process | Filter by folder visibility; make "show names I cannot open" an explicit choice |
| Plain mode has no cursor and must re-walk at start (§5) | The unprivileged journal identifies changed folders (**measured**, undocumented) | Use it when present; keep the re-walk as fallback |
| Every change feed supplies folder and name (§5, rule 5) | The unprivileged journal supplies IDs only | Add a "re-list this one folder" event; `Lost` covers the whole tree below |
| macOS asks for Full Disk Access (§3) | Apple now steers users to per-folder grants, which daemons normally cannot hold | Design for per-folder grants under an app identity; prototype on a Mac early |
| macOS crawls with `getattrlistbulk` (§5) | It can trigger iCloud downloads | Set the no-download policy before the first call |
| The elevated session is a comfortable middle mode (§3) | Administrator Protection adds a prompt each time, under a different account | Prefer the installed helper; identify the user by session, not by the helper's account |
| The index has one state (§7) | Trouble is local to a volume or folder | Report state per root, including offline and denied |
| Network and cloud drives are out of the first version (§1) | The owner's own opens come partly from a cloud-synced folder (**measured**; details kept outside the repository) | Exclude network mounts only. Synced folders are local folders and must be included |
| No whole-file rewrite on small changes (§6) | True per change, but each merge still rewrites the base: about 95 MB at 2.7M entries (**inference**) | Budget bytes written per day; merge rarely |
| Exclusion presets apply to the index (decision 10) | "Off by default" is supported; omission at index time is what hides files | Make ignore rules a query filter first; index-time exclusion is a memory option |
| "Developer-aware default exclusions" are worth more than any layout (`knowledge.md` §3) | Conflicts with decision 10 and with the value of completeness | Keep the 57% saving as a fact; drop "default" |
| 1,048,576 is the usual watch limit (`knowledge.md` §4) | It depends on memory and is far lower on typical laptops | Correct it; record the kernel memory cost |
| Everything 1.5 became beta on 2026-10-06 (`knowledge.md` §5b) | That is the announcement post; the changelog calls it beta [from 14 May 2026](https://www.voidtools.com/forum/viewtopic.php?t=9787) | Record both dates |

Two layout questions also need measuring before the format is frozen. Numbering entries by name makes global search cheap, but it scatters each folder's contents across the index. Scoped queries, path terms and folder totals all depend on fast "is this under that folder?" checks. A merge also renumbers entries and discards deletions, so `changes --since` needs its own short, bounded history. Both points are **inference**.

### Budgets to add or change

`verification.md` measures private memory. With a memory-mapped base, that figure would leave out most of the index, so **the 60-byte budget would pass without proving anything**. The comparison with Everything, which holds its index in private memory, would be unfair in Kojast's favour (**inference**). Report private memory, mapped memory in use, and kernel watch memory together, and apply the budget to the sum of the first two.

The proposed figures below are engineering judgement, to be revised after the first real measurements.

| Measure | Now | Proposed |
|---|---|---|
| First index, Windows **plain** mode, 2.7M | None | 60 s to complete, with results usable while scanning. Today's evidence: 149 s for a full walk; the prototype's 629,186 entries in 15.2 s scales to about 64 s |
| Coverage in plain mode | None | Every refused folder counted and listed |
| Memory | 60 bytes, private | 60 bytes, private plus mapped; watch memory reported beside it |
| Worst query | 20 ms at 1.1M | Keep, and add 50 ms at 10M |
| First query after hours idle | None | 100 ms, since evictable memory has to be read back |
| Live update visible | 1 s | Keep as the 99th percentile; add a 100 ms median where the platform allows. Users praise "one millisecond ago" |
| Bytes written per day, idle CPU | CPU only | Budget both, including the self-audit, which reads a 3.28 GB file table on each full pass here |
| Offline volume | None | Zero entries lost after unplugging, dropping a share and reconnecting; ejection never blocked |
| Name fidelity | "Non-ASCII names" | Invalid Unicode, 255-unit names, both Unicode forms, mixed case rules |

Test trees need variety as well as size. The plan scales one developer's laptop, where 0.03% of names are non-ASCII and 57.5% of entries repeat an existing name. Add a media or NAS shape with long unique names, and a tree with mostly non-Latin names, because the lower-case trick keeps a second copy of those. Gate releases at 10 million entries, run a churn test at 30 million, and load a synthetic 100-million-entry index to check limits. At 3.5–5 GB it should fit on the development machine.

### Order and positioning

The build order puts Everything-compatible access last, although `knowledge.md` says front-end access "matters early". Move that bridge directly after the Windows step, since it is the cheapest way for an Everything user to try Kojast. Settle status, scope, tokens and changes in step 5, when the protocol is first written, because adding them later breaks clients. Bring a small macOS permission test forward too: continuous-integration machines cannot show what real users will meet, and the project has no Mac.

The pitch "Everything, on every OS, with an index you can trust" holds, with the weight on its last clause. "On every OS" is no longer unique for Mac and Windows together, now that Raycast covers both. Linux coverage, whole-disk completeness, an open protocol and visible honesty remain distinctive. Avoid three claims: faster than Everything, private from other users until filtering exists, and time saved for agents until it is tested.

## Conclusion

The research moves the centre of the project. Kojast began as a question about layout and speed, and those are the parts already closest to proven. The unproven part is behaviour at the edges: a folder that refuses access, a drive that is unplugged, a watch limit that is reached, a name that is not valid text. Incumbents have repeatedly lost trust at those edges, often by failing without saying so. People and agents turn out to need the same thing there, which is an answer that states its own limits. That is one feature to build, not two products.

Four short experiments should come before the format and protocol are fixed: folder-scoped queries on the name-ordered layout at 2.7 and 10 million entries; the cost of checking folder visibility across a full drive; plain-mode catch-up from the unprivileged journal under a true standard account; and per-folder access for a background process on a real Mac. A fifth, comparing an agent using the shell with one using a prototype command line, should decide how much of the agent interface earns its place. If scoping proves slow or the Mac grant fails, the design changes materially, and it is far cheaper to learn that now.
