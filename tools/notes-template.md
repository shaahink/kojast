```
task:     W30a
status:   done | stopped at green, the rest is W30a-2 | blocked: <why>
gated:    <the last commit that changes code>   red: <commit>, hosted run <id>, red in <tests>
gate:     windows GREEN <log>, linux GREEN <log>
lines:    product +N -M (expected E); tests +N; worked H:MM from the first build place
closes:   #37, #38 | none
differs:  none | <one line each>
```

<What was done, and the commands that show it. This file is `tracker/<phase>/notes/<task>.md`, forty lines at most. `tools/land.ps1` reads the block, `tools/fold.ps1` the four sections: one line for each row, with an id of its own, or the word none. A row that was folded is not folded again.>

## Changelog

- L-W30a-1, Fixed: <for a user; or Added, Changed, Deprecated, Removed, Security, Known>

## Decisions

| K-W30a-1 | <date>, by the run; rule: <honest, simpler or faster> | <decision> | <reason> | <rejected> | <detail> |

## Findings

| X-W30a-1 | W30a | <finding> | <the task that takes it, "left: why", or "next phase"> |

## Bugs for GitHub

none
