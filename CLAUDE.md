# Kojast

An open-source, cross-platform instant filename search tool modelled on voidtools Everything. Early stage: a command-line tool and library in `crates/kojast` (walk, live changes on Linux and Windows, an engine other programs can ask) on a core without I/O in `crates/kojast-core` (the compact index, search and the live rules) with its checks in `xtask`, and a desktop window over the engine in `desktop/` (a workspace of its own, outside the gate; `desktop/README.md`), beside the research, the benchmarks, throwaway prototypes in `spikes/`, and the documents. Since phase three (task W26b) the engine answers from the compact index.

- **Branches:** `main` is the owner's and only the owner merges into it. Work lands on the phase branch named in `TRACKER.md`. The repository is public: nothing from the owner's disk (file names, paths under the home folder) goes into a tracked file.

**What to read, in this order:**

1. `TRACKER.md`: the state, what is decided for this phase, the rules for every task, the task table.
2. Your task in the phase's plan, which `TRACKER.md` names, and the findings it names.
3. What the task's own "Read" line says. Not the rest of `docs/` or `reports/`.

**The documents say what is built**, not what is proposed:

- `docs/architecture.md`: what is built, and what is not. `docs/decisions.md`: what is decided, by whom and why; every new decision gets a row there, by the fold: a task writes its rows into its own notes file, `tracker/<phase>/notes/<task>.md`, and touches no shared file of records. `docs/matches.md`: what "the index matches the disk" means. `docs/engineering.md`: the code rules and the glossary. `docs/verification.md`: the checks and how to run them. `reports/README.md`: which report still holds.
- The run edits them to keep them true, in the pull request of the task that changes the code; the owner approves by merging the phase (decision 10 in `TRACKER.md`).
- After each research or build step, add what was learned to its one home, marked as measured, code, claimed or estimate. Results: records, and `bench/RESULTS.md` made from them, through `tools/measure.ps1`. What the systems do: `docs/platform-facts.md`, with a fact test. Lessons: `docs/lessons.md`, with their source. Correct wrong entries in place.

**Warnings:**

- `private/` holds owner-only notes and is never committed. Do not copy its contents into tracked files.
- `bench/` has the scripts used to measure other tools; reuse them to measure this one against the same file tree (Docker volume `ifs-corpus`; the `ifs-` prefix is from the folder's old name).
- Raw-volume benchmarks on Windows need admin and `sudo` is disabled: put all elevated steps in one script and warn before the UAC prompt.
- Several studied tools are GPL (anything, FSearch, Kerything). Use their ideas, never their code.
- Code under `spikes/` is throwaway and exempt from the lint rules. Nothing is copied from it wholesale. Since 2026-12-29 (the owner's decision 2 in `tracker/phase-3.md`) the compact index of `spikes/live-index` is ported test-first: file by file, each function with its test, under the product's lints.
