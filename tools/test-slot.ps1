<#
The tests of the two build places: tools/slot.ps1, tools/window.ps1, and that tools/gate.ps1 and
tools/measure.ps1 take their places themselves.

    pwsh tools/test-slot.ps1 [-Times 20] [-Only WORDS]

Each test has its own pair of places and its own folder, named by KOJAST_SLOT_TEST, so it neither
takes nor waits for the real places, and OneDrive is a stand-in. Nothing here depends on timing:
the commands wait for files that the test makes, and every wait has a limit that names the test.
Exits with 1 if a test was red.
#>
param([int]$Times = 1, [string]$Only = '')
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$limit = 120 # seconds, for each wait
$pwsh = [Environment]::ProcessPath
$slot, $window, $gate, $measure = 'slot', 'window', 'gate', 'measure' | ForEach-Object { Join-Path $PSScriptRoot "$_.ps1" }
$env:KOJAST_SLOT = $null
$path = $env:PATH

# The commands the tests wrap. hold: says that it runs, and ends when it is told to.
$scripts = @{
    hold   = @'
param($name)
Set-Content "$env:KOJAST_SLOT_TEST/new-$name" $PID; Move-Item "$env:KOJAST_SLOT_TEST/new-$name" "$env:KOJAST_SLOT_TEST/started-$name"
$clock = [Diagnostics.Stopwatch]::StartNew()
while (-not (Test-Path "$env:KOJAST_SLOT_TEST/go-$name")) { if ($clock.Elapsed.TotalSeconds -gt 300) { exit 99 }; Start-Sleep -Milliseconds 50 }
'@
    # Holds through a program of its own, as cargo does with rustc.
    parent = @'
param($name)
& ([Environment]::ProcessPath) -NoProfile -File "$PSScriptRoot/hold.ps1" $name
exit $LASTEXITCODE
'@
    # What gate.ps1 does: a script that takes a place, called inside a place.
    takes  = @'
param($name, $slot)
$pwsh = [Environment]::ProcessPath
& $pwsh -NoProfile -File "$PSScriptRoot/hold.ps1" $name
& $pwsh -NoProfile -File $slot -Minutes 0.5 -- $pwsh -NoProfile -Command 'exit 0'
exit $LASTEXITCODE
'@
    says   = @'
[Environment]::GetCommandLineArgs() + $PWD.Path | ConvertTo-Json | Set-Content "$env:KOJAST_SLOT_TEST/said"
exit 7
'@
    # In place of OneDrive's program: notes what it was asked, and once started it stays.
    drive  = @'
param($asked)
Add-Content "$PSScriptRoot/events" "drive $asked"
if ($asked -eq '/shutdown') { exit }
$env:KOJAST_SLOT_TEST = $PSScriptRoot
& "$PSScriptRoot/hold.ps1" drive
'@
}

function Wait-Until([scriptblock]$what, [string]$for) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $what)) {
        if ($clock.Elapsed.TotalSeconds -gt $limit) { throw "waited $limit s for: $for" }
        Start-Sleep -Milliseconds 50
    }
}
function Assert([bool]$holds, [string]$what) { if (-not $holds) { throw "not so: $what" } }

function Start-Script([string[]]$arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new($pwsh)
    foreach ($one in @('-NoProfile', '-File') + $arguments) { $start.ArgumentList.Add($one) }
    $start.WorkingDirectory = $folder
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $start.RedirectStandardError = $start.RedirectStandardInput = $true
    $process = [Diagnostics.Process]::Start($start)
    $process.StandardInput.Close()
    $script:begun += $process
    $process | Add-Member Out $process.StandardOutput.ReadToEndAsync()
    $process | Add-Member Err $process.StandardError.ReadToEndAsync() -PassThru
}
function Start-Hold([string]$name, [string[]]$options = @(), [string]$kind = 'hold') {
    Start-Script (@($slot) + $options + @('--', $pwsh, '-NoProfile', '-File', "$folder/$kind.ps1", $name) + @(if ($kind -eq 'takes') { $slot }))
}
function Test-Started([string]$name) { Test-Path "$folder/started-$name" }
function Wait-Started([string]$name, $process) {
    Wait-Until { (Test-Started $name) -or $process.HasExited } "$name to run"
    if (-not (Test-Started $name)) { throw "$name did not run; it ended with $($process.ExitCode): $($process.Err.Result)" }
}
function Wait-Waiting([string]$name, $process) {
    Wait-Until { (Get-Waits) -match "waits.* $name$" -or $process.HasExited } "$name to say that it waits"
    Assert (-not (Test-Started $name)) "$name does not run while it waits"
    Assert (-not $process.HasExited) "$name waits, and has not ended"
}
function Get-Waits { @(Get-Content "$folder/waits.txt" -ErrorAction Ignore) }
function Send-Go([string]$name) { $null = New-Item "$folder/go-$name" }
function Assert-Code($process, [int]$code, [string]$what) {
    Wait-Until { $process.HasExited } "$what to end"
    Assert ($process.ExitCode -eq $code) "$what ends with $code; it was $($process.ExitCode): $($process.Err.Result) $($process.Out.Result)"
}
# The process by its handle, so that a number that is given out again does not count as alive.
function Get-Started([string]$name) {
    $process = Get-Process -Id (Get-Content "$folder/started-$name")
    $null = $process.Handle
    $script:begun += $process
    $process
}
function Set-Drive {
    Set-Content "$folder/drive.cmd" "@`"$pwsh`" -NoProfile -File `"$folder\drive.ps1`" %1"
    Set-Content "$folder/onedrive-path.txt" "$folder\drive.cmd"
}

