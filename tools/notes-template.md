```
task:     W30a
status:   done | stopped at green, the rest is W30a-2 | blocked: <why>
gated:    <the last commit that changes code>   red: <commit>, hosted run <id>, red in <tests>
gate:     windows GREEN <log>, linux GREEN <log> | hosted full gate, run <id>: windows GREEN, linux GREEN | none owed: <why>
lines:    product +N -M (expected E); tests +N; worked H:MM from the first build place
closes:   #37, #38 | none
differs:  none | <one line each>
```

<What was done, and the commands that show it. This file is `tracker/<phase>/notes/<task>.md`, forty lines at most. `tools/land.ps1` reads the block and lands only the status `done` with a gate in one of its three forms; earlier red runs may follow as `; before it <what>`. `none owed` is for a task that changed documents and `tools/` alone, without `gate.ps1` and `measure.ps1`. After the gated commit only this file may change. The title of every commit begins with the task's id, `W30a: ` or, for tests, `W30a, red: `; any other is not landed. A file named here as `target/<name>` in backticks is kept when the task lands. `tools/fold.ps1` reads the four sections: one line for each row, with an id of its own, or the word none. A row that was folded is not folded again.>

## Changelog

- L-W30a-1, Fixed: <for a user; or Added, Changed, Deprecated, Removed, Security, Known>

## Decisions

| K-W30a-1 | <date>, by the run; rule: <honest, simpler or faster> | <decision> | <reason> | <rejected> | <detail> |

## Findings

| X-W30a-1 | W30a | <finding> | <the task that takes it, "left: why", or "next phase"> |

## Bugs for GitHub

none
