<#
The tests of land.ps1, red.ps1 and fold.ps1.

    pwsh tools/landing-tests.ps1 [-Only <part of a name>] [-Part 1 -Of 4]

-Part takes every fourth test, from the first on: .github/workflows/tools.yml runs the parts beside
each other.

Every test makes a repository of its own below a temporary folder: a bare "origin", a clone in
place of the main checkout and a checkout of the task T9. `gh` and `docker` are stand-ins that
write down what they were asked. Nothing here reaches GitHub, Docker or this repository.
Exit code: 0 if all are green, else 1.
#>
param([string]$Only = '', [int]$Part = 1, [ValidateRange(1, 99)] [int]$Of = 1)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$top = Join-Path ([IO.Path]::GetTempPath()) "kojast-landing-tests-$PID"
$notesPath = 'tracker/phase-4/notes/T9.md'

# The stand-in for gh. It answers from state.json beside it, reads the head of a branch from the
# bare repository, and merges there as GitHub would.
$fakeGh = @'
$all = $args
Add-Content -LiteralPath "$PSScriptRoot/calls.log" (($all -join ' ') -replace '\r?\n', ' // ')
# A test names in the file "fail" what fails now.
if ((Test-Path "$PSScriptRoot/fail") -and ($all -join ' ') -match (Get-Content "$PSScriptRoot/fail")) { 'made to fail'; exit 1 }
Add-Content -LiteralPath "$PSScriptRoot/done.log" (($all -join ' ') -replace '\r?\n', ' // ')
$s = Get-Content -Raw -LiteralPath "$PSScriptRoot/state.json" | ConvertFrom-Json
# The comments on an issue or a pull request, from what was posted.
function Comments($about) {
    @(Get-Content "$PSScriptRoot/done.log" | Where-Object { $_ -like "$about *" } | ForEach-Object { @{ body = $_ } })
}
function Option($name) { $i = [array]::IndexOf($all, $name); if ($i -ge 0) { $all[$i + 1] } }
function Head($branch) { git -C $s.origin rev-parse --verify -q "refs/heads/$branch" }
function Json($what) { ConvertTo-Json -Depth 9 -Compress -InputObject $what }
$request = @{ number = 5; title = $s.title; baseRefName = $s.base; isDraft = $true; isCrossRepository = $s.fork
    headRefName = 'task/t9'; headRefOid = Head 'task/t9'; state = 'OPEN'; statusCheckRollup = @($s.rollup) }
switch ("$($all[0]) $($all[1])") {
    'pr list' {
        if ((Option '--state') -eq 'merged') {
            $request.mergeCommit = @{ oid = "$(if (Test-Path "$PSScriptRoot/merged") { Get-Content "$PSScriptRoot/merged" })" }
            Json @($request | Where-Object { $_.mergeCommit.oid })
        } elseif (Test-Path "$PSScriptRoot/merged") { Json @(@{ number = 7; isCrossRepository = $false; body = $s.body } | Where-Object { $s.phasePr -and (Option '--base') -eq 'main' }) }
        elseif ((Option '--base') -eq 'main') {
            Json @(@{ number = 7; isCrossRepository = $false; body = $s.body } | Where-Object { $s.phasePr })
        } else { Json (@($request | Where-Object { $s.pr }) + @($s.others | Where-Object { $_ -and -not (Option '--head') })) }
    }
    'issue view' {
        $labels = @(Get-Content "$PSScriptRoot/done.log" | Where-Object { $_ -like "issue edit $($all[2]) *" } | ForEach-Object { @{ name = 'fixed: awaits merge' } })
        Json @{ comments = Comments "issue comment $($all[2])"; labels = $labels }
    }
    'pr view' {
        if ($all[2] -eq '7') { Json @{ comments = Comments 'pr comment 7' }; break }
        # While it lands, nobody else can take the lock.
        try { [IO.File]::Open($s.lock, 'Open', 'ReadWrite', 'ReadWrite').Dispose(); Set-Content "$PSScriptRoot/unlocked" '' } catch { }
        if (Test-Path "$PSScriptRoot/merged") {
            $request.state = 'MERGED'; $request.mergeCommit = @{ oid = "$(Get-Content "$PSScriptRoot/merged")" }
        }
        Json $request
    }
    'pr create' { $s.pr = $true; Json $s | Set-Content "$PSScriptRoot/state.json" }
    'pr edit' { $s.body = Option '--body'; Json $s | Set-Content "$PSScriptRoot/state.json" }
    'pr merge' {
        $head = Head 'task/t9'
        if ((Option '--match-head-commit') -ne $head) { 'the head is another'; exit 1 }
        $new = git -C $s.origin -c user.name=t -c user.email=t@t commit-tree "$head^{tree}" -p (Head $s.base) -m (Option '--subject')
        git -C $s.origin update-ref "refs/heads/$($s.base)" $new
        git -C $s.origin update-ref -d refs/heads/task/t9
        Set-Content "$PSScriptRoot/merged" $new
    }
    'workflow run' { $s.started = $true; Json $s | Set-Content "$PSScriptRoot/state.json" }
    'run list' {
        $sha = if ($s.staleHead) { '0' * 40 } else { Head 'task/t9' }
        if ((Option '--event') -eq 'pull_request') { Json @(@{ databaseId = 100; headSha = $sha }) }
        else { Json @(@{ databaseId = 200; headSha = $sha } | Where-Object { $s.started }) }
    }
    'run view' {
        if ($all -contains '--log-failed') { "linux`tThe gate, quick`t2026 test live::a_red_one ... FAILED"; break }
        if ($all[2] -eq '12') { Json $s.named; break } # The run that a gate line names.
        $isFull = $all[2] -eq '200'
        $run = $isFull ? $s.full : $s.quick
        Json @{ headSha = Head 'task/t9'; event = $isFull ? 'workflow_dispatch' : 'pull_request'
            status = $run.status; conclusion = $run.conclusion; jobs = @($run.jobs) }
    }
}
exit 0
'@

function Job($name, $conclusion = 'success') {
    @{ name = $name; conclusion = $conclusion; steps = @(@{ name = 'The gate'; conclusion = $conclusion }) }
}
function Run($jobs, $conclusion = 'success') { @{ status = 'completed'; conclusion = $conclusion; jobs = @($jobs) } }
function Check($name, $conclusion = 'SUCCESS', $started = '2026-12-31T00:00:00Z', $status = 'COMPLETED', $workflow = 'ci') {
    @{ __typename = 'CheckRun'; workflowName = $workflow; name = $name; status = $status; conclusion = $conclusion; startedAt = $started }
}
function Run-FullGate($windows = 'success', $names = @('full-gate, ubuntu-26.04', 'full-gate, windows-2025')) {
    Run @((Job $names[0]), (Job $names[1] $windows)) $windows
}

function Git-At {
    $folder, $rest = $args
    $out = & git -C $folder @rest 2>&1
    if ($LASTEXITCODE -ne 0) { throw "git $rest : $out" }
    $out | Where-Object { $_ -isnot [Management.Automation.ErrorRecord] }
}
function Put($path, $text) {
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    [IO.File]::WriteAllText($path, ($text -replace "`r", '') + "`n")
}
function Commit($folder, $message) { Git-At $folder add -A; Git-At $folder commit -q -m $message; Git-At $folder rev-parse HEAD }

function Notes($gated, $closes = '#37, #38', $changelog = '- L-T9-1, Fixed: A thing works.') {
    @"
``````
task:     T9
status:   done
gated:    $gated   red: abc, hosted run 1, red in a test
gate:     windows GREEN a.log, linux GREEN b.log
lines:    product +1 -1 (expected 2); tests +1; worked 0:10
closes:   $closes
differs:  none
``````

## Changelog

$changelog

## Decisions

| K-T9-1 | 2026-12-31, by the run | One | Two | Three | Four |

## Findings

| X-T9-1 | T9 | A finding | left: a reason |

## Bugs for GitHub

none
"@
}

