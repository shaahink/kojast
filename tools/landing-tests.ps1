<#
The tests of land.ps1, red.ps1 and fold.ps1.

    pwsh tools/landing-tests.ps1 [-Only <part of a name>]

Every test makes a repository of its own below a temporary folder: a bare "origin", a clone in
place of the main checkout and a checkout of the task T9. `gh` and `docker` are stand-ins that
write down what they were asked. Nothing here reaches GitHub, Docker or this repository.
Exit code: 0 if all are green, else 1.
#>
param([string]$Only = '')
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$top = Join-Path ([IO.Path]::GetTempPath()) "kojast-landing-tests-$PID"
$notesPath = 'tracker/phase-4/notes/T9.md'

# The stand-in for gh. It answers from state.json beside it, reads the head of a branch from the
# bare repository, and merges there as GitHub would.
$fakeGh = @'
$all = $args
Add-Content -LiteralPath "$PSScriptRoot/calls.log" (($all -join ' ') -replace '\r?\n', ' // ')
$s = Get-Content -Raw -LiteralPath "$PSScriptRoot/state.json" | ConvertFrom-Json
function Option($name) { $i = [array]::IndexOf($all, $name); if ($i -ge 0) { $all[$i + 1] } }
function Head($branch) { git -C $s.origin rev-parse --verify -q "refs/heads/$branch" }
function Json($what) { ConvertTo-Json -Depth 9 -Compress -InputObject $what }
$request = @{ number = 5; title = $s.title; baseRefName = $s.base; isDraft = $true; isCrossRepository = $s.fork
    headRefName = 'task/t9'; headRefOid = Head 'task/t9'; state = 'OPEN'; statusCheckRollup = @($s.rollup) }
