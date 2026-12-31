# Phase four: the findings, and where each one goes

A worker's finding is `X-<task>-N`, written in its notes file `tracker/phase-4/notes/<task>.md` and folded in here. Plain numbers, from X100, are the orchestrator's (R5). Functional bugs are GitHub issues and not rows here (K160). The findings of phase three are in `tracker/phase-3/findings.md`; what is still open of them is placed in `carried.md`.

A finding is closed by its task's notes, or stays here with its reason. None is dropped silently. Outcome is one of: the task that takes it; `left: <why>`; `next phase`.

| # | Found by | Finding | Outcome |
|---|---|---|---|
| X100 | the opening, in the log of the run | The hosted run 52780383250 (2026-12-30, started by hand on `phase-3` at `e3d55a8`) was red on Linux in the step "The gate, full" and had no line anywhere. One step of the gate failed, "churn, faulted": the fault was caught for 3 of 10 seeds (3, 5 and 9) where 5 are wanted. Every other step passed, the plain churn for all ten seeds among them. The job for Windows was green. It is the known check that is red by chance (X55); 3 is as low as the lowest round written down there | T3 |
| X101 | the opening | `carried.md`, table 3, list (c) "Not sure whether bugs", says that points 15 and 16 are recorded here. Their text was not found: the three lists of 2026-12-30 are cited by number in the plan and in `carried.md`, also in the earlier drafts of both, and are themselves in no file of the repository, in no commit searched and in no issue. So what the two points say is not known here | open: whoever has the list writes the two points into this row. No task, as `carried.md` has it |
