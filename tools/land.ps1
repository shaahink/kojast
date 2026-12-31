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

Exit codes: 0 landed; 1 refused, nothing was merged; 3 merged, or it cannot be told, and what the
last lines name is left. Started again, it sees that the task is merged and does only what is left.
A dry run ends with 3 if a landing would leave something.

A task that owes no gate lands on the required checks alone. Where another task has changed the lines
around this one's, the full gate must run for the two together.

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
# git sets some of these for a hook. They would send a command to another repository than the one
# it names, or hide a difference from the search.
'DIR', 'WORK_TREE', 'INDEX_FILE', 'COMMON_DIR', 'OBJECT_DIRECTORY', 'ALTERNATE_OBJECT_DIRECTORIES', 'NAMESPACE', 'PREFIX', 'EXTERNAL_DIFF' |
    ForEach-Object { Remove-Item "env:GIT_$_" -ErrorAction Ignore }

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
    if (-not $script:Slug) {
        $url = Invoke-Git $Main remote get-url origin
        $script:Slug = $url -match 'github\.com[:/]([^/]+/[^/]+?)(\.git)?/?$' ? $Matches[1] : 'no/repository'
        if ($Slug -eq 'no/repository' -and $Gh -eq 'gh') { $script:Slug = $null; Stop-With 'the origin is not on GitHub' }
    }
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
# What cannot be deleted there stays, with a word: it must not end a landing in the middle.
function Remove-Temporary([string]$Path) {
    try { if (Test-Path -LiteralPath $Path) { Remove-Item -Recurse -Force -LiteralPath $Path } } catch { Write-Host "left in the temporary folder: $Path" }
}

# The search of outgoing.ps1 over a range. Its output holds the lines of the list, so it is
# not shown, and an error of it is not either.
function Test-Range([string]$Checkout, [string]$Range) {
    $code = 2; $said = @()
    try { $said = @(& "$PSScriptRoot/outgoing.ps1" -Repo $Checkout -Range $Range 6>&1); $code = $LASTEXITCODE } catch { $code = 2 }
    @{ code = $code; lines = ("$said" -match '(\d+) added lines searched') ? [int]$Matches[1] : 0 }
}

# The rule by which a text holds a name of the list, or nothing. First the search of outgoing.ps1.
# It searches commits, so the text is made one, in a repository of its own: line by line, and once
# more with all white space made one space, as a name can be broken by a line end.
function Find-NameRule([string]$Text) {
    $box = New-TemporaryPath
    try {
        git init -q $box
        $as = '-c', 'user.name=x', '-c', 'user.email=x', '-c', 'commit.gpgSign=false', '-c', 'core.hooksPath=/dev/null', '-c', 'core.autocrlf=false'
        Invoke-Git $box @as commit -q --allow-empty -m a | Out-Null
        # The space: a line that begins with "++" would look like the head of a difference.
        $lines = @(@($Text -split '\r\n|\r|\n') + ($Text -replace '\s+', ' ') | ForEach-Object { " $_" })
        [IO.File]::WriteAllText("$box/text", ($lines -join "`n") + "`n")
        Invoke-Git $box @as add -f text | Out-Null
        Invoke-Git $box @as commit -q -m b | Out-Null
        $found = Test-Range $box 'HEAD~1..HEAD'
        if ($found.code -ne 0 -or $found.lines -ne $lines.Count) { return "the search of outgoing.ps1, which ended with $($found.code)" }
    } finally { Remove-Temporary $box }
    # What is written so that it only looks like the name. An error here is a hit too, and is not
    # shown, as it could hold a line of the list.
    try { Find-Disguise $Text } catch { 'the text or a line of the list could not be compared' }
}

# One form for what looks the same: composed letters, no invisible characters, each white space one
# space. The last ones are blank and yet no format or control characters by their class.
function ConvertTo-Plain([string]$Text) {
    $Text.Normalize('FormKC') -replace '\s+', ' ' -replace '[\p{Cf}\p{Cc}\u2800\u115F\u1160\u034F\u17B4\u17B5\u180B-\u180F\uFE00-\uFE0F]|\uDB40[\uDC00-\uDFFF]'
}
function Get-Letters([string]$Text) { $Text.Normalize('FormKC') -replace '[^\p{L}\p{N}]|[\u115F\u1160]' }