# A copy of the first world, which is made once: that takes thirty commands of git. Only the
# paths in git's own files are of the copy.
function New-World {
    $script:count++
    if (-not $script:first) { $script:first = New-FirstWorld }
    $w = @{ gated = $script:first.gated }
    $from, $to = "$top/first", "$top/$script:count"
    Copy-Item -Recurse -Force -LiteralPath $from $to
    foreach ($file in "$to/main/.git/config", "$to/main/.git/worktrees/t9/gitdir", "$to/main/.claude/worktrees/t9/.git") {
        (Get-Item -Force -LiteralPath $file).Attributes = 'Normal' # git hides the last of the three.
        [IO.File]::WriteAllText($file, [IO.File]::ReadAllText($file).Replace(($from -replace '\\', '/'), ($to -replace '\\', '/')))
    }
    Set-Places $w $to
    $named = Run-FullGate
    $named.headSha = $w.gated; $named.workflowName = 'ci'; $named.event = 'workflow_dispatch'
    $w.state = @{ named = $named; origin = $w.origin; lock = "$($w.main)/target/run/landing.lock"; title = 'T9: a change'; base = 'phase-4'; fork = $false; pr = $true; phasePr = $true
        body = "Older words.`n"; started = $false; staleHead = $false; rollup = @((Check linux), (Check windows), (Check nightly 'SKIPPED'))
        quick = Run @((Job linux), (Job windows), (Job nightly 'skipped')); full = Run-FullGate }
    $w
}
function Set-Places($w, $root) {
    $w.root = $root; $w.origin = "$root/origin.git"; $w.main = "$root/main"
    $w.task = "$root/main/.claude/worktrees/t9"; $w.outside = "$root/outside"
}
# The stand-in answers from the state of the world as it is now.
function Save-State($w) { $w.state | ConvertTo-Json -Depth 9 | Set-Content "$($w.root)/bin/state.json" }

# A repository with a phase branch, and the task T9 with one commit of code and its notes.
function New-FirstWorld {
    $w = @{}
    Set-Places $w "$top/first"
    New-Item -ItemType Directory -Force $w.root, "$($w.root)/bin" | Out-Null
    git init -q --template= --bare -b main $w.origin
    git init -q --template= -b main $w.main
    foreach ($pair in @('user.name', 'T'), @('user.email', 't@t'), @('commit.gpgsign', 'false'), @('core.autocrlf', 'false')) {
        Git-At $w.main config $pair[0] $pair[1]
    }
    Git-At $w.main remote add origin ($w.origin -replace '\\', '/')
    Put "$($w.main)/.gitignore" "target`n.claude"
    Put "$($w.main)/TRACKER.md" "# T`n`n**Phase branch:** ``phase-4``"
    Put "$($w.main)/crates/a.rs" ((1..30 | ForEach-Object { "line $_" }) -join "`n")
    Put "$($w.main)/CHANGELOG.md" "# Changelog`n`n## Unreleased: phase three`n`n### Fixed`n`n- Old."
    Put "$($w.main)/docs/decisions.md" "# D`n`n| Id | Date, who | Decision | Reason | Rejected | Detail |`n|---|---|---|---|---|---|`n| K170 | d | See K-T9-1 | r | | |"
    Put "$($w.main)/tracker/phase-4/findings.md" "# F`n`n| # | Found by | Finding | Outcome |`n|---|---|---|---|`n| X100 | a | b | c |"
    Put "$($w.main)/.github/workflows/ci.yml" 'options: [full-gate]'
    Put "$($w.main)/crates/blocks.rs" (("fn one() {`n    a();`n    b();`n    allow = false`n    c();`n    d();`n}`n" * 4))
    Put "$($w.main)/.gitattributes" '*.lock -diff'
    Put "$($w.main)/Cargo.lock" "one`ntwo"
    [IO.File]::WriteAllBytes("$($w.main)/crates/data.bin", [byte[]](0..99))
    Commit $w.main 'start' | Out-Null
    Git-At $w.main push -q origin main main:phase-4
    Git-At $w.main fetch -q origin
    Git-At $w.main checkout -q -b phase-4 origin/phase-4
    Git-At $w.main worktree add -q $w.task -b task/t9 origin/phase-4
    Edit-Line $w.task 15 'the task'
    $w.gated = Commit $w.task 'T9: a change'
    Put "$($w.task)/$notesPath" (Notes $w.gated)
    Commit $w.task 'T9: notes' | Out-Null
    Git-At $w.main push -q origin task/t9
    Put "$($w.task)/target/debug/built" 'x'
    Put "$($w.outside)/keep" 'x'
    $fakeGh | Set-Content "$($w.root)/bin/gh.ps1"
    'Add-Content -LiteralPath "$PSScriptRoot/docker.log" ($args -join " "); exit 0' | Set-Content "$($w.root)/bin/docker.ps1"
    Put "$($w.root)/names.txt" "# made up`nZanzibarPlan"
    $w
}
function Edit-Line($folder, $number, $text) {
    $lines = Get-Content "$folder/crates/a.rs"; $lines[$number - 1] = $text
    Put "$folder/crates/a.rs" ($lines -join "`n")
}
# The task as if it had made another change, with this gate line.
function Set-Task($w, [scriptblock]$change, [string]$gate) {
    Git-At $w.task reset -q --hard phase-4
    & $change
    $w.gated = Commit $w.task 'T9: another change'
    Set-Notes $w ((Notes $w.gated) -replace '(?m)^gate:.*$', "gate:     $gate")
}
function Set-Notes($w, [string]$text) {
    Put "$($w.task)/$notesPath" $text
    Commit $w.task 'T9: notes again' | Out-Null
    Git-At $w.main push -q -f origin task/t9
}
# Every file of a world, with git's own, and what is in it.
function Get-Everything($w) {
    $files = Get-ChildItem -Recurse -Force -File $w.main, $w.origin | Sort-Object FullName
    ($files | ForEach-Object { "$($_.FullName) $((Get-FileHash -LiteralPath $_.FullName).Hash)" }) -join "`n"
}
# A commit on the phase branch, as if another task had landed meanwhile.
function Add-ToPhase($w, [scriptblock]$change) {
    & $change
    Commit $w.main 'another task' | Out-Null
    Git-At $w.main push -q origin phase-4
}

function Invoke-Tool($w, [string]$name) {
    if (-not (Test-Path "$($w.root)/bin/kept")) {
        Save-State $w; Set-Content "$($w.root)/bin/kept" ''
    }
    $env:KOJAST_PRIVATE_NAMES = "$($w.root)/names.txt"
    $more = @($args | Where-Object { $null -ne $_ })
    if ($name -eq 'land') { $more += '-Docker', "$($w.root)/bin/docker.ps1" }
    if ($name -ne 'fold') { $more += '-PollSeconds', '0', '-WaitMinutes', '0' }
    $out = pwsh -NoProfile -File "$PSScriptRoot/$name.ps1" -Repo $w.main -Gh "$($w.root)/bin/gh.ps1" @more 2>&1 | Out-String
    @{ code = $LASTEXITCODE; out = $out }
}
function Calls($w) { if (Test-Path "$($w.root)/bin/calls.log") { Get-Content "$($w.root)/bin/calls.log" } }
function Refs($folder) { (Git-At $folder for-each-ref '--format=%(refname) %(objectname)') -join "`n" }

function Assert($holds, [string]$what) { if (-not $holds) { throw $what } }
function Assert-Lands($w) {
    $r = Invoke-Tool $w land -Task T9 @args
    Assert ($r.code -eq 0) "exit code $($r.code), not 0: $($r.out)"
    Assert (Test-Path "$($w.root)/bin/merged") 'it was not merged'
    $r
}
# Refused for the reason that is asked for, and nothing was merged, pushed or deleted.
function Assert-Refused($w, [string]$why, [switch]$MayPush) {
    $before = Refs $w.origin
    $r = Invoke-Tool $w land -Task T9
    Assert ($r.code -eq 1) "exit code $($r.code), not 1: $($r.out)"
    Assert ($r.out -match "refused: .*$why") "not refused for '$why': $($r.out)"
    Assert (-not (@(Calls $w) -match '^pr (merge|ready)')) 'it went on to the merge'
    Assert (Test-Path "$($w.task)/target/debug/built") 'the build output is gone'
    if (-not $MayPush) { Assert ((Refs $w.origin) -eq $before) 'a ref of the origin changed' }
}

