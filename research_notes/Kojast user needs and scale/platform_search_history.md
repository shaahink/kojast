# Platform-standard local file search on Windows, macOS and Linux: history, design, documented failures (as of December 2026)

Source-quality legend used below: [primary] = vendor/upstream docs, blogs, bug trackers, forum posts by the developers; [press] = tech press; [secondary] = aggregator/SEO blog, or forum anecdote; treat as a lead, not proof. Most findings come from search-tool summaries of the linked pages; where a page was fetched directly it was read through a summarising fetcher, so verify exact quotes before printing them as verbatim.

## Q1. Windows: history, design, defaults, failures, and whether fast NTFS enumeration was ever exposed

### Takeaway
Windows has had 30 years of content-and-properties indexing (Index Server, Indexing Service, the cancelled WinFS, Windows Search) built around a crawl-plus-change-notification database with a deliberately limited default scope and word-prefix matching; its recurring failures are scope gaps, resource use, database bloat, and coupling the search UI to Bing and web services. Only in 2026 did Microsoft ship two-character and in-name substring matching and move "This PC" searches onto the index.

### Cited Findings

**History and design**
- [primary, Microsoft Windows Search platform blog, March 2020] Cairo (1991) included an Object File System "later known as WinFS"; Index Server 2.0 shipped as an IIS option pack for Windows NT 4.0 (1996) with IFilter text extractors; Windows 2000 shipped Indexing Service as an optional component; the NTFS USN journal (NTFS 3.0) is described as "the primary way the indexing service gets notified of file/folder changes even in Windows 10" — [Microsoft: The evolution of Windows Search](https://devblogs.microsoft.com/windows-search-platform/the-evolution-of-windows-search/)
- [primary] Windows XP (2001) enabled the service by default (cisvc.exe) with separate "catalogs"; Vista (2007) made it SearchIndexer.exe / WSearch and indexed user libraries by default; Windows 7 did not index contents of all files by default; Windows 8 turned on content indexing for the user profile; Windows 10 added excluded folders and an "Enhanced" mode that (per this post) indexes metadata only outside the user profile — [same](https://devblogs.microsoft.com/windows-search-platform/the-evolution-of-windows-search/)
- WinFS was planned for Windows Vista/Server 2008; on 27 August 2004 Microsoft decoupled it to ship later, and in June 2006 (Quentin Clark, 23 June) announced it would not ship as a standalone product; parts went into SQL Server and ADO.NET. Performance and complexity are the commonly cited reasons — [Wikipedia: WinFS](https://en.wikipedia.org/wiki/WinFS)
- The current index is Windows.edb (ESE) on Windows 10 and Windows.db on Windows 11, in C:\ProgramData\Microsoft\Search\Data\Applications\Windows — [primary, Microsoft Learn troubleshooting, updated 2026-02-19](https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/windows-search-performance-issues). That Windows.db is SQLite is stated by [secondary: WOSHUB](https://woshub.com/windows-edb-file-too-big-how-to-reduce-size/), not by the Microsoft page.

**Default scope**
- "Classic" mode indexes Documents, Pictures, Music and the Desktop; "Enhanced" indexes the whole PC and Microsoft warns it may use more system resources — [primary: Microsoft Support, indexing FAQ](https://support.microsoft.com/windows/indexing-in-windows-faq-da061c83-af6b-095c-0f7a-4dfecda4d15a)
- If any location in a library is not indexed, the whole library drops to "basic" functionality and Start menu search does not return files from it — [primary: Microsoft Learn, Windows libraries](https://learn.microsoft.com/windows/client-management/windows-libraries)
- [press, Aug 2026] Microsoft plans to auto-index folders the user favours or uses, with the ability to block a folder — [Windows Latest](https://www.windowslatest.com/2026/08/02/windows-11-search-will-now-learn-which-folders-matter-to-you-and-index-them-automatically/)

**Why non-indexed Explorer search is slow**
- Non-indexed search has to walk the files at query time; the indexer scans once, then "listens for file system notifications" — [Wikipedia: Windows Search](https://en.wikipedia.org/wiki/Windows_Search)
- [press, Nov 2026] Optional preview update KB5132057 (19 Nov 2026; builds 26200.10075 / 26300.10075, 25H2 and 26H2) moves "This PC" searches onto the index, making them much faster and consistent with Home search, and replaces the search UI with a WinUI 3 design (rolled out in waves) — [TechPowerUp](https://www.techpowerup.com/355054/new-windows-search-finally-arrives-in-windows-11-update), [gHacks, 2026-11-21](https://www.ghacks.net/2026/11/21/windows-11-kb5132057-brings-a-new-search-that-can-change-settings-the-last-preview-update-of-2026/). As of late December 2026 this is an optional preview, not proven by independent testing.

**Matching model (prefix, not substring)**
- In Windows Search SQL the `*` wildcard in CONTAINS is allowed only at the end of a term (prefix matching), not for suffixes — [primary: Microsoft Learn, search SQL wildcards](https://learn.microsoft.com/en-us/windows/win32/search/-search-sql-wildcards); a leading-wildcard filename query such as `"*serve"` is invalid and matches nothing — [primary (older doc): Wildcards in CONTAINS](https://msdn.microsoft.com/en-us/library/bb231275(v=vs.85).aspx)
- [press, 2026-06-01] Before mid-2026, search mainly matched the start of a filename (e.g. "StartMenuComparisonMay" needed the beginning typed; "XP" surfaced XPS Viewer over XP wallpaper files). The May 2026 optional update KB5089573 lets search "find and prioritize files with as few as two characters"; "search by substring" (e.g. typing "april" or "status") was in Insider builds 26300.8553 / 26220.8544, expected broadly "in the coming months"; both behind Controlled Feature Rollout — [Windows Latest](https://www.windowslatest.com/2026/06/01/microsoft-is-killing-windows-11-searchs-biggest-annoyance-lets-you-find-files-with-just-2-characters/)

**Microsoft's own 2026 admissions**
- 20 March 2026 quality letter (Pavan Davuluri) set a goal of faster, more accurate search with on-device results kept visibly separate from web results — [primary: Our commitment to Windows quality](https://blogs.windows.com/windows-insider/2026/03/20/our-commitment-to-windows-quality/)
- 13 July 2026 (Experimental channel): two-character file search; local items "more reliably appear ahead of web and Store suggestions"; promotional content removed from web results; new setting in Settings > Privacy & Security > Search to turn web and Store suggestions on/off; cloud/connected files shown when stronger match — [primary: Improving Windows Search Box](https://blogs.windows.com/windows-insider/2026/07/13/improving-windows-search-box-with-less-clutter-and-more-control/)
- 31 July 2026 progress update, broader rollout planned from autumn — [primary](https://blogs.windows.com/windows-insider/2026/07/31/windows-quality-an-update-on-the-commitment-we-made-in-march/)

**Resource use, database size, corruption**
- [primary] Typical user: under 30,000 indexed items; power user up to 300,000; performance issues possible above 400,000; hard guidance that beyond 1 million the indexer "may fail or cause resource problems"; index is generally about 10% of indexed content size; a documented status is that "something has corrupted the Indexer registry keys or database. The service can no longer start" (remedy: delete the data folder); rebuild can take up to 24 hours; offline defrag via esentutl is an official remedy; some antivirus/"optimizer" tools disable the service — [Microsoft Learn](https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/windows-search-performance-issues)
- Official KB: Windows.edb larger than expected when a PST file is indexed (Windows 8/8.1/10) — [KB2952967](https://support.microsoft.com/help/2952967/windows-edb-bets-big-when-a-pst-file-is-indexed-in-windows-10-8-1-8)
- [secondary] Reports of Windows.edb at 14 GB on a 120 GB SSD (rebuilt to about 2.5 GB) and up to 50 GB — [WOSHUB](https://woshub.com/windows-edb-file-too-big-how-to-reduce-size/), [mysysadmintips](https://www.mysysadmintips.com/windows/clients/949-windows-search-index-database-windows-edb-grows-too-large)

**Dated breakage incidents**
- Aug/Sep 2019: optional update KB4512941 (30 Aug 2019, Windows 10 1903) caused SearchUI.exe high CPU (30-40%) and missing results on devices where web search from desktop search had been disabled — [press: Tom's Hardware](https://www.tomshardware.com/news/windows-10-update-causes-high-cpu-usage,40290.html), [Windows Central](https://www.windowscentral.com/microsoft-investigating-bug-causing-high-cpu-usage-windows-10-update-kb4512941)
- 5 Feb 2020: Windows 10 search showed a blank box for many users; Microsoft attributed it to a temporary server-side issue (Bing integration); disabling Bing restored local search — [The Register](https://www.theregister.co.uk/2020/02/05/windows_10_binged/), [Windows Central](https://www.windowscentral.com/windows-search-down-many-showing-blank-box-instead-search-results)
- June 2023: Start menu / Windows Search / UWP apps failing to open, resolved in KB5027303 (27 June 2023) — [primary: Release health, Win11 22H2 resolved issues](https://learn.microsoft.com/windows/release-health/resolved-issues-windows-11-22h2)
- Oct 2025: after KB5066835 users reported blank search panels and missing taskbar icons — [primary-forum: Microsoft Q&A](https://learn.microsoft.com/en-ca/answers/questions/5586854/windows-start-menu-search-functionality-is-stopped), [press: PiunikaWeb, 2025-10-17](https://piunikaweb.com/2025/10/17/windows-11-update-broken-taskbar-search/) (not confirmed by release health in this research)
- April 2026: a server-side Bing update (~6 April) blanked Start menu search on some Windows 11 23H2 devices (WI1273488); Microsoft rolled it back server-side — [press: gHacks, 2026-04-09](https://www.ghacks.net/2026/04/09/microsoft-fixes-broken-windows-11-start-menu-search-caused-by-faulty-bing-server-update/)

**Semantic indexing and Recall**
- Improved (semantic) Windows Search for Copilot+ PCs entered Insider preview 17 January 2025, Snapdragon first — [primary: Windows Insider blog](https://blogs.windows.com/windows-insider/2025/01/17/previewing-improved-windows-search-on-copilot-pcs-with-windows-insiders-in-the-dev-channel)
- It is on by default on Copilot+ PCs, data stored locally; optimised for Chinese (Simplified), English, French, German, Japanese, Spanish; document (.txt, .pdf, Office) and image formats; only local files in indexed locations — [primary: Microsoft Support](https://support.microsoft.com/windows/da061c83-af6b-095c-0f7a-4dfecda4d15a), [Microsoft Learn training](https://learn.microsoft.com/en-us/training/modules/improved-windows-search/2-explain-improved-windows-search)
- Recall (announced 2024) originally stored extracted screen text in a readable SQLite database in AppData (Kevin Beaumont); after backlash Microsoft added Windows Hello enrolment, proof of presence and just-in-time decryption — [The Register, 2024-06-07](https://www.theregister.com/2024/06/07/microsoft_recall_changes)
- March-April 2026: Alexander Hagenah's "TotalRecall Reloaded" showed decrypted data could be extracted without elevation by injecting into AIXHost.exe; reported 6 March, Microsoft closed it 3 April as "not a vulnerability" — [CSO Online](https://www.csoonline.com/article/4159643/microsofts-windows-recall-still-allows-silent-data-extraction.html), [iTnews](https://www.itnews.com.au/news/microsoft-says-new-windows-recall-bypass-isnt-a-vulnerability-624918)

**Has Microsoft exposed fast NTFS enumeration / how do its own tools search?**
- PowerToys Command Palette's built-in file search uses the Windows Search index (not MFT enumeration); an Everything extension is available separately — [secondary: windowsforum](https://windowsforum.com/news/powertoys-command-palette-still-uses-windows-search-indexer.445861/)
- Command Palette contributor Jiří Polášek's GitHub issue "CmdPal: Make indexer great again" (opened a January; the article implies 2026) lists: unreliable multi-threaded use of the search engine components, priming repeated per query, no cancellation (older queries can overwrite newer results), unsafe filters — [PowerToys issue #44728](https://github.com/microsoft/PowerToys/issues/44728) (details via the article above)
- Microsoft's newer API is App Content Search (AppContentIndexer) in the Windows App SDK: per-app semantic/lexical index of content the app itself feeds and updates, NPU/limited-access; it is not a system filename enumerator — [primary: Microsoft Learn](https://learn.microsoft.com/en-us/windows/ai/apis/app-content-search)
- Third parties do read the MFT: Raycast says walking NTFS "the normal way is too slow" and its scanner "reads the Master File Table directly" — [primary: Raycast technical deep dive](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)

### Inferences
- The design decisions behind the failures: (a) indexing content and properties via plug-in filters (heavy, crash-prone, large database) just to answer mostly filename questions; (b) limited default scope to control that cost, which makes results look "missing"; (c) word-breaker/prefix matching inherited from full-text search, wrong for filenames like `CamelCaseReport2026`; (d) one search box shared with Bing/Store, so server-side faults can break local search (2020, 2026).
- The USN journal has been the indexer's change feed for years, so change detection was never the missing piece; the missing pieces were whole-volume scope, a name-only in-memory structure and substring matching. The reason for not enumerating the MFT is plausibly privilege/ACL and file-system generality, but no Microsoft statement was found.
- 2026 is the first year Microsoft visibly converged on what launchers already did (2-char, substring, local-over-web, web opt-out). A new tool cannot assume these gaps persist on every machine, but rollout is gradual.

### Gaps
- Windows 95 "Find Files" (design: live walk) not sourced.
- No Microsoft engineer statement on why Windows Search is not like Everything, and no relevant Raymond Chen post found. Do not claim one exists.
- No evidence found that Dev Home or any Microsoft product exposes MFT enumeration to users.
- The year of Command Palette issue #44728 should be checked on GitHub.
- A Microsoft Learn page stating the filename substring limitation in one place was not found.
- No statistics on how often users disable WSearch.

## Q2. macOS: Sherlock, Spotlight, Finder, redesigns, failures, and why alternatives exist

### Takeaway
Spotlight is a per-volume metadata-and-content database fed by file-type importer plug-ins; its typical failures are silent (an importer or index problem makes existing files invisible with no error or progress indicator), it excludes system/library/package locations by design, and it does poorly on network and cloud-evicted files. Third-party tools exist mainly to bypass the database (live file-system search) or to give better query control over it.

### Cited Findings

**History and design**
- AppleSearch (1994, client-server), Find File (System 7.5, September 1994), Sherlock (Mac OS 8.5, 1998; background metadata+content index; web plug-ins), Sherlock 2 (1999), Sherlock 3 (Jaguar, 2002; "Sherlocked" dispute with Karelia's Watson); Spotlight replaced Sherlock in Tiger (April 2005); Leopard (2007) extended query language and networked Macs; Yosemite (2014) merged web and local search; Ventura (2022) added Live Text/image analysis to indexes — [Eclectic Light: A brief history of local search, 2025-06-07](https://eclecticlight.co/2025/06/07/a-brief-history-of-local-search/)
- Index lives in hidden `.Spotlight-V100` at each volume root; `mds`, `mdworker` with `mdimporter` plug-ins, and `mediaanalysisd` (images) build it; search is a separate step, and `NSMetadataQuery` and `mdfind` can return different results for the same files — [Eclectic Light: Diagnose Spotlight local search problems, 2025-11-20](https://eclecticlight.co/2025/11/20/diagnose-spotlight-local-search-problems/)
- Tahoe (macOS 26, 2025) redesigned Spotlight with Actions, filters/quick keys and clipboard history; 26.1 (Nov 2025) added retention options (30 min / 8 h / 7 days) — [MacRumors: Do more with Spotlight in Tahoe](https://www.macrumors.com/how-to/do-more-with-spotlight-in-macos-tahoe/), [MacRumors 2025-11-04](https://www.macrumors.com/2025/11/04/more-spotlight-clipboard-settings-macos-26-1/)
- macOS 27 "Golden Gate" (2026) adds Siri AI "Search or Ask", initially via waitlist — [secondary: Apple Scoop](https://applescoop.org/story/macos-27-golden-gate-problems-and-how-to-fix-them)

**Privacy and web mixing**
- Yosemite (Oct 2014): Spotlight Suggestions sent queries (and approximate location if enabled) to Apple, some onward to Bing, on by default; Apple said data was minimised and sent over HTTPS — [The Register, 2014-10-20](https://www.theregister.com/2014/10/20/apple_spotlight_privacy_qualms/), [MacRumors](https://www.macrumors.com/2014/10/20/apple-spotlight-suggestions-privacy-statement)

**Dated failure reports**
- Catalina 10.15.6 (July 2020) to Big Sur 11.3 (April 2021): bug stopped content indexing of Rich Text files. FIXED — [Eclectic Light](https://eclecticlight.co/2025/10/26/last-week-on-my-mac-why-spotlight-cant-find-some-files/)
- Mojave (2018) to Tahoe 26.6.2: plain-text files starting with strings like "LG", "HPA", "Draw" silently not content-indexed (names still indexed) because of magic-number type misidentification; importer failed with NSCoderReadCorruptError, visible only in the unified log. FIXED in Golden Gate 27.0 — [Eclectic Light 2025-10-26](https://eclecticlight.co/2025/10/26/last-week-on-my-mac-why-spotlight-cant-find-some-files/), [fix report 2026-09-17](https://eclecticlight.co/2026/09/17/spotlight-indexing-bug-fixed-in-golden-gate/)
- Dec 2022: documented mds_stores / mdworker runaway behaviour — [Eclectic Light](https://eclecticlight.co/2022/12/08/spotlight-problems-mds_stores-and-mdworker-in-trouble/)
- Sequoia 15.2 (late 2024/2025): users reported persistent corespotlightd CPU tied to Pages files in iCloud Drive (some say since Ventura); reindexing did not help — [Apple Community thread 255894068](https://discussions.apple.com/thread/255894068?page=3) (user reports)
- Tahoe 26.x (2025-26): users report "No results" for any file even after reindexing, or Apps results but nothing in Files mode — [Apple Community 256166507](https://discussions.apple.com/thread/256166507), [256178172](https://discussions.apple.com/thread/256178172), [TidBITS Talk](https://talk.tidbits.com/t/spotlight-in-os-26-not-indexing-all-files/32065) (user reports; no Apple acknowledgement found)
- Golden Gate 27 (autumn 2026): full reindex on upgrade leaves results incomplete (Siri AI can miss files meanwhile), no persistent progress indicator — [secondary: Macworld.info](https://macworld.info/article/spotlight-indexing-macos-27-slow/) (not the official Macworld domain)

**Index repair and diagnosis**
- `mdutil -E` erases and rebuilds indexes; rebuilding can temporarily make matters worse — [Eclectic Light: When and how to rebuild](https://eclecticlight.co/2024/11/19/when-and-how-to-rebuild-spotlight-indexes/), [Diagnose article](https://eclecticlight.co/2025/11/20/diagnose-spotlight-local-search-problems/)
- Indexes can contain correct data for a file while Spotlight search withholds it (Sequoia) — [Eclectic Light 2024-11-29](https://eclecticlight.co/2024/11/29/using-and-troubleshooting-spotlight-in-sequoia-summary/)

**Exclusions**
- Excluded or invisible: Search Privacy locations, disabled categories, file types with no importer, Core Spotlight data held inside apps — [Eclectic Light](https://eclecticlight.co/2025/11/20/diagnose-spotlight-local-search-problems/); System/Library folders and insides of packages are normally excluded — [Find Any File manual](https://apps.tempel.org/FindAnyFile/manual.php)

**Network and cloud volumes**
- Searching network shares usually falls back to live enumeration unless the server supports Spotlight indexing; users report it slow or not working over SMB (vs AFP) — [MacRumors forum](https://forums.macrumors.com/threads/i-cant-seem-to-be-able-to-search-for-files-on-my-mounted-nas-drives.2356566/) (anecdotal, undated range 2017-2026)
- Online-only files cannot be content-indexed; names generally remain findable — [TidBITS 2023-03-10](https://tidbits.com/2023/03/10/apples-file-provider-forces-mac-cloud-storage-changes/). With Optimise Mac Storage, evicted iCloud Drive files can be lost from Spotlight search — [Eclectic Light 2023-07-19](https://eclecticlight.co/2023/07/19/searching-icloud-drive-with-spotlight/). (These two differ on whether evicted files still match by name.)

**locate on macOS**
- The locate database job ships disabled (`/System/Library/LaunchDaemons/com.apple.locate.plist`); users see "locate database (/var/db/locate.database) does not exist" until they load it or run `/usr/libexec/locate.updatedb` — [OS X Daily 2011](https://osxdaily.com/2011/11/02/enable-and-use-the-locate-command-in-the-mac-os-x-terminal/), [Tencent Cloud developer article](https://cloud.tencent.com/developer/article/1867817)

**Why third-party tools exist**
- Find Any File (Thomas Tempelmann): deliberately uses no database; uses file-system fast search (`searchfs`/CatSearch) where available, else slow walk; finds files inside bundles/packages and in System/Library; optional admin "root" mode finds files "Spotlight never will", including other users' folders; searches APFS Time Machine snapshots; can use Everything or SSH for remote servers; limits: content search only plain text and zip-based formats, cloud-only files by name only — [primary: FAF manual](https://apps.tempel.org/FindAnyFile/manual.php); author positions it as a complement to Spotlight — [FAF home](https://apps.tempel.org/FindAnyFile/)
- HoudahSpot is a front end on Spotlight offering far more query control and better result display (not a bypass) — [FAF home](https://apps.tempel.org/FindAnyFile/)
- EasyFind (DEVONtechnologies) searches without Spotlight, by name or content — [secondary comparison](https://macfilesearch.com/best-mac-file-search-apps.html)

### Inferences
- Core design trade-off: rich metadata/content via plug-ins means correctness depends on every importer and on a hidden database users cannot inspect; failures are silent and the only remedy is a blunt rebuild. A name-only index built directly from the file system can verify itself and report coverage and freshness.
- Apple's "files people care about" scoping is deliberate, so developers and power users are the underserved group.

### Gaps
- No dated source on Big Sur-era complaints that web/Siri suggestions bury files; no source on the absence of a filename-substring mode in Spotlight (do not assert it without testing).
- No Apple documentation or WWDC session on Core Spotlight/File Provider was retrieved.
- ProFind's rationale not found; EasyFind official page not fetched.
- Finder search slowness in general (local disk) not sourced beyond network cases.

## Q3. Linux: find/locate, desktop indexers, launchers, file managers, and why there is no default Everything-like index

### Takeaway
Linux splits into a name-only `locate` database refreshed daily (cheap but stale) and desktop-environment content indexers (live but repeatedly blamed for CPU/RAM/battery cost, and limited in scope); the kernel's change-notification APIs make a complete, live, unprivileged whole-filesystem name index awkward.

### Cited Findings

**locate family**
- plocate uses an inverted index of byte trigrams, so queries do not scan every entry — [primary: plocate man page](https://plocate.sesse.net/plocate.1.html)
- The database is refreshed by a daily timer/cron (`plocate-updatedb.timer`, often with random delay up to 12 h), so files created since the last run are invisible — [secondary: techearl](https://techearl.com/find-vs-locate-vs-mlocate)
- Arch moved from mlocate to plocate with the updatedb timer enabled by default in 2024 — [arch-general](https://lists.archlinux.org/archives/list/arch-general@lists.archlinux.org/message/76SZ6LL3X5RYIRBMI6HU4O7FKEJ2FR56/)

**Beagle, Strigi, Nepomuk**
- Beagle (C#/Mono, Lucene.Net) had its final release 0.3.9 on 26 January 2009 — [Wikipedia](https://en.wikipedia.org/wiki/Beagle_(software)); it carried a "memory hog" reputation — [TechRadar](https://techradar.com/news/software/applications/6-of-the-best-desktop-search-tools-for-linux-666158/2)
- KDE 4's semantic desktop (Nepomuk, Strigi, Virtuoso, Soprano) missed performance expectations and was replaced by Baloo in KDE 4.13 (2014); Virtuoso was singled out for resource cost — [Wikipedia: NEPOMUK](https://en.wikipedia.org/wiki/NEPOMUK_(software)), [Gentoo forums](https://forums.gentoo.org/viewtopic-p-7522240.html)

**Baloo (KDE 5/6)**
- Bug 404057: very high memory use and heavy writing while re-indexing unchanged files — [KDE bug 404057](https://bugs.kde.org/show_bug.cgi?id=404057)
- Bug 380456 reports baloo_file_extractor using 9.2 GiB — [KDE bug 380456](https://bugs.kde.org/show_bug.cgi?id=380456)
- Bug 428416: 100% CPU and 4 GB RAM while detecting unindexed files; all new-file info was bundled into a single transaction (swap/OOM risk) — [KDE bug 428416](https://bugs.kde.org/show_bug.cgi?id=428416) (last modified 2023)
- btrfs: unstable device IDs made Baloo reindex everything after each reboot; FIXED in Frameworks 5.111 (2023) — [Planet KDE](https://planet.kde.org/matija-suklje-hook-2023-09-27-backups-and-btrfs-raid1/), [bug 402154](https://bugs.kde.org/show_bug.cgi?id=402154)
- 2026 regression: a kernel 7.2 btrfs f_fsid change gave every file a new document ID, rebuilding the whole index (Baloo 6.30.0, status "reported") — [KDE bug 525145](http://www.mail-archive.com/kde-bugs-dist@kde.org/msg1206304.html)
- Index size complaint filed as bug 528422 "Baloo index too large" (2026) — [kde-bugs-dist](http://www.mail-archive.com/kde-bugs-dist@kde.org/msg1229787.html)
- inotify watch exhaustion: Baloo logs that it hit the folder watch limit and "file changes will be ignored"; remedy is raising `fs.inotify.max_user_watches` — [Arch forum](https://bbs.archlinux.org/viewtopic.php?id=235557), [ArchWiki mirror, 2022 snapshot](https://kiwix.lema.org/archlinux_en_all_nopic_2022-12/A/Baloo)
- LMDB index corruption error (MDB_BAD_TXN) with constant high CPU; remedy purge and reindex — [KDE bug 406868](https://bugs.kde.org/show_bug.cgi?id=406868)
- Common user response: restrict to file names only, exclude folders, or disable — [KDE Discuss](https://discuss.kde.org/t/limit-baloo-usage/22887), [blog: Make Baloo usable](https://previnder.com/make-baloo-usable/)

**Tracker / TinySPARQL / LocalSearch (GNOME)**
- Renamed July 2024: Tracker SPARQL to TinySPARQL, Tracker Miners to LocalSearch — [Wikipedia: TinySPARQL](https://en.wikipedia.org/wiki/TinySPARQL)
- Users on Fedora and Manjaro report CPU spikes from tracker-miner / localsearch-3 and mask the service; disabling removes GNOME file search — [Fedora Discussion](https://discussion.fedoraproject.org/t/tracker-miner-service-causing-high-cpu-usage/115906), [Manjaro forum](https://forum.manjaro.org/t/how-to-fix-high-cpu-usage-of-localsearch-3/171737)
- [primary, 19 Oct 2025, Carlos Garnacho] Nautilus and GNOME Shell had a fast index only for XDG folders; elsewhere search fell back to slower crawling without content search. Proposal for GNOME 50: recursive home indexing by default, per-removable-device databases (off for now), skip git repositories and `.nomedia`; user objections about battery reindexing and NFS; safeguards include a 5-second extractor watchdog and marking stuck files bad — [GNOME Discourse](https://discourse.gnome.org/t/a-more-comprehensive-localsearch-index-for-gnome-50/32030)
- The LocalSearch extractor is sandboxed (praised as "extremely strong", May 2026) — [Sam Thursfield's blog](https://samthursfield.wordpress.com/posts/)

**File managers**
- An HN user complained that Nautilus replacing type-ahead with slow recursive search made it "unusable" for them (~2022, anecdotal) — [HN 31024971](https://news.ycombinator.com/item?id=31024971)
- Dolphin relies on Baloo for indexed search; GNOME Files uses its own filename/recursive controls plus LocalSearch — [secondary guide](https://www.itechguides.com/fix-slow-linux-file-searches-and-find-missing-files-in-dolphin-and-gnome-files/)

**Change notification (kernel)**
- fanotify directory marks are not recursive; extra marks are needed per subdirectory — [primary: fanotify(7)](https://man7.org/linux/man-pages/man7/fanotify.7.html)
- Filesystem-wide ("superblock root") watching and name-info events were added to fanotify over several series — [LWN: super block root watch](https://lwn.net/Articles/716973/), [LWN: event with name info](https://lwn.net/Articles/812675/); FAN_RENAME arrived in 5.17; mount/filesystem marks are unavailable to unprivileged users — [kernel-internals](https://kernel-internals.org/vfs/inotify/), [man page](https://man7.org/linux/man-pages/man7/fanotify.7.html)
- New open-source "Everything for Linux" projects use fanotify and need CAP_SYS_ADMIN (and CAP_DAC_READ_SEARCH), with full rescans when events are lost — [example project README](https://github.com/droidstreamer/FindAnything-linux) (self-description; listed only as evidence of the privilege constraint, clone architectures are out of scope)

### Inferences
- No single distro reason was found for not shipping an Everything-like index; the evidence points to structure: (a) no unprivileged recursive/filesystem-wide notification; (b) many filesystems and mounts, no universal change journal; (c) multi-user permission filtering; (d) desktop projects invested in content/metadata indexers instead, whose bad reputation makes distros cautious about scope.
- A Linux tool must treat "watch limit hit", "events overflowed" and "device IDs changed" as normal states with visible recovery, and should key files on stable identifiers.

### Gaps
- No distro maintainer or kernel developer quote explicitly on why an instant index is not shipped by default.
- btrfs `send`/`find-new` and ZFS `diff` as change sources were not researched.
- Recoll, Albert, Ulauncher, rofi, KRunner, GNOME Shell search providers, Nemo, Thunar/Catfish: no substantive sourced findings.
- Whether GNOME 50 actually shipped recursive home indexing was not verified (the thread shows the plan as of Nov 2025). Check GNOME 50 release notes.
- ArchWiki live pages were blocked by bot protection.

## Q4. Cross-cutting design choices and lessons

### Takeaway
The recurring pattern across all three platforms is that content-plus-metadata indexing everything in the background creates cost, silent staleness and distrust, while restricting scope to control that cost creates "file exists but search can't find it"; users respond by disabling the built-in indexer or installing a second tool.

### Cited Findings
- Content vs names: Microsoft says index size is about 10% of indexed content and degrades above 400k items — [Microsoft Learn](https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/windows-search-performance-issues). KDE users' common mitigation is names-only indexing — [KDE Discuss](https://discuss.kde.org/t/limit-baloo-usage/22887).
- Explicit vs "everything" scope: Windows defaults to a narrow Classic scope — [Microsoft Support](https://support.microsoft.com/windows/indexing-in-windows-faq-da061c83-af6b-095c-0f7a-4dfecda4d15a); GNOME moved in 2025 toward recursive home indexing because XDG-only scope caused slow fallback — [GNOME Discourse](https://discourse.gnome.org/t/a-more-comprehensive-localsearch-index-for-gnome-50/32030); Raycast's own index covers home and Applications by default — [secondary](https://filect.io/blog/spotlight-alternative-mac/).
- Change journal vs crawl: Windows has the USN journal — [Microsoft](https://devblogs.microsoft.com/windows-search-platform/the-evolution-of-windows-search/); Linux relies on inotify watch limits or privileged fanotify — [fanotify(7)](https://man7.org/linux/man-pages/man7/fanotify.7.html).
- Cloud placeholders: Windows indexes names/properties of online-only OneDrive files but not non-local content — [secondary guide](https://www.solvingmicrosoft365.com/guides/onedrive-files-on-demand-deep-dive/); under the Cloud Files API reading a placeholder's data downloads it, and a third-party indexer was found to hydrate every OneDrive file — [GitHub issue](https://github.com/nkmohit/shale/issues/666). macOS: see Q2.
- Removable/network volumes: GNOME's proposal stores removable-device indexes on the device, offline volumes can still appear in results (data expires after 3 days), fstab mounts are not recursed, and network auto-detection was rejected — [GNOME Discourse](https://discourse.gnome.org/t/a-more-comprehensive-localsearch-index-for-gnome-50/32030).
- Web/local mixing: Microsoft added web opt-out and local-first ranking in 2026 — [Windows Insider blog](https://blogs.windows.com/windows-insider/2026/07/13/improving-windows-search-box-with-less-clutter-and-more-control/).

### Inferences: lessons for a new cross-platform instant filename tool
1. Name/path index first; content and semantic indexing opt-in and separate. Never read file data by default (avoids cloud hydration, importer crashes, privacy exposure).
2. Substring matching anywhere in the name, from the first or second keystroke; ranking must not put word-boundary heuristics ahead of literal matches.
3. Complete, visible scope: show exactly what is and is not indexed, why, and how fresh; never fail silently. Provide a "why can't I find this file" diagnostic.
4. Use change journals where they exist; where they do not, detect loss (overflow, watch limits, device-ID changes) and say so; verify incrementally, never force 24-hour rebuilds.
5. Small footprint as a headline property: indexer resource use is why users disable built-ins. Be interruptible, cancel superseded queries (the CmdPal issue shows the cost of not doing so).
6. Local only; no web results, telemetry of queries, or server dependency in the search path (2014 Yosemite, 2020 and 2026 Bing incidents).
7. Index database is sensitive data (Recall): protect it, keep it per user, respect permissions.
8. Cloud placeholders: list by metadata, mark as online-only. Removable/network drives: keep offline snapshots, label them, configurable per volume.
9. Meet users where they search: global hotkey, file dialog, file manager, terminal/CLI.
10. Platform vendors are closing gaps (Windows 2026), so differentiate on whole-disk completeness, predictability, cross-platform consistency and no web mixing, not just "faster than Explorer".

### Gaps
- No quantitative data on the share of users who disable built-in indexers, or survey of why.
- Privacy trade-off of content vs name indexing is inferred, not sourced to a study.

## Q5. Third-party launchers and file managers; where users want search to live

### Takeaway
Launchers win on the entry point (global hotkey, file dialogs) and many borrow the OS index; the notable 2026 shift is Raycast replacing Spotlight with its own filename indexer that reads the NTFS MFT on Windows.

### Cited Findings
- Raycast v1 file search relied on Spotlight metadata, was limited to what Spotlight indexed, was a separate command, and could not work on Windows; v2 uses a custom Rust indexer in a separate process, updated via file system events, with full file search in root search, and a direct MFT scanner on NTFS that indexes drives "within seconds" — [primary: Raycast blog](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast). [secondary] It still uses Spotlight for content search and defaults to home + Applications — [filect](https://filect.io/blog/spotlight-alternative-mac/). v2 reportedly left beta 25 August 2026 (unverified) — [note.com](https://note.com/mori_tips/n/n7ef2ea9c8284?hl=en).
- Alfred's file search uses macOS (Spotlight) metadata — [secondary](https://omnifile.app/blog/spotlight-alternative-windows-everything-alternative-mac.html)
- Listary's distinguishing feature is search inside Windows Open/Save dialogs — [Windows Central round-up](https://www.windowscentral.com/microsoft/windows-11/6-alternatives-to-replace-the-search-functionality-on-windows-11), [windowsforum](https://windowsforum.com/threads/listary-faster-explorer-search-integrated-with-dialogs.394174/)
- PowerToys Command Palette (global hotkey) shows Windows-index file results; 0.103 lists them alongside settings and commands; Everything is available as an extension — [windowsforum](https://windowsforum.com/news/powertoys-command-palette-still-uses-windows-search-indexer.445861/)
- Find Any File integrates the Everything service for Windows shares — [FAF manual](https://apps.tempel.org/FindAnyFile/manual.php)

### Inferences
- The surfaces with demonstrated demand are the global hotkey, the file dialog and the file manager. Launchers depending on the OS index inherit its gaps, which is why Raycast built its own; a fast headless index with an API/CLI could serve as a backend for launchers and file managers on all three platforms.
- Raycast is now a direct, cross-platform (Mac, Windows) competitor for instant filename search; Linux is not covered by these sources.

### Gaps
- LaunchBar, Flow Launcher, and Total Commander / Directory Opus / Files / Double Commander Everything integrations not researched.
- No download or user-count data to quantify popularity; no vendor rationale pages from Alfred or Listary fetched.
- No evidence specifically on terminal-based search demand.

## Q6. Mobile and cloud contrast (brief)

### Takeaway
Evidence here is thin: mobile/ChromeOS local search has its own silent index failures, and no primary source on cloud-drive ranking was retrieved.

### Cited Findings
- iOS 26.x users report Files/Spotlight returning no results, sometimes until reboot (26.0.1, 26.3, 26.4.x) — [Apple Community 256155606](https://discussions-cn-prz.apple.com/thread/256155606), [256229786](https://discussions.apple.com/thread/256229786), [256285761](https://discussions.apple.com/thread/256285761) (anecdotes)
- ChromeOS: an isolated June 2025 report of Files search finding nothing, attributed to profile corruption — [Chromebook community](https://support.google.com/chromebook/thread/352541351/user-profile-corrupted-after-update-%E2%80%93-cannot-access-local-files-or-google-play?hl=en)
- Microsoft now blends cloud and connected files into Windows search results when they are the stronger match — [Windows Insider blog](https://blogs.windows.com/windows-insider/2026/07/13/improving-windows-search-box-with-less-clutter-and-more-control/)

### Inferences
- Desktop vendors are moving toward blended, ranked, cloud-inclusive results (Windows 2026, Siri AI in macOS 27), which suggests expectations from phones and cloud drives are influencing desktop; this is an inference, not sourced user research. A recents-aware ranking is a reasonable default, with a predictable sort available.

### Gaps
- Google Drive, OneDrive web and Dropbox/Dash search design and ranking: no sources retrieved.
- iPadOS Files and ChromeOS search design not documented from vendor sources.
- No user research found on mobile expectations carrying to desktop.
