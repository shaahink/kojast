<#
Shows on the hosted machines that a task's first commit, its tests, is red.

    pwsh tools/red.ps1 -Task W30a [-Title '...'] [-DryRun]

Push the red commit first. This opens the draft pull request into the phase branch, if there is
none, waits for its hosted run and prints the line for the notes: the commit, the run and the
tests that were red. Do not push again before it has ended: a newer push cancels the run.

Exit codes: 0 the commit is red; 1 it is green, or it could not be told.
#>
param(
    [Parameter(Mandatory)] [string]$Task,
    [string]$Title = '',
    [switch]$DryRun,
    [string]$Repo = (Split-Path $PSScriptRoot -Parent),
    [string]$Gh = 'gh',
    [int]$PollSeconds = 30,
    [int]$WaitMinutes = 45
)
. "$PSScriptRoot/land.ps1" -Task $Task -DryRun:$DryRun -Repo $Repo -Gh $Gh -PollSeconds $PollSeconds -WaitMinutes $WaitMinutes

Invoke-Guarded {
    $script:Main = Get-MainCheckout $Repo
    $Phase = Get-PhaseBranch $Main
    if ($Task -notmatch '^[A-Za-z0-9]+(-[A-Za-z0-9]+)*$') { Stop-With 'no id of a task' }
    $branch = "task/$($Task.ToLowerInvariant())"
    $head = "$(Invoke-Git $Main ls-remote origin "refs/heads/$branch")".Split("`t")[0]
    if (-not $head) { Stop-With "$branch is not on the origin: push the red commit first" }

    if (-not (Get-Request $branch $Phase)) {
        if (-not $Title) { $Title = Invoke-Git $Main log -1 --format=%s $head }
        $body = "Task $Task, a draft from its red commit $head on. The notes are in tracker/$Phase/notes/$Task.md."
        Assert-Text "$Title`n$body" 'the title or the text of the pull request'
        Invoke-Change "open a draft pull request of $branch into $Phase" {
            Invoke-Gh pr create --draft --base $Phase --head $branch --title $Title --body $body
        }
    }
    if ($DryRun) { "would wait for the run of $head"; return }

    $run = Wait-Run $branch 'pull_request' $head
    if ($run.conclusion -eq 'success') { Stop-With "$head is green in the hosted run $($run.id): it shows no fault" }
    if ($run.conclusion -ne 'failure') { Stop-With "the hosted run $($run.id) ended with $($run.conclusion): it says nothing" }
    $log = Invoke-Gh run view $run.id --log-failed
    $tests = @([regex]::Matches($log, '\btest (\S+)(?: - should panic)? \.\.\. FAILED') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
    $steps = foreach ($job in $run.jobs | Where-Object conclusion -EQ 'failure') {
        "$($job.name): $(($job.steps | Where-Object conclusion -EQ 'failure').name -join ', ')"
    }
    $what = if ($tests) { $tests -join ', ' } else { "no test by name; look at the log ($($steps -join '; '))" }
    "red: $head, hosted run $($run.id), red in $what"
}