$tests = [ordered]@{
    'two wrapped scripts that take a place themselves both end' = {
        $a = Start-Hold a -kind takes; $b = Start-Hold b -kind takes
        Wait-Started a $a; Wait-Started b $b # both places are taken now
        Send-Go a; Send-Go b
        Assert-Code $a 0 a; Assert-Code $b 0 b
    }
    'a third build waits while two run' = {
        $a = Start-Hold a; $b = Start-Hold b
        Wait-Started a $a; Wait-Started b $b
        $c = Start-Hold c
        Wait-Waiting c $c
        Send-Go a
        Wait-Started c $c
        Send-Go b; Send-Go c
        foreach ($one in $a, $b, $c) { Assert-Code $one 0 'each build' }
        Assert ([bool]((Get-Waits) -match 'took a place after \d+ s.* c$')) 'the wait of c is written with its length'
    }
    'a wait past its limit ends with an error' = {
        $a = Start-Hold a; $b = Start-Hold b
        Wait-Started a $a; Wait-Started b $b
        $late = Start-Hold late '-Minutes', '0.01'
        Assert-Code $late 2 'the build past its limit'
        $session = Start-Hold session '-Session', '-Minutes', '0.01'
        Assert-Code $session 2 'the session past its limit'
        Assert ($late.Err.Result -match 'no place') 'the error says why'
        Assert (-not (Test-Started late) -and -not (Test-Started session)) 'neither ran'
        Assert (@((Get-Waits) -match 'gave up').Count -eq 2) 'both are written'
        Send-Go a; Send-Go b
        Assert-Code $a 0 a; Assert-Code $b 0 b
    }
    'a session waits for a build, and a build for a session' = {
        $a = Start-Hold a
        Wait-Started a $a
        $s = Start-Hold s '-Session'; $t = Start-Hold t '-Session'
        Wait-Waiting s $s; Wait-Waiting t $t
        Send-Go a
        Wait-Until { (Test-Started s) -or (Test-Started t) } 'one session to run'
        $first, $second = (Test-Started s) ? @('s', 't') : @('t', 's')
        Assert (-not (Test-Started $second)) 'only one session runs'
        $b = Start-Hold b
        Wait-Waiting b $b
        Send-Go $first; Send-Go $second; Send-Go b
        foreach ($one in $a, $s, $t, $b) { Assert-Code $one 0 'each of them' }
    }
    'an ended wrapper leaves no command running' = {
        $a = Start-Hold a -kind parent
        Wait-Started a $a
        $command = Get-Started a
        $a.Kill() # the wrapper alone, not what it started
        Wait-Until { $command.HasExited } 'the command to end with its wrapper'
        $s = Start-Hold s '-Session' # both places are free again
        Wait-Started s $s
        Send-Go s
        Assert-Code $s 0 s
    }
    'a session is refused while a container of an ended build runs' = {
        Set-Content "$folder/containers" 'c0ffee'
        $s = Start-Hold s '-Session'
        Assert-Code $s 2 'the session'
        Assert ($s.Err.Result -match 'c0ffee' -and -not (Test-Started s)) 'the error names the container, and nothing ran'
        $b = Start-Hold b # a build may run beside it
        Wait-Started b $b
        Send-Go b
        Assert-Code $b 0 b
    }
    'the command gets its arguments and folder, and gives its exit code' = {
        $p = Start-Script $slot, '--', $pwsh, '-NoProfile', '-File', "$folder/says.ps1", 'a b', '--', '-Minutes', '', 'x,y', 'q"q'
        Assert-Code $p 7 'the wrapper'
        $said = Get-Content -Raw "$folder/said" | ConvertFrom-Json
        Assert (($said[-7..-2] -join '|') -ceq 'a b|--|-Minutes||x,y|q"q') "the arguments are as given: $($said -join '|')"
        Assert ($said[-1] -eq $folder) 'the folder is the caller''s'
        Assert-Code (Start-Script $slot, $pwsh, '-Version') 2 'a call without --'
        Assert-Code (Start-Script $slot, '-Minutes', '-1', '--', $pwsh, '-Version') 2 'a limit below nought'
    }
    'the gate and the measuring script take their places themselves' = {
        # In place of cargo, a program that says which place it runs in.
        Set-Content "$folder/cargo.cmd" '@echo %KOJAST_SLOT%>>"%KOJAST_SLOT_TEST%\cargo-ran"'
        $g = Start-Script $gate, '-System', 'windows', '-Quick'
        Assert-Code $g 0 'the gate'
        Assert ((Get-Content "$folder/cargo-ran") -eq 'build') 'the gate ran in a build place'
        Assert-Code (Start-Script $measure, '-Build', 'no-such-commit') 2 'a build of no commit'
        Assert-Code (Start-Script $measure, '-Scenario', 'code', '-New', 'no-such-build', '-Everything') 2 'a session of no build'
        $took = @((Get-Waits) -match 'took')
        Assert ($took.Count -eq 3) "each took its places once: $took"
        Assert ($took[1] -match ' build ' -and $took[2] -match ' session .*-Everything') 'a build takes one place, a session both'
        $inside = Start-Script $slot, '--', $pwsh, '-NoProfile', '-File', $measure, '-Scenario', 'code', '-New', 'no-such-build'
        Assert-Code $inside 2 'a session inside a build place'
        Assert ($inside.Err.Result -match 'inside a build place') 'it is refused for its place'
    }
    'a window starts OneDrive again when a session throws' = {
        Set-Drive
        $note = 'Add-Content "$env:KOJAST_SLOT_TEST/events" "{0} $env:KOJAST_SLOT $(Test-Path $env:KOJAST_SLOT_TEST/measuring)"'
        $w = Start-Script $window, (($note -f 'one') + '; throw "on purpose"'), ($note -f 'two')
        Assert-Code $w 1 'the window'
        Wait-Until { Test-Started drive } 'OneDrive to be started'
        $events = (Get-Content "$folder/events") -join '|'
        Assert ($events -eq 'drive /shutdown|one session True|two session True|drive /background') "in this order: $events"
        Assert (-not (Test-Path "$folder/measuring")) 'the window is no longer marked as open'
        $drive = Get-Started drive
        Assert (-not $drive.HasExited) 'OneDrive outlives the window'
        Assert ($drive.SessionId -eq (Get-Process -Id $PID).SessionId) 'OneDrive runs on the desktop of the user'
        Send-Go drive
        Wait-Until { $drive.HasExited } 'the stand-in to end'
        $null = New-Item "$folder/measuring"
        Assert-Code (Start-Script $window, 'exit 0') 1 'a window while another is marked as open'
        Assert (Test-Path "$folder/measuring") 'the mark of the other is left'
        Assert (@(Get-Content "$folder/events").Count -eq 4) 'and OneDrive is left alone'
    }
    'a window that is ended starts OneDrive again' = {
        Set-Drive
        $w = Start-Script $window, "& '$folder/hold.ps1' session"
        Wait-Started session $w
        $w.Kill($true) # all of it, as whoever ends a background command does: no finally runs
        Wait-Until { Test-Started drive } 'OneDrive to be started'
        Wait-Until { -not (Test-Path "$folder/measuring") } 'the mark to be removed'
        $drive = Get-Started drive
        Send-Go drive
        Wait-Until { $drive.HasExited } 'the stand-in to end'
    }
}

