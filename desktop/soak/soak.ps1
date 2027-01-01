# The long run: plays day.script round after round for the minutes that run.txt says and reads
# each minute, by process id, the memory of the window and of its engine. It passes only if the
# window stayed within 1 MB and made the rounds that run.txt asks for. It is not judged, which
# fails too, if it was cut short or the engine's process was not found. For a hosted machine:
# it opens a window.
#
# What it does not measure: the icon, the key from anywhere, the settings file and an engine
# that serves others. A script has none of them.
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
if ($run -notmatch '(?m)^rounds: (\d+)') { throw 'run.txt does not say how many rounds' }
$wanted = [int]$Matches[1]
# The first scan, and the lists that grow to their bounds, are over by then.
$settled = 10
$most = 1MB

# 'passed', or why not. `$Read`: what was read each minute, a memory of 0 where the process was
# not there. `$Lasted`: the minutes from the window's start to its end.
function Get-Verdict($Read, [double]$Lasted, [int]$Code, [int]$Rounds) {
    $after = @($Read | Where-Object Minute -GE $settled)
    if ($Code -ne 0) { return "not judged: the window ended with $Code" }
    if ($Lasted -lt $minutes -or $after.Count -lt 2) {
        return 'not judged: cut short after {0:0.0} of {1} minutes' -f $Lasted, $minutes
    }
    $without = @($after | Where-Object { -not $_.Engine }).Count
    if ($without) { return "not judged: the engine's process was not found at $without readings" }
    $of = $after.Window | Measure-Object -Minimum -Maximum
    $why = @(
        if ($of.Maximum - $of.Minimum -gt $most) { 'the window did not stay within 1 MB' }
        if ($Rounds -lt $wanted) { "only $Rounds rounds of $wanted" }
    )
    if ($why) { return "red: $($why -join '; ')" }
    'passed'
}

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
        if ($child) { $engine = Get-Process -Id $child.ProcessId -ErrorAction Ignore }
    }
    $window.Refresh()
    if ($engine) { $engine.Refresh() }
    $one = [pscustomobject]@{
        Minute = $minute
        Window = if ($window.HasExited) { 0 } else { $window.PrivateMemorySize64 }
        Engine = if ($engine -and -not $engine.HasExited) { $engine.PrivateMemorySize64 } else { 0 }
    }
    # The run ends near a whole minute. A reading while the window closes is none.
    if (-not ($one.Window -and $one.Engine) -and $window.WaitForExit(10000)) { break }
    $read += $one
    $in = { param($bytes) ($bytes / 1MB).ToString('0.00') }
    $engineIn = if ($one.Engine) { & $in $engine.WorkingSet64 } else { '-' }
    '{0,6}  {1} MB, {2} MB, {3} | {4} MB, {5} MB' -f $minute, (& $in $one.Window),
        (& $in $window.WorkingSet64), $window.HandleCount, (& $in $one.Engine), $engineIn
}

# The one list that only the typing of a round asks for.
$rounds = @(Select-String -Path $log -Pattern '\brepor\b' | Where-Object Line -Match "\tlist\t").Count
"ended with $($window.ExitCode) after $rounds rounds"
$after = @($read | Where-Object Minute -GE $settled)
$both = if ($after) { 'Window', 'Engine' }
foreach ($who in $both) {
    $all = $after.$who | Measure-Object -Minimum -Maximum
    '{0}: from minute {1} on between {2:0.00} and {3:0.00} MB; first {4:0.00}, last {5:0.00}' -f
        $who, $settled, ($all.Minimum / 1MB), ($all.Maximum / 1MB),
        ($after[0].$who / 1MB), ($after[-1].$who / 1MB)
}
$lasted = ($window.ExitTime - $window.StartTime).TotalMinutes
$verdict = Get-Verdict $read $lasted $window.ExitCode $rounds
"verdict after {0:0.0} minutes: $verdict" -f $lasted
if ($verdict -ne 'passed') { throw $verdict }