# The text as it is, decoded (twice, as a sign can be encoded again), and each also without HTML,
# the targets of links, quote marks and the signs of emphasis.
function Get-Forms([string]$Text) {
    $decoded = $Text
    foreach ($time in 1, 2) { $decoded = [Net.WebUtility]::HtmlDecode([uri]::UnescapeDataString($decoded)) }
    foreach ($form in $Text, $decoded) {
        $form
        $form -replace '(?s)<!--.*?-->|<[^<>]*>|\]\([^()]*\)|(?m)^[ \t]*>+' -replace '[*_`~\[\]]'
    }
}

# Every line of the list is a pattern, and is looked for in each form of the text, with its white
# space and without. A line is plain text if nothing of a pattern is left in it once an option at
# its start, as (?i), is gone and each escaped sign, as \\ or \., is taken as that sign: only then
# is it also compared by letters and digits alone, which refuses some harmless texts.
function Find-Disguise([string]$Text) {
    $list = if ($env:KOJAST_PRIVATE_NAMES) { $env:KOJAST_PRIVATE_NAMES } else { Join-Path $HOME '.kojast/private-names.txt' }
    $names = @(Get-Content -LiteralPath $list | Where-Object { $_.Trim() -and -not $_.StartsWith('#') })
    $anyCase = [Text.RegularExpressions.RegexOptions]'IgnoreCase, CultureInvariant'
    foreach ($form in Get-Forms $Text | Select-Object -Unique) {
        $plain = ConvertTo-Plain $form
        # Without white space, and for each character that is left its place in $plain.
        $places = @(for ($i = 0; $i -lt $plain.Length; $i++) { if (-not [char]::IsWhiteSpace($plain[$i])) { $i } })
        $tight = -join $places.ForEach({ $plain[$_] })
        $letters = Get-Letters $form
        foreach ($name in $names) {
            if ([regex]::IsMatch($form, $name, $anyCase)) { return 'the search as it is, decoded or without markup' }
            $pattern = ConvertTo-Plain $name
            if ([regex]::IsMatch($plain, $pattern, $anyCase)) { return 'the search without invisible characters' }
            # What stands for white space or the edge of a word goes too. Every pair of a backslash
            # and a sign is read, so that the "\s" of "\\src" stays.
            $pattern = $pattern -replace '(?:\[(?:\\s| )+\]|\\[sbB]| )(?:[*+?]|\{\d+(?:,\d*)?\})?|(\\.)', '$1'
            # A short name is found in any text once the spaces are gone ("can now"), so it must
            # begin and end where a word does. (?=...) finds a match at every place.
            foreach ($match in [regex]::Matches($tight, "(?=(?<whole>$pattern))", $anyCase)) {
                $length = $match.Groups['whole'].Length
                if ($length -eq 0) { continue }
                $first, $last = $places[$match.Index], $places[$match.Index + $length - 1]
                $isWhole = ($first -eq 0 -or -not [char]::IsLetterOrDigit($plain[$first - 1])) -and
                    ($last -eq $plain.Length - 1 -or -not [char]::IsLetterOrDigit($plain[$last + 1]))
                if ($length -ge 8 -or $isWhole) { return 'the search without white space' }
            }
            $words = $name -replace '^\(\?[a-z]+\)'
            if (($words -replace '\\[^\p{L}\p{N}]') -match '[\\\[\](){}.*+?|^$]') { continue }
            $words = Get-Letters $words
            if ($words -and $letters.Contains($words, 'OrdinalIgnoreCase')) { return 'the letters and digits alone' }
        }
    }
}
function Assert-Text([string]$Text, [string]$What) {
    $rule = Find-NameRule $Text
    if ($rule) { Stop-With "$What was not passed by the search for the list of names ($rule); nothing is posted" }
}

