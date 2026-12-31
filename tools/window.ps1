<#
A measuring window: takes both build places, stops OneDrive, runs the sessions in turn, and starts
OneDrive again if it ran before. Each session is one line of PowerShell, run in the caller's folder:

    pwsh tools/window.ps1 "pwsh tools/measure.ps1 -Scenario code -Bursts 6 ..." "pwsh tools/measure.ps1 ..."

A session that fails does not stop the next one. Exit codes:

    0    every session ran and ended with 0, and OneDrive is as it was
    1    a session failed, or the window was refused or broke off
    2    there was no place (tools/slot.ps1)
    3    OneDrive ran before and could not be started again
    130  ended with Ctrl+C

While the window is open the file target/run/measuring of the main checkout is there: checkouts older
than the build places look for it. It names the process that measures and its guard by id and start
time, and says whether OneDrive ran. If that process is gone the mark is stale and is replaced; a mark
that somebody made by hand is left, and the window is refused. Do not remove the mark of a window.

OneDrive's program is in target/run/onedrive-path.txt; if that file is missing it is taken from the
running process and written there. It allows one instance, so it is started again only when the old
one is gone, looked at, and tried again. That is done in a `finally`. No `finally` runs in a process
that is ended from outside, so before OneDrive is stopped a guard is started, which waits for the end
of this process, does what is still to be done, and writes into waits.txt how it went. Both are
started by the system's management service: what a window starts itself is ended with its place.

-Seconds is how long OneDrive may take to appear, in each of five tries. It may take three times as
long to end before the window is given up, and nine times as long before it is started again.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(ValueFromRemainingArguments)] [string[]]$Sessions,
    [ValidateRange(1, 600)] [int]$Seconds = 20,
    # For this script only: be the guard of this process, with the files in -Run.
    [int]$Guard,
    [string]$Run
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$pwsh = [Environment]::ProcessPath

if (-not $Guard) {
    if (-not $Sessions) { throw 'no session is given' }
    if ($env:KOJAST_SLOT -ne 'session') {
        $over = $false
        try {
            & $pwsh -NoProfile -File "$PSScriptRoot/slot.ps1" -Session -- $pwsh -NoProfile -File $PSCommandPath -Seconds $Seconds @Sessions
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
$mark, $noted = "$Run/measuring", "$Run/onedrive-path.txt"

# A number is given out again, so a process is its number and its start.
function Get-Start([int]$id) {
    try { (Get-Process -Id $id -ErrorAction Stop).StartTime.ToFileTimeUtc() } catch { 0 }
}
function Test-Alive($id, $started) { $id -and (Get-Start $id) -eq $started }
# The mark as an object; nothing if it is not there or was made by hand.
function Read-Mark {
    try { $read = Get-Content -Raw $mark -ErrorAction Stop | ConvertFrom-Json } catch { return }
    if ($null -ne $read.started) { $read }
}
# Whole or not at all: it is written beside its place and moved there.
function Write-Mark($what) {
    Set-Content "$mark-$PID" ($what | ConvertTo-Json -Compress)
    [IO.File]::Move("$mark-$PID", $mark, $true)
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
    $left = Read-Mark
    if ($left.id -ne $Guard) { exit } # the window has put all right, or another has begun
    # A mark without its guard was left before OneDrive was asked to end.
    $drive = Get-Content $noted -TotalCount 1
    $runs = if ($left.guard) { Start-OneDrive $left.marked } else { $true }
    $said = $null -eq $runs ? 'OneDrive still runs, it was not stopped or does not end' : $runs ? 'OneDrive runs' : $failed
    foreach ($try in 1..40) {
        try { [IO.File]::AppendAllText("$Run/waits.txt", ('{0:yyyy-MM-dd HH:mm:ss}  pid {1}  guard of window {2}: {3}{4}' -f (Get-Date), $PID, $Guard, $said, "`n")); break } catch { Start-Sleep -Milliseconds 50 }
    }
    if ((Read-Mark).id -eq $Guard) { Remove-Item $mark -ErrorAction Ignore }
    exit
}

if (-not (Test-Path $noted) -and -not $env:KOJAST_SLOT_TEST) {
    $running = Get-Process -Name OneDrive -ErrorAction Ignore | Where-Object Path | Select-Object -First 1
    if ($running) { Set-Content $noted $running.Path }
}
$drive = if (Test-Path $noted) { Get-Content $noted -TotalCount 1 }
if ($drive -and -not (Test-Path -LiteralPath $drive -PathType Leaf)) { throw 'the program in onedrive-path.txt is not there, so OneDrive could not be started again' }

$ran = $false
if (Test-Path $mark) {
    $old = Read-Mark
    if (-not $old -or (Test-Alive $old.id $old.started)) { throw "a window is marked as open: $mark. A mark made by hand is removed by whoever made it" }
    'window: the mark of a window that is gone is there'
    # Its guard may still be at work; both places are ours, so no other window can come between.
    if (Test-Alive $old.guard $old.guard_started) { Wait-Process -Id $old.guard -Timeout (20 * $Seconds) -ErrorAction Ignore }
    if (Test-Path $mark) {
        'window: that mark is stale and is replaced'
        $ran = [bool]$old.ran # it ran before that window, and nobody has started it again
    }
}
$ran = $drive -and ($ran -or [bool](Get-OneDrive) -or [bool](Get-OneDrive OneDrive.Sync.Service))
if (-not $ran) { 'window: OneDrive does not run, so it is neither stopped nor started' }

function Stop-OneDrive {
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

$red, $over, $runs = 0, $false, $true
try {
    $open = [ordered]@{ id = $PID; started = Get-Start $PID; ran = $ran; marked = [DateTime]::UtcNow.ToFileTimeUtc(); guard = 0; guard_started = 0 }
    Write-Mark $open
    if ($ran) {
        $open.guard = Start-Outside "`"$pwsh`" -NoProfile -File `"$PSCommandPath`" -Guard $PID -Run `"$Run`" -Seconds $Seconds"
        $open.guard_started = Get-Start $open.guard
        Write-Mark $open
        Stop-OneDrive
    }
    foreach ($one in $Sessions) {
        "window: $one"
        & $pwsh -NoProfile -Command "`$ErrorActionPreference = 'Stop'; $one`nexit `$LASTEXITCODE"
        "window: ended with $LASTEXITCODE"
        if ($LASTEXITCODE) { $red++ }
    }
    $over = $true
} catch {
    $over = $true
    $red++
    [Console]::Error.WriteLine("window: broken off: $_")
} finally {
    if ($ran) { $runs = Start-OneDrive $open.marked }
    # If it does not run the mark stays, and the guard tries once more and removes it.
    if ($runs) { Remove-Item $mark -ErrorAction Ignore } else { [Console]::Error.WriteLine("window: $failed") }
    if (-not $over) { [Environment]::Exit(130) }
}
"window: $($Sessions.Count) sessions, $red failed"
exit ($runs ? [int]($red -gt 0) : 3)
