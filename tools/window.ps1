<#
A measuring window: takes both build places, stops OneDrive, runs the sessions in turn, and starts
OneDrive again. Each session is one line of PowerShell, run in the caller's folder:

    pwsh tools/window.ps1 "pwsh tools/measure.ps1 -Scenario code -Bursts 6 ..." "pwsh tools/measure.ps1 ..."

A session that fails does not stop the next one. Exits with 0 if all ended with 0, with 1 if one did
not or the window could not be opened, with 2 if there was no place (tools/slot.ps1).

While the window is open the file target/run/measuring of the main checkout is there, with the id of
the process that measures: checkouts older than the build places look for it. If it is there already,
the window is refused.

OneDrive's program is in target/run/onedrive-path.txt; if that file is missing it is taken from the
running process and written there. OneDrive is started again in a `finally`. No `finally` runs in a
process that is ended from outside, so before OneDrive is stopped a guard is started, which waits for
the end of this process and then does what is still to be done. Both are started by the system's
management service: what a window starts itself is ended with its place.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(ValueFromRemainingArguments)] [string[]]$Sessions,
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
        & $pwsh -NoProfile -File "$PSScriptRoot/slot.ps1" -Session -- $pwsh -NoProfile -File $PSCommandPath @Sessions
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

function Start-Outside([string]$line) {
    $hidden = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{ ShowWindow = [uint16]0 }
    $made = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $line; ProcessStartupInformation = $hidden }
    if ($made.ReturnValue) { throw "a program could not be started, code $($made.ReturnValue)" }
}
function Start-OneDrive { if (Test-Path $noted) { Start-Outside "`"$(Get-Content $noted -TotalCount 1)`" /background" } }

if ($Guard) {
    Wait-Process -Id $Guard -ErrorAction Ignore
    if ((Get-Content $mark -ErrorAction Ignore) -eq $Guard) { try { Start-OneDrive } finally { Remove-Item $mark } }
    exit
}

if (-not (Test-Path $noted)) {
    $running = Get-Process -Name OneDrive -ErrorAction Ignore | Where-Object Path | Select-Object -First 1
    if ($running) { Set-Content $noted $running.Path } else { 'OneDrive does not run and its program is not noted: nothing is stopped' }
}
$drive = if (Test-Path $noted) { Get-Content $noted -TotalCount 1 }
if ($drive -and -not (Test-Path -LiteralPath $drive -PathType Leaf)) { throw 'the program in onedrive-path.txt is not there, so OneDrive could not be started again' }

function Stop-OneDrive {
    & $drive /shutdown
    $below = (Split-Path $drive) + [IO.Path]::DirectorySeparatorChar
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($left = @(Get-Process -Name OneDrive, OneDrive.Sync.Service -ErrorAction Ignore |
                Where-Object { "$($_.Path)".StartsWith($below, [StringComparison]::OrdinalIgnoreCase) })) {
        if ($clock.Elapsed.TotalSeconds -gt 60) { throw 'OneDrive has not ended within 60 s' }
        # The service does not hear /shutdown. By its id, and only when it is alone.
        if ($left.Name -notcontains 'OneDrive') { $left | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction Ignore } }
        Start-Sleep -Milliseconds 500
    }
}

# An error if it is there: a window opened by hand, or one whose guard was ended too.
try { $null = New-Item $mark -Value "$PID" } catch { throw "a window is marked as open: $mark. If nothing measures, remove that file" }
$red = 0
try {
    Start-Outside "`"$pwsh`" -NoProfile -File `"$PSCommandPath`" -Guard $PID -Run `"$Run`""
    if ($drive) { Stop-OneDrive }
    foreach ($one in $Sessions) {
        "window: $one"
        & $pwsh -NoProfile -Command "`$ErrorActionPreference = 'Stop'; $one`nexit `$LASTEXITCODE"
        "window: ended with $LASTEXITCODE"
        if ($LASTEXITCODE) { $red++ }
    }
} finally {
    Start-OneDrive # if this fails the mark stays, and the guard tries once more
    Remove-Item $mark -ErrorAction Ignore
}
"window: $($Sessions.Count) sessions, $red failed"
exit [int]($red -gt 0)