switch ("$($all[0]) $($all[1])") {
    'pr list' {
        if ((Option '--base') -eq 'main') {
            Json @(@{ number = 7; isCrossRepository = $false; body = $s.body } | Where-Object { $s.phasePr })
        } else { Json @($request | Where-Object { $s.pr }) }
    }
    'pr view' {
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

# A repository with a phase branch, and the task T9 with one commit of code and its notes.
function New-World([string]$Closes = '#37, #38') {
    $script:count++
    $w = @{ root = "$top/$script:count"; origin = "$top/$script:count/origin.git"; main = "$top/$script:count/main" }
    $w.task = "$($w.main)/.claude/worktrees/t9"
    $w.outside = "$($w.root)/outside"
    New-Item -ItemType Directory -Force $w.root, "$($w.root)/bin" | Out-Null
    git init -q --bare -b main $w.origin
    git init -q -b main $w.main
    foreach ($pair in @('user.name', 'T'), @('user.email', 't@t'), @('commit.gpgsign', 'false'), @('core.autocrlf', 'false')) {
        Git-At $w.main config $pair[0] $pair[1]
    }
    Git-At $w.main remote add origin $w.origin
    Put "$($w.main)/.gitignore" "target`n.claude"
    Put "$($w.main)/TRACKER.md" "# T`n`n**Phase branch:** ``phase-4``"
    Put "$($w.main)/crates/a.rs" ((1..30 | ForEach-Object { "line $_" }) -join "`n")
    Put "$($w.main)/CHANGELOG.md" "# Changelog`n`n## Unreleased: phase three`n`n### Fixed`n`n- Old."
    Put "$($w.main)/docs/decisions.md" "# D`n`n| Id | Date, who | Decision | Reason | Rejected | Detail |`n|---|---|---|---|---|---|`n| K170 | d | See K-T9-1 | r | | |"
    Put "$($w.main)/tracker/phase-4/findings.md" "# F`n`n| # | Found by | Finding | Outcome |`n|---|---|---|---|`n| X100 | a | b | c |"
    Put "$($w.main)/.github/workflows/ci.yml" 'options: [full-gate]'
    Commit $w.main 'start' | Out-Null
    Git-At $w.main push -q origin main main:phase-4
    Git-At $w.main fetch -q origin
    Git-At $w.main checkout -q -b phase-4 origin/phase-4
    Git-At $w.main worktree add -q $w.task -b task/t9 origin/phase-4
    Edit-Line $w.task 15 'the task'
    $w.gated = Commit $w.task 'T9: a change'
    Put "$($w.task)/$notesPath" (Notes $w.gated $Closes)
    Commit $w.task 'T9: notes' | Out-Null
    Git-At $w.main push -q origin task/t9
    Put "$($w.task)/target/debug/built" 'x'
    Put "$($w.outside)/keep" 'x'
    $fakeGh | Set-Content "$($w.root)/bin/gh.ps1"
    'Add-Content -LiteralPath "$PSScriptRoot/docker.log" ($args -join " "); exit 0' | Set-Content "$($w.root)/bin/docker.ps1"
    Put "$($w.root)/names.txt" "# made up`nZanzibarPlan"
    $w.state = @{ origin = $w.origin; lock = "$($w.main)/target/run/landing.lock"; title = 'T9: a change'; base = 'phase-4'; fork = $false; pr = $true; phasePr = $true
        body = "Older words.`n"; started = $false; staleHead = $false; rollup = @()
        quick = Run @((Job linux), (Job windows), (Job nightly 'skipped')); full = Run-FullGate }
    $w
}
function Edit-Line($folder, $number, $text) {
    $lines = Get-Content "$folder/crates/a.rs"; $lines[$number - 1] = $text
    Put "$folder/crates/a.rs" ($lines -join "`n")
}
# A commit on the phase branch, as if another task had landed meanwhile.
function Add-ToPhase($w, [scriptblock]$change) {
    & $change
    Commit $w.main 'another task' | Out-Null
    Git-At $w.main push -q origin phase-4
}

function Invoke-Tool($w, [string]$name) {
    if (-not (Test-Path "$($w.root)/bin/kept")) {
        $w.state | ConvertTo-Json -Depth 9 | Set-Content "$($w.root)/bin/state.json"; Set-Content "$($w.root)/bin/kept" ''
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
        $w = New-World
        Add-ToPhase $w { Edit-Line $w.main 13 'near the change' }
        Assert-Refused $w 'range-diff'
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
    'notes that are red, unfinished or unreadable are refused'    = {
        foreach ($change in @('linux GREEN', 'linux RED', 'gate'), @('status:   done', 'status:   blocked: x', 'status'),
            @('task:     T9', 'task:     T8', 'names'), @('#37, #38', '#37 in part', 'closes'), @('(?m)^gated.*\n', '', 'gated')) {
            $w = New-World
            Put "$($w.task)/$notesPath" ((Notes $w.gated) -replace $change[0], $change[1])
            Commit $w.task 'T9: notes again' | Out-Null
            Git-At $w.main push -q origin task/t9
            Assert-Refused $w $change[2]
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
        Put "$($w.task)/$notesPath" ((Notes $w.gated) + "`nmore"); Commit $w.task 'for ZanzibarPlan' | Out-Null
        Git-At $w.main push -q origin task/t9
        Assert-Refused $w 'list of names'
    }

    # The checks.
    'a check that is red, skipped, missing or of another head is refused' = {
        foreach ($quick in (Run @((Job linux), (Job windows 'skipped'))), (Run @((Job linux 'failure'), (Job windows)) 'failure'),
            (Run @((Job linux))), (Run @((Job linux), (Job windows), (Job more 'failure')) 'failure'), (Run @() 'skipped')) {
            $w = New-World; $w.state.quick = $quick
            Assert-Refused $w 'run 100'
        }
        $w = New-World; $w.state.quick.status = 'in_progress'
        Assert-Refused $w 'not ended'
        $w = New-World; $w.state.staleHead = $true
        Assert-Refused $w 'not ended'
        $w = New-World
        $w.state.rollup = @(@{ __typename = 'CheckRun'; workflowName = 'other'; name = 'x'; status = 'COMPLETED'; conclusion = 'FAILURE'; startedAt = '2026-12-31T00:00:00Z' })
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
$red = 0
$chosen = @($tests.Keys | Where-Object { $_ -like "*$Only*" })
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
