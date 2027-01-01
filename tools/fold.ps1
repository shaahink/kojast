<#
Joins the notes of the tasks into the shared documents, and writes the first lines of the
phase's pull request.

    pwsh tools/fold.ps1 [-Repo CHECKOUT] [-DryRun]   # the documents of that checkout
    pwsh tools/fold.ps1 -Lines [-DryRun]             # the first lines, on GitHub

Without -Lines it reads every tracker/<phase>/notes/*.md of the checkout and adds the rows under
"Changelog", "Decisions" and "Findings" to CHANGELOG.md, docs/decisions.md and
tracker/<phase>/findings.md. A row is known by its id (the form is in tools/notes-template.md) and
is added once. A line that is there is never changed, also when the notes say something else by
now. If one row cannot be read, nothing is written. The commit and its pull request are yours.

With -Lines it takes what landed from the notes, what is in work from the open pull requests, and
the rest from the last line of each kind in target/run/state.md (`land.ps1 -Say 'next: ...'`):
state, next, missed, owner (at most five points, with " | " between them). It replaces its own
lines only; the rest of the text of the pull request stays.
#>
param([switch]$Lines, [switch]$DryRun, [string]$Repo = (Split-Path $PSScriptRoot -Parent), [string]$Gh = 'gh')
. "$PSScriptRoot/land.ps1" -DryRun:$DryRun -Repo $Repo -Gh $Gh

$kinds = 'Added', 'Changed', 'Deprecated', 'Removed', 'Fixed', 'Security', 'Known'

# The lines of one section of notes that hold something, each with its number.
function Get-Section([string[]]$Text, [string]$Heading, [string]$Name) {
    $at = @(0..($Text.Count - 1) | Where-Object { $Text[$_] -match "^## $Heading\s*$" })
    if ($at.Count -ne 1) { Stop-With "$Name has the heading `"## $Heading`" $($at.Count) times, not once" }
    for ($i = $at[0] + 1; $i -lt $Text.Count -and $Text[$i] -notmatch '^## '; $i++) {
        if ($Text[$i] -match '^\s*((none|nothing)\.?)?\s*$|^\|[\s:|-]+\|\s*$|^\| *(Id|#) *\||^<!--.*-->\s*$') { continue }
        @{ line = $Text[$i].Trim(); where = "$Name, line $($i + 1)" }
    }
}

function Get-Notes {
    $folder = "$Repo/tracker/$Phase/notes"
    if (Test-Path -LiteralPath $folder) { Get-ChildItem -LiteralPath $folder -Filter *.md | Sort-Object Name }
}

function Read-Rows([string]$File) {
    $task = [IO.Path]::GetFileNameWithoutExtension($File)
    $name = Split-Path $File -Leaf
    $text = @(Get-Content -LiteralPath $File)
    $id = [regex]::Escape($task) + '-\d+'
    foreach ($row in Get-Section $text 'Changelog' $name) {
        if ($row.line -cnotmatch "^- (L-$id), ($($kinds -join '|')): (\S.*)$" -or $row.line -match '<!--') {
            Stop-With "$($row.where): not of the form `"- L-$task-1, Fixed: text`" on one line"
        }
        $words = $Matches[3].Substring(0, 1).ToUpperInvariant() + $Matches[3].Substring(1)
        @{ to = 'log'; id = $Matches[1]; kind = $Matches[2]; line = "- $words <!-- $($Matches[1]) -->"; where = $row.where }
    }
    foreach ($table in @('Decisions', 'K', 6), @('Findings', 'X', 4)) {
        foreach ($row in Get-Section $text $table[0] $name) {
            $cells = [regex]::Matches($row.line, '(?<!\\)\|').Count - 1
            if ($row.line -cnotmatch "^\| *($($table[1])-$id) *\|.*\|$" -or $cells -ne $table[2]) {
                Stop-With "$($row.where): not a row `"| $($table[1])-$task-1 | ... |`" of $($table[2]) cells"
            }
            @{ to = $table[0]; id = $Matches[1]; line = $row.line; where = $row.where; cells = $cells }
        }
    }
    $bugs = @(Get-Section $text 'Bugs for GitHub' $name).Count
    if ($bugs) { Write-Host "${name}: $bugs lines under `"Bugs for GitHub`", which are filed by hand" }
}

# The ids of a line of a document: the first id at each place where the fold writes one, which is
# the first cell of a table and every mark in a line of the changelog, as a person may have joined two.
# What was put around it since, as emphasis, a link or words, does not matter. A second id counts if
# the two are said to be one, as "K171 = K-T9-1". An id at another place only cites the row.
function Get-RowId([string]$Line, [string]$To) {
    $places = if ($To -eq 'log') { [regex]::Matches($Line, '<!--(.*?)-->') | ForEach-Object { $_.Groups[1].Value } }
    elseif ($Line -match '^\s*\|((?:\\.|[^|\\])*)') { $Matches[1] }
    $id = '(?<![\w-])([KX]\d+|[KXL]-[\w-]*\d)(?![\w-])'
    foreach ($place in $places) {
        if ($place -replace '<[^>]*>|[*_`~\[\]\\]', ' ' -match "$id(?:\s*=\s*$id)?") { $Matches[1]; $Matches[2] }
    }
}

# Puts lines after the one at $At, each with its line ending. No byte of an old line changes.
function Add-After([Collections.Generic.List[string]]$Text, [int]$At, [string[]]$New) {
    $isLast = $Text[$At] -notmatch '\r?\n$'
    $end = -not $isLast ? $Matches[0] : ($At -gt 0 -and $Text[$At - 1].EndsWith("`r`n") ? "`r`n" : "`n")
    $lines = [string[]]@($New | ForEach-Object { "$_$end" })
    if ($isLast) { # The file ends without a line ending, and still does.
        $Text[$At] += $end
        $lines[-1] = $New[-1]
    }
    $Text.InsertRange($At + 1, $lines)
}

function Add-TableRow([Collections.Generic.List[string]]$Text, $Row, [string]$Name) {
    $last = $Text.FindLastIndex({ param($line) $line.Trim().StartsWith('|') })
    if ($last -lt 0 -or [regex]::Matches($Text[$last], '(?<!\\)\|').Count - 1 -ne $Row.cells) {
        Stop-With "the last table of $Name does not have $($Row.cells) columns"
    }
    Add-After $Text $last $Row.line
}

# Below "### <kind>" of the phase's unreleased section; both are made if they are missing.
function Add-LogRow([Collections.Generic.List[string]]$Text, $Row) {
    $word = ('zero one two three four five six seven eight nine ten' -split ' ')[[int]($Phase -replace '\D')]
    $first = $Text.FindIndex({ param($line) $line.StartsWith('## ') })
    if ($first -lt 1) { Stop-With 'CHANGELOG.md has no section below its title' }
    if ($Text[$first] -notmatch "^## \[?Unreleased\]?(: phase $word\b.*)?\s*$") {
        Add-After $Text ($first - 1) "## Unreleased: phase $word", ''
    }
    $end = $Text.FindIndex($first + 1, { param($line) $line.StartsWith('## ') })
    if ($end -lt 0) { $end = $Text.Count }
    $at = $Text.FindIndex($first, $end - $first, { param($line) $line.TrimEnd() -ceq "### $($Row.kind)" })
    $new = @($Row.line)
    if ($at -lt 0) {
        # Before the first kind that comes later in the order.
        $later = $kinds | Select-Object -Skip ($kinds.IndexOf($Row.kind) + 1) | ForEach-Object { "### $_" }
        $before = $Text.FindIndex($first, $end - $first, { param($line) $line.TrimEnd() -cin $later })
        if ($before -gt 0) { Add-After $Text ($before - 1) "### $($Row.kind)", '', $Row.line, ''; return }
        $new = '', "### $($Row.kind)", '', $Row.line
    } else {
        $next = $at + 1
        while ($next -lt $end -and -not $Text[$next].StartsWith('### ')) { $next++ }
        $end = $next
    }
    while (-not $Text[$end - 1].Trim()) { $end-- }
    if ($end - 1 -eq $at) { $new = '', $Row.line }
    Add-After $Text ($end - 1) $new
}

function Invoke-Fold {
    $paths = @{ log = 'CHANGELOG.md'; Decisions = 'docs/decisions.md'; Findings = "tracker/$Phase/findings.md" }
    # Strict, so that a byte that is no UTF-8 stops the fold; a byte order mark stays in the first line.
    $utf8 = [Text.UTF8Encoding]::new($false, $true)
    $texts = @{}; $known = @{}
    foreach ($to in $paths.Keys) {
        $raw = $utf8.GetString([IO.File]::ReadAllBytes("$Repo/$($paths[$to])"))
        $texts[$to] = [Collections.Generic.List[string]]@([regex]::Matches($raw, '[^\n]*\n|[^\n]+$').Value)
        $known[$to] = @($texts[$to] | ForEach-Object { Get-RowId $_ $to })
    }
    $seen = @{}; $added = @()
    foreach ($row in Get-Notes | ForEach-Object { Read-Rows $_.FullName }) {
        if ($seen[$row.id]) { Stop-With "$($row.where): the id $($row.id) is used twice" }
        $seen[$row.id] = $true
        if ($row.id -in $known[$row.to]) { continue }
        if ($row.to -eq 'log') { Add-LogRow $texts.log $row } else { Add-TableRow $texts[$row.to] $row $paths[$row.to] }
        $added += $row
    }
    if ($added -and (Find-NameRule ($added.line -join "`n"))) {
        # Which one, by its place and id; the name itself is not shown.
        $bad = @($added | ForEach-Object { if ($rule = Find-NameRule $_.line) { "$($_.where), $($_.id): $rule" } })
        Stop-With "not passed by the search for the list of names, so nothing is written: $($bad -join '; ')"
    }
    foreach ($to in $added.to | Sort-Object -Unique) {
        $new = @($added | Where-Object to -EQ $to).id -join ', '
        Invoke-Change "add to $($paths[$to]): $new" {
            [IO.File]::WriteAllBytes("$Repo/$($paths[$to])", $utf8.GetBytes(-join $texts[$to]))
        }
    }
    "$($added.Count) rows added, $($seen.Count - $added.Count) were there"
}

function Write-FirstLines {
    $request = Get-Request $Phase 'main'
    if (-not $request) { Stop-With "$Phase has no pull request into main" }
    $said = @{ state = 'running'; next = 'not said'; missed = 'not measured since the start'; owner = 'nothing' }
    if (Test-Path -LiteralPath "$Main/target/run/state.md") {
        foreach ($line in Get-Content -LiteralPath "$Main/target/run/state.md") {
            if ($line -match '^(?:\S+ )?(state|next|missed|owner): (.+)$') { $said[$Matches[1]] = $Matches[2].Trim() }
        }
    }
    $points = @($said.owner -split ' \| ')
    if ($points.Count -gt 5) { Stop-With 'more than five points for the owner' }
    $landed = @(foreach ($file in Get-Notes) {
            Read-Block (Get-Content -LiteralPath $file.FullName) $file.Name
        })
    $issues = @($landed.issues | Where-Object { $_ } | Sort-Object { [int]$_ } -Unique)
    $merged = foreach ($block in $landed) { $block.task + ($block.issues ? " (#$($block.issues -join ', #'))" : '') }
    $open = Invoke-Gh pr list --state open --base $Phase --limit 100 --json 'number,headRefName,isCrossRepository' | ConvertFrom-Json |
        Where-Object { -not $_.isCrossRepository -and $_.headRefName -match '^task/' } |
        ForEach-Object { "$($_.headRefName.Substring(5).ToUpperInvariant()) (pull request #$($_.number))" }
    $head = Invoke-Git $Main rev-parse --short "refs/remotes/origin/$Phase"
    $start = Invoke-Git $Main merge-base refs/remotes/origin/main "refs/remotes/origin/$Phase"
    $first, $last = '<!-- first lines, by tools/fold.ps1 -->', '<!-- end of the first lines -->'
    $new = @(
        $first
        "State: $($said.state). Start $($start.Substring(0, 7)), head $head, $($landed.Count) landings."
        "Merged: $($merged ? $merged -join ' · ' : 'nothing yet')"
        "In work: $($open ? $open -join ' · ' : 'nothing'). Next: $($said.next)"
        "Missed musts: $($said.missed)"
        "For the owner: $($points -join "`n- ")"
        if ($issues) { ''; "Closes #$($issues -join ', closes #')" }
        $last
    ) -join "`n"
    $old = "$($request.body)" -replace '\r'
    $from, $to = $old.IndexOf($first), $old.IndexOf($last)
    if (($from -lt 0) -ne ($to -lt 0) -or $to -lt $from) { Stop-With 'the marks of the first lines are damaged in the pull request' }
    # Written by hand the first time, they are the lines up to the first empty one.
    $rest = if ($from -ge 0) { $old.Remove($from, $to + $last.Length - $from) } else { $old -replace '^State: [^\n]*(\n[^\n]+)*' }
    $body = "$new`n`n$($rest.Trim())".Trim()
    Assert-Text $body 'the text of the pull request'
    if ($DryRun) { $new }
    Invoke-Change "write the first lines of pull request $($request.number)" { Invoke-Gh pr edit $request.number --body $body }
}

Invoke-Guarded {
    $script:Repo = (Resolve-Path -LiteralPath $Repo).Path
    $script:Main = Get-MainCheckout $Repo
    $script:Phase = Get-PhaseBranch $Repo
    if ($Lines) { Write-FirstLines } else { Invoke-Fold }
}
