<#
A measuring window: takes both build places, stops OneDrive, runs the sessions in turn, and starts
OneDrive again if it ran before. Each session is one line of PowerShell, run in the caller's folder:

    pwsh tools/window.ps1 "pwsh tools/measure.ps1 -Scenario code -Bursts 6 ..." "pwsh tools/measure.ps1 ..."

Whether a window is open now, asked before a test is started; it takes no place and changes nothing:

    pwsh tools/window.ps1 -IsOpen    # 0 no; 1 yes; 2 it could not be told
    until pwsh tools/window.ps1 -IsOpen; do sleep 15; done

To end a window between two sessions, make the file target/run/window-stop: the window looks for it
before each session, removes it, begins no other one and puts all right.

-RunMinutes is how long each session may run, 180 if it is not given. Past it tools/slot.ps1 ends that
session with all it has started, and the next one begins. The window as a whole has no limit.

A session that fails does not stop the next one. Exit codes:

    0    every session ran and ended with 0, and OneDrive is as it was
    1    a session failed, or the window was refused or broke off
    2    there was no place (tools/slot.ps1)
    3    OneDrive ran before and could not be started again
    4    it was asked to stop, and what ran until then ended with 0
    130  ended with Ctrl+C

While the window is open the file target/run/measuring of the main checkout is there: checkouts older
than the build places look for it. It names the process that measures and its guard by id and start
time, and says whether OneDrive ran. If that process is gone the mark is stale and is replaced; a mark
that somebody made by hand is left, and the window is refused. Do not remove the mark of a window.
Windows look at the mark and write it one at a time, by the file measuring-lock beside it. The file
measuring-owed-ID is there from just before window ID asks OneDrive to end until OneDrive runs again.

OneDrive's program is in target/run/onedrive-path.txt; if that file is missing it is taken from the
running process and written there. It allows one instance, so it is started again only when the old
one is gone, looked at, and tried again. That is done in a `finally`. No `finally` runs in a process
that is ended from outside, so before all else a guard is started, which waits for the end of this
process, does what is still to be done, and writes into waits.txt how it went. Both are
started by the system's management service: what a window starts itself is ended with its place.
If the guard is ended and then the window, OneDrive stays stopped and the mark stays: no script
prevents that. The next window puts both right, or somebody starts OneDrive by hand.

-Seconds is how long OneDrive may take to appear, in each of five tries. It may take three times as
long to end before the window is given up, and nine times as long before it is started again.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(ValueFromRemainingArguments)] [string[]]$Sessions,
    [ValidateRange(1, 600)] [int]$Seconds = 20,
    [switch]$IsOpen,
    [ValidateScript({ $_ -gt 0 -and $_ -le 1440 })] [double]$RunMinutes = 180,
    # For this script only: be the guard of this process, with the files in -Run, for this program.
    [int]$Guard,
    [string]$Drive,
    [string]$Run
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$pwsh = [Environment]::ProcessPath

trap { if ($IsOpen) { [Console]::Error.WriteLine("window: $_"); exit 2 }; break }
if ($IsOpen) { $Seconds = 1 }
if (-not $Guard) {
    if (-not $Sessions -and -not $IsOpen) { throw 'no session is given' }
    if ($env:KOJAST_SLOT -ne 'session' -and -not $IsOpen) {
        $over = $false
        try {
            & $pwsh -NoProfile -File "$PSScriptRoot/slot.ps1" -Session -RunMinutes none -- $pwsh -NoProfile -File $PSCommandPath -Seconds $Seconds -RunMinutes $RunMinutes @Sessions
            $over = $true
        } finally {
            if (-not $over) { [Environment]::Exit(130) } # Ctrl+C; pwsh by itself would end with 0
        }
        exit $LASTEXITCODE
    }
    $Run = $env:KOJAST_SLOT_TEST
    if (-not $Run) {
        $git = git -C $PSScriptRoot rev-parse --path-format=absolute --git-common-dir
        if ($LASTEXITCODE) { throw 'git does not say where the main checkout is' }
        $Run = Join-Path (Split-Path $git) 'target/run'
    }
}
$mark, $noted, $stop = "$Run/measuring", "$Run/onedrive-path.txt", "$Run/window-stop"
$debt = "$mark-owed-$($Guard ? $Guard : $PID)"

