# User feedback on voidtools Everything and its alternatives (collected December 2026)

## Praise: why people call Everything indispensable

### Takeaway
The praise is very consistent: results appear as you type over the whole disk, new files show up at once, and it stays small and simple. The main comparison is Windows Search, followed by Spotlight and `locate`, and many users say it changed how they organise files.

### Cited Findings
Scale of attention:
- Three large Hacker News front-page threads: [2019, 103 points, 59 comments](https://news.ycombinator.com/item?id=18842260); [Aug 2024, 177 points, 101 comments](https://news.ycombinator.com/item?id=41337268); [Feb 2026, 148 points, 58 comments](https://news.ycombinator.com/item?id=46938615). It resurfaces about every one to two years and is praised each time.

Speed and as-you-type results (the most repeated):
- "used it to find a file while Windows Search was still saying 'Working on it...'" (2026-02-08) [HN](https://news.ycombinator.com/item?id=46938616)
- "literally as fast as I can type" (2018) [HN](https://news.ycombinator.com/item?id=16299749)
- "This tool is living proof that high-performance software is straight up addictive." (2026-02-09) [HN](https://news.ycombinator.com/item?id=46940449)

Live index:
- "truly instant results and a truly live index - it will find files created one millisecond ago." Same comment: "Perfect UI, perfect results ordering (no cute prediction about what you might want)" (2024-08-28) [HN](https://news.ycombinator.com/item?id=41384279)

Simple UI, used as a file manager:
- "Genius UI and more than a file search. I often use it as a minimalist file manager." (2024-08-25) [HN](https://news.ycombinator.com/item?id=41344861); similar "I unintentionally slide into using it sometimes as a file manager" (2026-02-09) [HN](https://news.ycombinator.com/item?id=46943017)
- "Sometimes you just want a text box, a 300k application and you want to Search Everything." (quoting Scott Hanselman's tools list) [HN](https://news.ycombinator.com/item?id=3353624)

Small footprint and startup:
- Vendor's figures: about 250,000 files use about 35 MB RAM and under 14 MB disk; about 5 s to index; 1,000,000 files take about 1 minute [FAQ](https://www.voidtools.com/faq/)

Changes habits (a recurring theme):
- "I no longer need to remember where they are, just a part of the name. Coincidentally, this means my files are better organized" (2026-02-08) [HN](https://news.ycombinator.com/item?id=46938964)
- "I hardly ever navigate to a file anymore." (2021-02-11) [HN](https://news.ycombinator.com/item?id=26101387)

Install-first utility:
- "This is the first thing i install on windows for like 10 years. Then i set up Ctrl+alt+s to toggle the everything window." (2026-02-08) [HN](https://news.ycombinator.com/item?id=46938887). A global hotkey is mentioned many times, e.g. [1](https://news.ycombinator.com/item?id=46938665), [2](https://news.ycombinator.com/item?id=41386175), [3](https://news.ycombinator.com/item?id=22965297).
- "Everything is peak software." (2024-08-29) [HN](https://news.ycombinator.com/item?id=41386175)
- "I've got my entire corporate branch using it." (2026-02-08) [HN](https://news.ycombinator.com/item?id=46938898)
- "I joke that the efficiency gains from its introduction organization-wide alone pay my salary!" (time saved on network drives, 2026-01-29) [HN](https://news.ycombinator.com/item?id=46810447)

Query power, integration, portability:
- Size filters such as `*.txt size:>1024kb` [HN](https://news.ycombinator.com/item?id=46938665); the advanced queries are "like a command line tool" [HN](https://news.ycombinator.com/item?id=46938986)
- CLI is "very easy to work with" for scripting (2026-02-09) [HN](https://news.ycombinator.com/item?id=46940002)
- HTTP server praised for LAN sharing [HN](https://news.ycombinator.com/item?id=41374178)
- Portable mode used where installs are restricted: "Try the portable version. Works at my workplace" [HN](https://news.ycombinator.com/item?id=41385617)
- No ads and no web results mixed in: "I'm not sure why anyone other than Microsoft would want to mix local file results and web results" (2026-09-18) [HN](https://news.ycombinator.com/item?id=49752010); "no nagging ads" [HN](https://news.ycombinator.com/item?id=46801043)

Comparisons:
- "Literally the only good piece of software left on windows." [HN](https://news.ycombinator.com/item?id=46938935)
- "Locate is kind of slow, even just executing a search is slower than Everything" (2019) [HN](https://news.ycombinator.com/item?id=18844243)

### Inferences
- The qualities people would punish a successor for losing, roughly in order: as-you-type latency over the whole disk; freshness within seconds; results that are complete (hidden and system folders included); deterministic sorting with no web results or ads; hotkey to window; low memory; no configuration on first run.
- Comparisons are mostly against Windows Search, so "faster than the OS search" is a low bar; users who come from Everything expect instant and complete.

### Gaps
- Reddit threads could not be retrieved (no results surfaced through search), so r/Windows, r/sysadmin, r/DataHoarder and r/productivity are not represented. AlternativeTo returned HTTP 403. No G2 or Capterra reviews surfaced.

## Complaints and limits

### Takeaway
The widely repeated complaints are filename-only search (content search is slow or opt-in), network and non-NTFS volumes, memory on very large indexes, permission-blind results with elevation/service confusion, and Windows-only. Crashes, corrupt databases, ejection blocking and AV flags appear as real but smaller clusters.

### Cited Findings
Content search:
- Official: content search exists via `content:` but "File content is not indexed, searching content is slow." [FAQ](https://www.voidtools.com/faq/)
- "Everything indexes everything EXCEPT contents, unfortunately." (2022-12-01) [HN](https://news.ycombinator.com/item?id=33818066). Users pair it with Agent Ransack, FileLocator, DocFetcher, AstroGrep or ripgrep (several independent comments: [1](https://news.ycombinator.com/item?id=41385852), [2](https://news.ycombinator.com/item?id=24483185), [3](https://news.ycombinator.com/item?id=31571683), [4](https://news.ycombinator.com/item?id=18843645)).
- 1.5 content indexing is "fast because it keeps the index entirely within RAM and thus you can't yet throw an arbitrarily-large disk of stuff at it" (2026-02-08) [HN](https://news.ycombinator.com/item?id=46939159)
- Setup confusion: a 1.5 alpha content search returned nothing because the "Exclude not content indexed" option was checked (2024-03-21) [forum](https://www.voidtools.com/forum/viewtopic.php?t=14788). Forum title search for "content search" finds 93 topics.

Network drives and NAS (widely repeated; 36 forum topics with "network drive" in the title):
- Live monitoring depends on the server: "Everything uses ReadDirectoryChanges to monitor changes to your TrueNAS shares. This is likely not implemented on TrueNAS." (2025-04-26) [forum](https://www.voidtools.com/forum/viewtopic.php?t=16458)
- "Index keeps removing files on network drive": VPN drops, the share is rescanned while offline and seen as empty (2025-10) [forum](https://www.voidtools.com/forum/viewtopic.php?t=16984)
- "for networked drives must periodic'ly re-index them, at moderate cost" (2023-06-29) [HN](https://news.ycombinator.com/item?id=36526803)
- "in general everything is pretty bad at non-physical and non-local drives" (2019) [HN](https://news.ycombinator.com/item?id=18844236)
- Running as admin hides mapped drives; the FAQ tells users to run as a standard user with the service [FAQ](https://www.voidtools.com/faq/)

Cloud and virtual drives:
- "New version of Box Drive prevents Everything from opening items in Box": 35 replies, about 124,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=11383)
- "Everything not Finding New Google Drive": 27 replies, about 98,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=10517)

FAT, exFAT, removable and offline volumes:
- FAT/FAT32/exFAT volumes must be added by hand as folder indexes [FAQ](https://www.voidtools.com/faq/)
- Developer: exFAT is slow because "It is missing features that make indexing - for example - NTFS volumes blazingly fast." (user had 1.6M files, about 15 minutes) (2019-07) [forum](https://www.voidtools.com/forum/viewtopic.php?t=8307). 13 topics have "exFAT" in the title.
- "Keep offline volumes in the index" is the most-viewed help topic on the Support board (about 863,000 views, 56 replies) [forum](https://www.voidtools.com/forum/viewtopic.php?t=4296)
- "identify multiple removable disks by its label" 30 replies, about 60,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=5319)
- Blocks safe ejection: "the only way i can eject my external hdd is to close everything" (2025-09) [forum](https://www.voidtools.com/forum/viewtopic.php?t=16957); older: "Everything prevents TrueCrypt from unmounting volumes?" 40 replies, about 160,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=522)

Stale index, rebuilds, corruption, crashes (less frequent; 9 topics with "corrupt" in the title, several of which are about finding corrupt user files):
- "database always corrupt" after every sleep/reboot, 26 replies, about 47,000 views (2020) [forum](https://www.voidtools.com/forum/viewtopic.php?t=8931)
- "Constantly have to 'Force Rebuild'", 41 replies, about 129,000 views; developer suspected 8.3 short names in the USN journal (2019) [forum](https://www.voidtools.com/forum/viewtopic.php?t=7646)
- "program won't start anymore", 50 replies, about 343,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=6991)
- "Time-out on Windows start | Everything Service", 38 replies, about 203,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=6870)
- "Folder scan is 4x slower than EFU creation", 28 replies, about 245,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=7545)

Memory and disk writes on large indexes:
- Developer: "700MB is expected for 8million files", per user, on a shared Remote Desktop server; turning off size/date indexing saves about 250 MB (2026-03) [forum](https://www.voidtools.com/forum/viewtopic.php?t=17475)
- "It is a HUGE memory hog so buyer beware" (2026-02-08, one-off wording) [HN](https://news.ycombinator.com/item?id=46939126)
- "I've seen 'Everything' also consuming multiple GB of RAM with all my drives being indexed... so I only run 'Everything' if and when I need it." (2024-08-29) [HN](https://news.ycombinator.com/item?id=41386306)
- Docker layer folders made indexing never finish while memory grew without limit (2021) [forum](https://www.voidtools.com/forum/viewtopic.php?t=9953)
- The whole database file is rewritten: "a several-hundred-MB file was being unnecessarily rewritten on a regular basis... I uninstalled it" (2026-02-08) [HN](https://news.ycombinator.com/item?id=46939259)

UAC, admin, service:
- NTFS indexing needs admin rights; the UAC prompt is avoided by installing the service. This is a standing FAQ entry [FAQ](https://www.voidtools.com/faq/). "Run program without admin privilege in admin mode Everything": 19 replies, about 30,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=6083)
- Without the service in portable mode there is no background index maintenance [HN](https://news.ycombinator.com/item?id=41352828)

Permissions and privacy:
- "Everything on the other hand will give you everything without caring if you have access to the file or not." (2024-08-28) [HN](https://news.ycombinator.com/item?id=41385660)
- A commenter saying they worked at Microsoft gave ACL bypass as why Windows does not do this; others replied that permissions could be stored and filtered at query time, as slocate does [claim](https://news.ycombinator.com/item?id=41384244), [rebuttal](https://news.ycombinator.com/item?id=41384315)
- Search history is written to disk on close/exit: thread with 22 replies, about 69,000 views (the post quoted asks for more frequent saving, not less) [forum](https://www.voidtools.com/forum/viewtopic.php?t=10490)

Ranking:
- "I LOVE this... but where it to fuzzy match like sublime's super+p I would love it even more." (2019) [HN](https://news.ycombinator.com/item?id=18843520). Fuzzy matching a subsequence is what was meant [HN](https://news.ycombinator.com/item?id=18844933)
- The opposite view: literal multi-substring matching is better than fuzzy, whose results "might as well be random" (2016) [HN](https://news.ycombinator.com/item?id=12714040)
- "Listary is way friendlier" when you do not need to search everything (2019) [HN](https://news.ycombinator.com/item?id=18844066)

Dated UI and dark mode:
- Dark mode was a top ask: "Dark Interface/Theme" 34 replies, about 89,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=8399); 26 topics with "dark mode" in the title; poll reply "Just one: Dark mode" (2020) [forum](https://www.voidtools.com/forum/viewtopic.php?p=34132). Shipped only in 1.5.
- Third-party review summaries list a dated or minimal interface as a con [Techloy](https://www.techloy.com/everything-voidtools-review/), [forum repost of a review](https://www.voidtools.com/forum/viewtopic.php?p=82845)

Long alpha:
- 1.5 alpha was announced [March 2021](https://www.voidtools.com/forum/viewtopic.php?t=9806); the [1.5 Beta announcement is dated 2026-10-06](https://www.voidtools.com/forum/viewtopic.php?p=83696), about five and a half years later; still beta with build 1427b on [2026-12-22](https://www.voidtools.com/forum/viewtopic.php?t=9787). 1.4 remained the stable release in that period.
- "the (hilariously long running) Everything beta version" (2024-08-29) [HN](https://news.ycombinator.com/item?id=41386410); many say the alpha was very stable anyway [HN](https://news.ycombinator.com/item?id=46938986)

Smaller one-offs:
- Discord detects `Everything.exe` as a game called Everything [HN](https://news.ycombinator.com/item?id=41385754), also a [forum thread](https://www.voidtools.com/forum/viewtopic.php?t=13566) (about 56,000 views)
- Files and folders not mixed in result sorting [HN](https://news.ycombinator.com/item?id=41386737) (added in 1.5)
- AV false positive: Trend Micro flagged it as spyware and deleted the executable (2020) [forum](https://www.voidtools.com/forum/viewtopic.php?t=9187); an Avast URL block also has a [thread](https://www.voidtools.com/forum/viewtopic.php?t=12065)

Windows-only and ARM:
- "Everything for linux ?": 35 replies, about 152,000 views, still active in November 2026 [forum](https://www.voidtools.com/forum/viewtopic.php?t=6917). "Everything for android": 18 replies, about 60,000 views [forum](https://www.voidtools.com/forum/viewtopic.php?t=9949)
- ARM64 is a small cluster (8 title matches, e.g. [installer request](https://www.voidtools.com/forum/viewtopic.php?t=17221)); 1.5 lists ARM/ARM64 downloads [forum](https://www.voidtools.com/forum/viewtopic.php?t=9787)

### Inferences
- The hard technical complaints (network, cloud, removable, exFAT) share one cause: they fall outside the NTFS MFT/USN fast path. A cross-platform tool has that fallback path as its normal case on Linux and macOS, so it must handle it well: never wipe an index because a volume is offline, show index freshness per location, and do not hold handles that block ejection.
- Ranking/frecency is a minority request among Everything users and fuzzy matching is contested, so fuzzy or frecency should be optional and literal matching with explicit sorting the default.
- Forum view counts accumulate over up to 13 years and include people arriving from search engines; treat them as relative interest, not counts of affected users.

### Gaps
- No substantive user complaints found about high-DPI, localisation, ReFS, or Windows on ARM performance; these were not searched exhaustively (a new thread on national characters appeared 2026-12-23: [forum](https://www.voidtools.com/forum/viewtopic.php?t=18127)).
- File-dialog integration complaints were not found as such; only strong demand for add-ons (see next section).

## Feature requests and what 1.5 added

### Takeaway
The most-discussed requests are tags and file properties, open-sourcing, taskbar/launcher and file-dialog integration, searching inside archives, dark mode and Linux. 1.5 answered most of the in-app ones; dark mode and properties/tags are the most visibly valued, while content indexing and configuration depth cause confusion.

### Cited Findings
Suggestions board (about 2,039 topics), by replies, with views ([board](https://www.voidtools.com/forum/viewforum.php?f=4)):
- Ability to Search Tags: 57 replies, 226k views [t=9877](https://www.voidtools.com/forum/viewtopic.php?t=9877). "I think many people would agree" (2021-03-22)
- Is there any intention to make this open source?: 53, 93k [t=6169](https://www.voidtools.com/forum/viewtopic.php?t=6169)
- Poll, favourite features for next version: 47, 139k [t=9566](https://www.voidtools.com/forum/viewtopic.php?t=9566)
- Add functionality to taskbar: 42, 101k [t=6825](https://www.voidtools.com/forum/viewtopic.php?t=6825); Everything Toolbar in the Taskbar: 15, 41k [t=4485](https://www.voidtools.com/forum/viewtopic.php?t=4485)
- Search archives: 42, 99k [t=1594](https://www.voidtools.com/forum/viewtopic.php?t=1594)
- Add trailing backslash to name for folders: 36, 205k [t=10621](https://www.voidtools.com/forum/viewtopic.php?t=10621)
- Search image width and height: 36, 139k [t=5947](https://www.voidtools.com/forum/viewtopic.php?t=5947)
- Everything for linux ?: 35, 152k [t=6917](https://www.voidtools.com/forum/viewtopic.php?t=6917)
- Dark theme: 34, 89k [t=8399](https://www.voidtools.com/forum/viewtopic.php?t=8399)
- Favorites button: 13, 449k [t=6306](https://www.voidtools.com/forum/viewtopic.php?t=6306)
- Others with high traffic: bookmark sub-menus (28, 66k), custom remapping of file paths (22, 63k), NTFS file ID column (10, 67k), MP3 tags (13, 41k), file hash/checksum column (7, 44k), freeze database (14, 41k), launcher-style UI (19, 36k), thumbnail speed (19, 43k) (same board)

Integration demand, outside the Suggestions board:
- "QuickSwitch" (jump file dialogs to a folder): 245 replies, 1.5M views [t=9881](https://www.voidtools.com/forum/viewtopic.php?t=9881)
- ES command-line interface: 283 replies, 1.5M views [t=5762](https://www.voidtools.com/forum/viewtopic.php?t=5762)
- "JumpToFolder" for file managers and dialogs: 132 replies, 554k views [t=11194](https://www.voidtools.com/forum/viewtopic.php?t=11194); "Use the power of Everything in Explorer and File dialogs": 124, 461k [t=6697](https://www.voidtools.com/forum/viewtopic.php?t=6697)
- Total Commander support: 32 replies, 154k views [t=303](https://www.voidtools.com/forum/viewtopic.php?t=303)

Duplicates and comparison:
- "Find dups in one folder against the rest of the PC": 33 replies, 134k views [t=7644](https://www.voidtools.com/forum/viewtopic.php?t=7644); "Comparing drives/folders for files": 21, 93k [t=7393](https://www.voidtools.com/forum/viewtopic.php?t=7393)

2020 pre-1.5 poll, sample replies: content indexing, dupe options, dark mode, tree view, thumbnails, extra file properties (bitrate, EXIF), background database update, Android/cloud indexing, custom data columns [t=9566](https://www.voidtools.com/forum/viewtopic.php?t=9566). One user: "apparently I'm pretty happy with how things are right now" [p=34095](https://www.voidtools.com/forum/viewtopic.php?p=34095)

What 1.5 added (official list): property indexing/search/sort, dark mode, background update, faster search, natural sort, index journal, Everything Server, find duplicates, virtual folders, undo, mixed files and folders, FAT indexing, tabs, findbar, sessions, folder sidebar, weighted searches, hard-link tracking, omit results, filter and bookmark rework, punctuation/whitespace-insensitive and prefix/suffix options, plug-ins [announcement](https://www.voidtools.com/forum/viewtopic.php?p=83696)

Reported as valuable:
- "especially Dark Mode and support for Properties/Tags/xattr/ADS/XMP" (2026-02-08) [HN](https://news.ycombinator.com/item?id=46938894)
- "a lot of my needs have been addressed with the 1.5 update" (2021-07) [forum](https://www.voidtools.com/forum/viewtopic.php?p=38247)
- Everything Server for an SMB share used by a small business since about 2022: "It has been very good. People don't have to waste time doing deep folder hierarchies." (2024-08-29) [HN](https://news.ycombinator.com/item?id=41386087)
- `si:` queries against the Windows index for content, "returns results instantaneously" (2023) [HN](https://news.ycombinator.com/item?id=38679938)

Reported as confusing or limited: content indexing setup and RAM model (see complaints section); tuning memory requires understanding "fast size sort" vs indexed size and similar options [forum](https://www.voidtools.com/forum/viewtopic.php?t=17475)

### Inferences
- The two biggest add-on threads (CLI and QuickSwitch) suggest users want the index to be a platform: scriptable from a CLI and reachable inside file dialogs and launchers.
- Folder-size indexing was not found discussed as a headline request here, though it appears in several support threads.

### Gaps
- No vote counts exist (phpBB shows replies and views only); the poll thread was read in part (first and last pages of 48 posts), so no tally of the most-wanted feature was made.
- No user verdicts found specifically on tabs, omit rules, filters or the index journal.

## Trust, governance and security

### Takeaway
Most individual users trust the developer warmly, but there have been concrete incidents: a 2025 code-signing certificate abuse, privilege-escalation and HTTP server vulnerabilities, and ransomware bundling Everything. Open-source requests centre on trust and continuity, with a vocal minority opposed.

### Cited Findings
Certificate incident (May 2025; thread has 53 posts, about 107,000 views):
- Developer, 2025-05-16: Microsoft told him the voidtools certificate "may have been stolen or compromised" and "was used to sign a wormhole driver"; it went onto the Windows vulnerable driver blocklist [p=75289](https://www.voidtools.com/forum/viewtopic.php?p=75289)
- 2025-05-17: "My dev environment is clean... I have made the decision to open source Everything." Reason given: "Trust." [p=75317](https://www.voidtools.com/forum/viewtopic.php?p=75317), [p=75328](https://www.voidtools.com/forum/viewtopic.php?p=75328)
- New EV certificate 2025-05-22 [p=75386](https://www.voidtools.com/forum/viewtopic.php?p=75386)
- User reaction was mostly supportive; some objected to open-sourcing ("The code is too valuable... it will be used to do harm") [p=75332](https://www.voidtools.com/forum/viewtopic.php?p=75332)

CVEs and server flaws:
- CVE-2025-12683 (published 2025-11-04, CVSS 4.0 5.8): the SYSTEM service's named pipe had a NULL DACL, giving all local users full control; denial of service, and escalation when chained [Wiz](https://www.wiz.io/vulnerability-database/cve/cve-2025-12683) (that page is AI-generated and lists no affected version range; a search summary of NVD/PT gave 1.4.1.1029: [PT](https://dbugs.ptsecurity.com/vulnerability/PT-2025-44963))
- CVE-2020-24567 (CVSS 7.8): DLL planting against the service, only where low-privileged users can write to the install folder [NVD](https://nvd.nist.gov/vuln/detail/CVE-2020-24567)
- CVE-2021-20784: HTTP header injection in the HTTP server, versions 1.0 to 1.2 per the search summary [Vulners listing](https://vulners.com/search/vendors/voidtools/products/everything)
- May 2023: directory traversal in the HTTP server allowed reading win.ini; the first fix was incomplete and a second followed (1.4.1.1024) [forum](https://www.voidtools.com/forum/viewtopic.php?p=56621)
- Developer in 2026 told a business on an old build "Security has improved, the newer version will likely be unable to connect to your Everything server" [p=80623](https://www.voidtools.com/forum/viewtopic.php?p=80623)

Ransomware:
- Trend Micro (2023): Mimic ransomware uses Everything's APIs (Everything32.dll) to find files to encrypt, shipping the legitimate Everything.exe [Trend Micro](https://www.trendmicro.com/en_us/research/23/a/new-mimic-ransomware-abuses-everything-apis-for-its-encryption-p.html)

Closed source, bus factor:
- "downloading a binary blob from some third party that's reading all files on your system seems a little too trusting." (2021-06-21) [HN](https://news.ycombinator.com/item?id=27584285)
- "I'd like open source for trust + ability to make very small tweaks... + trust that the program will be around long into the future." (says they were a security engineer; 2025-06-13) [p=75759](https://www.voidtools.com/forum/viewtopic.php?p=75759)
- Source escrow suggested as a hybrid (2026-03) [p=80537](https://www.voidtools.com/forum/viewtopic.php?p=80537); "+1 to open-source... I would be keen to contribute new features" (2026-05-17) [p=81986](https://www.voidtools.com/forum/viewtopic.php?p=81986)
- Developer in 2017: was considering releasing 1.4 source and open server plug-ins [p=18313](https://www.voidtools.com/forum/viewtopic.php?p=18313)
- FSearch request "Make it available for Windows": "_Fsearch_ open-source, _Everything_ not open-source. Nuff said." (2023) [GitHub #492](https://github.com/cboxdoerfer/fsearch/issues/492)
- Third parties resell Everything; a forum user raised this as an argument about open-sourcing [p=75499](https://www.voidtools.com/forum/viewtopic.php?p=75499); lookalike sites use the name [Techloy](https://www.techloy.com/everything-voidtools-review/); a [scam warning thread](https://www.voidtools.com/forum/viewtopic.php?t=16917) exists

Workplace restrictions (anecdotal):
- "I cannot install Everything on my work computer" (2024-08-25) [HN](https://news.ycombinator.com/item?id=41351670); replies cite allow-listing of signed or hashed binaries [HN](https://news.ycombinator.com/item?id=41384237)
- Admin features exist: an [Everything Group Policy](https://www.voidtools.com/forum/viewtopic.php?t=11948) help topic; the Everything Server licence was tightened in June 2025 [p=75556](https://www.voidtools.com/forum/viewtopic.php?p=75556)

### Inferences
- A privileged indexer is the main attack surface: a new tool should use a locked-down IPC channel, filter results by the querying user's permissions, ship with network servers off, and publish reproducible signed builds.
- A fast local file-search API is itself useful to attackers; open source does not remove that and may draw AV attention.

### Gaps
- No documented enterprise-wide ban, no CISA advisory, and no LockBit link to Everything was found in this round (the LockBit claim in the brief is unverified here; only Mimic, built on leaked Conti code, was confirmed).
- No administrator discussion from r/sysadmin could be retrieved.

## Alternatives on Windows

### Takeaway
Users mostly treat other tools as front ends to Everything or companions for content search, not replacements. Windows Search is the near-universal foil; WizFile is the main like-for-like alternative with a few converts.

### Cited Findings
Windows Search (very frequent complaint):
- "Search in Windows is THE indicator of how poorly Microsoft has maintained their core operating system" (2024-08-25) [HN](https://news.ycombinator.com/item?id=41346977)
- "every search will include two Internet results (Bing only of course) and a Microsoft Store reference." (2026-02-09) [HN](https://news.ycombinator.com/item?id=46940087)
- Ranking complaints: typing "bash" suggests Git Bash first [HN](https://news.ycombinator.com/item?id=41384827)
- "the first thing i do after a fresh windos install is disable indexing. It just hammers away on the drives endlessly" (2024-08-29) [HN](https://news.ycombinator.com/item?id=41386952)

Launchers (depend on Everything):
- Users combine it with Flow Launcher, PowerToys Run, Wox, Keypirinha, Fluent Search, EverythingToolbar: [1](https://news.ycombinator.com/item?id=41384679), [2](https://news.ycombinator.com/item?id=46938994), [3](https://news.ycombinator.com/item?id=46941761), [4](https://news.ycombinator.com/item?id=41385352)
- The integration is fragile: Flow Launcher has 89 issues with "Everything" in the title, including [1.5a support](https://github.com/Flow-Launcher/Flow.Launcher/issues/1716) (21 comments), [crashes](https://github.com/Flow-Launcher/Flow.Launcher/issues/2519) (24 comments), ["service is not running" false error](https://github.com/Flow-Launcher/Flow.Launcher/issues/4179), [1.5 sort support](https://github.com/Flow-Launcher/Flow.Launcher/issues/4068) (7 thumbs-up)
- PowerToys: repeated requests to use Everything, e.g. [#16002](https://github.com/microsoft/PowerToys/issues/16002), [#50956](https://github.com/microsoft/PowerToys/issues/50956) (Command Palette, 2026-10); 19 issues match "Everything search" in the title, not all of them requests

Listary:
- Praised as "way friendlier" [HN](https://news.ycombinator.com/item?id=18844066); [another user](https://news.ycombinator.com/item?id=18852734) used it three years
- Dropped Everything as a backend in Listary 5 (2016) over IPC cost; a user objected because they wanted Everything's advanced syntax and no duplicate index in memory [Listary forum](https://discussion.listary.com/t/listary-5-beta-5-00-2334/2408?page=11)

WizFile / UltraSearch:
- "I switched away from this to Wizfile and I really recommend it", citing constant CPU use by Everything on several PCs (2019, one-off) [HN](https://news.ycombinator.com/item?id=18843871), [reason](https://news.ycombinator.com/item?id=18844511); others noted WizFile lacked regex and UNC then [HN](https://news.ycombinator.com/item?id=18849837)
- UltraSearch liked for no index build step [HN](https://news.ycombinator.com/item?id=41384524); long-running comparison thread at [MalwareTips](https://malwaretips.com/threads/everything-vs-ultrasearch.132496/)

Content-search companions:
- FileLocator / Agent Ransack: "I had Everything installed but didn't use it as much as expected. I've gravitated toward FileLocator Pro instead" (content search, no index) (2023-12) [HN](https://news.ycombinator.com/item?id=38685634); another calls it "insanely fast at searching file contents, so long as your data is on an SSD" (2025) [HN](https://news.ycombinator.com/item?id=44332720)
- DocFetcher used for content: "Everything is excellent, but DocFetcher could be improved." [HN](https://news.ycombinator.com/item?id=31571683)

Newer file managers and tools:
- "Everything... plus filepilot makes windows almost usable" [HN](https://news.ycombinator.com/item?id=46939032); Directory Opus integrated Everything [HN](https://news.ycombinator.com/item?id=41384071)
- Many 2025-2026 "rival" Show HNs got little traction; one received the critique that it walked the disk on every search and "your project is at far too early a state to share" (2025-06) [HN](https://news.ycombinator.com/item?id=44238100)

### Inferences
- Users who stay do so because launchers and file managers already plug into Everything. A successor needs a stable, documented query API and compatible syntax to get the same network effect.
- A new tool will be judged against Everything's latency in its first minute; a no-index crawler is rejected.

### Gaps
- Nothing specific found on the Files app, DocFetch feedback beyond one-line mentions, or systematic "tried X, went back" accounts; the three-way WizFile/Listary comparison evidence is thin and old.

## macOS and Linux

### Takeaway
"The one thing I miss from Windows" recurs for over a decade. The unmet need is a GUI that searches the whole disk (including what Spotlight skips), updates instantly, is always trustworthy, and supports rich sort and filter, not just a CLI or an on-demand crawl.

### Cited Findings
Recurring wording of the need:
- "It's the app I miss the most on Linux and OS X." (2011-12) [HN](https://news.ycombinator.com/item?id=3353556)
- "This is the only tool I miss from Windows on macOS and linux both." (2019) [HN](https://news.ycombinator.com/item?id=18843933)
- "It's literally the only thing from windows I miss." (2024-08) [HN](https://news.ycombinator.com/item?id=41384926)
- "biggest thing I miss. Have never been able to find equivalent for Mac — stuff that comes close but really not quite the magic of Everything." (2026-02) [HN](https://news.ycombinator.com/item?id=46938746)
- "I wish I could find a Linux alternative with a similar GUI and filter/search bar syntax." (2026-02) [HN](https://news.ycombinator.com/item?id=46941101)
- "Currently on linux there is nothing that comes close to it." (2026-10-20) [forum](https://www.voidtools.com/forum/viewtopic.php?p=83845)
- "I got tired of losing it every time I switched to Linux or macOS, so I built my own" (2026-02) [forum](https://www.voidtools.com/forum/viewtopic.php?p=80306)
- "one of the reasons I stay on Windows is Everything" (2023-12) [HN](https://news.ycombinator.com/item?id=38676910)

Spotlight:
- "increasingly unreliable over the years... absolutely nothing in my iCloud drive can be found with Spotlight" (2023-12) [HN](https://news.ycombinator.com/item?id=38677408)
- "The whole thing is opaque, breaks, and offers no clear recourse" (2023-12) [HN](https://news.ycombinator.com/item?id=38685993)
- "I find it failing when I'm trying to find some obscure file in /Library/ or with-in Xcode SDK's." (2020) [HN](https://news.ycombinator.com/item?id=22854321)
- "Its somehow begun to suck by making too many assumptions" (2019) [HN](https://news.ycombinator.com/item?id=18843812)
- Counter-view: some find Spotlight better than Windows Search and adequate [HN](https://news.ycombinator.com/item?id=32970232)

macOS tools:
- Find Any File: "indispensable" but "nowhere near as fast" [HN](https://news.ycombinator.com/item?id=40436987); "it scans on demand, so it never quite feels like Everything. The closest I've found is Cling... keeps its own index of the whole disk, including the hidden files and app data Spotlight skips" (2026-10-05) [HN](https://news.ycombinator.com/item?id=49963035)
- Alfred: recommended often; "sometimes it fails to find files" [HN](https://news.ycombinator.com/item?id=41384141)
- Cardinal: "slower to start-up than Everything but just as useful once running"; OneDrive files appear twice [HN](https://news.ycombinator.com/item?id=46938824); "almost as responsive, except that the current search doesn't update when you delete a file" (2025-12) [HN](https://news.ycombinator.com/item?id=46167866)
- Cardinal's most-voted issues (all small, max 4 thumbs-up): [HTTP API](https://github.com/cardisoft/cardinal/issues/4), [pinyin/romaji matching](https://github.com/cardisoft/cardinal/issues/2), [query syntax discoverability](https://github.com/cardisoft/cardinal/issues/44), [column reorder](https://github.com/cardisoft/cardinal/issues/43), [exclude locations](https://github.com/cardisoft/cardinal/issues/25)

Linux tools:
- FSearch "doesn't come close to Everything": no rename/bulk rename, no drag-and-drop or move, no real-time update at the time (2018-07) [forum](https://www.voidtools.com/forum/viewtopic.php?p=22467)
- "best locate front-end for Linux, but... crappy drag'n'drop, no daemonization to minimize to system tray... locate itself doesn't auto-update the index" (2023-12) [HN](https://news.ycombinator.com/item?id=38677106); "far from it's Windows based original" (2023-12) [HN](https://news.ycombinator.com/item?id=38676858). Author replied it is not abandoned [HN](https://news.ycombinator.com/item?id=38677250)
- FSearch top issues: [drag and drop](https://github.com/cboxdoerfer/fsearch/issues/11) (29 thumbs-up, open since 2016), [monitor folders for changes](https://github.com/cboxdoerfer/fsearch/issues/26) (19, 50 comments), [minimize to tray](https://github.com/cboxdoerfer/fsearch/issues/52) (12), [web interface](https://github.com/cboxdoerfer/fsearch/issues/10) (9), [grid view](https://github.com/cboxdoerfer/fsearch/issues/597) (7), [search while database updates](https://github.com/cboxdoerfer/fsearch/issues/51) (7); ["Database update is time-consuming each time after fsearch is started"](https://github.com/cboxdoerfer/fsearch/issues/233) (25 comments); [Everything-like filters](https://github.com/cboxdoerfer/fsearch/issues/319) (24 comments)
- locate: "usually built via a cron job though, it's not always up to date" [HN](https://news.ycombinator.com/item?id=46938766)
- "Want to find any file anywhere instantly (including newly created)? No, impossible" on Linux, answered with FSearch (2026-01) [HN](https://news.ycombinator.com/item?id=46474114), [reply context](https://news.ycombinator.com/item?id=46473902)
- Running Everything under Wine is discussed, with users struggling to follow setup (2025-12) [forum](https://www.voidtools.com/forum/viewtopic.php?p=79473)
- Linux 7.1's new NTFS driver was raised as making Linux support easier (forum, 2026-05; claim not verified here) [p=81727](https://www.voidtools.com/forum/viewtopic.php?p=81727)

### Inferences
- The must-haves a cross-platform tool is repeatedly measured on: background daemon with real-time updates; no rescan wait at launch; search during indexing; drag-and-drop, rename, move and context menu on results; tray plus global hotkey; Everything-like syntax and filters.
- Users accept a slower first index if later launches and updates are instant and visible results refresh live.

### Gaps
- No user feedback retrieved for Raycast file search, HoudahSpot, EasyFind, ProFind, Catfish, KDE Baloo/KFind, GNOME LocalSearch, ANGRYsearch, Recoll, fd or fzf beyond passing mentions (fd/fzf are recommended as CLI workflow, [HN](https://news.ycombinator.com/item?id=38679946)). Ask Ubuntu and Ask Different searches returned nothing relevant.

## Adoption and abandonment

### Takeaway
People adopt it out of frustration with OS search, usually by word of mouth, and keep it through hotkey habit and integrations. The few abandonments cite resource use, disk rewrites, needing content search, or not using filename search enough.

### Cited Findings
- Word of mouth: "Saw this mentioned in a comment recently" [HN](https://news.ycombinator.com/item?id=46938616); "I forget to recommend it" [HN](https://news.ycombinator.com/item?id=41386175); many HN readers in 2024 had never heard of it: "Where has this been all my life?" [HN](https://news.ycombinator.com/item?id=41384912)
- Teaching helps in organisations: a 30-minute session, then 6 to 12 months of positive feedback [HN](https://news.ycombinator.com/item?id=46810447)
- Habit: "become part of your keyboard muscle memory" (2020) [HN](https://news.ycombinator.com/item?id=22277550); long-term retention: "to this day im still using everything" (2026-06, thread's original poster) [p=82441](https://www.voidtools.com/forum/viewtopic.php?p=82441)
- Scripting use: CLI-based tooling built around it [HN](https://news.ycombinator.com/item?id=46940002)
- Abandonment or limited use: disk rewrites [HN](https://news.ycombinator.com/item?id=46939259); memory, run on demand only [HN](https://news.ycombinator.com/item?id=41386306); CPU, moved to WizFile [HN](https://news.ycombinator.com/item?id=18844511); preferred content search [HN](https://news.ycombinator.com/item?id=38685634); re-indexing at every start in memory-only mode is "even worse" [HN](https://news.ycombinator.com/item?id=46940796)
- Gaps in coverage send users to a second tool: settings panels and built-in apps are not found by Everything, so the Start menu or a launcher is still needed [HN](https://news.ycombinator.com/item?id=41384945)

### Inferences
- Problems a new open-source cross-platform tool must solve: instant, live, complete filename search on macOS and Linux; a real GUI with file actions; good behaviour on network, cloud and removable volumes; optional content search that does not require everything in RAM; scriptable API and launcher/file-dialog integration.
- Things it must not get wrong: latency, stale or silently wrong results, wiping an offline volume's index, blocking ejection, heavy or repeated disk writes, unbounded memory, showing other users' filenames, an exposed privileged service, and confusing first-run options.

### Gaps
- No quantitative retention or abandonment data found; all evidence is self-reported and skews toward enthusiasts and power users.