$red = 0
foreach ($round in 1..$Times) {
    foreach ($name in $tests.Keys | Where-Object { $_ -match $Only }) {
        $folder = Join-Path ([IO.Path]::GetTempPath()) "kojast-slot-$PID-$([guid]::NewGuid().ToString('n').Substring(0, 8))"
        $null = New-Item -ItemType Directory $folder
        foreach ($one in $scripts.Keys) { Set-Content "$folder/$one.ps1" $scripts[$one] }
        # In place of Docker, so that the containers of real builds do not count here.
        Set-Content "$folder/docker.cmd" '@if exist "%KOJAST_SLOT_TEST%\containers" type "%KOJAST_SLOT_TEST%\containers"'
        $env:PATH = "$folder;$path"
        $env:KOJAST_SLOT_TEST = $folder
        $begun = @()
        $clock = [Diagnostics.Stopwatch]::StartNew()
        try { & $tests[$name]; $said = 'ok ' } catch { $said = 'RED'; $why = "$_"; $red++ }
        '{0} {1,2} {2,5:N1} s  {3}' -f $said, $round, $clock.Elapsed.TotalSeconds, $name
        if ($said -eq 'RED') { "      $why" }
        # Whatever a red test left, each by the handle it was started with or found by.
        foreach ($process in $begun) { if (-not $process.HasExited) { $process.Kill($true); $null = $process.WaitForExit(20000) } }
        foreach ($try in 1..100) {
            try { Remove-Item -Recurse -Force $folder; break } catch { Start-Sleep -Milliseconds 100 } # a program that is just ending
        }
    }
}
"$red red"
exit [int]($red -gt 0)
