# Personal file retrieval behaviour: evidence through December 2026

Reading key: "[read]" = figure checked in the paper's text. "[snippet]" = figure seen only in a search-result summary of the source; verify before quoting in public. Most core studies are old (2003-2015) and many predate SSDs and good as-you-type OS search.

## 1. Navigation versus search: what share of retrievals use each?

### Takeaway
For users' own files, folder navigation dominates and search is usually a minority fallback (roughly 4-15% of retrievals in Bergman's self-report data, about 10% for most people and about 50% for a small "hyper-searcher" group). This rests largely on mainstream Mac/Windows users retrieving documents, not on developers or users of Everything-style tools.

### Cited Findings
- Bergman, Beyth-Marom, Nachmias, Gradovitch & Whittaker, "Improved search engines and navigation preference in PIM", ACM TOIS 2008: across two studies users *estimated* navigation for 56-68% of retrievals and search for only 4-15%, regardless of search engine; improving engine quality had limited, inconsistent effect on search use. [snippet] — [OpenU record](https://cris.openu.ac.il/iw/publications/improved-search-engines-and-navigation-preference-in-personal-inf-2/)
- The same research line reports search used mainly as a last resort, when users do not remember the folder. [snippet] — [Bergman et al., "File hyper-searching explained", HCI 2024](https://www.tandfonline.com/doi/full/10.1080/07370024.2024.2379838)
- Bergman, Israeli & Benn, Aslib JIM 2021: "hyper-searchers" (search share more than 1 SD above mean) were 7 of 65 participants; they searched 51% (SD 14%) versus 10% (SD 9%) for the rest; re-analysis of four earlier datasets (N=1,252) gave similar results. [snippet] — [paper PDF](https://e-space.mmu.ac.uk/627576/1/10-1108_AJIM-08-2020-0250-1.pdf)
- HCI 2024 follow-up: in the retrieval task hyper-searchers searched 67%, over 13 times the control group's 5%. [snippet] — [Taylor & Francis](https://www.tandfonline.com/doi/full/10.1080/07370024.2024.2379838)
- Teevan, Alvarado, Ackerman & Karger, "The perfect search engine is not enough", CHI 2004, 15 MIT computer-science grad students (email, files, web combined): keyword search was used in only 39% of searches; people mostly "orienteered" in small contextual steps rather than "teleporting", even when they knew what they wanted. Reasons: lower cognitive load, sense of location, context for judging the result. [read] — [CHI 2004 PDF](https://people.csail.mit.edu/teevan/work/publications/papers/chi04.pdf)
- Barreau & Nardi 1995 (SIGCHI Bulletin 27(3); self-report data from 1993-94) found an overwhelming preference for navigation over search, and use of file location as a reminder. [snippet] — [dblp record](https://dblp.org/rec/journals/jasis/Barreau08); [1996 SIGCHI Bulletin critique](https://homepages.cwi.nl/~steven/sigchi/bulletin/1996.1/fertig.html). Barreau 1995 had only 7 participants, 3 of whom used folders at all [read] — [Bergman et al. 2010, related work](https://www.tau.ac.il/education/muse/publications/101.pdf)
- Fitchett & Cockburn, "An empirical characterisation of file retrieval", IJHCS 2015 (vol 74): four-week log study plus interviews, 26 participants on their own Macs; revisitation is roughly Zipfian; covers file browsers, search and recent-item lists. [snippet] — [ScienceDirect abstract](https://www.sciencedirect.com/science/article/abs/pii/S107158191400127X). Fitchett's thesis reports search as a method of last resort. [snippet] — [Canterbury repository](https://ir.canterbury.ac.nz/handle/10092/8968)
- Age (Bergman, Israeli & Whittaker, ASIST 2019, "Search is the future? The young search less for files"): 289 participants, 1,557 shared-file retrievals (confirmed on 653 combined): participants over 50 searched over four times as much as those in their twenties. This contradicts the idea that younger users have moved to search. Shared files only. [snippet] — [dblp](https://dblp.org/rec/conf/asist/BergmanIW19.html)
- "Kids don't understand folders": the 2021 Verge article "File not found" is anecdotal (instructors' observations, e.g. a physics lecturer from 2017), not a controlled study. — [reproduction](https://disqusrefugees.squarespace.com/blog/file-not-found-a-generation-that-grew-up-with-google-is-forcing-professors-to-rethink-their-lesson-plans); [Simon Willison link post](https://simonwillison.net/2021/Sep/23/file-not-found/)
- Developers: Liu et al. (BIGFile, CHI 2018) pilot with 15 technical Mac/Windows users described search as a "last resort" if navigation fails; their trees averaged depth 7.7, branching 5.62, 8.2 files per folder, far deeper than earlier samples. [read] — [BIGFile PDF](https://www.cs.ubc.ca/labs/edapt/papers/liu2018.pdf)

### Inferences
- A filename-search tool competes with navigation, not with other search tools. The easiest wins are "I forgot where it is" moments and hybrid moves: find, then reveal in folder, or restrict to a folder and narrow.
- A third-party search tool's users are self-selected and likely resemble hyper-searchers and power users, so population averages understate how they will use it. No study measures that population.

### Gaps
- No logged (not self-reported) navigation:search split from 2020-2026 was found.
- A figure of "search = 4.5% of retrievals" is attributed by a secondary source to Fitchett & Cockburn 2015; I could not verify it in the paper (paywalled; Canterbury repository returned 403). Do not quote it without checking.
- Dinneen & Julien, "The ubiquitous digital file" (JASIST 2020 review) could not be retrieved.
- Jones, "Keeping Found Things Found", and Bergman & Whittaker (2016) were not consulted directly.
- No peer-reviewed 2021-2026 study testing the "students don't understand folders" claim was found.

## 2. Why prefer navigation, when do people search, and does instant search change it?

### Takeaway
Navigation relies on recognition and spatial memory and demands less attention; search needs recall and returns a shifting list. Search rises when location is unknown or the files or folder structure are not the user's own. Older evidence says better engines did not shift the habit much; SIS suggests a fast, filterable, unified index does raise use and satisfaction.

### Cited Findings
- fMRI: folder navigation activates brain regions used for real-world navigation; search activates the left inferior frontal gyrus (language processing). Benn, Bergman, Glazer et al., Scientific Reports 2015. [snippet] — [Nature](https://www.nature.com/articles/srep14719)
- Dual-task: Bergman, Tene-Rubinstein & Shalom (2013): participants remembered significantly more words while retrieving by navigation than by search; search took nearly three times longer. [snippet] — [paper](https://is.biu.ac.il/files/is/The%20use%20of%20attention%20resources%20in%20navigation%20versus%20search.pdf)
- Navigation is fast and mostly successful for active files: Bergman, Whittaker, Sanderson, Nachmias & Ramamoorthy, JASIST 2010, 296 participants, 1,131 recently used files: 94% found, mean 14.76 s, folder depth 2.86, 11.82 files and 10.64 subfolders per folder. 79% direct success, 15% after wrong turns, 6% failure. [read] — [preprint](https://www.tau.ac.il/education/muse/publications/101.pdf)
- Fitchett et al., "Improving navigation-based file retrieval" (CHI 2013) cites navigation as dominant (over 60%) and slow: over 12 s per retrieval on Mac, over 17 s on Windows. [read] — [PDF (archived)](https://web.archive.org/web/2020id_/https://www.csse.canterbury.ac.nz/andrew.cockburn/papers/file-interfaces.pdf)
- Same paper, lab experiment (16 participants judging by the preference question): "Search Directed Navigation" (type a query, matching folders/files highlight in place in the hierarchy) had 0.6% errors vs 4.6% for the standard browser, was fastest for first retrievals, and 12 of 16 preferred it over traditional search tools. With unstable icon positions, mean times were 11.5 s standard, 8.0 s SDN, 6.1 s predictive Icon Highlights. Some said direct result listing was an advantage of search. [read] — [PDF](https://web.archive.org/web/2020id_/https://www.csse.canterbury.ac.nz/andrew.cockburn/papers/file-interfaces.pdf)
- Stuff I've Seen (Dumais, Cutrell, Cadiz, Jancke, Sarin & Robbins, SIGIR 2003; 234 Microsoft employees, 6 weeks): after adoption, users reported finding things more easily and using native search less (files p<0.03, n about 45 questionnaire pairs). Users said it helped when they remembered only one or two vague things, and with buried or misfiled items. [read] — [SIGIR 2003 PDF](https://www.cs.odu.edu/~sampath/courses/w17/cs599/papers/SISCore-SIGIR2003-Final.pdf)

### Inferences
- "Instant" addresses time cost but not the recall/attention cost. To reduce the latter: show results on the first keystroke, allow an empty-query recent list, keep ordering stable, and show the path prominently so users can recognise location.
- Showing matches in the context of folders (group by parent, "reveal in folder", browse from a hit) is supported by orienteering and SDN evidence.

### Gaps
- No study isolates the effect of as-you-type, millisecond-latency filename search (Everything-style) on navigation-versus-search choice.

## 3. What do people remember about a file, and how accurately?

### Takeaway
People remember topic, people, rough time and context better than exact words, names or dates, and their time and location memories are often partial or wrong. Filters should therefore be fuzzy, combinable and forgiving, with recency ordering as the default.

### Cited Findings
- Elsweiler, Baillie & Ruthven, "Exploring memory in email re-finding" (ACM TOIS 2008; 34 participants in phase one; email, not files), share of re-finding tasks where the attribute was remembered: topic 85.1%, reason sent 80.9%, sender 77.1%, time 57.5%, other recipients 46.8%, URL 21.8%, attachment 12.8%, images 2.1%. All common attributes 42.3% of tasks; three or more 74.1%. Memory decays: sender remembered in 95.6% of recent ("hot") tasks, 71.1% "warm", 56.7% "cold". [read] — [TOIS preprint](https://epub.uni-regensburg.de/22682/1/Tois2008_exploring_email.pdf)
- The same paper reports that Blanc-Brude & Scapin (2007, interviews about personal documents) found associated events remembered most, but keywords, time and location often only partly remembered or recollected incorrectly. [read] — [same PDF](https://epub.uni-regensburg.de/22682/1/Tois2008_exploring_email.pdf)
- Elsweiler, Ruthven & Jones (JASIST 2007): one-week diary, 25 people, 261 everyday memory lapses; most were retrospective; context of use was often recalled when item details were not. (The diary covered everyday memory, applied to PIM by analogy.) [snippet for counts] — [PDF](https://epub.uni-regensburg.de/22679/1/jasist2007-towards_memory.pdf)
- SIS logs: 25% of free-text queries contained a person's name; date and file type were the common filters; date sort was heavily preferred. [read] — [SIGIR 2003](https://www.cs.odu.edu/~sampath/courses/w17/cs599/papers/SISCore-SIGIR2003-Final.pdf)
- Phlat: users recognise files by filename rather than embedded document title, because users name their own files and titles are often wrong or empty. [read] — [Cutrell et al., CHI 2006](https://www.microsoft.com/en-us/research/wp-content/uploads/2006/04/phlat-color-camera-readyv0.31.pdf)

### Inferences
- Priority of attributes for a filename tool: name fragments (any order), path/folder fragment, type (as groups such as "picture" or "document", not only extension), rough modified/opened time (buckets: today, week, month, year), then size.
- "Sender"/source is highly memorable for email but is mostly absent from filesystem metadata; download origin (Zone.Identifier, macOS "where from") is a possible proxy. This is a design idea, not evidence-backed.
- A time filter should widen gracefully when it yields nothing, since remembered dates are unreliable.

### Gaps
- No accuracy percentages were found for memory of filename, extension, folder, date or size of files. No study of size recall was found.

## 4. Query behaviour in desktop search

### Takeaway
Queries are about 1.6 words, operators are rare, but users readily use clickable filters and date sort, iterate several times, and scroll well beyond the top three results. These are 2002-2006 Microsoft-employee data (mostly email), with no newer public equivalent.

### Cited Findings
- SIS (234 users, 6 weeks, 8,200+ queries, about 2,500 files/items opened from 8,000+ searches; 4.4 queries per day): mean 1.59 words; 7.5% used Boolean, phrase or field syntax typed in the box; 48% used a UI filter; of query refinements 50% involved filters, 35% changed the query string, the rest sort/columns. Users took advantage on 84% of work days. [read] — [SIGIR 2003](https://www.cs.odu.edu/~sampath/courses/w17/cs599/papers/SISCore-SIGIR2003-Final.pdf)
- SIS sort: regardless of the default (relevance or date), users issued more date-sorted queries (p<<0.001); those defaulted to date rarely switched away. [read] — same source
- SIS post-use survey: users had trouble understanding fuzzy and Boolean modes and reported little use of advanced syntax. [read] — same source
- Phlat (Cutrell, Robbins, Dumais & Sarin, CHI 2006; hundreds of Microsoft employees; 18,500+ queries, 5,144 sessions): mean 1.60 words (SD 1.31); 3.61 queries per session; Boolean/phrase under 1%; typed filters 6.4%; 47% of queries used a filter, 17% were filter-only; average result set 478 (SD 3,184); 2.5 items invoked per session; about 25% of sessions invoked nothing (not necessarily failure). [read] — [Phlat PDF](https://www.microsoft.com/en-us/research/wp-content/uploads/2006/04/phlat-color-camera-readyv0.31.pdf)
- Phlat filter use (share of all queries): People 18.3%, Type 16.7%, Date 7.7%, Path 7.3%, Tags 7.0%; over a third of filtered queries combined more than one. [read] — same source
- Phlat rank of invoked items: only 30% were in the top 3 positions (web search: over 70%), with a very long tail; users preferred scrolling a date-sorted list to re-querying. Indexes ranged 5,733 to 472,000+ items (median 36,182). [read] — same source
- Phlat complaints: index lag after moves/renames made items unfindable by path; missing preview pane was the most common reason for abandoning it; "open parent folder" was popular. [read] — same source

### Inferences
- Design for one or two short tokens, AND semantics, order-independent substring matching, filters as visible chips (with no hidden "stuck" filter), deep virtualised scrolling and instant re-sort.
- Live index freshness after renames and moves is a correctness requirement, not a nicety.
- Current collections (hundreds of thousands to millions of files) are far larger than these, so one-word queries will return far more hits and ranking matters more.

### Gaps
- No studies found on prefix versus substring typing, typo rates, or keystrokes before selection in desktop file search. No Spotlight, Windows Search, Alfred, Raycast, Listary, PowerToys Run or Flow Launcher query telemetry was found.
- Enterprise search logs were not reviewed.

## 5. Re-finding, recency, frecency and fuzzy matching

### Takeaway
File access is highly skewed (roughly Zipfian) with a strong recency effect and a long tail: in SIS 46% of opened items were under a month old but 11% were over a year old. Blend recency/frequency into ranking, never use it to hide old files.

### Cited Findings
- SIS age of opened items: 6.6% first seen that day, 21.9% within a week, 45.9% within a month, 89.4% within a year, some 8 years old. Re-access fitted log(freq) = -0.68 log(days since modified) + 2.02 (r2=.62); files behaved like web pages; email decayed faster. Mostly email (76%; files 10%). [read] — [SIGIR 2003](https://www.cs.odu.edu/~sampath/courses/w17/cs599/papers/SISCore-SIGIR2003-Final.pdf)
- File retrieval revisitation is approximately Zipfian (26 Mac users, 4 weeks). [snippet] — [Fitchett & Cockburn 2015](https://www.sciencedirect.com/science/article/abs/pii/S107158191400127X)
- AccessRank (Fitchett & Cockburn, CHI 2012) predicts revisits using recency, frequency, temporal clustering and time of day, for files, web, windows and commands; the authors report better prediction than prior algorithms. — [abstract](https://unpaywall.org/10.1145%2F2207676.2208380); [BIGFile's description](https://www.cs.ubc.ca/labs/edapt/papers/liu2018.pdf)
- Google Drive Quick Access (KDD 2017), ML prediction of the file to be opened: users located documents in half the time versus manual navigation or search. Cloud, organisation users; vendor-reported. — [Google Research](https://research.google/pubs/quick-access-building-a-smart-experience-for-google-drive/); [blog](https://ai.googleblog.com/2017/03/quick-access-in-drive-using-machine.html)
- zoxide: +1 per visit; multiplied by 4 (last hour), 2 (last day), 0.5 (last week), 0.25 otherwise; ages out low scores. — [zoxide wiki](https://redirect.github.com/ajeetdsouza/zoxide/wiki/Algorithm)
- Firefox's classic frecency weighted recent visits by age bucket (100 for up to 4 days down to 10 beyond 90 days) times visit-type bonus; the algorithm has since been revised in 2026 releases. [snippet] — [Firefox docs](https://firefox-source-docs.mozilla.org/browser/urlbar/ranking.html)
- fzf: subsequence matching with Smith-Waterman-style optimal alignment; scoreMatch 16, gap start -3, gap extension -1, word-boundary bonus 8, consecutive bonus 4, first-character bonus multiplied by 2, extra bonus for whitespace/delimiter boundaries, camelCase starts favoured; tuned so the boundary bonus is cancelled by gaps over 8 characters. [read] — [algo.go](https://raw.githubusercontent.com/junegunn/fzf/master/src/algo/algo.go)
- Everything keeps run count and date run for items opened from it, with `runcount:` / `daterun:` filters and instant sort by either. — [voidtools run history](https://www.voidtools.com:443/support/everything/run_history)
- Raycast Root Search ranks with frecency and lets users reset it; its Windows file search tokenises names on punctuation and camel humps, lowercases, ASCII-folds and ANDs terms. [snippet] — [Raycast manual](https://manual.raycast.com/file-search), [Windows file search](https://manual.raycast.com/windows/file-search)
- Listary uses frecency (forum reply). [snippet] — [Listary forum](https://discussion.listary.com/t/sort-by-file-opened-count-frequency/4861)

### Inferences
- Rank: match quality (exact name, prefix, word boundary/camelCase, substring, then subsequence) blended with decayed open-frequency from the tool itself and filesystem modified time. Offer pure date sort one keystroke away.
- Filesystem access time is unreliable as "last opened" on many systems (NTFS last-access updates and Linux relatime); this is general technical knowledge, not sourced here. The tool should keep its own open history.
- Developer users expect fzf-like subsequence and boundary behaviour; general users did not understand "fuzzy" modes in SIS, so fuzziness should be automatic and ranked below literal matches.

### Gaps
- No controlled user study comparing fuzzy-matching schemes or frecency versus recency-only for local file search.
- VS Code and JetBrains quick-open ranking source/blogs were not retrieved.

## 6. User groups and tasks beyond "open a known file"

### Takeaway
Collections differ sharply by occupation (IT users largest and most duplicated), and typical collections now run to tens or hundreds of thousands of files, but behavioural evidence on non-"open" tasks (disk usage, dedup, audit, config hunting) is essentially absent.

### Cited Findings
- Dinneen & Julien, "What's in people's digital file collections?", ASIS&T 2019, 348 participants (data from 2016 on): personal collections typically 45,000-85,000 files in 7,000-21,000 folders; IT collections 61,000-829,000 files, about ten times personal ones; images 22-29% and development files 4-35% most common. [read] — [preprint](https://arxiv.org/pdf/2402.06421)
- Same study: 23-34% of files had duplicated names (44% of folders on average); IT 40-48% file duplication vs 20-26% personal. Duplication was inferred from names, not content. [read] — same source
- Developers spend about 35% of time on the mechanics of navigating within and between source files (Ko et al., lab observation). [snippet] — [Ko et al. 2006](https://faculty.washington.edu/ajko/papers/Ko2006SeekRelateCollect.pdf)
- Vendor material only for cleanup: a JAM Software survey of 141 TreeSize users mentions duplicate finding as a use; methodology not given. [snippet] — [JAM Software](https://www.jam-software.com/treesize/how-users-like-to-use-treesize.shtml)
- Coding agents and CLI users: working-tree grep/glob is favoured for being always current; indexed tools help mainly on very large repos and repeated queries. One developer's index cut a 1.3M-file search from 67 to 2.2 CPU-seconds with roughly unchanged median tokens per task. Single-author, unreplicated. [snippet] — [InventiveHQ](https://inventivehq.com/blog/code-index-vs-grep-ai-coding-agents-tokens)
- fff (file finder for Neovim and AI agents, with MCP server): typo-resistant Smith-Waterman matching, frecency, git status, file size and definition signals. Self-reported project claims. [snippet] — [fff README](https://raw.githubusercontent.com/dmtrKovalenko/fff.nvim/main/README.md)

### Inferences
- Duplicate basenames are very common, so results need path disambiguation, size and date visible at a glance.
- A filename index can cheaply serve "does it exist anywhere", "what changed recently", "largest files", "same name/size" and "find a config/DLL". Value of these is plausible but not measured by research found here.
- Agents would plausibly want: CLI/MCP access, glob and regex, gitignore awareness with an override, structured output with size/mtime, result caps with total counts, deterministic ordering, and a freshness guarantee (or fallback to live scan). Inference from tool design, not from studies.

### Gaps
- No studies found on sysadmin, creative-professional (large media libraries) or researcher file-finding behaviour, or on frequency of disk-space, dedup, audit or recent-change tasks.
- fd and ripgrep usage patterns were not researched in primary sources.

## 7. Failure, slowness and time lost

### Takeaway
About 6% of navigation attempts fail for active personal files, more for shared (22% vs 13%) and cloud files, and near-misses are much more common (15%). The widely quoted "hours per day searching" statistics are weakly grounded.

### Cited Findings
- Bergman et al. 2010: failures 6%; mean 45.05 s when failing, 27.82 s for eventual success (mean 3.1 wrong steps), 12.29 s for direct success; 24 of 69 failures participants did not even try because they had no idea of the location; time and success worsen with folder depth and size (desktop files 5.6 s, depth 8-11 25.22 s). Recent files only, so failure for old files is likely higher. [read] — [preprint](https://www.tau.ac.il/education/muse/publications/101.pdf)
- Bergman, Whittaker et al. "Shared files: the retrieval perspective" (JASIST 2014; 275 users, 860 shared files): 22% failure in shared folders vs 13% in personally organised ones. [snippet] — [Wiley](https://asistdl.onlinelibrary.wiley.com/doi/abs/10.1002/asi.23147)
- A 2024 study/review reports higher retrieval failure for cloud storage than local storage. [snippet; no number] — [HCI 2024](https://www.tandfonline.com/doi/full/10.1080/07370024.2024.2310551)
- BIGFile pilot (15 users): main difficulties were repeated file/folder names and only partial knowledge of location or target name. [read] — [CHI 2018](https://www.cs.ubc.ca/labs/edapt/papers/liu2018.pdf)
- IDC/McKinsey: a vendor blog's analysis says McKinsey's "19% of the workweek searching" is McKinsey re-basing earlier IDC estimates, not its own survey, and that the "9.3 hours a week" figure traces to an uncited 2013 guest post. The debunk is itself from a vendor and unverified against the primary reports. [snippet] — [Ainora](https://ainora.lt/blog/hours-wasted-searching-for-information-studies); see also [M-Files on the spread of estimates](https://www.m-files.com/blog/articles/how-long-does-it-actually-take-to-find-a-document-dissecting-the-many-stats-out-there/)

### Inferences
- Do not market on consultancy time-lost figures. These statistics also cover all information (email, intranet, web), not local filenames.
- Failure cases a tool should target: no idea of location (global search), wrong-folder near misses (path fragment), same-named versions (sort by modified, show path/size), offline drives or cloud placeholders (index them and label them).

### Gaps
- No quantified data on failures due to multiple versions, generic names like "final_v2", or files on another device/cloud-only.

## 8. AI and semantic search by 2026

### Takeaway
All major platforms now offer natural-language or semantic file search (Windows on Copilot+ PCs, Apple's Siri AI in Spotlight on macOS 27, Gemini in Drive), raising expectations of "describe it" queries, while reliability of basic name search, indexing coverage, privacy and accuracy draw complaints. No independent accuracy or latency benchmark or 2025-2026 user study was found.

### Cited Findings
- Windows: semantic file search is a Copilot+ PC feature allowing descriptive queries, limited to certain text, image and document formats, alongside traditional indexing. [snippet] — [Windows roadmap](https://www.microsoft.com/en-us/windows/business/roadmap)
- Recall: announced 2024, reworked after security/privacy criticism; snapshots stored locally, gated by Windows Hello, off by default per 2026 guides. — [Wikipedia](https://en.wikipedia.org/wiki/Windows_Recall)
- macOS 26 Tahoe (2025) redesigned Spotlight with actions, quick keys and a new indexer; user forums report files not found, missing Documents results and web results instead of local files, with index rebuild as the usual workaround. Anecdotal, no counts. — [Apple Community](https://discussions.apple.com/thread/256166507); [TidBITS Talk](https://talk.tidbits.com/t/spotlight-in-os-26-not-indexing-all-files/32065)
- macOS 27 Golden Gate (WWDC June 2026): Siri AI merged into Spotlight with an updated index covering files, Mail and Calendar. Six Colors' review: much better than Tahoe, but results vary (some searches returned loosely relevant PDFs; targeted questions work better than broad), and apps outside the index are invisible. [read] — [Six Colors](https://sixcolors.com/post/2026/09/macos-27-golden-gate-review-bridging-the-tahoe-gap/)
- Google Drive: natural-language queries in the search bar with cited AI answers, on eligible paid plans. [snippet] — [Drive help](https://support.google.com/drive/answer/16685111?hl=en)

### Inferences
- A positioning opening exists for deterministic, complete, instant, local, private filename search, especially on non-Copilot+ hardware and for users burned by index gaps. Offer simple natural time/type shorthands without requiring AI.
- Complete coverage (system, hidden, developer folders, external drives) and transparent index status are differentiators.

### Gaps
- No measured accuracy, speed or adoption data for Windows semantic search, Recall, Spotlight/Siri AI or Drive Gemini. No study of whether they change navigation-versus-search behaviour.
