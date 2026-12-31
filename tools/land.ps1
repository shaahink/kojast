<#
Lands one task on the phase branch: the ten steps of "Landing a task" in the phase's plan.

    pwsh tools/land.ps1 -Task W30a -DryRun     # says what it would do and changes nothing
    pwsh tools/land.ps1 -Task W30a
    pwsh tools/land.ps1 -Say 'next: W30b, V1'  # one line for the state file and the pull request

What it may do is little, and each point has a test in tools/landing-tests.ps1:
- It pushes one refspec, task/<id>:task/<id>, with lease.
- It merges only into the phase branch that TRACKER.md of the main checkout names, never into
  main, and never past a check: `--admin` is written nowhere here.
- It deletes only the folder "target" of the task's checkout directly below .claude/worktrees,
  never through a link and never target/baseline, and that checkout's folder in Docker's volume.
- Whatever it posts is first searched by outgoing.ps1 for the names of the owner's list.
Whatever it cannot tell, it refuses. The rebase is made in a clone in the temporary folder, so
the checkout of the worker stays as it is, and a dry run too leaves nothing behind.

Exit codes: 0 landed; 1 refused, nothing was merged; 3 merged, but what the last lines name is
still to be done by hand.

red.ps1 and fold.ps1 load this file for its functions; loaded so, it does nothing by itself.
#>
param(
    [string]$Task = '',
    [string]$Say = '',
    [switch]$DryRun,
    [string]$Repo = (Split-Path $PSScriptRoot -Parent),
    [string]$Gh = 'gh', # These two are other programs in the tests.
    [string]$Docker = 'docker',
    [int]$PollSeconds = 30,
    [int]$WaitMinutes = 45,
    [int]$DockerSeconds = 300
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
# Or a name that is not Latin is read wrongly from git, and then not found by the search.
[Console]::OutputEncoding = [Text.UTF8Encoding]::new()

function Stop-With([string]$Why) { throw "refused: $Why" }

# Runs a whole script: an error of any kind is a message and exit code 1.
function Invoke-Guarded([scriptblock]$Do) {
    try { & $Do } catch { "$_"; exit 1 }
}

# git in a folder. An exit code that is not 0 is an error. No param(): git's own options pass.
function Invoke-Git {
    $folder, $rest = $args
    $out = & git -C $folder @rest 2>&1
    $code = $LASTEXITCODE
    $lines = @($out | Where-Object { $_ -isnot [Management.Automation.ErrorRecord] })
    if ($code -ne 0) { Stop-With "git $($rest -join ' ') ended with ${code}: $($out -join ' / ')" }
    $lines
}

function Get-MainCheckout([string]$From) {
    $git = Invoke-Git $From rev-parse --path-format=absolute --git-common-dir
    if ((Split-Path $git -Leaf) -ne '.git') { Stop-With "$From is in no ordinary checkout" }
    [IO.Path]::GetFullPath((Split-Path $git -Parent))
}

function Get-PhaseBranch([string]$Checkout) {
    $named = @(Get-Content -LiteralPath "$Checkout/TRACKER.md" | Where-Object { $_ -match '^\*\*Phase branch:' })
    if ($named.Count -ne 1 -or $named[0] -cnotmatch '^\*\*Phase branch:\*\* `(phase-[0-9]+)`\s*$') {
        Stop-With 'TRACKER.md does not name one phase branch in its line "Phase branch"; main is never one'
    }
    $Matches[1]
}

# gh, always for the repository that is the origin of the main checkout.
function Invoke-Gh {
    $url = Invoke-Git $Main remote get-url origin
    $slug = if ($url -match 'github\.com[:/]([^/]+/[^/]+?)(\.git)?/?$') { $Matches[1] } else { 'no/repository' }
    if ($slug -eq 'no/repository' -and $Gh -eq 'gh') { Stop-With 'the origin is not on GitHub' }
    $out = & $Gh @args -R $slug 2>&1
    $code = $LASTEXITCODE
    if ($code -ne 0) { Stop-With "gh $($args[0..1] -join ' ') ended with ${code}: $($out -join ' / ')" }
    @($out | Where-Object { $_ -isnot [Management.Automation.ErrorRecord] }) -join "`n"
}

# Every change goes through here, so that a dry run changes nothing.
function Invoke-Change([string]$What, [scriptblock]$Do) {
    if ($DryRun) { Write-Host "would $What"; return }
    Write-Host $What
    & $Do | Out-Null
}

function New-TemporaryPath { Join-Path ([IO.Path]::GetTempPath()) "kojast-land-$([guid]::NewGuid().ToString('N'))" }

# The search of outgoing.ps1 over a range. Its output holds the lines of the list, so it is
# not shown, and an error of it is not either.
function Test-Range([string]$Checkout, [string]$Range) {
    $code = 2; $said = @()
    try { $said = @(& "$PSScriptRoot/outgoing.ps1" -Repo $Checkout -Range $Range 6>&1); $code = $LASTEXITCODE } catch { $code = 2 }
    @{ code = $code; lines = ("$said" -match '(\d+) added lines searched') ? [int]$Matches[1] : 0 }
}

# Refuses a text that holds a name of the list. outgoing.ps1 searches commits, so the text is
# made one, in a repository of its own.
function Assert-Text([string]$Text, [string]$What) {
    $box = New-TemporaryPath
    try {
        git init -q $box
        $as = '-c', 'user.name=x', '-c', 'user.email=x', '-c', 'commit.gpgSign=false', '-c', 'core.hooksPath=/dev/null', '-c', 'core.autocrlf=false'
        Invoke-Git $box @as commit -q --allow-empty -m a | Out-Null
        # The space: a line that begins with "++" would look like the head of a difference.
        $lines = @($Text -split '\r?\n' | ForEach-Object { " $_" })
        [IO.File]::WriteAllText("$box/text", ($lines -join "`n") + "`n")
        Invoke-Git $box @as add -f text | Out-Null
        Invoke-Git $box @as commit -q -m b | Out-Null
        $found = Test-Range $box 'HEAD~1..HEAD'
    } finally { if (Test-Path -LiteralPath $box) { Remove-Item -Recurse -Force -LiteralPath $box } }
    if ($found.code -ne 0 -or $found.lines -ne $lines.Count) {
        Stop-With "$What was not passed by the search for the list of names (outgoing.ps1: $($found.code)); it is not posted"
    }
}

# The open pull request of a branch, or nothing. One from a fork can have a branch of any name.
function Get-Request([string]$Branch, [string]$Base) {
    $fields = 'number,title,body,baseRefName,headRefName,isCrossRepository'
    $all = @(Invoke-Gh pr list --state open --head $Branch --base $Base --limit 50 --json $fields | ConvertFrom-Json)
    $ours = @($all | Where-Object { -not $_.isCrossRepository })
    if ($ours.Count -gt 1) { Stop-With "more than one pull request of $Branch into $Base" }
    $ours
}

# Adds a line to the state file and posts it on the phase's pull request.
function Add-StateLine([string]$Line) {
    Assert-Text $Line 'the line for the state'
    $line = "$(Get-Date -Format 'yyyy-MM-ddTHH:mm') $Line"
    Invoke-Change "write to target/run/state.md: $line" {
        New-Item -ItemType Directory -Force "$Main/target/run" | Out-Null
        Add-Content -LiteralPath "$Main/target/run/state.md" $line
    }
    $phases = Get-Request $Phase 'main'
    if (-not $phases) { Write-Host "$Phase has no pull request into main: the line is in the file only"; return }
    Invoke-Change "post it on pull request $($phases.number)" { Invoke-Gh pr comment $phases.number --body $line }
}

# The block that notes begin with, as a table. The first line that is no field ends it.
function Read-Block([string[]]$Lines, [string]$Name) {
    $block = @{}
    foreach ($line in $Lines | Where-Object { $_.Trim() -and $_ -notmatch '^```' }) {
        if ($line -cnotmatch '^(task|status|gated|gate|lines|closes|differs):\s*(.*)$') { break }
        if ($block.ContainsKey($Matches[1])) { Stop-With "$Name has the field $($Matches[1]) twice" }
        $block[$Matches[1]] = $Matches[2].Trim()
    }
    foreach ($field in 'task', 'status', 'gated', 'gate', 'closes') {
        if (-not $block[$field]) { Stop-With "$Name has no field `"$field`" in its first block" }
    }
    if ($block.closes -notmatch '^(none\b.*|#\d+([ ,]+#\d+)*)$') {
        Stop-With "$Name, closes: neither `"none`" nor a list of issues like #37, #38"
    }
    $block.issues = @(if ($block.closes -match '^#') { [regex]::Matches($block.closes, '\d+').Value })
    $block
}

# Waits for the newest hosted run of exactly this commit, but for the runs in $Not.
function Wait-Run([string]$Branch, [string]$Kind, [string]$Sha, [long[]]$Not = @(), [int]$Minutes = $WaitMinutes) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $failed = 0
    while ($true) {
        try {
            $id = Get-RunIds $Branch $Kind $Sha | Where-Object { $_ -notin $Not } | Select-Object -First 1
            if ($id) {
                $run = Get-Run $id
                if ($run.headSha -eq $Sha -and $run.event -eq $Kind -and $run.status -eq 'completed') { return $run }
            }
            $failed = 0
        } catch { if (++$failed -ge 3) { throw } }
        if ($clock.Elapsed.TotalMinutes -ge $Minutes) {
            Stop-With "the hosted run ($Kind) of $Sha has not ended after $Minutes minutes, or there is none"
        }
        Start-Sleep -Seconds $PollSeconds
    }
}
function Get-RunIds([string]$Branch, [string]$Kind, [string]$Sha) {
    $all = Invoke-Gh run list --workflow ci.yml --branch $Branch --event $Kind --commit $Sha --limit 20 --json 'databaseId,headSha'
    @($all | ConvertFrom-Json | Where-Object headSha -EQ $Sha | ForEach-Object { [long]$_.databaseId } | Sort-Object -Descending)
}
function Get-Run([long]$Id) {
    $run = Invoke-Gh run view $Id --json 'headSha,event,status,conclusion,jobs' | ConvertFrom-Json
    $run | Add-Member id $Id -PassThru
}

# The checks of a pull request: `linux` and `windows` ended in success, and no other job is red.
function Assert-Quick($Run) {
    foreach ($name in 'linux', 'windows') {
        $jobs = @($Run.jobs | Where-Object name -CEQ $name)
        if ($jobs.Count -ne 1 -or $jobs[0].conclusion -ne 'success') {
            Stop-With "run $($Run.id): the job $name is not green ($($jobs.conclusion -join ', '))"
        }
    }
    if ($Run.conclusion -ne 'success') { Stop-With "run $($Run.id) ended with $($Run.conclusion)" }
}
# The jobs of a full gate started by hand are told by how their names begin ($Jobs): one for
# ubuntu and one for windows, whatever their versions. A run that has no jobs yet may be one.
function Test-HasFullGate($Run, [string]$Jobs) {
    @($Run.jobs | Where-Object { "$($_.name)".StartsWith($Jobs) }).Count -gt 0 -or ($Run.status -ne 'completed' -and -not $Run.jobs)
}
function Assert-FullGate($Run, [string]$Jobs) {
    foreach ($system in 'ubuntu', 'windows') {
        $found = @($Run.jobs | Where-Object { "$($_.name)".StartsWith("$Jobs$system") })
        if ($found.Count -ne 1 -or $found[0].conclusion -ne 'success') {
            Stop-With "run $($Run.id), the full gate: the job `"$Jobs$system...`" is not green ($($found.conclusion -join ', '))"
        }
    }
    if ($Run.conclusion -ne 'success') { Stop-With "run $($Run.id), the full gate, ended with $($Run.conclusion)" }
}

# Whether a difference holds anything but documents. Plain files only, and beside code a
# document is code, as CI has it: it can be compiled in, or be a test's data.
function Test-BringsCode([string]$Checkout, [string]$From, [string]$To) {
    foreach ($line in Invoke-Git $Checkout diff --raw --no-renames --ignore-submodules=none $From $To) {
        $about, $path = $line -split "`t", 2
        $isPlain = $about -match '^:(100644 100644|000000 100644|100644 000000) '
        $isDocument = $path -cmatch '^(tracker|reports|docs)/|\.md$' -and $path -cnotmatch '^(crates|xtask|spikes|desktop)/'
        if (-not ($isPlain -and $isDocument)) { return $true }
    }
    $false
}

# Refuses unless the commits of two ranges are the same patches, one for one.
function Assert-SamePatches([string]$Checkout, [string]$Before, [string]$After, [int]$Count) {
    if ($Count -eq 0) { return }
    $lines = @(Invoke-Git $Checkout range-diff --no-color $Before $After)
    $same = @($lines -match '^\s*\d+:\s+[0-9a-f]+ = \s*\d+:\s+[0-9a-f]+ ')
    if ($lines.Count -ne $Count -or $same.Count -ne $Count) {
        Stop-With "git range-diff $Before $After shows a changed patch: gate the task again"
    }
}

# Where the build output of a branch's checkout is, or nothing if there is no such checkout.
function Get-TaskCheckout([string]$Branch) {
    $at = $null; $found = $null
    foreach ($line in Invoke-Git $Main worktree list --porcelain) {
        if ($line -match '^worktree (.+)$') { $at = $Matches[1] }
        elseif ($line -ceq "branch refs/heads/$Branch") { $found = [IO.Path]::GetFullPath($at) }
    }
    if (-not $found) { return }
    $below = [IO.Path]::GetFullPath("$Main/.claude/worktrees")
    if ([IO.Path]::GetDirectoryName($found) -ne $below) { Stop-With "the checkout of $Branch is not directly below .claude/worktrees" }
    foreach ($folder in "$Main/.claude", $below, $found) { Assert-Folder $folder }
    $found
}
function Assert-Folder([string]$Path) {
    $item = Get-Item -Force -LiteralPath $Path
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { Stop-With "$Path is a link: nothing is deleted through it" }
    if (-not $item.PSIsContainer) { Stop-With "$Path is no folder" }
}
function Remove-Target([string]$Checkout) {
    $target = Join-Path $Checkout 'target'
    if (-not (Get-Item -Force -LiteralPath $target -ErrorAction SilentlyContinue)) { Write-Host 'no folder target to remove'; return }
    Assert-Folder $target
    Invoke-Change "delete $target, but for a baseline in it" {
        # PowerShell deletes a link inside as a link, and not what it points to.
        Get-ChildItem -Force -LiteralPath $target | Where-Object Name -NE 'baseline' | Remove-Item -Recurse -Force
        if (-not (Get-ChildItem -Force -LiteralPath $target)) { Remove-Item -Force -LiteralPath $target }
    }
}
function Remove-DockerTarget([string]$Checkout) {
    # Named as in gate.ps1, which builds the main checkout, `kojast`, in another folder.
    $leaf = Split-Path $Checkout -Leaf
    if ($leaf -notmatch '^[A-Za-z0-9_-]+$' -or $leaf -eq 'kojast') { Stop-With "the folder of $leaf in Docker's volume may be that of another checkout" }
    Invoke-Change "delete /build/kojast-user/target-$leaf in the volume ifs-build" {
        # Docker can stop answering, and the task is merged by now: the rest must still be done.
        $job = Start-ThreadJob {
            & $using:Docker run --rm -v ifs-build:/build ifs-bench:tools rm -rf '--' "/build/kojast-user/target-$using:leaf" 2>&1 | Out-String
            $LASTEXITCODE
        }
        if (-not (Wait-Job $job -Timeout $DockerSeconds)) { Stop-With "docker gave no answer for $DockerSeconds seconds" }
        $said = @(Receive-Job $job)
        if ($said[-1] -ne 0) { Stop-With "docker ended with $said" }
    }
}

function Invoke-Landing {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    if ($Task -notmatch '^[A-Za-z0-9]+(-[A-Za-z0-9]+)*$') { Stop-With 'no task, or no id of a task' }
    $branch = "task/$($Task.ToLowerInvariant())"
    $notes = "tracker/$Phase/notes/$Task.md"
    $origin = Invoke-Git $Main remote get-url origin
    if ((Invoke-Git $Main rev-parse --abbrev-ref HEAD) -cne $Phase) { Stop-With "the main checkout is not on $Phase" }

    $request = Get-Request $branch $Phase
    if (-not $request) { Stop-With "there is no open pull request of $branch into $Phase" }
    $number = $request.number
    $subject = "$($request.title) (#$number)"
    if ($subject.Length -gt 72) { $subject = $request.title }
    if ($subject.Length -gt 72) { Stop-With "the title of pull request $number has more than 72 characters" }

    $work = New-TemporaryPath
    try {
        # A fresh clone, which borrows the objects that are here. No setting of the main
        # checkout for pushing reaches it.
        Invoke-Git $Main clone -q --no-tags --reference $Main --branch $branch $origin $work | Out-Null
        foreach ($name in 'user.name', 'user.email') { Invoke-Git $work config $name (Invoke-Git $Main config $name) | Out-Null }
        $head = Invoke-Git $work rev-parse HEAD
        $onto = Invoke-Git $work rev-parse "refs/remotes/origin/$Phase"

        # Step 1. The block, and what came after the gated commit.
        $block = Read-Block (Invoke-Git $work show "${head}:$notes") $notes
        if ($block.task -cne $Task) { Stop-With "$notes names the task $($block.task)" }
        if ($block.status -notmatch '^(done|stopped at green)\b') { Stop-With "the status in $notes is: $($block.status)" }
        if ($block.gate -cmatch '\bRED\b') { Stop-With "the gate in $notes is red" }
        if ($block.gated -notmatch '^[0-9a-f]{7,40}\b') { Stop-With "$notes, gated: no commit" }
        $gated = Invoke-Git $work rev-parse --verify "$($Matches[0])^{commit}"
        $base = Invoke-Git $work merge-base $onto $head
        if (Invoke-Git $work rev-list --merges "$base..$head") { Stop-With "there is a merge commit in $branch" }
        # The branch may have been rebased since its gate, by a landing that then stopped. So
        # its first commits must be the gated ones as patches, and the rest the notes only.
        $gatedBase = Invoke-Git $work merge-base $onto $gated
        $gatedCount = [int](Invoke-Git $work rev-list --count "$gatedBase..$gated")
        $commits = @(Invoke-Git $work rev-list --reverse "$base..$head")
        if ($gatedCount -eq 0 -or $commits.Count -lt $gatedCount) { Stop-With "the gated commit is not in $branch" }
        if ($gated -ne $commits[$gatedCount - 1]) {
            Assert-SamePatches $work "$gatedBase..$gated" "$base..$($commits[$gatedCount - 1])" $gatedCount
        }
        foreach ($commit in $commits | Select-Object -Skip $gatedCount) {
            $files = @(Invoke-Git $work diff-tree --no-commit-id --name-only --no-renames -r $commit)
            if ($files | Where-Object { $_ -cne $notes }) { Stop-With "$commit comes after the gated commit and changes more than the notes" }
        }

        # Step 2. The rebase.
        Invoke-Git $work rebase -q --no-autosquash $onto | Out-Null
        $new = Invoke-Git $work rev-parse HEAD
        if ($new -ne $head) { Assert-SamePatches $work "$base..$head" "$onto..$new" $commits.Count }
        $bringsCode = Test-BringsCode $work $gatedBase $onto

        # Step 3. What goes out: each commit by itself, as one can hold what the next takes away.
        $out = @(Invoke-Git $work rev-list --reverse "$onto..$new")
        foreach ($range in @("$onto..$new") + @($out | ForEach-Object { "$_~1..$_" })) {
            $found = Test-Range $work $range
            if ($found.code -ne 0) { Stop-With "outgoing.ps1 ended with $($found.code) for $range" }
        }
        $words = @($subject) + (Invoke-Git $work log --format=%B "$onto..$new") +
            (Invoke-Git $work -c core.quotePath=false log --name-only --no-renames --format= "$onto..$new")
        Assert-Text ($words -join "`n") 'a message or a path of a commit, or the title'

        # Step 4. The push. The address and the refspec are written out, and the lease names the
        # commit that was read above.
        if ($new -ne $head) {
            Invoke-Change "push ${branch}:$branch, $head to $new" {
                Invoke-Git $work push -q --no-follow-tags --no-recurse-submodules "--force-with-lease=refs/heads/${branch}:$head" `
                    $origin "${new}:refs/heads/$branch"
            }
        } else { Write-Host "nothing to push: $branch is on the head of $Phase$($DryRun ? ' (else it would push)' : '')" }

        # Steps 5 and 6. The hosted checks of exactly this head.
        if ($bringsCode) {
            # One that was started before for this head is the one that counts, also when it is red:
            # landing twice must not try until it is green. `gh run rerun` is a person's choice.
            # Before T4 the run by hand has no input, and its jobs have the name of the nightly run.
            $hasInput = (Invoke-Git $work show "${new}:.github/workflows/ci.yml") -match '\bfull-gate\b'
            $jobs = $hasInput ? 'full-gate, ' : 'nightly ('
            $others = @(if (-not $DryRun -or $new -eq $head) { Get-RunIds $branch 'workflow_dispatch' $new })
            $known = $others | Where-Object { Test-HasFullGate (Get-Run $_) $jobs } | Select-Object -First 1
            if (-not $known) {
                $choice = @(if ($hasInput) { '-f', 'run=full-gate' })
                Invoke-Change "start the full gate on $branch" { Invoke-Gh workflow run ci.yml --ref $branch @choice }
            }
            if ($known -or -not $DryRun) {
                $full = Wait-Run $branch 'workflow_dispatch' $new @($others | Where-Object { $_ -ne $known }) ($DryRun ? 0 : $WaitMinutes)
                Assert-FullGate $full $jobs
                Write-Host "run $($full.id): the full gate is green"
            }
        }
        if ($DryRun -and $new -ne $head) { Write-Host 'would wait for the checks linux and windows of the new head' }
        else {
            $quick = Wait-Run $branch 'pull_request' $new @() ($DryRun ? 0 : $WaitMinutes)
            Assert-Quick $quick
            Write-Host "run $($quick.id): linux and windows are green"
        }

        # Step 7. Everything is looked at once more, as the waiting was long.
        $now = Invoke-Gh pr view $number --json 'state,isDraft,title,baseRefName,headRefName,headRefOid,isCrossRepository,statusCheckRollup' | ConvertFrom-Json
        if ($now.state -ne 'OPEN' -or $now.baseRefName -cne $Phase -or $now.headRefName -cne $branch -or $now.isCrossRepository -or
            $now.headRefOid -ne ($DryRun ? $head : $new) -or $now.title -cne $request.title) { Stop-With "pull request $number is not what it was" }
        if (((Invoke-Git $work ls-remote $origin "refs/heads/$Phase") -split "`t")[0] -ne $onto) { Stop-With "$Phase has moved meanwhile: land again" }
        if (-not $DryRun -or $new -eq $head) { Assert-NoRedCheck $now.statusCheckRollup }
        if ($now.isDraft) { Invoke-Change "mark pull request $number as ready" { Invoke-Gh pr ready $number } }
        Invoke-Change "merge pull request $number into ${Phase}: $subject" {
            $failed = $null
            try { Invoke-Gh pr merge $number --squash --match-head-commit $new --subject $subject } catch { $failed = $_ }
            $after = Invoke-Gh pr view $number --json 'state,mergeCommit' | ConvertFrom-Json
            if ($after.state -ne 'MERGED') { Stop-With "pull request $number is not merged. $failed" }
            $script:merged = $after.mergeCommit.oid
        }
    } finally { if (Test-Path -LiteralPath $work) { Remove-Item -Recurse -Force -LiteralPath $work } }
    if ($DryRun) { $script:merged = '<the merged commit>' }

    # From here on the task is merged: a step that fails is named at the end, and the rest is done.
    $script:owed = @()
    function Step([string]$What, [scriptblock]$Do) { try { & $Do } catch { $script:owed += "${What}: $_" } }

    # Step 8. The issues.
    foreach ($issue in $block.issues) {
        Step "issue $issue" {
            $text = "Repaired by task $Task in $script:merged on $Phase (pull request #$number). This issue closes when $Phase reaches main."
            Assert-Text $text 'the comment'
            Invoke-Change "comment on issue $issue" { Invoke-Gh issue comment $issue --body $text }
            Invoke-Change "label issue $issue" { Invoke-Gh issue edit $issue --add-label 'fixed: awaits merge' }
        }
    }
    # Step 9. The build output.
    Step 'the build output' {
        $checkout = Get-TaskCheckout $branch
        if (-not $checkout) { Write-Host "no checkout of $branch here: no build output to remove"; return }
        Step 'the folder target' { Remove-Target $checkout }
        Step "the folder in Docker's volume" { Remove-DockerTarget $checkout }
    }
    # Step 10. The main checkout and the state.
    Step 'the main checkout' {
        if ((Invoke-Git $Main rev-parse --abbrev-ref HEAD) -cne $Phase) { Stop-With "it is not on $Phase any more" }
        Invoke-Change "pull $Phase in the main checkout" { Invoke-Git $Main pull -q --ff-only --no-tags origin $Phase }
    }
    Step 'the line for the state' {
        $issues = $block.issues ? ($block.issues | ForEach-Object { "#$_" }) -join ' ' : 'no issue'
        $free = [math]::Round((Get-Item -LiteralPath $Main).PSDrive.Free / 1GB)
        Add-StateLine "landed ${Task}: $script:merged; $issues; $([math]::Round($clock.Elapsed.TotalMinutes)) minutes; $free GB free"
    }
    if ($script:owed) {
        "$Task is merged as $script:merged, but this is still to be done by hand:"
        $script:owed
        exit 3
    }
    if ($DryRun) { "dry run: $Task would land, as far as can be told before the push" } else { "landed $Task as $script:merged" }
}

# Of several runs of one check only the latest counts. A skipped one is not red here: that
# `linux` and `windows` were not skipped is told from their run.
function Assert-NoRedCheck($Checks) {
    $latest = $Checks | Group-Object { "$($_.workflowName)/$($_.name)$($_.context)" } |
        ForEach-Object { $_.Group | Sort-Object startedAt | Select-Object -Last 1 }
    foreach ($check in $latest) {
        $state = $check.conclusion ? $check.conclusion : ($check.state ? $check.state : $check.status)
        if ($state -notin 'SUCCESS', 'SKIPPED') { Stop-With "the check $($check.name)$($check.context) is $state" }
    }
}

if ($MyInvocation.InvocationName -eq '.') { return }

Invoke-Guarded {
    $script:Main = Get-MainCheckout $Repo
    $script:Phase = Get-PhaseBranch $Main
    if ($Say) { Add-StateLine $Say; return }
    # Held by this process and given back by the system when it ends, however it ends.
    $lock = $null
    $lockPath = "$Main/target/run/landing.lock"
    if (-not $DryRun) {
        New-Item -ItemType Directory -Force (Split-Path $lockPath) | Out-Null
        try { $lock = [IO.File]::Open($lockPath, 'OpenOrCreate', 'ReadWrite', 'None') } catch { Stop-With 'another landing is running (target/run/landing.lock is held)' }
    }
    try { Invoke-Landing } finally { if ($lock) { $lock.Dispose() } }
}
