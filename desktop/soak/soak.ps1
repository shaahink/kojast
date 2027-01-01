# The long run: plays day.script round after round and reads each minute, by process id, the
# memory of the window and of its engine. Ends with 1 if the window has grown or has not
# done its rounds. For a hosted machine: it opens a window.
#
# It ends nothing. The script closes the window, and the engine ends with it.
param(
    [Parameter(Mandatory)] [string] $Programs,
    [Parameter(Mandatory)] [string] $Root,
    [Parameter(Mandatory)] [string] $Folder
)
$ErrorActionPreference = 'Stop'

$run = Get-Content "$PSScriptRoot/run.txt" -Raw
if ($run -notmatch '(?m)^minutes: (\d+)') { throw 'run.txt does not say how many minutes' }
$minutes = [int]$Matches[1]
# The first scan, and the lists that grow to their bounds, are over by then.
$settled = 10
$most = 1MB

New-Item -ItemType Directory -Force $Folder | Out-Null
$script = "$Folder/whole.script"
$day = Get-Content "$PSScriptRoot/day.script" -Raw
"${day}repeat $($minutes * 60)`nquit`n" | Set-Content -NoNewline $script
$log = "$Folder/questions.log"
$given = @('--script', $script, '--engine', "$Programs/kojast.exe", '--connect', 'own',
    '--timing-log', $log, $Root)
$window = Start-Process "$Programs/kojast-desktop.exe" -ArgumentList $given -PassThru
# Held, so that the code it ends with can be read.
$null = $window.Handle
$began = Get-Date

$engine = $null
$read = @()
'minute  window private, in memory, handles | engine private, in memory'
while (-not $window.WaitForExit(60000)) {
    $minute = [int][math]::Round(((Get-Date) - $began).TotalMinutes)
    if ($minute -gt $minutes + 15) { throw "the window did not end in $minute minutes" }
    if (-not $engine) {
        $of = "ParentProcessId = $($window.Id) AND Name = 'kojast.exe'"
        $child = Get-CimInstance Win32_Process -Filter $of | Select-Object -First 1
        if ($child) { $engine = Get-Process -Id $child.ProcessId }
    }
    $window.Refresh()
    if ($engine) { $engine.Refresh() }
    $one = [pscustomobject]@{
        Minute = $minute; Window = $window.PrivateMemorySize64
        Engine = if ($engine) { $engine.PrivateMemorySize64 } else { 0 }
    }
    $read += $one
    $in = { param($bytes) ($bytes / 1MB).ToString('0.00') }
    $engineIn = if ($engine) { & $in $engine.WorkingSet64 } else { '-' }
    '{0,6}  {1} MB, {2} MB, {3} | {4} MB, {5} MB' -f $minute, (& $in $one.Window),
        (& $in $window.WorkingSet64), $window.HandleCount, (& $in $one.Engine), $engineIn
}

# The one list that only the typing of a round asks for.
$rounds = @(Select-String -Path $log -Pattern '\brepor\b' | Where-Object Line -Match "\tlist\t").Count
"ended with $($window.ExitCode) after $rounds rounds"
$after = @($read | Where-Object Minute -GE $settled)
if ($window.ExitCode -ne 0 -or $after.Count -lt 2) { throw 'the run did not end as it should' }
foreach ($who in 'Window', 'Engine') {
    $all = $after.$who | Measure-Object -Minimum -Maximum
    '{0}: from minute {1} on between {2:0.00} and {3:0.00} MB; first {4:0.00}, last {5:0.00}' -f
        $who, $settled, ($all.Minimum / 1MB), ($all.Maximum / 1MB),
        ($after[0].$who / 1MB), ($after[-1].$who / 1MB)
}
$of = $after.Window | Measure-Object -Minimum -Maximum
if ($of.Maximum - $of.Minimum -gt $most) { throw 'the window did not stay within 1 MB' }
if ($rounds -lt $minutes * 10) { throw "only $rounds rounds" }