$tests = [ordered]@{
    # The five of the plan.
    'a commit with code after the gated one is refused'           = {
        $w = New-World
        Edit-Line $w.task 20 'later'; Commit $w.task 'later' | Out-Null
        Edit-Line $w.task 20 'line 20'; Commit $w.task 'and taken back' | Out-Null
        Git-At $w.main push -q origin task/t9
        Assert-Refused $w 'after the gated'
    }
    'a rebase that changes a patch is refused'                    = {
        $w = New-World # The own lines of the task are others than the gated ones: rebased by hand.
        $w.gated = Git-At $w.task rev-parse HEAD~1
        Git-At $w.task reset -q --hard phase-4
        Edit-Line $w.task 1 'far away'; Commit $w.task 'another base' | Out-Null
        Git-At $w.task push -q origin HEAD:phase-4
        Edit-Line $w.task 15 'the task, otherwise'; $new = Commit $w.task 'T9: a change'
        Set-Notes $w (Notes $w.gated)
        Assert-Refused $w "$new.*other lines than.*$($w.gated)"
    }
    'a rebase over a change beside the task''s lines needs the full gate' = {
        $beside = { Edit-Line $w.main 13 'near the change' }
        $w = New-World
        Add-ToPhase $w $beside
        $r = Assert-Lands $w
        Assert (@(Calls $w) -match '^workflow run ci.yml') 'no full gate was started'
        Assert ($r.out -match "only the lines around.*$($w.gated)") "it does not name the commit: $($r.out)"
        $w = New-World # Without a full gate nothing has tested the two together.
        Set-Task $w { Put "$($w.task)/tools/a.ps1" ((1..30 | ForEach-Object { "line $_" }) -join "`n") } 'none owed: only scripts'
        Git-At $w.main merge -q --ff-only "$($w.gated)"; Git-At $w.main push -q origin phase-4; Git-At $w.main fetch -q origin
        Set-Task $w { Put "$($w.task)/tools/a.ps1" ((Get-Content -Raw "$($w.task)/tools/a.ps1").TrimEnd() -replace 'line 15\b', 'the task') } 'none owed: only scripts'
        Add-ToPhase $w { Put "$($w.main)/tools/a.ps1" ((Get-Content -Raw "$($w.main)/tools/a.ps1").TrimEnd() -replace 'line 13\b', 'near') }
        Assert-Refused $w "only the lines around.*$($w.gated)"
    }
    'the commits of another open task are not landed with this one' = {
        foreach ($rebased in $false, $true) {
            $w = New-World # T9 is cut from the branch of T8, which is not landed.
            Git-At $w.task reset -q --hard phase-4
            Edit-Line $w.task 5 'of T8'; $theirs = Commit $w.task 'T8: a change'
            Git-At $w.task push -q origin HEAD:refs/heads/task/t8
            Edit-Line $w.task 15 'the task'; $w.gated = Commit $w.task 'T9: a change'
            Set-Notes $w (Notes $w.gated)
            if ($rebased) { # T8 has other ids by now, and one commit more.
                Git-At $w.main branch -q -f t8 phase-4
                Git-At $w.main worktree add -q "$($w.root)/t8" t8
                Edit-Line "$($w.root)/t8" 28 'first'; Commit "$($w.root)/t8" 'T8: before' | Out-Null
                Git-At "$($w.root)/t8" cherry-pick $theirs | Out-Null
                Git-At "$($w.root)/t8" push -q -f origin HEAD:refs/heads/task/t8
            }
            $w.state.others = @(@{ number = 6; headRefName = 'task/t8'; isCrossRepository = $false })
            Assert-Refused $w "pull request 6, task/t8.*$theirs"
        }
        $w = New-World # The other way round: T8 is cut from this one, which lands first.
        Git-At $w.task push -q origin "$($w.gated):refs/heads/task/t8"
        $w.state.others = @(@{ number = 6; headRefName = 'task/t8'; isCrossRepository = $false })
        Assert-Lands $w | Out-Null
    }
    'a task that owes no gate lands without one'                  = {
        $none = 'none owed: scripts and documents only'
        $w = New-World
        Set-Task $w { Put "$($w.task)/tools/a.ps1" 'x'; Put "$($w.task)/docs/a.md" 'x' } $none
        Add-ToPhase $w { Edit-Line $w.main 1 'code of another task' }
        Assert-Lands $w | Out-Null
        Assert (-not (@(Calls $w) -match '^workflow')) 'a full gate was started'
        $changes = [ordered]@{ 'crates/a.rs' = { Edit-Line $w.task 15 'x' }; 'tools/gate.ps1' = { Put "$($w.task)/tools/gate.ps1" 'x' }
            'tools/measure.ps1' = { Put "$($w.task)/tools/measure.ps1" 'x' }; '.github/workflows/ci.yml' = { Put "$($w.task)/.github/workflows/ci.yml" 'full-gate' }
            'crates/read.md' = { Put "$($w.task)/crates/read.md" 'x' }; 'Cargo.lock' = { Put "$($w.task)/Cargo.lock" 'three' } }
        foreach ($path in $changes.Keys) {
            $w = New-World
            Set-Task $w $changes[$path] $none
            Assert-Refused $w "owes a gate.*$([regex]::Escape($path))"
        }
        foreach ($line in 'none owed', 'none owed:', 'none') {
            $w = New-World
            Set-Task $w { Put "$($w.task)/tools/a.ps1" 'x' } $line
            Assert-Refused $w 'form of the template'
        }
    }
    'a target that is a link is not followed'                     = {
        $w = New-World
        Remove-Item -Recurse "$($w.task)/target"
        New-Item -ItemType Junction -Path "$($w.task)/target" -Target $w.outside | Out-Null
        $r = Invoke-Tool $w land -Task T9
        Assert ($r.code -eq 3) "exit code $($r.code), not 3: $($r.out)"
        Assert ($r.out -match 'is a link') "no word of the link: $($r.out)"
        Assert (Test-Path "$($w.outside)/keep") 'what the link points to is gone'
    }
    'folding twice gives each row once'                           = {
        $w = New-World
        Copy-Item "$($w.task)/$notesPath" (New-Item -ItemType Directory "$($w.main)/tracker/phase-4/notes")
        $documents = 'CHANGELOG.md', 'docs/decisions.md', 'tracker/phase-4/findings.md'
        $before = $documents | ForEach-Object { , (Get-Content "$($w.main)/$_") }
        foreach ($time in 1, 2) {
            $r = Invoke-Tool $w fold
            Assert ($r.code -eq 0) "fold $time ended with $($r.code): $($r.out)"
            foreach ($i in 0..2) {
                $now = Get-Content "$($w.main)/$($documents[$i])"
                Assert (@($now -match ('A thing works', '^\| K-T9-1 \|', '^\| X-T9-1 \|')[$i]).Count -eq 1) "$($documents[$i]) has the row not once after fold $time"
                Assert (-not (Compare-Object $before[$i] $now | Where-Object SideIndicator -eq '<=')) "an old line of $($documents[$i]) changed"
            }
        }
        $log = Get-Content -Raw "$($w.main)/CHANGELOG.md"
        Assert ($log -match '(?s)phase four.*A thing works.*phase three.*Old') 'the row is not in the section of phase four'
    }
    'a text with a name of the list is not posted'                = {
        $w = New-World
        $r = Invoke-Tool $w land -Say 'next: the ZanzibarPlan'
        Assert ($r.code -eq 1 -and $r.out -match 'refused: .*list of names') "exit code $($r.code): $($r.out)"
        Assert ($r.out -notmatch 'ZanzibarPlan') 'the name was printed'
        Assert (-not (@(Calls $w) -match 'comment')) 'it was posted'
        $r = Invoke-Tool $w land -Say 'next: W30a'
        Assert ($r.code -eq 0 -and (@(Calls $w) -match 'pr comment 7 .*next: W30a')) "a good text was not posted: $($r.out)"
        Put "$($w.root)/names.txt" '# nothing'
        $r = Invoke-Tool $w land -Say 'next: W30b'
        Assert ($r.code -eq 1 -and -not (@(Calls $w) -match 'W30b')) 'posted with an empty list of names'
    }

    # The whole of a landing.
    'a landing does its ten steps'                                = {
        $w = New-World
        $r = Assert-Lands $w
        $merged = "$(Get-Content "$($w.root)/bin/merged")"
        $calls = @(Calls $w)
        Assert ((Git-At $w.main rev-parse HEAD) -eq $merged) 'the main checkout was not pulled'
        Assert (-not (Test-Path "$($w.task)/target")) 'the build output is there'
        Assert ((Get-Content "$($w.root)/bin/docker.log") -eq 'run --rm -v ifs-build:/build ifs-bench:tools rm -rf -- /build/kojast-user/target-t9') 'another docker command'
        foreach ($issue in 37, 38) {
            Assert ($calls -match "^issue comment $issue .*$merged") "no comment on $issue"
            Assert ($calls -match "^issue edit $issue --add-label fixed: awaits merge") "no label on $issue"
        }
        Assert ((Get-Content -Raw "$($w.main)/target/run/state.md") -match "T9.*$merged.*#37 #38.*GB free") 'no line in the state file'
        Assert ($calls -match "^pr comment 7 .*$merged") 'the line was not posted'
        Assert (-not (Test-Path "$($w.root)/bin/unlocked")) 'another landing could have run beside it'
        Assert (-not ($calls -match '--admin|--auto|^workflow')) 'a call that is not allowed or not needed'
    }
    'no other ref is pushed, whatever git is set to'              = {
        $w = New-World
        Add-ToPhase $w { Put "$($w.main)/docs/other.md" 'x' }
        $others = Refs $w.origin
        Git-At $w.main tag -a -m x stray task/t9
        Git-At $w.main branch other
        Git-At $w.main config remote.origin.mirror true
        Git-At $w.main config --add remote.origin.push '+refs/*:refs/*'
        $env:GIT_CONFIG_COUNT = 2
        $env:GIT_CONFIG_KEY_0 = 'push.followTags'; $env:GIT_CONFIG_VALUE_0 = 'true'
        $env:GIT_CONFIG_KEY_1 = 'push.default'; $env:GIT_CONFIG_VALUE_1 = 'matching'
        try { Assert-Lands $w | Out-Null } finally { Remove-Item env:GIT_CONFIG_* }
        $names = (Git-At $w.origin for-each-ref '--format=%(refname)') -join ' '
        Assert ($names -eq 'refs/heads/main refs/heads/phase-4') "the origin has $names"
        Assert ($others -match [regex]::Escape((Git-At $w.origin rev-parse main))) 'main moved'
    }
    'a dry run changes nothing'                                   = {
        $w = New-World
        Add-ToPhase $w { Edit-Line $w.main 1 'far away' }
        $look = { (Refs $w.origin), (Refs $w.main), (Refs $w.task), ((Get-ChildItem -Recurse -Force -File $w.main).FullName -join "`n") -join "`n" }
        $before = & $look
        $r = Invoke-Tool $w land -Task T9 -DryRun
        Assert ($r.code -eq 0) "exit code $($r.code): $($r.out)"
        Assert ((& $look) -eq $before) 'something changed'
        Assert (-not (@(Calls $w) -notmatch '^(pr|run) (list|view)')) "it asked for: $(Calls $w)"
        Assert ($r.out -match 'would push' -and $r.out -match 'would merge') "it does not say what it would do: $($r.out)"
    }

    # What is refused before the push.
    'a phase branch that is main, or not named, is refused'       = {
        foreach ($line in '**Phase branch:** `main`', 'no line') {
            $w = New-World
            Put "$($w.main)/TRACKER.md" $line
            Assert-Refused $w 'TRACKER.md'
        }
    }
    'a pull request into main, or from a fork, is refused'        = {
        $w = New-World; $w.state.base = 'main'
        Assert-Refused $w 'pull request'
        $w = New-World; $w.state.fork = $true
        Assert-Refused $w 'pull request'
    }
    'a second landing at the same time is refused'                = {
        $w = New-World
        New-Item -ItemType Directory -Force "$($w.main)/target/run" | Out-Null
        $held = [IO.File]::Open("$($w.main)/target/run/landing.lock", 'OpenOrCreate', 'ReadWrite', 'None')
        try { Assert-Refused $w 'another landing' } finally { $held.Dispose() }
        Assert-Lands $w | Out-Null
    }
    'a merge commit in the branch is refused'                     = {
        $w = New-World
        Add-ToPhase $w { Edit-Line $w.main 1 'far away' }
        Git-At $w.task merge -q --no-edit phase-4
        Git-At $w.main push -q origin task/t9
        Assert-Refused $w 'merge commit'
    }
    'notes that are unfinished or unreadable are refused'         = {
        $w = New-World
        foreach ($change in @('status:   done', 'status:   blocked: x', 'status'),
            @('status:   done', 'status:   done | stopped at green, the rest is T9-2 | blocked: <why>', 'status'),
            @('status:   done', 'status:   stopped at green, the rest is T9-2', 'status'),
            @('task:     T9', 'task:     T8', 'names'), @('#37, #38', '#37 in part', 'closes'), @('(?m)^gated.*\n', '', 'gated')) {
            Set-Notes $w ((Notes $w.gated) -replace $change[0], $change[1])
            Assert-Refused $w $change[2]
        }
    }
    'only a gate that says GREEN for both systems lands'          = {
        $w = New-World
        foreach ($gate in 'windows GREEN a.log, linux FAILED b.log', 'windows GREEN a.log, linux red', 'windows GREEN a.log, linux RED b.log',
            'windows GREEN a.log', 'not run', 'windows GREEN a.log, linux not GREEN b.log', 'windows GREEN, linux GREEN', 'windows GREEN <log>, linux GREEN <log>',
            'hosted full gate, run 12: windows GREEN, linux RED', 'hosted full gate: windows GREEN, linux GREEN', 'windows GREEN a.log, linux GREEN b.log, but red') {
            Set-Notes $w ((Notes $w.gated) -replace '(?m)^gate:.*$', "gate:     $gate")
            Assert-Refused $w ([regex]::Escape($gate))
        }
        Set-Notes $w ((Notes $w.gated) -replace '(?m)^gate:.*$', 'gate:     hosted full gate, run 12: windows GREEN, linux GREEN; before it run 11: linux RED')
        Assert-Lands $w | Out-Null
    }
    'a hosted run that the gate names is looked at'               = {
        $w = New-World
        Set-Notes $w ((Notes $w.gated) -replace '(?m)^gate:.*$', 'gate:     hosted full gate, run 12: windows GREEN, linux GREEN')
        $good = $w.state.named
        $two = 'full-gate, ubuntu-26.04', 'full-gate, windows-2025'
        foreach ($wrong in @{ jobs = (Run-FullGate 'failure').jobs; conclusion = 'failure' }, @{ jobs = (Run-FullGate 'failure').jobs }, @{ jobs = @((Job $two[0])) },
            @{ jobs = (Run-FullGate 'success' @('quick gate, linux', 'tests-20, windows-2025')).jobs }, @{ headSha = '1' * 40 }, @{ workflowName = 'other' },
            @{ status = 'in_progress'; conclusion = '' }) {
            $w.state.named = $good.Clone()
            foreach ($key in $wrong.Keys) { $w.state.named[$key] = $wrong[$key] }
            Save-State $w
            Assert-Refused $w 'run 12'
        }
        $w.state.named = $good; Save-State $w
        Set-Content "$($w.root)/bin/fail" '^run view 12'
        Assert-Refused $w 'run view'
        Remove-Item "$($w.root)/bin/fail"
        Assert-Lands $w | Out-Null
    }
    'a commit that is not the gated one, byte for byte, is refused' = {
        # Each writes a change in one of two ways that git range-diff takes for the same.
        $ways = @{
            'an equal block'        = { param($folder, $way)
                $lines = Get-Content "$folder/crates/blocks.rs"; $lines[($way * 7) + 3] = '    allow = true'; Put "$folder/crates/blocks.rs" ($lines -join "`n") }
            'a binary file'         = { param($folder, $way) [IO.File]::WriteAllBytes("$folder/crates/data.bin", [byte[]](@(0..98) + (199 + $way))) }
            'a file without a diff' = { param($folder, $way) Put "$folder/Cargo.lock" "one`nway $way" }
        }
        foreach ($name in $ways.Keys) {
            foreach ($moves in $false, $true) {
                $w = New-World
                Git-At $w.task reset -q --hard phase-4
                & $ways[$name] $w.task 1; $gated = Commit $w.task 'T9: a change'
                Git-At $w.task reset -q --hard phase-4
                if ($moves) { # And the same after the worker has rebased.
                    Add-ToPhase $w { Edit-Line $w.main 1 'far away' }
                    Git-At $w.task reset -q --hard phase-4
                }
                & $ways[$name] $w.task 2; Commit $w.task 'T9: a change' | Out-Null
                Set-Notes $w (Notes $gated)
                try { Assert-Refused $w 'not what was gated' } catch { throw "$name, rebased ${moves}: $_" }
            }
        }
    }
    'outgoing.ps1 searches paths, messages and each commit'       = {
        $w = New-World
        $env:KOJAST_PRIVATE_NAMES = "$($w.root)/names.txt"
        $ask = { $out = pwsh -NoProfile -File "$PSScriptRoot/outgoing.ps1" -Repo $w.task -Range 'phase-4..HEAD' | Out-String; @{ code = $LASTEXITCODE; out = $out } }
        Assert ((& $ask).code -eq 0) 'a clean range is not clean'
        $changes = [ordered]@{
            'a path'                       = { Put "$($w.task)/docs/ZanzibarPlan.md" 'x'; Commit $w.task 'one' }
            'a path that is deleted again' = { Put "$($w.task)/docs/ZanzibarPlan.md" 'x'; Commit $w.task 'one'; Remove-Item "$($w.task)/docs/ZanzibarPlan.md"; Commit $w.task 'two' }
            'a message'                    = { Put "$($w.task)/docs/a.md" 'x'; Commit $w.task "one`n`nfor the ZanzibarPlan" }
            'a line that is taken back'    = { Edit-Line $w.task 5 'ZanzibarPlan'; Commit $w.task 'one'; Edit-Line $w.task 5 'line 5'; Commit $w.task 'two' }
        }
        $start = Git-At $w.task rev-parse HEAD
        foreach ($what in $changes.Keys) {
            Git-At $w.task reset -q --hard $start
            & $changes[$what] | Out-Null
            $r = & $ask
            Assert ($r.code -eq 1 -and $r.out -match 'ZanzibarPlan') "${what}: exit code $($r.code): $($r.out)"
        }
    }
    'a private name in what goes out is refused'                  = {
        $w = New-World # In one commit and taken out by the next: the push would still carry it.
        Git-At $w.task reset -q --hard phase-4
        Edit-Line $w.task 5 'ZanzibarPlan'; Commit $w.task 'one' | Out-Null
        Edit-Line $w.task 5 'none'; $gated = Commit $w.task 'two'
        Put "$($w.task)/$notesPath" (Notes $gated); Commit $w.task 'notes' | Out-Null
        Git-At $w.main push -q -f origin task/t9
        Assert-Refused $w 'outgoing.ps1'
        $w = New-World # In the message of a commit.
        Put "$($w.task)/$notesPath" ((Notes $w.gated) + "`nmore"); Commit $w.task 'for the Zanzibar Plan' | Out-Null # outgoing.ps1 itself does not know it so
        Git-At $w.main push -q origin task/t9
        Assert-Refused $w 'list of names'
    }

    # The checks.
    'a check that is red, skipped, missing or of another head is refused' = {
        $w = New-World
        foreach ($quick in (Run @((Job linux), (Job windows 'skipped'))), (Run @((Job linux 'failure'), (Job windows)) 'failure'),
            (Run @((Job linux))), (Run @((Job linux), (Job windows), (Job more 'failure')) 'failure'), (Run @() 'skipped')) {
            $w.state.quick = $quick; Save-State $w
            Assert-Refused $w 'run 100'
        }
        $w = New-World; $w.state.quick.status = 'in_progress'
        Assert-Refused $w 'not ended'
        $w = New-World; $w.state.staleHead = $true
        Assert-Refused $w 'not ended'
        $w = New-World
        $w.state.rollup += Check other 'FAILURE'
        Assert-Refused $w 'check'
    }
    'a rebase that brought code waits for the full gate'          = {
        $w = New-World
        Add-ToPhase $w { Edit-Line $w.main 1 'far away' }
        $r = Assert-Lands $w
        Assert (@(Calls $w) -match '^workflow run ci.yml --ref task/t9 -f run=full-gate') 'no full gate was started'
        foreach ($end in 'failure', 'skipped') {
            $w = New-World; $w.state.full = Run-FullGate $end
            Add-ToPhase $w { Put "$($w.main)/crates/a.md" 'a document beside code is code' }
            Assert-Refused $w 'run 200' -MayPush
        }
        # The second try: the branch is rebased already, and the gate is still owed.
        # A red one is not tried again until it is green.
        Assert-Refused $w 'run 200'
        Assert (@(@(Calls $w) -match '^workflow run').Count -eq 1) 'a second full gate was started'
        $w = New-World
        Add-ToPhase $w { Put "$($w.main)/docs/other.md" 'x' }
        Assert-Lands $w | Out-Null
        Assert (-not (@(Calls $w) -match '^workflow')) 'a full gate for documents only'
    }

    'the full gate is told by the names of its two jobs'          = {
        $nightly = 'nightly (ubuntu-26.04)', 'nightly (windows-2025)'
        foreach ($names in $nightly, @('full-gate, ubuntu-26.04', 'tests-20, windows-2025'), @('full-gate, ubuntu-26.04', 'full-gate, ubuntu-24.04')) {
            $w = New-World; $w.state.full = Run-FullGate 'success' $names
            Add-ToPhase $w { Edit-Line $w.main 1 'far away' }
            Assert-Refused $w 'run 200' -MayPush
        }
        $w = New-World; $w.state.full = Run-FullGate 'success' $nightly # As CI was before T4.
        Add-ToPhase $w { Edit-Line $w.main 1 'far away'; Put "$($w.main)/.github/workflows/ci.yml" 'on: workflow_dispatch' }
        Assert-Lands $w | Out-Null
        Assert (@(Calls $w) -match '^workflow run ci.yml --ref task/t9 -R') 'it was started with an input'
    }

    'the newest check of a name decides, and an unfinished one stops' = {
        $late = '2026-12-31T09:00:00Z'
        $w = New-World
        $good = $w.state.rollup
        foreach ($name in 'linux', 'windows') {
            foreach ($more in (Check $name '' $null 'QUEUED'), (Check $name '' $late 'IN_PROGRESS'), (Check $name 'FAILURE' $late), (Check $name 'SKIPPED' $late)) {
                $w.state.rollup = $good + $more; Save-State $w
                Assert-Refused $w "check $name"
            }
        }
        $w.state.rollup = @(Check linux); Save-State $w
        Assert-Refused $w 'check windows'
        foreach ($name in 'linux', 'windows') {
            # Red in one run of this head is red, whatever another run or another workflow says.
            $w.state.rollup = $good + (Check $name 'FAILURE' '2026-12-30T00:00:00Z'); Save-State $w
            Assert-Refused $w "check $name"
            $w.state.rollup = @($good | Where-Object name -NE $name) + (Check $name 'FAILURE') + (Check $name 'SUCCESS' $late 'COMPLETED' 'other'); Save-State $w
            Assert-Refused $w "check $name"
            $w.state.rollup = @($good | Where-Object name -NE $name) + (Check $name 'SUCCESS' $late 'COMPLETED' 'other'); Save-State $w
            Assert-Refused $w "check $name"
        }
        # A run that a newer one cancelled is not red.
        $w.state.rollup = $good + (Check linux 'CANCELLED' '2026-12-30T00:00:00Z'); Save-State $w
        Assert-Lands $w | Out-Null
    }

    # After the merge.
    'after the merge nothing is a refusal, and a second start does the rest' = {
        # GitHub gives no answer just after the merge, and then one step fails.
        foreach ($fail in '^pr view .*mergeCommit', '^issue (comment|view) 38', '^pr comment 7') {
            $w = New-World
            Add-ToPhase $w { Put "$($w.main)/docs/other.md" 'x' } # So the head that was merged is not the worker's.
            Set-Content "$($w.root)/bin/fail" $fail
            $r = Invoke-Tool $w land -Task T9
            $merged = "$(Get-Content "$($w.root)/bin/merged")"
            Assert ($r.code -in 0, 3 -and $r.out -notmatch 'refused' -and $r.out -match $merged) "${fail}: exit code $($r.code): $($r.out)"
            if ($r.code -eq 3) { Assert ($r.out -match "merged as $merged; left:") "what is left is not named: $($r.out)" }
            Remove-Item "$($w.root)/bin/fail"
            foreach ($time in 1, 2) {
                $r = Invoke-Tool $w land -Task T9
                Assert ($r.code -eq 0 -and $r.out -match "merged already as $merged") "${fail}, start $time after it: $($r.code): $($r.out)"
            }
            $done = @(Get-Content "$($w.root)/bin/done.log")
            foreach ($once in '^pr merge', '^issue comment 37', '^issue comment 38', '^issue edit 37', '^issue edit 38', '^pr comment 7') {
                Assert (@($done -match $once).Count -eq 1) "${fail}: '$once' was done $(@($done -match $once).Count) times"
            }
            Assert (@((Get-Content "$($w.main)/target/run/state.md") -match "landed T9: $merged").Count -eq 1) 'the line is in the state not once'
            Assert ((Git-At $w.main rev-parse HEAD) -eq $merged -and -not (Test-Path "$($w.task)/target")) 'a step was left out'
        }
    }
    'a landing that was ended just after the merge is finished'   = {
        $w = New-World
        Save-State $w
        Push-Location $w.main
        try { & "$($w.root)/bin/gh.ps1" pr merge 5 --match-head-commit (Git-At $w.task rev-parse HEAD) --subject 'T9' } finally { Pop-Location }
        $before = Get-Everything $w
        $r = Invoke-Tool $w land -Task T9 -DryRun
        Assert ($r.code -eq 0 -and (Get-Everything $w) -eq $before) "the dry run changed something: $($r.out)"
        Assert-Lands $w | Out-Null
        Assert (@(@(Calls $w) -match '^issue comment').Count -eq 2 -and -not (Test-Path "$($w.task)/target")) 'the steps were not done'
    }

    'commits that no pull request holds are not called landed'    = {
        foreach ($pushed in $false, $true) {
            $w = New-World
            if ($pushed) { Add-ToPhase $w { Put "$($w.main)/docs/other.md" 'x' } }
            Assert-Lands $w | Out-Null
            Edit-Line $w.task 20 'new work'; Commit $w.task 'T9: more' | Out-Null
            Put "$($w.task)/target/debug/built" 'x'
            if ($pushed) { Git-At $w.main push -q origin task/t9 }
            $before = @(Get-Content "$($w.root)/bin/done.log" | Where-Object { $_ -notmatch ' (list|view) ' }), @(Get-Content "$($w.root)/bin/docker.log") | ForEach-Object Count
            $r = Invoke-Tool $w land -Task T9
            Assert ($r.code -eq 1 -and $r.out -match 'refused: .*no pull request holds') "pushed ${pushed}: exit code $($r.code): $($r.out)"
            Assert (Test-Path "$($w.task)/target/debug/built") "pushed ${pushed}: the new build output is gone"
            $after = @(Get-Content "$($w.root)/bin/done.log" | Where-Object { $_ -notmatch ' (list|view) ' }), @(Get-Content "$($w.root)/bin/docker.log") | ForEach-Object Count
            Assert ("$after" -eq "$before") "pushed ${pushed}: something was posted or deleted"
        }
        # The pushed head lands, and the checkout has a commit more: its build output stays.
        $w = New-World
        Edit-Line $w.task 20 'not pushed'; Commit $w.task 'T9: more' | Out-Null
        $r = Invoke-Tool $w land -Task T9
        Assert ($r.code -eq 3 -and $r.out -match 'left:' -and (Test-Path "$($w.root)/bin/merged")) "exit code $($r.code): $($r.out)"
        Assert ((Test-Path "$($w.task)/target/debug/built") -and -not (Test-Path "$($w.root)/bin/docker.log")) 'the build output of new work is gone'
    }

    'work that is not committed keeps its build output'           = {
        foreach ($kind in 'a changed file', 'a new file', 'a staged file') {
            foreach ($second in $false, $true) {
                $w = New-World
                if ($second) { Assert-Lands $w | Out-Null; Put "$($w.task)/target/debug/built" 'x'; Remove-Item "$($w.root)/bin/docker.log" }
                if ($kind -eq 'a new file') { Put "$($w.task)/notes in work/new.txt" 'x' } else { Edit-Line $w.task 20 'in work' }
                if ($kind -eq 'a staged file') { Git-At $w.task add -A }
                Git-At $w.main config status.showUntrackedFiles no
                $r = Invoke-Tool $w land -Task T9
                Assert ($r.code -eq 3 -and $r.out -match 'left:' -and $r.out -match 'not committed') "$kind, second start ${second}: exit code $($r.code): $($r.out)"
                Assert ((Test-Path "$($w.task)/target/debug/built") -and -not (Test-Path "$($w.root)/bin/docker.log")) "$kind, second start ${second}: the build output is gone"
            }
        }
    }

    'logs that the notes name are kept'                           = {
        $w = New-World
        Set-Notes $w ((Notes $w.gated) -replace 'red in a test', 'red in a test (`target/last-suite.log`, `target/deep/two.log`, `target/not-there.log`)')
        Put "$($w.task)/target/last-suite.log" 'one'; Put "$($w.task)/target/deep/two.log" 'two'
        $r = Assert-Lands $w
        $kept = "$($w.main)/target/run/kept/T9"
        Assert ((Get-Content "$kept/last-suite.log") -eq 'one' -and (Get-Content "$kept/deep/two.log") -eq 'two') "they were not kept: $($r.out)"
        Assert (-not (Test-Path "$($w.task)/target")) 'the build output is there'
        $w = New-World # What cannot be copied is not deleted.
        Set-Notes $w ((Notes $w.gated) -replace 'red in a test', 'red in a test (`target/last-suite.log`)')
        Put "$($w.task)/target/last-suite.log" 'one'
        Put "$($w.main)/target/run/kept" 'a file in the way'
        $r = Invoke-Tool $w land -Task T9
        Assert ($r.code -eq 3 -and $r.out -match 'last-suite') "exit code $($r.code): $($r.out)"
        Assert (Test-Path "$($w.task)/target/last-suite.log") 'the log is gone'
    }
    'what land.ps1 says of a dry run and of a long number is so'  = {
        $w = New-World
        $r = Invoke-Tool $w land -Task T9 -DryRun
        Assert ($r.out -match 'GB free \(the gate wants 10\)') "the floor is not named: $($r.out)"
        Edit-Line $w.task 20 'in work'
        $r = Invoke-Tool $w land -Task T9 -DryRun
        Assert ($r.code -eq 3 -and $r.out -match 'would be left:' -and $r.out -notmatch 'is merged as') "exit code $($r.code): $($r.out)"
        $w = New-World
        Set-Notes $w ((Notes $w.gated) -replace '(?m)^gate:.*$', "gate:     hosted full gate, run $('9' * 25): windows GREEN, linux GREEN")
        Assert-Refused $w 'no number of a run'
    }

    # What is deleted.
    'only the build output of the checkout goes'                  = {
        $w = New-World # A link inside target, and a baseline.
        New-Item -ItemType Junction -Path "$($w.task)/target/link" -Target $w.outside | Out-Null
        Put "$($w.task)/target/baseline/abc/kojast.exe" 'x'
        Put "$($w.main)/target/baseline/abc/kojast.exe" 'x'
        Assert-Lands $w | Out-Null
        Assert (Test-Path "$($w.outside)/keep") 'a link inside target was followed'
        Assert (Test-Path "$($w.task)/target/baseline/abc/kojast.exe") 'the baseline is gone'
        Assert (Test-Path "$($w.main)/target/baseline/abc/kojast.exe") 'the baseline of the main checkout is gone'
        Assert (-not (Test-Path "$($w.task)/target/debug")) 'the build output is there'
    }
    'a checkout in another place is left alone'                   = {
        $w = New-World
        Git-At $w.main worktree move $w.task "$($w.root)/kojast"
        $r = Invoke-Tool $w land -Task T9
        Assert ($r.code -eq 3) "exit code $($r.code), not 3: $($r.out)"
        Assert (Test-Path "$($w.root)/kojast/target/debug/built") 'its target is gone'
        Assert (-not (Test-Path "$($w.root)/bin/docker.log")) 'something was deleted in the volume'
    }

    'a docker that fails or never answers does not stop the rest'  = {
        foreach ($docker in 'exit 5', 'Start-Sleep 3600') {
            $w = New-World
            Set-Content "$($w.root)/bin/docker.ps1" $docker
            $r = Invoke-Tool $w land -Task T9 -DockerSeconds 2
            Assert ($r.code -eq 3 -and $r.out -match 'docker (ended with|gave no answer)') "exit code $($r.code): $($r.out)"
            Assert ((Get-Content -Raw "$($w.main)/target/run/state.md") -match 'landed T9') 'no line for the state'
        }
    }

    # The names.
    'a name broken by white space is not posted'                  = {
        $w = New-World
        Put "$($w.root)/names.txt" "ZanzibarPlan`nBlue Heron"
        foreach ($text in "ab`rZanzibarPlan", "the Blue`nHeron", "the Blue`r`n  Heron", 'the Blue  Heron', "the Blue`tHeron", "the Blue$([char]0xA0)Heron") {
            $r = Invoke-Tool $w land -Say $text
            Assert ($r.code -eq 1 -and $r.out -match 'list of names' -and -not (@(Calls $w) -match 'comment')) "posted: $($text -replace '\s', '_'): $($r.out)"
        }
        Put "$($w.task)/$notesPath" ((Notes $w.gated) + "`nmore"); Commit $w.task "for the Blue`nHeron" | Out-Null
        Git-At $w.main push -q origin task/t9
        Assert-Refused $w 'list of names'
    }
    'a name in disguise is not posted'                            = {
        $w = New-World
        Put "$($w.root)/names.txt" "ZanzibarPlan`nBlue Heron`nJos$([char]0xE9)Plan`n(?i)share\\samples\\deep`nGrey[\s]Owl`n(?i)(?:Dark|Pale) Falcon`nColou?r Marrow`nQuill\w* Fen`n\bEd\b"
        $marks = 0xAD, 0x200B, 0x200C, 0x200D, 0x2060, 0x200E, 0xFEFF, 0x2800, 0x3164, 0x115F, 0x1B, 0x34F, 0xFE0F, 0x180E | ForEach-Object { "$([char]$_)" }
        $marks += [char]::ConvertFromUtf32(0xE0020)
        $texts = @($marks | ForEach-Object { "the Zanzi${_}barPlan" }) + @($marks[0, 1, 7] | ForEach-Object { "the Blue${_}Heron"; "the Blue ${_} Heron" })
        $texts += "Jose$([char]0x301)Plan", "the Zanzibar$([char]0x0B)Plan", "the Zanzibar$([char]0x2028)Plan", 'the Zanzi barPlan', 'Z a n z i b a r P l a n', 'SHARE/sam ples/deep', 'the Grey  Owl', 'grey owl',
            "$([char]0xFF3A)anzibarPlan", 'BLUEHERON'
        # With markup and other signs inside.
        $texts += '**Blue** Heron', 'Zanzibar**Plan**', "Blue`n> Heron", "Zanzibar-`nPlan", 'Blue-Heron', 'Blue_Heron', 'Blue%20Heron', 'Blue%2520Heron',
            'Blue<!-- a word -->Heron', "Zanzibar<!--`n-->Plan", 'Blue&nbsp;Heron', 'Zanzi&#98;arPlan', 'Zanzi&shy;barPlan', '<b>Blue</b> <i>Heron</i>', '[Blue](x.md) Heron',
            "Jos%C3%A9Plan", 'Jos&eacute;Plan', '<a title="Blue-Heron">x</a>', 'B.l.u.e.H.e.r.o.n'
        # The same for lines of the list that are patterns.
        foreach ($two in ('Pale', 'Falcon'), ('Color', 'Marrow'), ('Quillon', 'Fen')) {
            $a, $b = $two
            $texts += "$a$b", "$a`n  $b", "$($a.Insert(3, [string][char]0x200B)) $b", "$($a.Insert(2, [string][char]0xAD))$b", "$($a.Insert(2, ' ')) $b", "**$a** $b", "__$($a)__ ``$b``",
                "$a%20$b", "$a&nbsp;$b", "$a<!-- a word --> $b", "[$a](x.md) $b", "$a`n> $b", "<b>$a</b> $b"
        }
        $texts += "E$([char]0x200B)d said", '**Ed** said'
        # All in one process, and without the search of outgoing.ps1, which makes a repository for each.
        $script = "param(`$Tools, `$Main, `$Texts); . `"`$Tools/land.ps1`" -Repo `$Main; foreach (`$t in Get-Content -Raw `$Texts | ConvertFrom-Json) { `"rule:`$(Find-Disguise `$t)`" }"
        Set-Content "$($w.root)/ask.ps1" $script
        $env:KOJAST_PRIVATE_NAMES = "$($w.root)/names.txt"
        $ask = { param($all) ConvertTo-Json @($all) | Set-Content "$($w.root)/texts.json"; @(pwsh -NoProfile -File "$($w.root)/ask.ps1" $PSScriptRoot $w.main "$($w.root)/texts.json") }
        $rules = & $ask $texts
        Assert ($rules.Count -eq $texts.Count) "answers: $($rules -join ' / ')"
        foreach ($i in 0..($texts.Count - 1)) { Assert ($rules[$i] -ne 'rule:') "passed: $($texts[$i] | ConvertTo-Json -EscapeHandling EscapeNonAscii)" }
        $fine = & $ask @('landed W30a: 0123abc; #37 #38; 12 minutes; 61 GB free', 'a blue bird and a heron, 100% of 5 < 7 & 8 > 6')
        Assert (($fine -join ' ') -eq 'rule: rule:') "refused without a name: $($fine -join ' / ')"
        $r = Invoke-Tool $w land -Say $texts[1]
        Assert ($r.code -eq 1 -and $r.out -match 'refused: .*list of names' -and $r.out -notmatch 'Zanz' -and -not (@(Calls $w) -match 'comment')) "it was posted: $($r.out)"
    }
    'a row with a private name is not folded'                     = {
        $w = New-World
        Put "$($w.main)/$notesPath" ((Notes $w.gated) -replace 'A finding', 'The ZanzibarPlan')
        $before = Get-Everything $w
        $r = Invoke-Tool $w fold
        Assert ($r.code -eq 1 -and $r.out -match 'T9.md.*X-T9-1' -and $r.out -notmatch 'Zanzibar|K-T9-1') "exit code $($r.code): $($r.out)"
        Assert ((Get-Everything $w) -eq $before) 'something was written'
    }

    # A dry run, also with the settings that git gives to a hook.
    'a dry run of any script changes no file and no ref'          = {
        $w = New-World; $w.state.pr = $true
        Put "$($w.main)/$notesPath" (Notes $w.gated)
        $before = Get-Everything $w
        foreach ($run in @('land', '-Task', 'T9'), @('land', '-Say', 'next: W1'), @('fold'), @('fold', '-Lines'), @('red', '-Task', 'T9'), @('red', '-Task', 'T8')) {
            foreach ($inHook in $false, $true) {
                if ($inHook) { $env:GIT_DIR = "$($w.main)/.git"; $env:GIT_WORK_TREE = $w.main; $env:GIT_INDEX_FILE = "$($w.main)/.git/index" }
                try { $r = Invoke-Tool $w @run -DryRun } finally { Remove-Item env:GIT_DIR, env:GIT_WORK_TREE, env:GIT_INDEX_FILE -ErrorAction Ignore }
                Assert ($r.code -eq ($run[-1] -eq 'T8' ? 1 : 0)) "$run, in a hook ${inHook}: exit code $($r.code): $($r.out)"
                Assert ((Get-Everything $w) -eq $before) "$run, in a hook ${inHook}: something changed"
            }
        }
        Assert (-not (@(Calls $w) -notmatch '^(pr|run|issue) (list|view)')) "it asked for: $(Calls $w)"
    }

    # Folding and the first lines.
    'a row that cannot be read, or an id used twice, stops the fold' = {
        foreach ($bad in 'A line without an id', '- L-T8-1, Fixed: Of another task', "- L-T9-1, Fixed: One`n- L-T9-1, Fixed: Two") {
            $w = New-World
            Put "$($w.main)/$notesPath" (Notes $w.gated '#37' $bad)
            $r = Invoke-Tool $w fold
            Assert ($r.code -eq 1 -and $r.out -match 'refused: .*T9.md') "exit code $($r.code): $($r.out)"
            Assert (-not ((Git-At $w.main status --short) -match 'decisions|CHANGELOG')) 'something was written'
        }
    }
    'a folded row is known after an edit by hand'                 = {
        $w = New-World
        Put "$($w.main)/$notesPath" (Notes $w.gated)
        Assert ((Invoke-Tool $w fold).code -eq 0) 'the first fold failed'
        foreach ($edit in @('CHANGELOG.md', '(<!-- L-T9-1 -->)', '$1 (issue 37)'), @('docs/decisions.md', '\| K-T9-1 \|', '| [K-T9-1](#k) and more |'),
            @('tracker/phase-4/findings.md', '\| X-T9-1 \|', '|**`X-T9-1`**, seen twice|')) {
            $path = "$($w.main)/$($edit[0])"
            Put $path ((Get-Content -Raw $path) -replace $edit[1], $edit[2]).TrimEnd()
        }
        $before = Get-Everything $w
        $r = Invoke-Tool $w fold
        Assert ($r.code -eq 0 -and (Get-Everything $w) -eq $before) "a row was added again: $($r.out)"
        # In every kind of markup, at the place of the row's own id.
        $path = "$($w.main)/docs/decisions.md"
        $text = Get-Content -Raw $path
        foreach ($cell in '_K-T9-1_', '__K-T9-1__', '*K-T9-1*', '`K-T9-1`', '~~K-T9-1~~', '[_K-T9-1_][k]', '<b id="K1">K-T9-1</b>', 'Row K-T9-1') {
            Put $path ($text -replace '\| \[K-T9-1\]\(#k\) and more \|', "| $cell |").TrimEnd()
            $before = Get-Everything $w
            Assert ((Invoke-Tool $w fold).code -eq 0 -and (Get-Everything $w) -eq $before) "added again beside $cell"
        }
        # K-T9-1 is not K-T9-10.
        Put "$($w.main)/$notesPath" ((Notes $w.gated) -replace '(\| K-T9-1)( .*)', "`$1`$2`n`${1}0`$2")
        Assert ((Invoke-Tool $w fold).code -eq 0) 'the third fold failed'
        Assert (@((Get-Content "$($w.main)/docs/decisions.md") -match '^\| K-T9-10 \|').Count -eq 1) 'K-T9-10 was taken for K-T9-1'
    }
    'a row that is only cited is folded'                          = {
        $w = New-World
        Put "$($w.main)/$notesPath" ((Notes $w.gated '#37' "- L-T9-2, Fixed: The rest of L-T9-1.`n- L-T9-1, Added: The first.") -replace '\| One \|', '| As X-T9-1 |')
        $path = "$($w.main)/docs/decisions.md"
        Put $path ((Get-Content -Raw $path).TrimEnd() + "`n| K171, was K-T9-1 | d | e | f | g | h |")
        $r = Invoke-Tool $w fold
        Assert ($r.code -eq 0 -and $r.out -match '4 rows added') "exit code $($r.code): $($r.out)"
        $log = Get-Content "$($w.main)/CHANGELOG.md"
        Assert (@($log -match '^- The first\. <!-- L-T9-1 -->$').Count -eq 1 -and @($log -match 'L-T9-2 -->$').Count -eq 1) 'a row of the changelog is lost'
        Assert (@((Get-Content $path) -match '^\| K-T9-1 \|').Count -eq 1) 'the decision is lost'
        Assert ((Invoke-Tool $w fold).out -match '0 rows added') 'the second fold added a row'
    }
    'a row of the changelog begins with a capital, in the order of the kinds' = {
        $w = New-World
        Put "$($w.main)/$notesPath" (Notes $w.gated '#37' "- L-T9-1, Fixed: a small letter.`n- L-T9-2, Known: ``kojast`` begins with code.`n- L-T9-3, Added: élan.`n- L-T9-4, Changed: More.")
        Assert ((Invoke-Tool $w fold).code -eq 0) 'the fold failed'
        $log = @(Get-Content "$($w.main)/CHANGELOG.md")
        Assert ($log -ccontains '- A small letter. <!-- L-T9-1 -->' -and $log -ccontains '- `kojast` begins with code. <!-- L-T9-2 -->' -and $log -ccontains '- Élan. <!-- L-T9-3 -->') "not as wanted: $($log -join ' / ')"
        $end = [array]::IndexOf($log, '## Unreleased: phase three')
        $kinds = @($log[0..$end] -match '^### ') -join ' '
        Assert ($kinds -ceq '### Added ### Changed ### Fixed ### Known') "the order is: $kinds"
    }
    'a folded row is known beside another id or comment'          = {
        $w = New-World
        Put "$($w.main)/$notesPath" (Notes $w.gated '#37' "- L-T9-1, Fixed: One.`n- L-T9-2, Fixed: Two.")
        Assert ((Invoke-Tool $w fold).code -eq 0) 'the first fold failed'
        foreach ($edit in @('CHANGELOG.md', '(<!-- L-T9-1 -->)', '$1 <!-- checked -->'), @('CHANGELOG.md', '(<!-- checked -->)\n- ', '$1 '), @('docs/decisions.md', '\| K-T9-1 \|', '| K171 = K-T9-1 |')) {
            $path = "$($w.main)/$($edit[0])"
            $old = Get-Content -Raw $path
            $new = $old -replace $edit[1], $edit[2]
            Assert ($new -cne $old) "the test changed nothing: $($edit[2])"
            [IO.File]::WriteAllText($path, $new)
            $r = Invoke-Tool $w fold
            Assert ($r.code -eq 0 -and $r.out -match '0 rows added') "added again after $($edit[2]): $($r.out)"
        }
    }
    'two rows of a new kind get one heading'                      = {
        foreach ($end in '', "`n", "`r`n", "`n`n") {
            $w = New-World
            Put "$($w.main)/$notesPath" (Notes $w.gated '#37' "- L-T9-1, Added: One.`n- L-T9-2, Added: Two.`n- L-T9-3, Security: Three.`n- L-T9-4, Security: Four.")
            [IO.File]::WriteAllText("$($w.main)/CHANGELOG.md", "# C`n`n## Unreleased: phase four`n`n### Fixed`n`n- Old.$end")
            Assert ((Invoke-Tool $w fold).code -eq 0) 'the fold failed'
            $now = [IO.File]::ReadAllText("$($w.main)/CHANGELOG.md") -replace "`r"
            $want = "# C`n`n## Unreleased: phase four`n`n### Added`n`n- One. <!-- L-T9-1 -->`n- Two. <!-- L-T9-2 -->`n`n### Fixed`n`n- Old.`n`n### Security`n`n- Three. <!-- L-T9-3 -->`n- Four. <!-- L-T9-4 -->"
            Assert ($now.TrimEnd() -ceq $want) "not as wanted: $($now | ConvertTo-Json)"
        }
    }
    'a fold only adds bytes'                                      = {
        $w = New-World
        Put "$($w.main)/$notesPath" (Notes $w.gated)
        $mark = [byte[]](0xEF, 0xBB, 0xBF)
        # Both kinds of line ending, a byte order mark, empty lines at the end or no line ending there.
        $old = @{
            'CHANGELOG.md'                = "# C`r`n`n## Unreleased: phase four`r`n`r`n### Fixed`n`n- Old.`r`n`n`n## Older`r`n"
            'docs/decisions.md'           = "# D`r`n`n| Id | b | c | d | e | f |`r`n|---|---|---|---|---|---|`n| K1 | b | c | d | e | f |"
            'tracker/phase-4/findings.md' = "# F`n| # | b | c | d |`r`n|---|---|---|---|`n| X1 | b | c | d |`r`n`n`n"
        }
        $added = @{
            'CHANGELOG.md'                = "- A thing works. <!-- L-T9-1 -->`r`n"
            'docs/decisions.md'           = "`n| K-T9-1 | 2026-12-31, by the run | One | Two | Three | Four |"
            'tracker/phase-4/findings.md' = "| X-T9-1 | T9 | A finding | left: a reason |`r`n"
        }
        foreach ($path in $old.Keys) { [IO.File]::WriteAllBytes("$($w.main)/$path", $mark + [Text.Encoding]::UTF8.GetBytes($old[$path])) }
        $r = Invoke-Tool $w fold
        Assert ($r.code -eq 0) "exit code $($r.code): $($r.out)"
        foreach ($path in $old.Keys) {
            $new = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes("$($w.main)/$path"))
            $want = [Text.Encoding]::Latin1.GetString($mark + [Text.Encoding]::UTF8.GetBytes($old[$path]))
            $at = $new.IndexOf($added[$path], [StringComparison]::Ordinal)
            Assert ($at -ge 0) "${path}: the row is not there with the ending of the line before it: $($new | ConvertTo-Json)"
            Assert ([string]::Equals($new.Remove($at, $added[$path].Length), $want, "Ordinal")) "${path}: an old byte changed: $($new | ConvertTo-Json)"
        }
    }
    'the first lines are written once and the rest stays'         = {
        $w = New-World
        Put "$($w.main)/$notesPath" (Notes $w.gated)
        Put "$($w.main)/target/run/state.md" "2026 next: W1`n2026 next: W30a, W30c`n2026 owner: Look at one"
        foreach ($time in 1, 2) {
            $r = Invoke-Tool $w fold -Lines
            Assert ($r.code -eq 0) "exit code $($r.code): $($r.out)"
        }
        $body = (Get-Content -Raw "$($w.root)/bin/state.json" | ConvertFrom-Json).body
        Assert ([regex]::Matches($body, 'State: running').Count -eq 1) "the lines are there not once: $body"
        Assert ($body -match '(?s)1 landings.*T9 \(#37, #38\).*Next: W30a, W30c.*Look at one.*Closes #37, closes #38.*Older words') "not the lines: $body"
        Add-Content "$($w.main)/target/run/state.md" 'x owner: ZanzibarPlan'
        $r = Invoke-Tool $w fold -Lines
        Assert ($r.code -eq 1 -and @(@(Calls $w) -match '^pr edit').Count -eq 2) 'a private name went into the first lines'
    }

    # The red commit.
    'red.ps1 opens a draft and names the red tests'               = {
        $w = New-World; $w.state.pr = $false
        $w.state.quick = Run @((Job linux 'failure'), (Job windows)) 'failure'
        $r = Invoke-Tool $w red -Task T9
        Assert ($r.code -eq 0 -and $r.out -match 'hosted run 100, red in live::a_red_one') "exit code $($r.code): $($r.out)"
        Assert (@(Calls $w) -match '^pr create --draft --base phase-4 --head task/t9 ') 'no draft'
        $w = New-World
        $r = Invoke-Tool $w red -Task T9
        Assert ($r.code -eq 1 -and $r.out -match 'is green') "a green run passed for a red one: $($r.out)"
        Assert (-not (@(Calls $w) -match '^pr create')) 'a second pull request'
        $w = New-World; $w.state.pr = $false
        $r = Invoke-Tool $w red -Task T9 -Title 'ZanzibarPlan'
        Assert ($r.code -eq 1 -and -not (@(Calls $w) -match '^pr create')) 'a private name went into a title'
    }
}

$script:count = 0
$script:first = $null
$red = 0
$chosen = @($tests.Keys | Where-Object { $_ -like "*$Only*" })
$chosen = @(for ($i = $Part - 1; $i -lt $chosen.Count; $i += $Of) { $chosen[$i] })
if (-not $chosen) { "no test has `"$Only`" in its name"; exit 1 }
$old = $env:KOJAST_PRIVATE_NAMES
try {
    foreach ($name in $chosen) {
        try { & $tests[$name]; "ok    $name" } catch { $red++; "RED   $name`n      $_" }
    }
} finally {
    $env:KOJAST_PRIVATE_NAMES = $old
    if (Test-Path $top) { Remove-Item -Recurse -Force -LiteralPath $top }
}
"$red red"
exit [int]($red -gt 0)