# A number is given out again, so a process is its number and its start.
function Get-Start([int]$id) {
    try { (Get-Process -Id $id -ErrorAction Stop).StartTime.ToFileTimeUtc() } catch { 0 }
}
# 0 is no start: the process was gone when it was asked for.
function Test-Alive($id, $started) { $id -and $started -and (Get-Start $id) -eq $started }
# Another program may have a file open for a moment: tried until -Seconds are over, then an error.
function Repeat([scriptblock]$what) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        try { return & $what } catch { if ($clock.Elapsed.TotalSeconds -gt $Seconds) { throw } }
        Start-Sleep -Milliseconds 100
    }
}
# The mark as an object, one without an id if it was made by hand; nothing if it is not there; an
# error if it is there and cannot be read.
function Read-Mark {
    $text = Repeat { if ([IO.File]::Exists($mark)) { [IO.File]::ReadAllText($mark) } }
    if ($null -eq $text) { return }
    try { $read = $text | ConvertFrom-Json } catch { $read = $null }
    ($null -ne $read.started) ? $read : @{ id = $null }
}
# The look at the mark and the change of it, with no other window or guard between the two.
function Lock-Mark { Repeat { [IO.File]::Open("$mark-lock", 'OpenOrCreate', 'ReadWrite', 'None') } }
function Remove-Mark([int]$of) {
    $lock = Lock-Mark
    try { if ((Read-Mark).id -eq $of) { Repeat { [IO.File]::Delete($mark) } } } finally { $lock.Dispose() }
}
if ($IsOpen) {
    $now = Read-Mark
    if (-not $now) { 'no window is open'; exit 0 }
    if ($null -eq $now.id) { "a window is marked as open by hand: $mark"; exit 1 }
    if ((Test-Alive $now.id $now.started) -or (Test-Alive $now.guard $now.guard_started)) { "a window is open: $mark"; exit 1 }
    'no window is open: the mark is stale, its window is gone'
    exit 0
}

function Start-Outside([string]$line) {
    $hidden = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{ ShowWindow = [uint16]0 }
    $made = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $line; ProcessStartupInformation = $hidden }
    if ($made.ReturnValue) { throw "a program could not be started, code $($made.ReturnValue)" }
    $made.ProcessId
}
function Get-OneDrive([string]$name = 'OneDrive') {
    $below = (Split-Path $drive) + [IO.Path]::DirectorySeparatorChar
    Get-Process -Name $name -ErrorAction Ignore | Where-Object { "$($_.Path)".StartsWith($below, [StringComparison]::OrdinalIgnoreCase) }
}

# Starts OneDrive once the one that ran when the mark was made is gone. Says whether it runs; nothing
# at all if the old one is still there at the limit.
function Start-OneDrive([long]$marked) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (Get-OneDrive | Where-Object { (Get-Start $_.Id) -le $marked }) {
        if ($clock.Elapsed.TotalSeconds -gt 9 * $Seconds) { return }
        Start-Sleep -Milliseconds 200
    }
    foreach ($try in 1..5) {
        if (-not (Get-OneDrive)) { try { $null = Start-Outside "`"$drive`" /background" } catch { [Console]::Error.WriteLine("window: $_") } }
        $clock.Restart()
        while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
            # Seen twice, a second apart: one that starts and ends at once does not count.
            $seen = @(Get-OneDrive).Id
            Start-Sleep -Seconds 1
            if ($seen -and (@(Get-OneDrive).Id | Where-Object { $_ -in $seen })) { return $true }
        }
    }
    $false
}
$failed = 'ONEDRIVE DOES NOT RUN again, or has not ended: look at it by hand'

if ($Guard) {
    Wait-Process -Id $Guard -ErrorAction Ignore
    try {
        if ((Read-Mark).id -ne $Guard) { exit } # the window has put all right, or never began
    } catch { } # it is there and cannot be read, so all may still be to be done
    # The one that is to end ran before this guard did. If nobody asked it to, there is nothing to do.
    $owed = [IO.File]::Exists($debt)
    $runs = if ($owed) { Start-OneDrive (Get-Start $PID) } else { $true }
    $said = -not $owed ? 'OneDrive was not asked to end' : $null -eq $runs ? 'OneDrive still runs, it was not stopped or does not end' : $runs ? 'OneDrive runs' : $failed
    foreach ($try in 1..40) {
        try { [IO.File]::AppendAllText("$Run/waits.txt", ('{0:yyyy-MM-dd HH:mm:ss}  pid {1}  guard of window {2}: {3}{4}' -f (Get-Date), $PID, $Guard, $said, "`n")); break } catch { Start-Sleep -Milliseconds 50 }
    }
    [IO.File]::Delete($debt)
    Remove-Mark $Guard # if it cannot be removed it is stale, and the next window replaces it
    exit
}

if (-not (Test-Path $noted) -and -not $env:KOJAST_SLOT_TEST) {
    $running = Get-Process -Name OneDrive -ErrorAction Ignore | Where-Object Path | Select-Object -First 1
    if ($running) { Set-Content $noted $running.Path }
}
$drive = if (Test-Path $noted) { Get-Content $noted -TotalCount 1 }
if ($drive -and -not (Test-Path -LiteralPath $drive -PathType Leaf)) { throw 'the program in onedrive-path.txt is not there, so OneDrive could not be started again' }

# Said before it is so, in a file for the guard: from now on OneDrive is to be started at the end.
function Set-Owed { Repeat { [IO.File]::WriteAllText($debt, '') }; $script:owed = $true }
function Stop-OneDrive {
    Set-Owed
    if (Get-OneDrive) { & $drive /shutdown }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        $main, $service = @(Get-OneDrive), @(Get-OneDrive OneDrive.Sync.Service)
        if (-not $main -and -not $service) { return }
        if ($clock.Elapsed.TotalSeconds -gt 3 * $Seconds) { throw "OneDrive has not ended within $(3 * $Seconds) s" }
        # The service does not hear /shutdown. By its id, and only when it is alone.
        if (-not $main) { $service | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction Ignore } }
        Start-Sleep -Milliseconds 500
    }
}

