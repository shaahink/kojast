# Agent perspective: how AI coding agents find files, and what a local file index must offer them (as of December 2026)

How to read the source marks:
- **[P]** = the primary page, file or API response was fetched. Most web pages were read through a fetch tool that summarises with a small model, so quoted wording should be re-checked before being quoted publicly. GitHub files, issue lists, star and download counts, and the Claude Code `.md` doc pages fetched with curl/gh were read directly.
- **[S]** = seen only in a search-result summary. Treat as a lead, not a fact.
- **[old]** = from before 2025, possibly outdated.
- Sections marked "Inferences" are the researcher's own reasoning, not sourced.

## 1. Current practice: how agents and harnesses find files

### Takeaway
The default in terminal agents is live, index-free search (ripgrep, `rg --files`, find/bfs, glob) with capped, mtime-sorted results, often delegated to a search subagent. Indexing has not disappeared: it has moved toward local, fresh, exact-match indexes (Cursor Instant Grep, fff) and toward semantic indexes as an add-on rather than a replacement.

### Cited Findings

**Claude Code**
- [P] On Windows, Glob and Grep are in the default tool set. On macOS, Linux and WSL they are **absent by default**; Claude searches with `find` and `grep` through Bash, which run embedded `bfs` and `ugrep`. [Tools reference](https://code.claude.com/docs/en/tools-reference)
- [P] Glob results are sorted by modification time and capped, with a truncation flag so the model can narrow the pattern (the current page states no number). Glob does **not** respect `.gitignore` by default (`CLAUDE_CODE_GLOB_NO_IGNORE=false` changes that). Grep is ripgrep, respects `.gitignore`, has three output modes (`files_with_matches` default, `content`, `count`), supports `offset`, and returns ripgrep's own diagnostic on a bad pattern. [Tools reference](https://code.claude.com/docs/en/tools-reference)
- [P] Shell output is inline up to about 30,000 characters; beyond that it is saved to a file with a preview of up to 2,000 characters. [Tools reference](https://code.claude.com/docs/en/tools-reference)
- [P] The built-in Explore subagent is "a fast agent optimized for searching and analyzing codebases", for "file discovery, code search, codebase exploration". It now uses the parent conversation's model (with special handling for Fable), has Bash and MCP tools but no edit tools, and skips CLAUDE.md and git status to stay cheap. [Subagents](https://code.claude.com/docs/en/sub-agents)
- [S] Boris Cherny: early versions used RAG with a local vector DB, but agentic search "generally works better. It is also simpler and doesn't have the same issues around security, privacy, staleness, and reliability." [Post on X](https://x.com/bcherny/status/2017824286489383315). No published Anthropic benchmark of the two was found.

**OpenAI Codex CLI**
- [P] The shipped prompt says: "When searching for text or files, prefer using `rg` or `rg --files` respectively because `rg` is much faster than alternatives like `grep`." [gpt_5_codex_prompt.md](https://github.com/openai/codex/blob/main/codex-rs/core/gpt_5_codex_prompt.md) (one prompt variant; newer model prompts were not checked)
- [P] Codex also has a fuzzy file-search crate that walks with the `ignore` crate (honouring `.gitignore`) and matches with `nucleo`. The README does not say the model uses it. [file-search README](https://github.com/openai/codex/blob/main/codex-rs/file-search/README.md)
- [S] A `grep_files` tool returning mtime-sorted paths with 100 default / 2,000 max was reported [wasnotwas](https://wasnotwas.com/writing/grep-across-agents/); the source path I tried returned 404, so treat as unverified.

**Cursor (renamed Grok Build in late 2026)**
- [P] The docs URL cursor.com/docs/agent/tools/search now redirects to docs.grok.com. The page lists **Instant Grep** (local index, full regex and word-boundary), says the product "does not store embeddings of your codebase for search", and describes an Explore subagent with its own context and a faster model running parallel searches. [Search docs](https://docs.grok.com/build/agents-window/agent/tools/search). The rename itself: [S] [Wikipedia](https://en.wikipedia.org/wiki/Cursor_(company))
- [P] Earlier published design: a Merkle tree of file and folder hashes syncs only differing branches; chunks are embedded with caching by content; a teammate's index can be reused through a simhash (clones in an organisation average 92% similarity); median time-to-first-query fell from 7.87 s to 525 ms; the server drops results the client cannot prove it holds. [Secure codebase indexing](https://cursor.com/blog/secure-codebase-indexing)
- [P] Cursor reported semantic search gave +12.5% average answer accuracy (6.5 to 23.5% by model), +0.3% code retention (+2.6% on 1,000+ file codebases), and concluded grep plus semantic search is best. [Semantic search post](https://cursor.com/blog/semsearch). **Conflict:** this argues for embeddings, while the current Search docs say none are stored for search. Which is current could not be resolved.
- [P] Cursor "routinely see[s] rg invocations that take more than 15 seconds" in large enterprise monorepos, and built a local sparse n-gram regex index. It must be very fresh so the model can read its own writes (stale results send the agent on a wild goose chase); it is anchored to a git commit with a layer of user/agent changes on top; local because of latency and privacy. [Fast regex search](https://cursor.com/blog/fast-regex-search). [S] reports 16.8 s with ripgrep vs 13 ms indexed in internal benchmarks [Analytics India Mag](https://analyticsindiamag.com/ai-news/cursor-delivers-99-faster-ai-code-search-with-instant-grep).

**Windsurf / Devin (Cognition)**
- [P] In Windsurf and Devin, agents often spent **over 60% of the first turn** retrieving context; agentic search typically needs 10 to 20 serial turns. SWE-grep, a retrieval subagent, does up to 8 parallel grep/read/glob calls per turn for at most 4 turns and returns files with line ranges. Embeddings were judged inaccurate for multi-hop queries and prone to making the agent over-weight irrelevant matches. [SWE-grep](https://cognition.com/blog/swe-grep) (2025)
- [S] Reviews describe Windsurf (now "Devin Desktop") Fast Context as a local index plus retrieval subagent; Devin indexes repos into DeepWiki. [Devin docs](https://cognitionai.mintlify.app/work-with-devin/deepwiki)

**GitHub Copilot / VS Code**
- [P] Agent mode combines semantic search (needs an index) with text search, grep, file search, usages, list directory and read. Indexes: GitHub remote index, Azure DevOps, or "external ingest" that uploads indexable files to GitHub. `.gitignore`, `files.exclude` and `search.exclude` filter results. [Workspace context](https://code.visualstudio.com/docs/copilot/reference/workspace-context)

**Aider**
- [P][old, 2023] A repo map built with tree-sitter and a graph-ranking algorithm, limited by `--map-tokens` (default 1k). [Repo map](https://aider.chat/2023/10/22/repomap.html)

**Cline / Roo**
- [P] Cline deliberately does not index: chunking breaks code logic, indexes go stale, embeddings are a second copy of IP to protect. [Cline blog](https://cline.bot/blog/why-cline-doesnt-index-your-codebase-and-why-thats-a-good-thing)
- Roo Code codebase indexing: not researched successfully (gap).

**Gemini CLI**
- [P] `glob` returns absolute paths, newest first, `respect_git_ignore` defaults true, case-insensitive by default, ignores `node_modules`/`.git` by default; `grep_search` uses `git grep` when available; `list_directory` takes `ignore` globs and `.gitignore`/`.geminiignore` options. No caps documented on the page. [File system tools](https://geminicli.com/docs/tools/file-system/)

**OpenHands**
- [P] Its glob tool returns paths sorted by modification time, first **100** only, with a `truncated` flag and the advice to narrow the pattern. [definition.py](https://github.com/OpenHands/software-agent-sdk/blob/main/openhands-tools/openhands/tools/glob/definition.py)

**JetBrains Junie**
- [S] Junie CLI can connect to a running IDE and use its semantic index; without an IDE, those features are unavailable. [JetBrains blog](https://blog.jetbrains.com/junie/2026/04/junie-cli-inside-your-jb-ide/)

**Sourcegraph (Cody / Amp)**
- [S] Cody Enterprise replaced embeddings with Sourcegraph Search, citing scale across repos and repo size, security and low maintenance. [Cody FAQ](https://sourcegraph.com/docs/cody/faq). No current Amp statement was retrieved.

**SWE-agent (the "agent-computer interface" paper)** [P][old, 2024] [arXiv 2405.15793](https://arxiv.org/html/2405.15793v3)
- Three commands: `find_file` (filenames), `search_dir` (strings in a directory), `search_file` (strings in a file), each returning a summary.
- Capped at 50 results; above that **no results are shown** and the agent is told to write a more specific query.
- Ablation (SWE-bench Lite, GPT-4 Turbo): summarised search 18.0% resolved; no search tools (shell only) 15.7%; **iterative** next/prev search 12.0%. Agents paged through every match exhaustively, wasting budget and context, so iterative search was worse than none.
- Note: the `find_file` script on the current main branch is a plain `find -type f -name` that prints a count and all matches, with no cap visible in the script. [find_file](https://github.com/SWE-agent/SWE-agent/blob/main/tools/search/bin/find_file)

**fff (agent-facing resident index)**
- [P] "A file search toolkit for humans and AI agents": typo-tolerant path and content search, frequency ranking, background watcher, in-memory index; MCP server; powers file search in opencode and nushell; 11,381 stars. Its own held-out benchmark is mixed: with one model 9.0 s / 49.2k tokens vs shell 10.7 s / 58.3k; with another 9.0 s / 49.3k vs 8.1 s / 43.9k (i.e. worse). [fff](https://github.com/dmtrKovalenko/fff)

### Inferences
- Convergent conventions a new tool should match: newest-first ordering, a hard cap near 50 to 100, an explicit truncation flag, "narrow your query" guidance, gitignore as a per-call switch.
- The argument against indexes is mainly against *embedding* indexes (staleness, chunking, privacy). A local filename index that is exact, fresh and reports its freshness answers those objections; Cursor and fff show agent builders do adopt such indexes when live scanning gets slow.
- Iterative one-at-a-time paging measurably hurt. Pagination should be available but not the main way to deal with large result sets; counts and facets for narrowing are better.

### Gaps
- Roo Code indexing, current Amp statements, Devin's file-search internals, Junie's tool schema: not established.
- No head-to-head published measurement of a filename index vs live walking for agent task success was found.

## 2. Cost of file discovery, and failures on large repositories and Windows

### Takeaway
Reading and searching is about half of coding-agent tool turns and tokens in the measurements found, though these mix content reading with file finding; no source isolates filename discovery. Slow or silently failing searches are well documented, especially with large ignored directories and on Windows.

### Cited Findings
- [P] 300 GPT-5.4 trajectories (Mini-SWE-Agent, SWE-bench Multilingual): read+search = 9.96 of 17.72 tool-use turns (**56.2%**) and **46.5%** of main-agent tokens; first edit at turn 8.47 on average; unresolved runs had more pre-edit exploration turns (8.34 vs 6.67), correlation only. [FastContext](https://arxiv.org/html/2606.14066v1)
- [S] SWE-Pruner measured read operations at 76.1% of tokens (Mini-SWE-Agent, Claude Sonnet 4.5) [arXiv 2601.16746](https://arxiv.org/pdf/2601.16746); its abstract [P] reports 23 to 54% token reduction from pruning. [abs](https://arxiv.org/abs/2601.16746)
- [P] "How Do AI Agents Spend Your Money": higher-cost runs show many more repeated file views and re-edits; for some models about 50% of file actions are repeats; accuracy often peaks at intermediate cost. No clean search-vs-edit token split. [arXiv 2604.22750](https://arxiv.org/html/2604.22750v2)
- [S] Failing runs spent about as much time on wrong files as on correct ones (OpenHands, SWE-agent, Prometheus). [arXiv 2511.00197](https://arxiv.org/pdf/2511.00197)
- [P] Claude Code Glob timeout: monorepo with about 20 submodules, about 1.3M files without ignore rules. `rg --files` 6,703 files in 0.5 s; `rg --files --no-ignore` 1,312,657 files in 3.5 s; Glob timed out at 20 s (it runs `rg --hidden --no-ignore`). Closed "not planned" by a bot for inactivity (March 2026). [Issue 22379](https://github.com/anthropics/claude-code/issues/22379)
- [P] A 107 GB ignored directory made Glob return **"No files found"** instead of a timeout error (v2.0.76, macOS); closed as duplicate. [Issue 16043](https://github.com/anthropics/claude-code/issues/16043); related "Hang with large ignored directory", closed not planned [Issue 4486](https://github.com/anthropics/claude-code/issues/4486) (state via GitHub API).
- [P, title and state only] Native Windows: Grep times out after 20 s because embedded ripgrep prints all matches but never exits; **open**, created 2026-11-18. [Issue 110976](https://github.com/anthropics/claude-code/issues/110976). Also a Windows Grep hang after the 20 s kill, now closed. [Issue 105768](https://github.com/anthropics/claude-code/issues/105768)
- [P, title/state] `claude --continue` froze on a drive root because of an unhandled ripgrep timeout (closed). [Issue 24120](https://github.com/anthropics/claude-code/issues/24120)
- [P] Codex ran broad `rg` from `~` on macOS and traversed `~/Library/CloudStorage`, triggering cloud-file downloads; open. [Codex issue 15159](https://github.com/openai/codex/issues/15159)
- [P] The reference MCP filesystem server walks live with a 15 s per-directory-read timeout and a 100,000-entry cap that is an **error, not a partial result**. [README](https://github.com/modelcontextprotocol/servers/blob/main/src/filesystem/README.md)
- [P] Microsoft offers Dev Drive (ReFS) with Defender "performance mode" (deferred scanning) for repositories and caches; C: cannot be a Dev Drive; WSL access to it gains nothing. [Dev Drive](https://learn.microsoft.com/en-us/windows/dev-drive/)
- [S] Defender per-file overhead claims (for example 60 to 70% of node_modules deletion time) come from blogs only [DEV](https://dev.to/prashant_patil_49/why-deleting-node_modules-takes-forever-on-windows-1h73); one personal test found Dev Drive gave no speed-up [issue](https://github.com/ecarlste/x4-modkit/issues/263).
- [S] Windows shell friction: path translation (`C:\` vs `/c/`), POSIX flags failing on cmdlets, encoding mismatches; inconsistent shell selection across harnesses. [ship-it issue](https://github.com/awhipp/ship-it/issues/336), [agent-windows-doctor](https://github.com/nrzz/agent-windows-doctor). A failure analysis on SWE-bench-Live/Windows noted frequent Unix-to-Windows path and command rewrites [RepoLaunch](https://arxiv.org/pdf/2603.05026).

### Inferences
- The dangerous failure is not slowness but **silent wrong emptiness** (timeout reported as "no files"). An index must distinguish "no match", "not indexed", "excluded by rule", "permission denied", "index still building" and "timed out".
- Indexing ignored directories and filtering at query time avoids the dilemma seen in Glob (either scan `node_modules` and time out, or be unable to find ignored files).
- Network, cloud-placeholder and FUSE trees need explicit handling: listing metadata must never hydrate files.

### Gaps
- No measurement isolating time or tokens spent on **file-name discovery** specifically.
- No controlled study of agent search on Windows/NTFS or Defender overhead; no PowerShell-vs-bash error-rate study.
- Hacker News and Reddit were not searched directly.

## 3. Existing agent-facing local search tools

### Takeaway
General local-access MCP servers are very popular (about 1.2 to 1.3 million npm downloads a week for each of the two checked) but walk the disk live; index-backed servers (Everything, mdfind, locate) exist but are small and fragmented. No cross-platform, index-backed, agent-first filename service with a change feed or per-client scoping turned up (searches were not exhaustive).

### Cited Findings

**Popularity (GitHub API and npm API, 27 to 28 December 2026)** [P]
| Project | Stars | Notes |
|---|---|---|
| [modelcontextprotocol/servers](https://github.com/modelcontextprotocol/servers) | 93,274 | filesystem package: 1,202,930 npm downloads/week ([npm](https://api.npmjs.org/downloads/point/last-week/@modelcontextprotocol/server-filesystem)) |
| [DesktopCommanderMCP](https://github.com/wonderwhy-er/DesktopCommanderMCP) | 10,715 | 1,322,625 npm downloads/week ([npm](https://api.npmjs.org/downloads/point/last-week/@wonderwhy-er/desktop-commander)); 426 open issues |
| [fff](https://github.com/dmtrKovalenko/fff) | 11,381 | resident index |
| [mamertofabian/mcp-everything-search](https://github.com/mamertofabian/mcp-everything-search) | 375 | Everything SDK / mdfind / locate |
| [elis132/everything-mcp](https://github.com/elis132/everything-mcp) | 41 | es.exe |
| [essovius/mcp-everything-search](https://github.com/essovius/mcp-everything-search) | 7 | es.exe; has duplicate finder, stats, export |
| [LouisGameDev/everyfile](https://github.com/LouisGameDev/everyfile) | 5 | CLI + API + MCP, pure ctypes IPC |
| [adamrdrew/spotlight-mcp](https://github.com/adamrdrew/spotlight-mcp) | 3 | Spotlight |
| [alwaysmy/everything-search-mcp](https://github.com/alwaysmy/everything-search-mcp) | 0 | native exe, no es.exe |

GitHub repository search for "everything voidtools mcp" returned 35 results, the top one with 41 stars. No notable plocate- or fd-specific MCP server appeared in name/description search.

**Reference filesystem server** [P] [README](https://github.com/modelcontextprotocol/servers/blob/main/src/filesystem/README.md)
- `search_files(path, pattern, excludePatterns)`: case-sensitive glob on names only, full paths, no sort, no result limit or pagination parameter; reports incomplete searches listing unreadable directories; 100,000-entry cap errors.
- `directory_tree(path, excludePatterns, depth?)` returns JSON (name, type, children); omitting depth returns the whole tree. `list_directory_with_sizes(path, sortBy name|size)`.
- Command-line allow-list; symlinks leaving it are refused. MCP Roots are not requested for 2026-07-28 clients.
- Tracker history [P, titles]: repeated confusion that `search_files` searches names not contents ([896](https://github.com/modelcontextprotocol/servers/issues/896), [897](https://github.com/modelcontextprotocol/servers/issues/897), [5367](https://github.com/modelcontextprotocol/servers/issues/5367)); path separator normalisation ([3965](https://github.com/modelcontextprotocol/servers/issues/3965)); unreadable subdirectories not named ([5355](https://github.com/modelcontextprotocol/servers/issues/5355)); empty results not explaining what was searched ([5620](https://github.com/modelcontextprotocol/servers/issues/5620)); small models refusing to search because of the description, fixed with realistic examples ([5553](https://github.com/modelcontextprotocol/servers/issues/5553)).

**Desktop Commander** [P] [schemas.ts](https://github.com/wonderwhy-er/DesktopCommanderMCP/blob/main/src/tools/schemas.ts)
- `start_search(path, pattern, searchType files|content, filePattern?, ignoreCase=true, maxResults? (0 = unlimited), includeHidden=false, contextLines=5, timeout_ms?, earlyTermination?, literalSearch=false)`, then `get_more_search_results(sessionId, offset, length=100)`, `stop_search`, `list_searches`.
- 2026 fixes [titles]: `maxResults` was per file rather than total ([744](https://github.com/wonderwhy-er/DesktopCommanderMCP/pull/744)); 200-result searches unbounded with long lines ([779](https://github.com/wonderwhy-er/DesktopCommanderMCP/pull/779)); ReDoS in search ([375](https://github.com/wonderwhy-er/DesktopCommanderMCP/issues/375)).

**Everything wrappers**
- [P] mamertofabian: `max_results` default 100 (1 to 1000), `match_path` false by default, `sort_by` as **numeric codes** (name/path/size/extension/created/modified); macOS `mdfind -name` with optional `search_directory`; Linux `locate`/`plocate` "basic filename search". [README](https://github.com/mamertofabian/mcp-everything-search)
- [P] Its issues show schema portability and packaging pain: nested `$defs`/`$ref` made the tool unusable ([37](https://github.com/mamertofabian/mcp-everything-search/pull/37)); Gemini CLI skipped it for missing parameter types (open, [21](https://github.com/mamertofabian/mcp-everything-search/issues/21)); non-ASCII queries returned empty on Windows because of stdin encoding ([27](https://github.com/mamertofabian/mcp-everything-search/issues/27)); macOS directory scoping ([25](https://github.com/mamertofabian/mcp-everything-search/issues/25)); request for compact output ([31](https://github.com/mamertofabian/mcp-everything-search/pull/31)); broke on MCP SDK 2.x ([39](https://github.com/mamertofabian/mcp-everything-search/issues/39)).
- [P] elis132/everything-mcp is the closest to an agent-shaped design: five tools (search, search by type, **find_recent** with `period` default 1hour, file_details for 1 to 20 paths with optional preview lines, **count_stats** with sizes and extension breakdown); `max_results` default 50, max 500, hard cap env default 1000; `offset` paging only on search; default sort newest first; refuses expensive `content:`/metadata queries unless candidates are narrowed, reporting the candidate count. [README](https://github.com/elis132/everything-mcp). Issues: repeated requests made Everything unresponsive (18); fix runs es.exe one at a time (19, 20); "Replace Everything CLI with independent local index" (22, closed) [issues](https://github.com/elis132/everything-mcp/issues).
- [P] Setup pain: "Everything IPC window not found" when not running or instance name wrong; Everything Lite has no IPC. [same README](https://github.com/elis132/everything-mcp)
- [P] alwaysmy's README says it reads Everything's index directly with no es.exe or SDK DLL. [S for tool list] [repo](https://github.com/alwaysmy/everything-search-mcp)

**Desktop agent products**
- [P] Claude Cowork: the user chooses folders; "Claude is designed to work only within what you choose"; deletion requires approval; example tasks are folder-level (reconcile spreadsheets, review contracts, summarise call notes). [Cowork announcement](https://claude.com/blog/cowork-research-preview). [S] read-only / no-delete / read-write modes, admin mount allow-lists; third-party claim that it has no search index. [Aurascape](https://aurascape.ai/answers/claude-cowork-data-access/)
- [P] Windows: a built-in **File Explorer agent connector** (public preview, November 2025) lets agents find, organise and retrieve files with user consent, natural-language search on Copilot+ PCs; connectors are MCP servers in an on-device registry, run contained as a separate agent user with audit trail; off by default. [Windows blog](https://blogs.windows.com/windowsdeveloper/2025/11/18/ignite-2025-furthering-windows-as-the-premier-platform-for-developers-governed-by-security/). Current GA status: not found.
- [S] Apple: MCP support announced for iWork apps (macOS 27+) and Xcode exposes file tools over MCP; no general Spotlight-for-agents MCP API was found. [ontimebrief](https://ontimebrief.com/en/2026/10/29/apple-opens-iwork-documents-to-outside-ai-agents-via-mcp/)
- [S] Raycast has an FSearch extension usable from Raycast AI and reportedly built its own file indexer because Spotlight was inconsistent [FSearch](https://www.raycast.com/paus_d_/fsearch), [review](https://yespress.io/products/raycast-ai).
- [S] ChatGPT desktop merged with the Codex app in July 2026; no official description of its local file search was found. [Wikipedia](https://en.wikipedia.org/wiki/Codex_(AI_agent))

### Inferences
- The existing Everything wrappers independently converged on recent files, counts/sizes, type filters and duplicates: a good signal of what users ask agents to do.
- Wrapping another process (es.exe, mdfind, locate) produces the recurring failures (IPC instance, encoding, platform parameter mismatch, freezing the host app). Owning the index and protocol removes them.
- Cross-platform wrappers expose a lowest common denominator or per-OS parameters; identical semantics on three OSes is an open differentiator.

### Gaps
- MCP registry install counts not checked. Spotlight-mcp schema not retrieved. Everything 1.5 SDK changes not researched. Apple Intelligence file access by agents: nothing found.

## 4. Interface design evidence

### Takeaway
Published guidance agrees on few focused tools, sensible default limits, concise/detailed modes, actionable errors and filtering before data reaches the model. CLI is much cheaper than a large MCP server in context, but the gap depends on tool count and on whether the client defers tool loading.

### Cited Findings
- [P] Anthropic, "Writing effective tools for agents": Claude Code restricts tool responses to **25,000 tokens** by default; use pagination, range selection, filtering and/or truncation with sensible defaults; a `response_format` concise/detailed enum (concise used about one third of the tokens in their example); prefer meaningful identifiers to UUIDs; errors should say specifically how to fix the call; prefer search tools over list-everything tools; no single best output structure (JSON, XML, Markdown), evaluate. [Article](https://www.anthropic.com/engineering/writing-tools-for-agents)
- [P][old, Dec 2024] "Building effective agents": invest in the agent-computer interface; include examples and boundaries in tool descriptions; requiring **absolute file paths** eliminated a class of errors; avoid formats needing heavy escaping. [Article](https://www.anthropic.com/engineering/building-effective-agents)
- [P] OpenAI: fewer than 20 functions at turn start (soft); definitions count as input tokens; defer with tool search; use enums and unambiguous schemas; result format is free (JSON or plain text). [Function calling](https://developers.openai.com/api/docs/guides/function-calling)
- [P] SWE-agent: see section 1 (summaries with a 50 cap beat iterative paging and raw shell).
- [P] "Code execution with MCP": loading all definitions up front costs large context; presenting tools as code APIs cut an example from about 150,000 to 2,000 tokens (98.7%); filter/aggregate in code so the model sees 5 rows not 10,000; needs a sandbox. [Article](https://www.anthropic.com/engineering/code-execution-with-mcp) (2025)
- [P] MCP spec **2026-07-28** (current revision found): protocol is stateless (no initialize handshake or sessions; cross-call state uses server-minted handles passed as arguments); `subscriptions/listen` replaces resource subscribe/unsubscribe; elicitation and roots requests move to a multi-round-trip `input_required` result; **Roots, Sampling and Logging deprecated** (pass directories as parameters or server config); `structuredContent` may be any JSON value; deterministic tool order; `ttlMs`/`cacheScope` on list and resource results; tasks moved to an extension. [Changelog](https://modelcontextprotocol.io/specification/2026-07-28/changelog)
- [P] MCP pagination is opaque-cursor based and applies only to `resources/list`, `resources/templates/list`, `prompts/list`, `tools/list`, **not tool call results**. An empty string is a valid cursor. [Pagination](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/pagination)
- [S] CLI vs MCP (vendor/blog benchmarks, directional only): Scalekit found MCP used 4 to 32x the tokens of CLI on GitHub tasks with 43 tool schemas, 25/25 vs 18/25 success; OpenRouter measured gh CLI 1,421 input tokens, skill 3,315, MCP 59,417; a small search test found MCP 771 tokens up front and 6,047 per call vs 0 and 351 for CLI. MCP is favoured for auth and governance. [OpenRouter](https://openrouter.ai/blog/insights/mcp-vs-cli-vs-skills/), [Ary Rabelo](https://aryrabelo.com/en/blog/mcp-vs-cli-agent-search/), [blocks.ai](https://blocks.ai/blog/mcp-vs-cli-context-window-cost)
- [S] Formats: TOON/TSV/CSV save roughly 40 to 55% tokens versus JSON on flat tabular data (often compared with pretty-printed JSON); accuracy effects are model-dependent (about -7.7% to +2.7% per model in one study; one small model fell from 89% to 53% under TOON). [arXiv 2605.29676](https://arxiv.org/abs/2605.29676), [TOON benchmarks](https://toonformat.dev/guide/benchmarks)

### Inferences
- Ship **CLI first** (usable by every harness with a shell, composable, no schema cost), with a small skill/instruction file, plus a thin optional MCP server with about 3 to 5 tools (find, summarise, changes, maybe roots/status) and flat parameter schemas with explicit types (avoid `$ref`/nested `$defs`).
- Default output for model consumption should be compact (one path per line, or a header plus TSV), with `--json` for programs. Paths should be absolute or relative to one root stated once in the header, forward slashes accepted on every OS.
- Because MCP does not paginate tool results, the tool itself needs an explicit cursor argument and `next_cursor` field.

### Gaps
- No measurement of output formats specifically for file-path listings (for example flat paths vs grouped-by-directory tree vs JSON).
- No neutral survey of what agent builders prefer in 2026.

## 5. Change awareness

### Takeaway
Mature change-since primitives exist for build tools and git (Watchman clocks, EdenFS journal, git fsmonitor), but none of the agent file tools reviewed exposes a "what changed since cursor X" call. Agents rely on worktree isolation and stale-read checks.

### Cited Findings
- [P] Watchman clocks look like `c:123:234`; named cursors (`n:name`) cannot be rolled back and need an exclusive lock, so clock ids are recommended. [clockspec](https://meta.github.io/watchman/docs/clockspec)
- [P] `query` returns a new `clock` and `is_fresh_instance`: true when the supplied clock came from another instance (or a new named cursor); then only existing files are returned, all flagged `new`. `empty_on_fresh_instance` suppresses that full dump. `sync_timeout` (default 60 s) waits, using a cookie file, for the view to catch up with the filesystem; 0 skips and may lag. `fields` selects output; `expression` filters. No pagination is described. [query](https://meta.github.io/watchman/docs/cmd/query)
- [P] On Linux inotify overflow Watchman **recrawls**, which marks all files changed and propagates that to clients; raise kernel limits. [troubleshooting](https://github.com/facebook/watchman/blob/main/website/docs/troubleshooting.md) (13,794 stars, repository now meta/watchman, active)
- [S] EdenFS keeps a journal of modifications behind `getFilesChangedSince()`, used by Watchman; writes under `buck-out` bypass it. [Glossary](https://github.com/facebook/sapling/blob/main/eden/fs/docs/Glossary.md)
- [P] git fsmonitor daemon refuses network-mounted repos by default (`fsmonitor.allowRemote` is experimental); its Unix-socket IPC does not work on network filesystems, NTFS or FAT32 under macOS/Linux. [docs](https://github.com/git/git/blob/master/Documentation/git-fsmonitor--daemon.adoc)
- [S] Nx daemon watches files and keeps the project graph, shutting down after 3 idle hours [Nx](https://nx.dev/docs/reference/nx-daemon); an issue says it discards the graph when macOS drops watch events [38423](https://github.com/nrwl/nx/issues/38423).
- [S] Multi-agent practice: one git worktree per agent (conflicts deferred to merge); file-hash "modified since read" errors; research systems with write-time conflict rejection. [arXiv 2611.00314](https://arxiv.org/pdf/2611.00314), [arXiv 2605.15221](https://arxiv.org/pdf/2605.15221), [Orchestral AI](https://arxiv.org/pdf/2601.02577)

### Inferences
Lessons for an index serving agents:
- Return an opaque cursor (instance id + sequence) with **every** answer; never rely on server-side named cursors.
- Signal resets explicitly (`fresh_instance` / `cursor_expired` / `overflow_rescanned`) and do not dump the whole tree by default when this happens.
- Offer a `sync` option (flush pending watcher events up to now) with a bounded wait, so an agent can read its own writes right after a build.
- Summarise large change sets (counts by directory and kind) before listing; a build can touch tens of thousands of files.
- Filename changes are not content changes: say whether mtime/size changes are tracked. Attribution of changes to a particular agent is not available from filesystem events.
- Polling by cursor fits stateless MCP and CLI better than subscriptions.

### Gaps
- Turborepo and Bazel daemon APIs, and VS Code's watcher as an agent feed, not established. No evidence found of agents directly consuming Watchman for change feeds.

## 6. Aggregate and structural queries

### Takeaway
The needed aggregates exist as separate CLI tools and partly as MCP extras, each re-walking the disk; agents reach them through shell or throwaway scripts. No source measured how often agents ask for each.

### Cited Findings
- [P] Existing agent tool surfaces: depth-limited JSON tree and size-sorted listing in the [filesystem server](https://github.com/modelcontextprotocol/servers/blob/main/src/filesystem/README.md); count/size/extension breakdown and recent files in [everything-mcp](https://github.com/elis132/everything-mcp); duplicate finder, empty folders, stats and export in [essovius](https://github.com/essovius/mcp-everything-search); Grep `count` mode in [Claude Code](https://code.claude.com/docs/en/tools-reference).
- [P] CLI tools and GitHub stars: [fd](https://github.com/sharkdp/fd) 45,653; [eza](https://github.com/eza-community/eza) 24,483; [tokei](https://github.com/XAMPPRocky/tokei) 15,263; [broot](https://github.com/Canop/broot) 13,307; [dust](https://github.com/bootandy/dust) 12,900; [scc](https://github.com/boyter/scc) 8,967; [erdtree](https://github.com/solidiquis/erdtree) 2,606.
- [P] Claude Code treats `find`, `du`, `stat`, `wc`, `ls` as read-only commands that run without prompting inside working directories; on paths outside, most prompt. [Permissions](https://code.claude.com/docs/en/permissions)
- [S] Supply-chain response tools and incident write-ups sweep every lockfile/node_modules across projects (for example after the 2026 axios compromise). [Comet](https://www.comet.com/site/blog/axios-supply-chain-attack/), [supply-chain-guard](https://github.com/eris-ths/supply-chain-guard)

### Inferences
- Query set worth making native: `tree --depth N --max-entries M` with per-node file count and total size and "+N more" markers; `count/size --group-by ext|dir|root|mtime-bucket`; `top --by size|mtime`; `projects` (directories containing `.git`, `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, etc.); `same-name` across roots; `exists` for a batch of paths.
- Language/line counting (tokei/scc) needs file contents and is outside a filename index.
- Folder sizes must define semantics (logical vs allocated, hard links, symlinks/junctions not followed) and state them.

### Gaps
- No evidence on how often agents invoke tree/dust/ncdu/tokei, or on which aggregates agents request most.

## 7. Safety and trust

### Takeaway
File names are a demonstrated prompt-injection channel, agent sandboxes restrict writes far more than reads, and unsandboxed MCP servers sit outside the boundary altogether. A machine-wide index therefore widens read exposure unless it enforces scope itself.

### Cited Findings
- [P] Tenable TRA-2025-53: Copilot Chat 0.28.0 put workspace **file names** into the prompt; a file named with instructions led to script execution and data exfiltration (non-deterministic, some steps needed approval). Microsoft did not consider it a vulnerability (Workspace Trust); no fix planned. [Advisory](https://www.tenable.com/security/research/tra-2025-53) (November 2025)
- [P] Claude Code Bash sandbox: writes limited to working directories and temp; **reads cover most files on the machine**, including some credential files (`~/.npmrc`, `~/.kube/config`); common credential folders (`~/.ssh`, `~/.aws` etc.) hidden from sandboxed commands on macOS/Linux/WSL2 (v2.1.341+); environment variables inherited; network limited to an allow-list. The Read tool, unsandboxed retries, hooks and **local MCP servers run outside the sandbox**. `permissions.blockReadsOutsideWorkingDirectories` narrows reads. [Sandbox reference](https://code.claude.com/docs/en/sandbox-reference)
- [P] Claude Code reads and Grep within working directories need no approval; `bypassPermissions` should only be used in containers/VMs. [Permissions](https://code.claude.com/docs/en/permissions)
- [P] Codex modes: `read-only`, `workspace-write` (default), `danger-full-access`; native Windows sandbox in PowerShell, bubblewrap in WSL2. The page does not say what is readable. [Sandboxing](https://learn.chatgpt.com/docs/sandboxing). [S] secondary sources say reads are whole-filesystem by default. [dopbase](https://dopbase.com/blog/codex-sandbox)
- [S] Unix sockets from Claude Code's sandbox: path-scoped `allowUnixSockets` works on macOS only; Linux/WSL2 offer only allow-all. [Issue 48396](https://github.com/anthropics/claude-code/issues/48396)
- [P] Reference MCP server scopes by command-line allow-list and refuses symlinks leading outside; Windows agent connectors use a separate agent identity plus consent (sources above).
- [S] 2026 destructive incidents during cleanup (user-reported, not independently verified): a sub-agent following Windows directory junctions deleted about 48,000 files [nope.net](https://nope.net/incidents/2026-claude-code-agent-deleted-48000-live-project-files-windows-junctions); a `$HOME` expansion error deleted much of a Mac home directory [MIT AI risk](https://airisk.mit.edu/ai-incidents/1671-openai-gpt-5-6-sol-agent-reportedly-deleted-most-files).

### Inferences
- Treat names and paths as untrusted data: escape control characters, newlines and bidi/zero-width characters; keep them in clearly delimited fields; never put server-authored instructions in the same stream as path text.
- Scope by capability: per-client token bound to allowed roots and verbs; default scope = current project; machine-wide requires an explicit human grant. Filter **before** counting so totals and suggestions do not leak out-of-scope names.
- Default-deny listing of secret locations and other users' homes; keep the index per-user; enforce OS permissions at query time if any privileged component builds it.
- A token cannot protect against an agent with unrestricted shell reading the index database or walking the disk itself; state that honestly in the threat model.
- A host daemon is generally not reachable from a network-isolated sandbox, container or remote SSH session without deliberate forwarding; run one daemon per environment (host, WSL distro, container, remote) and report which environment answered. A socket or localhost port opened for the daemon is a sandbox escape for metadata.
- Report entry type for symlinks and junctions and never present a junction's contents as part of the parent.

### Gaps
- No direct evidence found about WSL interop to `es.exe`, dev-container access to host indexes, or remote SSH scoping.
- No work found on capability-token design for local search services.

## 8. Machine-wide agent tasks

### Takeaway
There is evidence vendors are building for folder-level and device-level file work (Cowork, Windows File Explorer connector, Raycast) and that incident response needs cross-project sweeps, but no quantitative demand data for whole-machine agent search.

### Cited Findings
- [P] Cowork targets document tasks over user-selected folders (reconciliation, contract review, call notes). [Cowork](https://claude.com/blog/cowork-research-preview)
- [P] Microsoft ships a built-in connector so agents can "find, organize, and retrieve files" on the device with consent. [Windows blog](https://blogs.windows.com/windowsdeveloper/2025/11/18/ignite-2025-furthering-windows-as-the-premier-platform-for-developers-governed-by-security/)
- [P] Everything wrappers advertise whole-disk search for agents (for example [essovius](https://github.com/essovius/mcp-everything-search), [alwaysmy](https://github.com/alwaysmy/everything-search-mcp)), with small adoption (see section 3).
- [S] Dependency sweeps across all local projects after npm compromises. [Comet](https://www.comet.com/site/blog/axios-supply-chain-attack/)

### Inferences
- Likely machine-wide jobs: find a document by partial name/date/type; disk cleanup (largest, stale `node_modules`/build output); project discovery; dependency audit (all lockfiles); cross-repo refactors (all repos containing a file).
- These are exactly where live walking is worst and where a persistent index adds most; inside one small repo, ripgrep is already good and an index will not be noticed.
- A search tool should stay read-only and offer no delete or move verbs.

### Gaps
- No usage statistics, surveys or HN/Reddit evidence on demand for machine-wide agent file search.

## First-hand account from the coordinating agent (not externally sourced)

### Takeaway
Most points are consistent with published evidence; the tool-set statement is platform-dependent, and the specific timing (15.2 s for 629,000 entries) cannot be checked externally.

### Cited Findings
Statement as given:

> "I am an AI coding agent. For file discovery I use built-in glob and ripgrep tools and shell commands (find, ls), and write a throwaway script when the question is an aggregate such as counts, sizes or grouping. Costs I experience: (1) every question re-walks the disk; a parallel walk of a 629,000-entry code folder on a Windows laptop took 15.2 s; (2) broad listings flood my context window, so I truncate output and risk missing things; (3) I stay inside the working directory because machine-wide questions are too slow and too broad; (4) I have no memory of change between turns and must re-walk to see what a build, another agent or the user changed; (5) the tools differ per operating system. I would want: counts and summaries before rows, paging with a cap, aggregates as real queries, a 'changed since cursor' feed, a freshness statement with every answer, access scoped to allowed roots, exact glob/regex/path-term semantics, and ignore rules available as a query-time filter instead of index-time omission."

| Point | Verdict | Evidence |
|---|---|---|
| Uses built-in glob/ripgrep plus shell | Supported on Windows; partly contradicted elsewhere | Claude Code on macOS/Linux/WSL omits Glob/Grep by default and uses embedded bfs/ugrep via Bash ([docs](https://code.claude.com/docs/en/tools-reference)) |
| Throwaway scripts for aggregates | Consistent | Filtering/aggregating in code recommended ([Anthropic](https://www.anthropic.com/engineering/code-execution-with-mcp)) |
| (1) Re-walks disk; 15.2 s for 629k | Re-walking supported; figure matches the project's own measurement (not external), with caveats | `docs/knowledge.md` section 2 records 629,186 entries, 15.2 s, 8 threads, collecting size and time as well as names, not elevated, cache state unknown, using the throwaway `spikes/layout` walker. It is not a names-only figure and not an rg/fd figure. Cursor sees rg over 15 s in large monorepos ([Cursor](https://cursor.com/blog/fast-regex-search)); but 1.3M files listed in 3.5 s on macOS ([22379](https://github.com/anthropics/claude-code/issues/22379)), so speed depends heavily on platform, cache and tool. Harnesses with resident indexes (Cursor, fff) do not re-walk for every query |
| (2) Broad listings flood context; truncation risk | Supported | 25k-token tool cap ([Anthropic](https://www.anthropic.com/engineering/writing-tools-for-agents)); 30k-character shell limit ([docs](https://code.claude.com/docs/en/tools-reference)); 50 and 100 result caps (SWE-agent, OpenHands). Nuance: paging is not automatically a fix, iterative paging lowered success ([SWE-agent](https://arxiv.org/html/2405.15793v3)) |
| (3) Stays in working directory because of slowness/breadth | Partly supported | Broad roots cause timeouts and cloud hydration ([24120](https://github.com/anthropics/claude-code/issues/24120), [15159](https://github.com/openai/codex/issues/15159)). But permissions and sandbox prompts are an additional reason ([permissions](https://code.claude.com/docs/en/permissions)), and agents do sometimes go outside |
| (4) No memory of change | Supported by absence | No reviewed agent tool offers changes-since; practice is re-reading, stale-read checks and worktrees. Nuance: mtime-sorted glob and `git status` give partial answers inside a repo |
| (5) Tools differ per OS | Supported | Claude Code tool set differs by OS; [S] shell mismatch reports on Windows; mamertofabian exposes different parameters per OS ([README](https://github.com/mamertofabian/mcp-everything-search)) |
| Want: counts/summaries first | Supported | SWE-agent summaries; Anthropic search-over-list; everything-mcp count_stats |
| Want: paging with cap | Supported with caveat | Anthropic guidance; caveat on iterative paging above |
| Want: aggregates as queries | Weakly supported | Exists in some wrappers; no usage data |
| Want: changed-since cursor | Design precedent, no agent-demand evidence | Watchman, EdenFS |
| Want: freshness statement | Supported | Cursor stresses freshness; Watchman `sync_timeout`/`is_fresh_instance` |
| Want: scoping to roots | Supported | Sandbox docs, filesystem server allow-list, Cowork folders |
| Want: exact glob/regex semantics | Supported | filesystem server tracker shows confusion over glob/name semantics; Cursor and grep-first agents rely on exact match |
| Want: ignore as query-time filter | Strongly supported | Glob and Grep differ on `.gitignore`; timeouts and silent emptiness from no-ignore walking ([16043](https://github.com/anthropics/claude-code/issues/16043)) |

### Inferences
- The account comes from one agent of the same model family as the researcher; it is a useful hypothesis list, not independent evidence.

### Gaps
- The 629,000-entry walk has unknown cache and Defender state; re-measure names-only with `rg --files` / `fd`, cold and warm, before using it to argue the cost to agents.

## 9. Concrete interface requirements (synthesis)

### Takeaway
The strongest opening is not "faster ripgrep" for one repo but a trustworthy, scoped, change-aware, machine-wide metadata service whose answers are small and self-describing. Everything in this section is the researcher's proposal derived from the evidence above.

### Cited Findings
- No new findings; see sections 1 to 8.

### Inferences
Requirements, roughly in priority order:
1. **Never ambiguous emptiness.** Every response carries status: complete | truncated | partial (with reasons: building, permission denied, excluded, volume not watched), indexed roots searched, environment (OS/WSL/container/remote).
2. **Summary first.** `total_matches` always; when above the cap, return counts by top directory and extension plus the newest N, with a suggested narrowing filter.
3. **Small default caps** (about 50 to 100 rows), a character/token budget option, stable opaque `cursor` for continuation, newest-first default, deterministic tie-break.
4. **Freshness:** `as_of`, change `cursor`, watcher lag, `--sync`.
5. **changes --since CURSOR** with explicit reset signalling and summarised output.
6. **Exact, documented matching:** glob, regex, substring and path terms as separate named modes; stated case rules per platform; `/` accepted everywhere; absolute paths or one declared base.
7. **Ignore rules at query time** (`--ignored=exclude|include|only`), with the same default on all surfaces and excluded counts reported ("412 more in ignored paths").
8. **Aggregates** as verbs (tree, count, size, top, projects, same-name), plus batch `exists/stat`.
9. **Scope:** per-root grants; current project by default; filtering before counting; no write verbs.
10. **Surfaces:** CLI (compact default, `--json`/NDJSON), local protocol, thin MCP server with few flat-schema tools, short skill/instructions file with examples. Exit codes that separate no-match from error.
11. **Errors that steer:** name the bad argument, give a corrected example, say what was searched.
12. **Robustness:** bounded query time with partial results, many concurrent clients without blocking (cf. everything-mcp freezing Everything), never hydrate cloud files, do not follow junctions/symlinks by default, escape hostile names.
13. **Zero-setup fallback** expectations: agents will keep using rg/glob unless the tool is discoverable and clearly better; the fff mixed benchmark suggests testing with real agents (tokens, time, task success) rather than assuming a speed win.

### Gaps
- None of these requirements has been validated with an agent evaluation; a small A/B harness (shell vs this tool on repo and machine-wide tasks) is the obvious next step.
- Search budget: Hacker News/Reddit, MCP registries, Roo, Turborepo/Bazel and remote/dev-container reachability remain under-researched.