# The open pull request of a branch, or nothing. One from a fork can have a branch of any name.
function Get-Request([string]$Branch, [string]$Base) {
    $fields = 'number,title,body,baseRefName,headRefName,isCrossRepository'
    $all = @(Invoke-Gh pr list --state open --head $Branch --base $Base --limit 50 --json $fields | ConvertFrom-Json)
    $ours = @($all | Where-Object { -not $_.isCrossRepository })
    if ($ours.Count -gt 1) { Stop-With "more than one pull request of $Branch into $Base" }
    $ours
}

# Whether a comment on an issue or a pull request holds these words.
function Test-Said([string]$Kind, [int]$Number, [string]$Words) {
    $comments = (Invoke-Gh $Kind view $Number --json comments | ConvertFrom-Json).comments
    @($comments | Where-Object { "$($_.body)".Contains($Words) }).Count -gt 0
}

# Adds a line to the state file and posts it on the phase's pull request. With $Once, only where
# there is no line yet that holds these words.
function Add-StateLine([string]$Line, [string]$Once = '') {
    Assert-Text $Line 'the line for the state'
    $file = "$Main/target/run/state.md"
    $stamped = "$(Get-Date -Format 'yyyy-MM-ddTHH:mm') $Line"
    if (-not ($Once -and (Test-Path -LiteralPath $file) -and [IO.File]::ReadAllText($file).Contains($Once))) {
        Invoke-Change "write to target/run/state.md: $stamped" {
            New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null
            Add-Content -LiteralPath $file $stamped
        }
    }
    $phases = Get-Request $Phase 'main'
    if (-not $phases) { Write-Host "$Phase has no pull request into main: the line is in the file only"; return }
    if ($Once -and (Test-Said 'pr' $phases.number $Once)) { return }
    Invoke-Change "post it on pull request $($phases.number)" { Invoke-Gh pr comment $phases.number --body $stamped }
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
    $run = Invoke-Gh run view $Id --json 'headSha,event,workflowName,status,conclusion,jobs' | ConvertFrom-Json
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

# How the names of these jobs begin at a commit. Before T4 the run by hand has no input, and its
# jobs have the name of the nightly run.
function Get-FullGateName([string]$Checkout, [string]$Commit) {
    (Invoke-Git $Checkout show "${Commit}:.github/workflows/ci.yml") -match '\bfull-gate\b' ? 'full-gate, ' : 'nightly ('
}
# The hosted run that a gate line names: of `ci`, of exactly the gated commit, and green.
function Assert-NamedRun([string]$Checkout, [long]$Id, [string]$Gated) {
    $run = Get-Run $Id
    if ($run.workflowName -cne 'ci' -or $run.headSha -ne $Gated -or $run.status -ne 'completed') {
        Stop-With "run $Id, which the gate names, is of `"$($run.workflowName)`" at $($run.headSha), $($run.status); it must be a finished one of ci at $Gated"
    }
    Assert-FullGate $run (Get-FullGateName $Checkout $Gated)
}

# The files of a difference that are no documents. Plain files only, and beside code a document is
# code, as CI has it: it can be compiled in, or be a test's data.
function Get-Code([string]$Checkout, [string]$From, [string]$To) {
    foreach ($line in Invoke-Git $Checkout diff --raw --no-renames --ignore-submodules=none $From $To) {
        $about, $path = $line -split "`t", 2
        $isPlain = $about -match '^:(100644 100644|000000 100644|100644 000000) '
        $isDocument = $path -cmatch '^(tracker|reports|docs)/|\.md$' -and $path -cnotmatch '^(crates|xtask|spikes|desktop)/'
        if (-not ($isPlain -and $isDocument)) { $path }
    }
}

# Refuses a "none owed" for a task that changed what a gate looks at: anything but documents and
# scripts. Two of the scripts are the gate and the measuring.
function Assert-NoneOwed([string]$Checkout, [string]$From, [string]$To) {
    $owing = @(Get-Code $Checkout $From $To | Where-Object { $_ -cnotmatch '^tools/' -or $_ -cmatch '^tools/(gate|measure)\.ps1$' })
    if ($owing) { Stop-With "the notes say that no gate is owed, but the task owes a gate for $($owing -join ', ')" }
}

# The patch of a commit, each byte one character, without the ids of the files and the places of
# the hunks, which a rebase may change. --text: the bytes of every file, whatever .gitattributes says.
function Get-Patch([string]$Checkout, [string]$Commit, [int]$Around = 3) {
    $file = New-TemporaryPath
    try {
        Invoke-Git $Checkout diff-tree -p --text --no-commit-id --no-renames --no-ext-diff --no-textconv --no-color `
            "--unified=$Around" --src-prefix=a/ --dst-prefix=b/ "--output=$file" $Commit | Out-Null
        [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($file)) -replace '(?m)^index .*\n' -replace '(?m)^@@ -\S+ \+\S+ @@.*$', '@@'
    } finally { Remove-Temporary $file }
}

# Refuses unless the commits of two ranges are the same patches, one for one, byte for byte. Gives
# the commits of the first range of which only the lines around the change are others by now.
function Compare-Patches([string]$Checkout, [string]$Before, [string]$After) {
    $old, $new = $Before, $After | ForEach-Object { , @(Invoke-Git $Checkout rev-list --reverse $_) }
    if ($old.Count -ne $new.Count) { Stop-With "$After has $($new.Count) commits and $Before has $($old.Count), so it is not what was gated: gate the task again" }
    foreach ($i in 0..($old.Count - 1)) {
        $words = $old[$i], $new[$i] | ForEach-Object { (Invoke-Git $Checkout log -1 --format=%B $_) -join "`n" }
        if (-not [string]::Equals($words[0], $words[1], 'Ordinal')) { Stop-With "$($new[$i]) has another message than $($old[$i]), so it is not what was gated: gate the task again" }
        if ([string]::Equals((Get-Patch $Checkout $old[$i]), (Get-Patch $Checkout $new[$i]), 'Ordinal')) { continue }
        if (-not [string]::Equals((Get-Patch $Checkout $old[$i] 0), (Get-Patch $Checkout $new[$i] 0), 'Ordinal')) {
            Stop-With "$($new[$i]) adds or removes other lines than $($old[$i]), so it is not what was gated: gate the task again"
        }
        $old[$i]
    }
}

# Refuses unless a commit holds, in every file, the phase branch with the gated change and nothing
# else. The patches do not tell in which of two equal places a change was made; this does.
function Assert-SameFiles([string]$Checkout, [string]$GatedBase, [string]$Gated, [string]$Onto, [string]$Commit) {
    $want = @(Invoke-Git $Checkout merge-tree --write-tree --no-messages "--merge-base=$GatedBase" $Onto $Gated)[0]
    if ($want -ne (Invoke-Git $Checkout rev-parse "$Commit^{tree}")) {
        $files = @(Invoke-Git $Checkout diff --name-only --no-renames $want $Commit) -join ', '
        Stop-With "$Commit is not what was gated in ${files}: gate the task again"
    }
}

# Refuses to land the commits of another open task along with this one, which was cut from its
# branch. The gate ran over them too, so nothing else tells. Whose a commit is, is told by its title.
function Assert-OwnCommits([string]$Checkout, [string]$Branch, [string]$Onto, [string]$Head) {
    $doubtful = @(Invoke-Git $Checkout log --reverse '--format=%H %s' "$Onto..$Head" | Where-Object { $_ -notmatch "^\w+ $([regex]::Escape($Task))(?![\w-])" })
    if (-not $doubtful) { return }
    $open = Invoke-Gh pr list --state open --base $Phase --limit 100 --json 'number,headRefName,isCrossRepository' | ConvertFrom-Json
    foreach ($other in $open | Where-Object { -not $_.isCrossRepository -and $_.headRefName -cne $Branch }) {
        # A "+" is a commit that the other branch has not, neither itself nor as the same patch.
        $own = @(Invoke-Git $Checkout cherry "refs/remotes/origin/$($other.headRefName)" $Head $Onto) -match '^\+' -replace '^\+ '
        $theirs = @($doubtful | Where-Object { ($_ -split ' ')[0] -notin $own })
        if ($theirs) { Stop-With "these commits are also in pull request $($other.number), $($other.headRefName), which is not landed: $($theirs -join '; '). Land that one first and rebase" }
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
# The files below `target` that notes name in backticks: a log can be the evidence of a gate.
function Get-Evidence([string[]]$Text) {
    [regex]::Matches($Text -join "`n", '`target/([^`\r\n]+)`') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique
}
# Copies them out of the checkout before its build output goes. What cannot be copied is an error.
function Copy-Evidence([string]$Checkout) {
    $target = [IO.Path]::GetFullPath("$Checkout/target")
    foreach ($name in $script:evidence) {
        $from = [IO.Path]::GetFullPath("$target/$name")
        if (-not $from.StartsWith($target + [IO.Path]::DirectorySeparatorChar) -or -not (Test-Path -LiteralPath $from -PathType Leaf)) { continue }
        Assert-Folder $target
        $to = "$Main/target/run/kept/$Task/$name"
        Invoke-Change "keep $name, which the notes name, in target/run/kept/$Task" {
            $null = New-Item -ItemType Directory -Force (Split-Path $to)
            Copy-Item -LiteralPath $from -Destination $to -Force
        }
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
    if (-not $request) {
        $landed = Invoke-Gh pr list --state merged --head $branch --base $Phase --limit 50 --json 'number,mergeCommit,isCrossRepository' | ConvertFrom-Json |
            Where-Object { -not $_.isCrossRepository } | Sort-Object number | Select-Object -Last 1
        if (-not $landed) { Stop-With "there is no open pull request of $branch into $Phase" }
        Resume-Landing $landed.number $landed.mergeCommit.oid $origin $branch $notes $clock
        return
    }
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
        $text = Invoke-Git $work show "${head}:$notes"
        $block = Read-Block $text $notes
        $script:evidence = Get-Evidence $text
        if ($block.task -cne $Task) { Stop-With "$notes names the task $($block.task)" }
        if ($block.status -cne 'done') { Stop-With "the status in $notes is: $($block.status)" }
        # Only what says that both are green, or that no gate is owed, in a form of the template.
        $log = '[^\s,;<>]+'
        $owes = $block.gate -cnotmatch '^none owed: \S'
        if ($owes -and $block.gate -cnotmatch "^(windows GREEN $log, linux GREEN $log|hosted full gate, run \d+: windows GREEN, linux GREEN)(; before it .+)?$") {
            Stop-With "the gate in $notes does not say GREEN for both systems, or `"none owed: <why>`", in a form of the template: $($block.gate)"
        }
        if ($block.gated -notmatch '^[0-9a-f]{7,40}\b') { Stop-With "$notes, gated: no commit" }
        $gated = Invoke-Git $work rev-parse --verify "$($Matches[0])^{commit}"
        if ($owes -and $block.gate -match '^hosted full gate, run (\d+):') {
            $run = 0L
            if (-not [long]::TryParse($Matches[1], [ref]$run)) { Stop-With "$($Matches[1]) in the gate of $notes is no number of a run" }
            Assert-NamedRun $work $run $gated
        }
        $base = Invoke-Git $work merge-base $onto $head
        if (Invoke-Git $work rev-list --merges "$base..$head") { Stop-With "there is a merge commit in $branch" }
        Assert-OwnCommits $work $branch $onto $head
        # The branch may have been rebased since its gate, by a landing that then stopped. So
        # its first commits must be the gated ones as patches, and the rest the notes only.
        $gatedBase = Invoke-Git $work merge-base $onto $gated
        $gatedCount = [int](Invoke-Git $work rev-list --count "$gatedBase..$gated")
        $commits = @(Invoke-Git $work rev-list --reverse "$base..$head")
        if ($gatedCount -eq 0 -or $commits.Count -lt $gatedCount) { Stop-With "the gated commit is not in $branch" }
        $moved = @(if ($gated -ne $commits[$gatedCount - 1]) {
            Compare-Patches $work "$gatedBase..$gated" "$base..$($commits[$gatedCount - 1])"
        })
        foreach ($commit in $commits | Select-Object -Skip $gatedCount) {
            $files = @(Invoke-Git $work -c core.quotePath=true diff-tree --no-commit-id --name-only --no-renames -r $commit)
            if ($files | Where-Object { $_ -cne $notes }) { Stop-With "$commit comes after the gated commit and changes more than the notes" }
        }

        # Step 2. The rebase.
        Invoke-Git $work rebase -q --no-autosquash $onto | Out-Null
        $new = Invoke-Git $work rev-parse HEAD
        if ($new -ne $head) { $moved += @(Compare-Patches $work "$base..$head" "$onto..$new") }
        $rebased = @(Invoke-Git $work rev-list --reverse "$onto..$new")
        Assert-SameFiles $work $gatedBase $gated $onto $rebased[$gatedCount - 1]
        if (-not $owes) { Assert-NoneOwed $work $onto $new }
        $needsGate = $owes -and [bool](Get-Code $work $gatedBase $onto)
        if ($moved) {
            $said = "only the lines around the task's own are others by now, in $($moved -join ', ')"
            if (-not $needsGate) { Stop-With "$said, and no full gate runs for the two together: look at it, and gate the task again or land it by hand" }
            Write-Host "$said; the full gate runs for the two together"
        }

        # Step 3. What goes out. The messages and paths are compared in more ways than outgoing.ps1 has.
        $found = Test-Range $work "$onto..$new"
        if ($found.code -ne 0) { Stop-With "outgoing.ps1 ended with $($found.code) for $onto..$new" }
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
        if ($needsGate) {
            # One that was started before for this head is the one that counts, also when it is red:
            # landing twice must not try until it is green. `gh run rerun` is a person's choice.
            $jobs = Get-FullGateName $work $new
            $others = @(if (-not $DryRun -or $new -eq $head) { Get-RunIds $branch 'workflow_dispatch' $new })
            $known = $others | Where-Object { Test-HasFullGate (Get-Run $_) $jobs } | Select-Object -First 1
            if (-not $known) {
                $choice = @(if ($jobs -eq 'full-gate, ') { '-f', 'run=full-gate' })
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
        if (-not $DryRun -or $new -eq $head) { Assert-Checks $now.statusCheckRollup }
        if ($now.isDraft) { Invoke-Change "mark pull request $number as ready" { Invoke-Gh pr ready $number } }
        Invoke-Change "merge pull request $number into ${Phase}: $subject" {
            $failed = $null
            try { Invoke-Gh pr merge $number --squash --match-head-commit $new --subject $subject } catch { $failed = $_ }
            $script:merged = Find-Merged $work $origin $number $onto $new $failed
            $script:isHeld = Test-Held $work (Get-LocalHead $branch) $onto "$new^{tree}" $new
        }
    } finally { Remove-Temporary $work }
    if ($DryRun) { $script:merged = '<the merged commit>'; $script:isHeld = $true }
    if (-not $script:merged) {
        "whether pull request $number is merged could not be told; left: start this again for $Task when GitHub answers"
        exit 3
    }
    Complete-Landing $number $script:merged $block.issues $clock $script:isHeld
}

# The commit that a pull request was merged as, or nothing if that cannot be told. Refuses only
# when GitHub says that it is not merged.
function Find-Merged([string]$Work, [string]$Origin, [int]$Number, [string]$Onto, [string]$New, $Failed) {
    $state = $null
    foreach ($try in 1..3) {
        try {
            $after = Invoke-Gh pr view $Number --json 'state,mergeCommit' | ConvertFrom-Json
            if ($after.state -eq 'MERGED' -and $after.mergeCommit.oid) { return $after.mergeCommit.oid }
            $state = $after.state
        } catch { Write-Host "GitHub gave no answer about pull request $Number" }
        Start-Sleep -Seconds $PollSeconds
    }
    # The phase branch tells it too: the first commit after the one that was landed on, with the same files.
    try {
        Invoke-Git $Work fetch -q --no-tags $Origin "refs/heads/$Phase" | Out-Null
        $first = @(Invoke-Git $Work rev-list --reverse --first-parent "$Onto..FETCH_HEAD")[0]
        if ($first -and (Invoke-Git $Work rev-parse "$first^{tree}") -eq (Invoke-Git $Work rev-parse "$New^{tree}")) { return $first }
    } catch { Write-Host 'and git gave none about the phase branch' }
    if ($Failed -and $state -in 'OPEN', 'CLOSED') { Stop-With "pull request $Number is not merged. $Failed" }
}

# The head of the branch in the checkouts here, or nothing.
function Get-LocalHead([string]$Branch) { Invoke-Git $Main for-each-ref '--format=%(objectname)' "refs/heads/$Branch" }

# Whether a head has nothing that was not landed: what it adds to the phase branch as that was
# ($Onto) gives exactly the files that were merged, or the phase branch has it. The commit itself
# need not be the merged head: a landing rebases, and the worker's checkout stays behind.
function Test-Held([string]$Checkout, [string]$Head, [string]$Onto, [string]$Landed, [string]$PhaseHead) {
    if (-not $Head) { return $true }
    try {
        if ((Invoke-Git $Checkout merge-base $PhaseHead $Head) -eq $Head) { return $true }
        $base = Invoke-Git $Checkout merge-base $Onto $Head
        $files = @(Invoke-Git $Checkout merge-tree --write-tree --no-messages "--merge-base=$base" $Onto $Head)[0]
        $files -eq (Invoke-Git $Checkout rev-parse $Landed)
    } catch { $false }
}

# A second start: the task is merged. Refuses, and does nothing, if its branch has got commits since.
function Resume-Landing([int]$Number, [string]$Merged, [string]$Origin, [string]$Branch, [string]$Notes, $Clock) {
    $box = New-TemporaryPath
    try {
        try { Invoke-Git $Main clone -q --bare --no-tags --reference $Main $Origin $box | Out-Null } catch {
            "$Task is merged as $Merged; left: what is still to be done could not be looked at; start this again"
            exit 3
        }
        $remote = Invoke-Git $box for-each-ref '--format=%(objectname)' "refs/heads/$Branch"
        foreach ($head in @($remote) + @(Get-LocalHead $Branch) | Where-Object { $_ }) {
            if (-not (Test-Held $box $head "$Merged~1" "$Merged^{tree}" "refs/heads/$Phase")) {
                Stop-With "$Task was merged as $Merged, but $Branch has commits since that no pull request holds, up to $head; nothing was done"
            }
        }
        try {
            $text = Invoke-Git $box show "${Merged}:$Notes"
            $script:evidence = Get-Evidence $text
            $issues = (Read-Block $text $Notes).issues
        }
        catch { $script:owed += "the issues, as the notes could not be read: $_" }
    } finally { Remove-Temporary $box }
    Complete-Landing $Number $Merged $issues $Clock $true -Again
}

# Steps 8 to 10. The task is merged: nothing is a refusal any more. A step that fails is named at
# the end, and the rest is done. $Again: some may be done already, so each is looked at first.
$script:owed = @()
function Step([string]$What, [scriptblock]$Do) { try { & $Do } catch { $script:owed += "${What}: $_" } }
function Complete-Landing([int]$Number, [string]$Merged, [string[]]$Issues, $Clock, [bool]$IsHeld, [switch]$Again) {
    $branch = "task/$($Task.ToLowerInvariant())"
    # Step 8. The issues.
    $label = 'fixed: awaits merge'
    foreach ($issue in $Issues) {
        Step "the comment on issue $issue" {
            if ($Again -and (Test-Said 'issue' $issue $Merged)) { return }
            $text = "Repaired by task $Task in $Merged on $Phase (pull request #$Number). This issue closes when $Phase reaches main."
            Assert-Text $text 'the comment'
            Invoke-Change "comment on issue $issue" { Invoke-Gh issue comment $issue --body $text }
        }
        Step "the label of issue $issue" {
            if ($Again -and $label -in (Invoke-Gh issue view $issue --json labels | ConvertFrom-Json).labels.name) { return }
            Invoke-Change "label issue $issue" { Invoke-Gh issue edit $issue --add-label $label }
        }
    }
    # Step 9. The build output.
    Step 'the build output' {
        $checkout = Get-TaskCheckout $branch
        if (-not $checkout) { Write-Host "no checkout of $branch here: no build output to remove"; return }
        if (-not $IsHeld) { Stop-With 'the checkout has commits that were not merged; nothing was deleted' }
        # No optional locks: git would else write its index, also in a dry run.
        if (Invoke-Git $checkout --no-optional-locks status --porcelain --untracked-files=all --ignore-submodules=none) {
            Stop-With 'the checkout has changes that are not committed; nothing was deleted'
        }
        Step 'the folder target' { Copy-Evidence $checkout; Remove-Target $checkout }
        Step "the folder in Docker's volume" { Remove-DockerTarget $checkout }
    }
    # Step 10. The main checkout and the state.
    Step 'the main checkout' {
        if ((Invoke-Git $Main rev-parse --abbrev-ref HEAD) -cne $Phase) { Stop-With "it is not on $Phase any more" }
        Invoke-Change "pull $Phase in the main checkout" { Invoke-Git $Main pull -q --ff-only --no-tags origin $Phase }
    }
    Step 'the line for the state' {
        $about = $Issues ? ($Issues | ForEach-Object { "#$_" }) -join ' ' : 'no issue'
        $free = [math]::Round((Get-Item -LiteralPath $Main).PSDrive.Free / 1GB)
        $begin = "landed ${Task}: $Merged"
        Add-StateLine "$begin; $about; $([math]::Round($Clock.Elapsed.TotalMinutes)) minutes; $free GB free (the gate wants 10)" ($Again ? $begin : '')
    }
    if ($script:owed) {
        $DryRun ? "dry run: of $Task this would be left:" : "$Task is merged as $Merged; left:"
        $script:owed -replace 'refused: '
        'start this again to do only what is left'
        exit 3
    }
    if ($Again) { "$Task is merged already as $Merged; what was left is $($DryRun ? 'named above' : 'done')" }
    elseif ($DryRun) { "dry run: $Task would land, as far as can be told before the push" }
    else { "landed $Task as $Merged" }
}

# All checks of the head. One that is not finished stops the landing, and of several of one name in
# one workflow the newest decides; another than `linux` and `windows` may have been skipped. Those
# two count only from the workflow `ci`, and red in any run of this head is red.
function Assert-Checks($Checks) {
    $running = $Checks | Where-Object { $_.status -and $_.status -ne 'COMPLETED' } | Select-Object -First 1
    if ($running) { Stop-With "the check $($running.name) is not finished ($($running.status)): land again when it is" }
    foreach ($name in 'linux', 'windows') {
        $ours = @($Checks | Where-Object { $_.workflowName -ceq 'ci' -and $_.name -ceq $name } | Sort-Object startedAt)
        $red = @($ours.conclusion | Where-Object { $_ -notin 'SUCCESS', 'SKIPPED', 'CANCELLED' })
        if ($red -or -not $ours -or $ours[-1].conclusion -ne 'SUCCESS') {
            Stop-With "the check $name of ci is not green on the head ($($ours.conclusion -join ', '))"
        }
    }
    foreach ($group in $Checks | Group-Object { "$($_.workflowName)/$($_.name)$($_.context)" }) {
        $last = $group.Group | Sort-Object startedAt | Select-Object -Last 1
        $state = $last.conclusion ? $last.conclusion : $last.state
        if ($state -notin 'SUCCESS', 'SKIPPED') { Stop-With "the check $($last.name)$($last.context) is $state" }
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