# The guard of a window that is gone may still be at work, and needs the lock.
$old = Read-Mark
if ($old -and (Test-Alive $old.guard $old.guard_started)) { Wait-Process -Id $old.guard -Timeout (20 * $Seconds) -ErrorAction Ignore }

$lock = Lock-Mark
try {
    $old = Read-Mark
    if ($old -and ($null -eq $old.id -or (Test-Alive $old.id $old.started) -or (Test-Alive $old.guard $old.guard_started))) {
        throw "a window is marked as open: $mark. A mark made by hand is removed by whoever made it"
    }
    if ($old) { 'window: the mark is stale, its window is gone, and is replaced' }
    # Owed: to start OneDrive at the end. From the start if the window that is gone stopped it, and
    # otherwise only once this one has asked it to end.
    [IO.File]::Delete($debt) # of an older process with this number
    $owed, $runs = $false, ($drive -and (Get-OneDrive)) # one look for both: it may be ending just now
    if ($drive -and $old.ran -and -not $runs) { Set-Owed }
    $ran = $owed -or $runs # its helper goes on after OneDrive is switched off, and says nothing
    if (-not $ran) { 'window: OneDrive does not run, so it is neither stopped nor started' }
    # The guard first, so that the mark is written once and whole. Without a mark of ours it leaves.
    # OneDrive or not: a mark that stays keeps every worker waiting.
    $with = if ($drive) { " -Drive `"$drive`"" }
    $watch = Start-Outside "`"$pwsh`" -NoProfile -File `"$PSCommandPath`" -Guard $PID -Run `"$Run`"$with -Seconds $Seconds"
    [IO.File]::Delete($stop) # it was meant for a window before this one
    $marked = [DateTime]::UtcNow.ToFileTimeUtc()
    [ordered]@{ id = $PID; started = Get-Start $PID; ran = [bool]$ran; guard = $watch; guard_started = Get-Start $watch } |
        ConvertTo-Json -Compress | Set-Content "$mark-$PID"
    # One step: a stale mark is replaced, and where there was none it fails if there is one now.
    try { Repeat { [IO.File]::Move("$mark-$PID", $mark, [bool]$old) } } catch { Remove-Item "$mark-$PID"; throw }
} finally { $lock.Dispose() }

$red, $begun, $stopped, $over, $runs = 0, 0, $false, $false, $true
try {
    if ($ran) { Stop-OneDrive }
    foreach ($one in $Sessions) {
        if ([IO.File]::Exists($stop)) { $stopped = $true; 'window: asked to stop, so no other session begins'; [IO.File]::Delete($stop); break }
        $begun++
        "window: $one"
        & $pwsh -NoProfile -File "$PSScriptRoot/slot.ps1" -Session -RunMinutes $RunMinutes -- $pwsh -NoProfile -Command "`$ErrorActionPreference = 'Stop'; $one`nexit `$LASTEXITCODE"
        "window: ended with $LASTEXITCODE"
        if ($LASTEXITCODE) { $red++ }
    }
    $over = $true
} catch {
    $over = $true
    $red++
    [Console]::Error.WriteLine("window: broken off: $_")
} finally {
    if ($owed) { $runs = Start-OneDrive $marked }
    # If it does not run the mark stays, and the guard tries once more and removes it.
    if ($runs) {
        try { [IO.File]::Delete($debt); Remove-Mark $PID } catch { [Console]::Error.WriteLine("window: the mark could not be removed, the next window replaces it: $_") }
    } else { [Console]::Error.WriteLine("window: $failed") }
    if (-not $over) { [Environment]::Exit(130) }
}
"window: $begun of $($Sessions.Count) sessions, $red failed"
exit ($runs ? ($red ? 1 : $stopped ? 4 : 0) : 3)
