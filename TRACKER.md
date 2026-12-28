# Kojast tracker

The working list for the current phase. A session starts here, takes the first task that is `todo` and not blocked, and updates this file before it stops.

**Phase: week one, the walking skeleton.** Done by hand in interactive sessions, not by Conductor. Source: `reports/Cold review 2026-12-28.md`, "The first two weeks".

**Goal of the phase:** a small `kojast` that indexes a folder tree, searches it, follows live changes on Linux and Windows without admin, and is proven against an outside oracle. It replaces nothing in the design yet; it exists to find out whether the design fits real file systems.

## Read before starting

1. `CLAUDE.md`
2. `docs/architecture.md` section 0 only (scope and open faults)
3. The task's own "Read" line below. Do not read the rest of `docs/` or `reports/` unless a task says so.

## Rules for every task

- **Work on branch `week-1`.** One task, one commit. Never commit to `main`; the owner merges.
- **Test first, seen red.** The acceptance check is written and shown failing before the code that makes it pass. Paste both outputs under the task's Evidence.
- **No silent loss.** Every I/O error is counted and reported. No `.ok()`, `unwrap_or_default()` or `let _ =` on an I/O result.
- **No elevation.** If a task needs admin, stop and mark it `blocked: owner`.
- **Stay inside the fixture root.** Tests create and change files only under a temporary folder they made.
- **Do not grow code from `spikes/`.** Do not open the source of GPL tools (anything, Anything, FSearch, Kerything).
- **Dependencies allowed without asking:** `serde`, `serde_json`, `rustix`, `windows-sys`. Anything else is `blocked: owner`.
- **A platform behaviour the code relies on gets a small test that asserts it** on the real system ("fact test"). No fact test, no reliance.
- **Keep raw output.** Measurements go to `bench/results/raw/` as the program printed them, with the command, run count and machine state.
- **Do not edit `docs/`** except to add measured results to `docs/knowledge.md`. Design changes are proposed under Notes here.
- **Stop and ask** when a fact test contradicts the design, a check is red three times for the same reason, or a task has taken twice the effort expected.

## Running on both systems

- **Windows:** natively, from the repository root.
- **Linux:** in Docker, image `ifs-bench:tools` (has Rust). Mount the repository read-only and build into the `ifs-build` volume:
  `docker run --rm -v "C:/Code/kojast:/src:ro" -v ifs-build:/build -e CARGO_TARGET_DIR=/build/kojast-target ifs-bench:tools bash -c "cd /src && cargo test"`
  From Git Bash, prefix with `MSYS_NO_PATHCONV=1`.
- **Trap:** file-change events do not arrive reliably for folders mounted from Windows. Linux fixture trees must live inside the container, under `/tmp`.
- **Trap:** the two toolchains differ (Windows had cargo 1.94, the Docker image 1.101 on 2026-12-28). W2 adds a `rust-toolchain.toml` so both build with the same version.

## Tasks

Status is one of `todo`, `doing`, `done`, `blocked: <who or what>`.

### W1. Define "matches the disk"
- **Status:** todo. Owner gate: the owner approves the page before W3.
- **Read:** cold review section 6, first paragraph; `docs/verification.md` section 2.4.
- **Do:** write `docs/matches.md`, one page. For a root that is live with no pending changes, state exactly what must be equal between the index and the disk: which fields; time resolution; whether folder times count; files open for writing; hard-link siblings; links and junctions; what "no pending changes" means and how a test knows it.
- **Done when:** the page exists and the owner has written "approved" with a date under Evidence.
- **Evidence:**

### W2. Walker, naive index, one-shot search
- **Status:** todo
- **Read:** `docs/architecture.md` section 3 ("What a user is shown") and section 6 rules 1 to 3.
- **Do:** one crate, `crates/kojast`, a library and a binary. A parallel walk that counts every refused folder and every failed entry. A naive index: a sorted map from path to kind, size and modified time. `kojast index --root DIR` walks and saves the index to a file. `kojast search QUERY [--json]` loads that file and searches by case-insensitive substring of the name, so a search does not pay for a walk. `--sort size` lists largest first. The answer states its status: complete, or partial with the refused folders listed, and how old the index is.
- **Done when:** `cargo test -p kojast` passes on Windows and Linux, including: a fixture tree built by the test is returned exactly; a folder made unreadable is reported as refused and the answer says partial; a name that is not valid Unicode survives a round trip on Linux.
- **Evidence:**

### W3. Outside oracle and three-way compare
- **Status:** todo. Needs W1 approved.
- **Read:** cold review section 6, the table row "Real file system".
- **Do:** `cargo xtask compare ROOT` compares three things: the tree the test driver knows it created; a listing by the system's own tool (`find` on Linux, `cmd /c dir /s /b /a` on Windows); a dump of the index. It never uses Kojast's own walker as the truth. A disagreement between driver and OS tool is reported as a test or platform surprise; only a disagreement with the index is a product fault.
- **Done when:** compare exits 0 on a clean fixture on both systems, and exits non-zero when built with a deliberate fault that drops every hundredth entry. Both outputs pasted.
- **Evidence:**

