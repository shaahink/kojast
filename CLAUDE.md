# Kojast

An open-source, cross-platform instant filename search tool modelled on voidtools Everything. Design stage: no product code yet, only research, benchmarks, a throwaway layout prototype in `spikes/`, and the design documents.

- **Start from `TRACKER.md`.** It lists the current tasks, the rules for doing them, and what to read for each.
- Version one scope and the open design faults are in `docs/architecture.md` section 0; read that first. An independent critique is in `reports/Cold review 2026-12-28.md`.
- `private/` holds owner-only notes and is never committed. Do not copy its contents into tracked files.
- Read `docs/knowledge.md` before any design or code work. It holds every measured result and lesson so far.
- Read the relevant part of `docs/architecture.md` before writing code, and follow `docs/engineering.md` and `docs/verification.md`. All three are proposals until the owner confirms them.
- After each research or build step, add what was learned to `docs/knowledge.md`, marked as measured, code, claimed or estimate. Correct wrong entries in place.
- `bench/` has the scripts used to measure other tools; reuse them to measure this one against the same file tree (Docker volume `ifs-corpus`; the `ifs-` prefix is from the folder's old name).
- Raw-volume benchmarks on Windows need admin and `sudo` is disabled: put all elevated steps in one script and warn before the UAC prompt.
- Several studied tools are GPL (anything, FSearch, Kerything). Use their ideas, never their code.
- Code under `spikes/` is throwaway and exempt from the lint rules. Do not grow product code from it; rebuild it properly in `crates/`.