### W4. Live changes from real feeds
- **Status:** todo. Needs W3.
- **Read:** `docs/architecture.md` section 6 and the first open fault in section 0; cold review finding 2.
- **Do:** `kojast watch --root DIR` keeps the naive index current from inotify on Linux and `ReadDirectoryChangesW` on Windows. Start watching before scanning. Give each folder listing a point in the feed, so a listing loses to any later event for that folder. Add a sync marker so a test can know all earlier changes have arrived. `cargo xtask churn --seed N --ops 200` applies seeded creates, deletes, renames, moves and folder renames while watching, waits for the marker, then runs the three-way compare.
- **Done when:** churn ends with zero differences for ten different seeds on both systems, in under a minute each, and goes red with a deliberate fault that ignores one event in fifty. Record the raw bytes of one feed session per system under `tests/golden/`.
- **Evidence:**

### W5. Fact tests
- **Status:** todo. Grows alongside W4.
- **Do:** one small test per platform behaviour W2 to W4 rely on. Start with: a recursive Windows watch reports names under a folder the user cannot list; a Linux rename arrives as a paired event; what each feed reports when its buffer overflows.
- **Done when:** every behaviour named in a code comment as relied upon has a fact test, and they pass on the real systems.
- **Evidence:**

### W6. Measurements to repeat
- **Status:** todo. Second part `blocked: owner` (needs a standard Windows account, which needs admin to create).
- **Do:** (a) walk the whole system drive without admin five times with the W2 walker; record time, entries, refused folders, with machine state. (b) Under a true standard account, test whether catch-up from the unprivileged change-journal call works and compare with a fresh walk.
- **Done when:** raw outputs are in `bench/results/raw/`, and `docs/knowledge.md` section 5d is corrected with run counts and spread.
- **Evidence:**

### W7. Continuous integration
- **Status:** `blocked: owner`. Needs a GitHub repository and a decision on public or private.
- **Do:** on each push: format, lints, tests and one churn seed on Linux and Windows; compile and walk only on macOS.
- **Done when:** a push to `week-1` shows all three green, and a deliberately broken commit shows red.
- **Evidence:**

### W9. Baseline: Everything's real query time
- **Status:** todo. The Everything SDK download is `blocked: owner` until approved; no admin needed.
- **Why:** we have never measured Everything's own search time. The only figure is a whole `es.exe` run, 80 to 100 ms, most of it process start. Without the real number, "as fast as Everything" cannot be checked and slowness would be found late.
- **Do:** from one long-lived process, send the standard queries to the installed Everything over its IPC in a loop; ten runs each; record time to first results and to full count. Same queries, sorted by name and by size.
- **Done when:** raw output is in `bench/results/raw/` and the figures are in `docs/knowledge.md` as the numbers to match.
- **Evidence:**

### W8. Daily use
- **Status:** todo, owner. Starts when W2 is done.
- **Do:** the owner uses `kojast search` on the code folder each day and notes every miss, wrong answer or annoyance under Notes.
- **Done when:** five days of notes exist.

## Owner's requirements to carry forward

Stated by the owner on 2026-12-28. Week one does not deliver these; later phases must.

- **No late surprise on speed.** Week one's naive index is a correctness skeleton and will be slow; do not judge the product by it. The moment the compact index replaces it, compare with Everything on the same tree and the same queries (W9 gives the baseline), for search time and for how it feels while typing. If Kojast is clearly slower and the cause is the design, stop and rethink before building further. Known and accepted: without admin, the first index on Windows is slower than Everything's, which uses a privileged service.
- **Reports are a strength to keep.** Largest files come free from the size order and stay in version one. Largest folders and folder totals are the first addition after the skeleton, measured before the index format is fixed.
- **Git and common conventions**, always as a query-time view that counts what it hides, never by leaving entries out of the index:
  - developers: `.gitignore` and the `.ignore` files used by `fd` and `ripgrep`; knowing where repositories are; "this project" as a scope.
  - everyone: hidden and system attributes on Windows, dot-files on Unix, cache folders marked with `CACHEDIR.TAG`, OS clutter such as `Thumbs.db` and `.DS_Store`, package caches and temp folders.
  - a default view of "my files" for ordinary users and "everything" one switch away.

## End of phase

Week one is complete when W1 to W5 are `done` and W6(a) is recorded. Then the owner decides whether to go on to week two (agent test, measured delta and merge, the first deliberate-breakage suite), using the stop rules in the cold review.

## Notes and handoff

Each session appends here: date, what was done, what is half-done, anything surprising, any proposed design change.

- 2026-12-28: the cold review cut `aggregate` from version one; the owner wants size reports kept. Largest files are in W2; folder totals follow the skeleton.
- 2026-12-28: tracker created. No task started. Repository has one commit on `main`; branch `week-1` does not exist yet.
