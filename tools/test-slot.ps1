<#
The tests of the two build places: tools/slot.ps1, tools/window.ps1, and that tools/gate.ps1 and
tools/measure.ps1 take their places themselves.

    pwsh tools/test-slot.ps1 [-Times 20] [-Only WORDS] [-Part 1 -Of 2]

Each test has its own pair of places and its own folder, named by KOJAST_SLOT_TEST, so it neither
takes nor waits for the real places, and OneDrive is a stand-in. Nothing here depends on timing:
the commands wait for files that the test makes, and every wait has a limit that names the test.
Exits with 1 if a test was red.

Before each test it looks whether a real measuring window is open, and waits until it is closed.
#>
param([int]$Times = 1, [string]$Only = '', [int]$Part = 1, [ValidateRange(1, 99)] [int]$Of = 1)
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
Set-Content "$env:KOJAST_SLOT_TEST/new-$name" $PID
$clock = [Diagnostics.Stopwatch]::StartNew()
while (-not (Test-Path "$env:KOJAST_SLOT_TEST/started-$name") -and $clock.Elapsed.TotalSeconds -lt 60) {
    Move-Item "$env:KOJAST_SLOT_TEST/new-$name" "$env:KOJAST_SLOT_TEST/started-$name" -ErrorAction Ignore; Start-Sleep -Milliseconds 20
}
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
@{ raw = [Environment]::GetCommandLineArgs(); args = @($args); folder = $PWD.Path } | ConvertTo-Json | Set-Content "$env:KOJAST_SLOT_TEST/said"
exit 7
'@
    # Runs a script in a console of its own and sends Ctrl+C to all of it when the session runs, or when
    # this script itself waits: sent earlier, while pwsh is starting, it ends pwsh or is lost.
    ctrlc  = @'
Add-Type -Namespace Win -Name Console -MemberDefinition '[DllImport("kernel32.dll")] public static extern bool SetConsoleCtrlHandler(IntPtr h, bool ignore); [DllImport("kernel32.dll")] public static extern bool GenerateConsoleCtrlEvent(uint e, uint group);'
$null = [Win.Console]::SetConsoleCtrlHandler([IntPtr]::Zero, $false) # what is started now hears it
$start = [Diagnostics.ProcessStartInfo]::new([Environment]::ProcessPath)
foreach ($one in @('-NoProfile', '-File') + $args) { $start.ArgumentList.Add($one) }
$start.UseShellExecute = $false
$process = [Diagnostics.Process]::Start($start)
while (-not (Test-Path "$PSScriptRoot/started-session") -and -not $process.HasExited -and
    -not ((Get-Content "$PSScriptRoot/waits.txt" -ErrorAction Ignore) -match "pid $($process.Id)  \w+ waits")) { Start-Sleep -Milliseconds 50 }
$null = [Win.Console]::SetConsoleCtrlHandler([IntPtr]::Zero, $true)
$sent = [Win.Console]::GenerateConsoleCtrlEvent(0, 0)
$process.WaitForExit()
"Ctrl+C sent: $sent; the script gave $($process.ExitCode)"
exit $process.ExitCode
'@
}

# In place of OneDrive: one instance, which takes its time to shut down (the file slow, in seconds)
# and may refuse to start (the file refuse: once, or always). It notes what it was asked.
$standIn = Join-Path ([IO.Path]::GetTempPath()) "kojast-stand-in-$PID.exe"
$source = [IO.Path]::ChangeExtension($standIn, 'cs')
Set-Content $source @'
using System; using System.Diagnostics; using System.IO; using System.Threading;
static class Drive {
    static string At(string name) { return Path.Combine(AppDomain.CurrentDomain.BaseDirectory, name); }
    static void Note(string what) {
        for (int n = 0; n < 200; n++) { try { File.AppendAllText(At("events"), "drive " + what + "\r\n"); return; } catch (IOException) { Thread.Sleep(20); } }
    }
    // A test or a virus scanner may be reading the file at this moment.
    static void Insist(Action what) {
        for (int n = 0; ; n++) { try { what(); return; } catch (Exception) { if (n == 500) throw; Thread.Sleep(20); } }
    }
    static void Main(string[] args) {
        Note(args[0]);
        if (args[0] == "/helper") { File.WriteAllText(At("started-helper"), Process.GetCurrentProcess().Id.ToString()); Thread.Sleep(300000); return; }
        if (args[0] == "/shutdown") { Insist(() => File.WriteAllText(At("shut"), "")); return; }
        if (File.Exists(At("refuse"))) { Insist(() => { if (File.ReadAllText(At("refuse")).Trim() == "once") File.Delete(At("refuse")); }); return; }
        FileStream one;
        try { one = new FileStream(At("instance"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None); } catch (IOException) { Note("second"); return; }
        Insist(() => File.Delete(At("shut")));
        Insist(() => File.WriteAllText(At("new-drive"), Process.GetCurrentProcess().Id.ToString()));
        Insist(() => File.Delete(At("started-drive")));
        Insist(() => File.Move(At("new-drive"), At("started-drive")));
        var clock = Stopwatch.StartNew();
        while (!File.Exists(At("shut")) && !File.Exists(At("go-drive")) && clock.Elapsed.TotalSeconds < 300) Thread.Sleep(20);
        if (File.Exists(At("slow"))) Thread.Sleep(1000 * int.Parse(File.ReadAllText(At("slow")).Trim()));
        GC.KeepAlive(one);
    }
}
'@
& "$env:SystemRoot\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$standIn" $source
if ($LASTEXITCODE) { throw 'the stand-in for OneDrive was not built' }

function Wait-Until([scriptblock]$what, [string]$for) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $what)) {
        if ($clock.Elapsed.TotalSeconds -gt $limit) { throw "waited $limit s for: $for" }
        Start-Sleep -Milliseconds 50
    }
}
# A file that is there, also when another program (a virus scanner) has it open for a moment.
function Read-File([string]$name) {
    Wait-Until { try { $script:text = [IO.File]::ReadAllText("$folder/$name"); $true } catch { $false } } "$name to be readable"
    $script:text.TrimEnd()
}
function Assert([bool]$holds, [string]$what) { if (-not $holds) { throw "not so: $what" } }

function Start-Script([string[]]$arguments) {
    $start = [Diagnostics.ProcessStartInfo]::new($pwsh)
    foreach ($one in @('-NoProfile', '-File') + $arguments) { $start.ArgumentList.Add($one) }
    $start.WorkingDirectory = $folder
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true # a console of its own, for Ctrl+C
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
function Get-Waits { @(if (Test-Path "$folder/waits.txt") { (Read-File 'waits.txt') -split '\r?\n' }) }
function Send-Go([string]$name) { $null = New-Item "$folder/go-$name" }
function Assert-Code($process, [int]$code, [string]$what) {
    Wait-Until { $process.HasExited } "$what to end"
    Assert ($process.ExitCode -eq $code) "$what ends with $code; it was $($process.ExitCode): $($process.Err.Result) $($process.Out.Result)"
}
# The process by its handle, so that a number that is given out again does not count as alive.
function Get-Started([string]$name) {
    $process = Get-Process -Id (Read-File "started-$name")
    $null = $process.Handle
    $script:begun += $process
    $process
}
# OneDrive as it is before a window: noted, and running unless -Stopped.
function Set-Drive([switch]$Stopped) {
    Copy-Item $standIn "$folder/OneDrive.exe"
    Set-Content "$folder/onedrive-path.txt" "$folder\OneDrive.exe"
    if ($Stopped) { return }
    Start-Process "$folder/OneDrive.exe" '/background'
    Wait-Until { Test-Started drive } 'OneDrive to run before the window'
    Get-Started drive
}
# OneDrive runs again, as another process than before, and nothing says that a window is open.
function Assert-Again($before) {
    Wait-Until { $before.HasExited } 'the first OneDrive to end'
    # Not there for a moment, while the stand-in replaces it.
    Wait-Until { ($id = Get-Content "$folder/started-drive" -ErrorAction Ignore) -and $id -ne $before.Id } 'OneDrive to be started again'
    Wait-Until { -not (Test-Path "$folder/measuring") } 'the mark to be removed'
    $again = Get-Started drive
    Assert (-not $again.HasExited) 'OneDrive runs after the window'
    $again
}
function Get-Events { (Read-File 'events') -split '\r?\n' -join '|' }
function Set-Mark($id, $started) { Set-Content "$folder/measuring" (@{ id = $id; started = $started; ran = $false } | ConvertTo-Json -Compress) }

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
    'a session goes before the builds that came earlier' = {
        $a = Start-Hold a; $b = Start-Hold b
        Wait-Started a $a; Wait-Started b $b
        $builds = foreach ($name in 'c', 'd', 'e') { $one = Start-Hold $name; Wait-Waiting $name $one; $one }
        $s = Start-Hold s '-Session'
        Wait-Waiting s $s
        Send-Go a; Send-Go b
        Wait-Started s $s
        foreach ($name in 'c', 'd', 'e') { Assert (-not (Test-Started $name)) "$name stands back" }
        foreach ($name in 's', 'c', 'd', 'e') { Send-Go $name }
        foreach ($one in @($a, $b, $s) + $builds) { Assert-Code $one 0 'each of them' }
    }
    'a session with the first place takes the second whoever came earlier' = {
        $a = Start-Hold a
        Wait-Started a $a # it has the first place
        $b = Start-Hold b
        Wait-Started b $b
        $s = Start-Hold s '-Session'
        Wait-Waiting s $s
        Send-Go a
        Assert-Code $a 0 a
        $first = [Threading.Mutex]::new($false, "Global\$(Split-Path -Leaf $folder)-build-place-1")
        $script:looks = 0 # that find the place taken, one after the other: the session has it for good
        Wait-Until {
            $free = try { $first.WaitOne(0) } catch [Threading.AbandonedMutexException] { $true }
            if ($free) { $first.ReleaseMutex(); $script:looks = 0 } else { $script:looks++ }
            $script:looks -ge 20
        } 's to take the first place'
        # A session that took its time earlier and made its ticket only now. The test holds it as its owner would.
        $late = [IO.File]::Open("$folder/tickets/0000000000000000001-session-1", 'CreateNew', 'Write', 'None')
        try {
            Send-Go b
            Wait-Started s $s
        } finally { $late.Dispose() }
        Send-Go s
        Assert-Code $b 0 b; Assert-Code $s 0 s
    }
    'builds get their places in the order they came' = {
        $a = Start-Hold a; $b = Start-Hold b
        Wait-Started a $a; Wait-Started b $b
        $names = 'c', 'd', 'e', 'f'
        $builds = foreach ($name in $names) { $one = Start-Hold $name; Wait-Waiting $name $one; $one }
        $before = 'a'
        foreach ($n in 0..3) {
            Send-Go $before
            Wait-Until { $names | Where-Object { $_ -ge $names[$n] -and (Test-Started $_) } } 'the next build to run'
            foreach ($later in $names | Where-Object { $_ -gt $names[$n] }) { Assert (-not (Test-Started $later)) "$later does not go before $($names[$n])" }
            Wait-Started $names[$n] $builds[$n]
            $before = $names[$n]
        }
        Send-Go $before; Send-Go b
        foreach ($one in @($a, $b) + $builds) { Assert-Code $one 0 'each build' }
    }
    'a ticket of a process that is gone holds nobody back' = {
        $null = New-Item -ItemType Directory "$folder/tickets"
        Set-Content "$folder/tickets/0000000000000000001-session-1" '' # as after a loss of power
        $a = Start-Hold a; $b = Start-Hold b
        Wait-Started a $a; Wait-Started b $b
        $s = Start-Hold s '-Session'
        Wait-Waiting s $s
        $c = Start-Hold c
        Wait-Waiting c $c
        $s.Kill()
        Send-Go a
        Wait-Started c $c
        Send-Go b; Send-Go c
        foreach ($one in $a, $b, $c) { Assert-Code $one 0 'each build' }
        Wait-Until { -not (Get-ChildItem "$folder/tickets") } 'the last ticket to be gone'
    }
    'a session that gives up lets the builds go on' = {
        $a = Start-Hold a; $b = Start-Hold b
        Wait-Started a $a; Wait-Started b $b
        Assert-Code (Start-Script "$folder/ctrlc.ps1", $slot, '-Session', '--', "$folder/hold.ps1", 's') 130 'the session ended with Ctrl+C'
        Assert-Code (Start-Hold s '-Session', '-Minutes', '0.02') 2 'the session past its limit'
        Wait-Until { -not (Get-ChildItem "$folder/tickets") } 'the last ticket to be gone'
        $c = Start-Hold c
        Wait-Waiting c $c
        Send-Go a
        Wait-Started c $c
        Send-Go b; Send-Go c
        foreach ($one in $a, $b, $c) { Assert-Code $one 0 'each build' }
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
        $hard = 'a b', '', 'q"q', 'x,y', '--target-dir=C:\x y', '--volume=C:\Code:/src:ro', '-v:x', '-x:', '-x:$true', '-Minutes', '-Session', '$PWD', '*', 'end\', 'a b\', '--', '-c', '--', "'"
        $says = "$folder/says.ps1"
        $direct = Start-Script (@($says) + $hard) # what pwsh itself hands to a script
        Assert-Code $direct 7 'the script alone'
        $alone = Read-File 'said' | ConvertFrom-Json
        foreach ($way in @($pwsh, '-NoProfile', '-File', $says), @($says)) {
            Remove-Item "$folder/said"
            Assert-Code (Start-Script (@($slot, '-Minutes', '1', '--') + $way + $hard)) 7 'the wrapper'
            $said = Read-File 'said' | ConvertFrom-Json
            $raw = $said.raw[-$hard.Count..-1]
            Assert (($raw -join '|') -ceq ($hard -join '|')) "the program gets them as given: $($raw -join '|')"
            Assert (($said.args -join '|') -ceq ($alone.args -join '|')) "a script gets them as without the wrapper: $($said.args -join '|')"
            Assert ($said.folder -eq $folder) 'the folder is the caller''s'
        }
        Assert-Code (Start-Script $slot, $pwsh, '-Version') 2 'a call without --'
        Assert-Code (Start-Script $slot, '-Minutes', '-1', '--', $pwsh, '-Version') 2 'a limit below nought'
    }
    'the gate and the measuring script take their places themselves' = {
        # In place of cargo, a program that says which place it runs in.
        Set-Content "$folder/cargo.cmd" '@echo %KOJAST_SLOT%>>"%KOJAST_SLOT_TEST%\cargo-ran"'
        $g = Start-Script $gate, '-System', 'windows', '-Quick'
        Assert-Code $g 0 'the gate'
        Assert ((Read-File 'cargo-ran') -eq 'build') 'the gate ran in a build place'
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
        $before = Set-Drive
        $note = 'Add-Content "$env:KOJAST_SLOT_TEST/events" "{0} $env:KOJAST_SLOT $(Test-Path $env:KOJAST_SLOT_TEST/measuring)"'
        $w = Start-Script $window, (($note -f 'one') + '; throw "on purpose"'), ($note -f 'two')
        Assert-Code $w 1 'the window'
        $drive = Assert-Again $before
        Assert ((Get-Events) -eq 'drive /background|drive /shutdown|one session True|two session True|drive /background') "in this order: $(Get-Events)"
        Assert ($drive.SessionId -eq (Get-Process -Id $PID).SessionId) 'OneDrive runs on the desktop of the user'
    }
    'OneDrive is not started by a window if it did not run' = {
        Set-Drive -Stopped
        Assert-Code (Start-Script $window, 'exit 0') 0 'the window'
        Assert (-not (Test-Path "$folder/events")) 'OneDrive is asked nothing'
        Wait-Until { -not (Test-Path "$folder/measuring") } 'the mark to be gone'
    }
    'OneDrive that is switched off stays off, though its helper runs' = {
        Set-Drive -Stopped
        Copy-Item $standIn "$folder/OneDrive.Sync.Service.exe"
        Start-Process "$folder/OneDrive.Sync.Service.exe" '/helper'
        Wait-Until { Test-Started helper } 'the helper to run'
        $helper = Get-Started helper
        Assert-Code (Start-Script $window, '-Seconds', '3', 'exit 0') 0 'the window'
        Assert ((Get-Events) -eq 'drive /helper') "OneDrive is asked nothing: $(Get-Events)"
        Assert (-not $helper.HasExited) 'the helper is left as it was'
        Wait-Until { -not (Test-Path "$folder/measuring") } 'the mark to be gone'
    }
    'a window that is ended starts OneDrive again' = {
        $before = Set-Drive
        $w = Start-Script $window, "& '$folder/hold.ps1' session"
        Wait-Started session $w
        $w.Kill($true) # all of it, as whoever ends a background command does: no finally runs
        $null = Assert-Again $before
    }
    'a window ended while OneDrive shuts down starts it again' = {
        $before = Set-Drive
        Set-Content "$folder/slow" 6
        $w = Start-Script $window, 'exit 0'
        Wait-Until { (Get-Events) -match '/shutdown' -or $w.HasExited } 'OneDrive to be asked to end'
        $w.Kill($true)
        $null = Assert-Again $before
    }
    'OneDrive that shuts down past the limit is started again' = {
        $before = Set-Drive
        Set-Content "$folder/slow" 8
        $w = Start-Script $window, '-Seconds', '1', "Set-Content '$folder/ran' 1"
        Assert-Code $w 1 'the window'
        Assert (-not (Test-Path "$folder/ran")) 'no session runs beside OneDrive'
        $null = Assert-Again $before
    }
    'OneDrive that does not start is tried again, and said' = {
        $before = Set-Drive
        Set-Content "$folder/refuse" 'once'
        Assert-Code (Start-Script $window, '-Seconds', '3', 'exit 0') 0 'the window'
        $before = Assert-Again $before
        Set-Content "$folder/refuse" 'always'
        $w = Start-Script $window, '-Seconds', '1', 'exit 0'
        Assert-Code $w 3 'the window that could not start it'
        Assert ($w.Err.Result -match 'ONEDRIVE DOES NOT RUN') 'the window says so'
        Wait-Until { -not (Test-Path "$folder/measuring") } 'the guard to give up too'
        Assert ([bool]((Get-Waits) -match 'ONEDRIVE DOES NOT RUN')) 'the guard writes it down'
    }
    'a mark is replaced if its window is gone, and only then' = {
        Set-Drive -Stopped
        $gone = Start-Script $slot
        Assert-Code $gone 2 'a process that is gone'
        Set-Mark $gone.Id 1
        $w = Start-Script $window, 'exit 0'
        Assert-Code $w 0 'the window after one that is gone'
        Assert ($w.Out.Result -match 'stale') 'it says so'
        $me = Get-Process -Id $PID
        Set-Mark $PID 1 # the number was given out again
        Assert-Code (Start-Script $window, 'exit 0') 0 'the window after one whose number is another''s'
        Set-Mark $PID $me.StartTime.ToFileTimeUtc()
        Assert-Code (Start-Script $window, 'exit 0') 1 'the window beside one that is open'
        Set-Content "$folder/measuring" 'opened by hand'
        Assert-Code (Start-Script $window, 'exit 0') 1 'the window beside one opened by hand'
        Assert ((Read-File 'measuring') -eq 'opened by hand') 'the mark of the other is left'
        Assert (-not (Test-Path "$folder/events")) 'OneDrive is left alone'
    }
    'a window ended before OneDrive ran again leaves it to the next' = {
        Set-Drive -Stopped
        Set-Content "$folder/measuring" '{"id":0,"started":1,"ran":true}'
        Assert-Code (Start-Script $window, 'exit 0') 0 'the next window'
        Wait-Until { Test-Started drive } 'OneDrive to be started'
        Assert (-not (Get-Started drive).HasExited) 'OneDrive runs after the window'
    }
    'a guard that cannot read the mark starts OneDrive all the same' = {
        $before = Set-Drive
        $w = Start-Script $window, '-Seconds', '3', "& '$folder/hold.ps1' session"
        Wait-Started session $w
        $open = [IO.File]::Open("$folder/measuring", 'Open', 'Read', 'None') # as a virus scanner may have it
        try {
            $w.Kill($true)
            Wait-Until { $before.HasExited -and ($id = Get-Content "$folder/started-drive" -ErrorAction Ignore) -and $id -ne $before.Id } 'OneDrive to be started again'
            Wait-Until { (Get-Waits) -match 'guard of window .*OneDrive runs' } 'the guard to write its line'
        } finally { $open.Dispose() }
        Assert (-not (Get-Started drive).HasExited) 'OneDrive runs'
        Remove-Item "$folder/started-session"
        Assert-Code (Start-Script $window, 'exit 0') 0 'the next window'
        Wait-Until { -not (Test-Path "$folder/measuring") } 'the mark to be gone'
    }
    'a guard has nothing to wait for if OneDrive was not asked to end' = {
        $before = Set-Drive
        $w = Start-Script "$folder/hold.ps1", 'w' # in place of a window that is ended just before it asks
        Wait-Started w $w
        Set-Mark $w.Id $w.StartTime.ToFileTimeUtc()
        $guard = Start-Script $window, '-Guard', "$($w.Id)", '-Run', $folder, '-Drive', "$folder\OneDrive.exe", '-Seconds', '3'
        Send-Go w
        Assert-Code $guard 0 'the guard'
        Assert (-not ((Get-Waits) -match 'still runs')) 'it did not wait for OneDrive to end'
        Wait-Until { -not (Test-Path "$folder/measuring") } 'the mark to be gone'
        Assert (-not $before.HasExited -and (Get-Events) -eq 'drive /background') 'OneDrive is left alone'
    }
    'OneDrive that ends while the next window looks is started again' = {
        $before = Set-Drive
        Set-Content "$folder/measuring" '{"id":0,"started":1,"ran":true}' # a window and its guard were both ended
        # The second look for OneDrive finds it gone.
        Set-Content "$folder/looks.ps1" @'
param($window)
$looks = 0
function Get-Process {
    if ($args[1] -eq 'OneDrive' -and ++$script:looks -eq 2) { $one = [Diagnostics.Process]::GetProcessById((Get-Content "$PSScriptRoot/started-drive")); $one.Kill(); $one.WaitForExit() }
    Microsoft.PowerShell.Management\Get-Process @args
}
& $window -Seconds 3 'exit 0'
exit $LASTEXITCODE
'@
        $env:KOJAST_SLOT = 'session'
        try { $w = Start-Script "$folder/looks.ps1", $window } finally { $env:KOJAST_SLOT = $null }
        Assert-Code $w 0 'the window'
        $null = Assert-Again $before
    }
    'of two windows started at once in one session one is refused' = {
        Set-Drive -Stopped
        foreach ($case in 'free', 'stale', 'free again') {
            if ($case -eq 'stale') { Set-Mark 0 1 }
            $env:KOJAST_SLOT = 'session' # as inside slot.ps1 -Session
            try { $both = 'x', 'y' | ForEach-Object { Start-Script $window, "& '$folder/hold.ps1' '$_$case'" } } finally { $env:KOJAST_SLOT = $null }
            Wait-Until { $both[0].HasExited -or $both[1].HasExited -or ((Test-Started "x$case") -and (Test-Started "y$case")) } 'one window to be refused'
            $lost = @($both | Where-Object HasExited)
            Assert ($lost.Count -eq 1) "$case`: one of the two is refused, not $($lost.Count)"
            Assert-Code $lost[0] 1 'the refused window'
            $name, $other = ($both[0] -eq $lost[0]) ? @("y$case", $both[1]) : @("x$case", $both[0])
            Wait-Started $name $other
            Assert ((Read-File 'measuring' | ConvertFrom-Json).id -eq $other.Id) 'the mark is that of the window that measures'
            Send-Go $name
            Assert-Code $other 0 'the window that measures'
            Wait-Until { -not (Test-Path "$folder/measuring") } 'the mark to be gone'
        }
    }
    'a window removes no mark but its own' = {
        Set-Drive -Stopped
        $w = Start-Script $window, "& '$folder/hold.ps1' session"
        Wait-Started session $w
        Set-Mark $PID (Get-Process -Id $PID).StartTime.ToFileTimeUtc()
        Send-Go session
        Assert-Code $w 0 'the window'
        Assert ((Read-File 'measuring' | ConvertFrom-Json).id -eq $PID) 'the mark of the other is left'
    }
    'a mark that is held open while a window opens breaks nothing off' = {
        $before = Set-Drive
        $w = Start-Script $window, '-Seconds', '3', "& '$folder/hold.ps1' session"
        $open = $null
        Wait-Until { try { $script:open = [IO.File]::Open("$folder/measuring", 'Open', 'Read', 'Read'); $true } catch { $w.HasExited } } 'the mark'
        try { Wait-Until { (Test-Started session) -or $w.HasExited } 'the session to run' } finally { $script:open.Dispose() }
        Wait-Started session $w
        Send-Go session
        Assert-Code $w 0 'the window'
        $null = Assert-Again $before
    }
    'a command past its running time is ended with all it started' = {
        $a = Start-Hold a '-RunMinutes', '0.15' -kind parent # it hangs: nobody sends it "go"
        Wait-Started a $a
        $command = Get-Started a
        Assert-Code $a 124 'the wrapper of a command that hangs'
        Wait-Until { $command.HasExited } 'what the command had started to end'
        Assert ($a.Err.Result -match 'running') "the error says why: $($a.Err.Result)"
        Assert ([bool]((Get-Waits) -match "pid $($a.Id) .*ended by its wrapper.*0.15 minutes.*parent\.ps1 a$")) "it is written: $(Get-Waits)"
        $s = Start-Hold s '-Session' # both places are free again
        Wait-Started s $s
        Send-Go s
        Assert-Code $s 0 s
        Assert-Code (Start-Script $slot, '-RunMinutes', '0', '--', $pwsh, '-Version') 2 'a running time of nought'
    }
    'a command that holds its place is named again and again' = {
        Set-Content "$folder/says-every" 1 # seconds, in place of ten minutes
        $a = Start-Hold a
        $s = $null
        Wait-Started a $a
        Wait-Until { @((Get-Waits) -match "pid $($a.Id)  build holds its place for \d+ s, its limit is 45 minutes: .* a$").Count -ge 2 } 'two lines about a'
        Send-Go a
        Assert-Code $a 0 a
        $s = Start-Hold s '-Session', '-RunMinutes', '200'
        Wait-Started s $s
        Wait-Until { (Get-Waits) -match "pid $($s.Id)  session holds both places for .*, its limit is 200 minutes: .* s$" } 'a line about s'
        Send-Go s
        Assert-Code $s 0 s
    }
    'a window ended where OneDrive did not run leaves no mark' = {
        Set-Drive -Stopped
        $w = Start-Script $window, "& '$folder/hold.ps1' session"
        Wait-Started session $w
        $w.Kill($true)
        Wait-Until { -not (Test-Path "$folder/measuring") } 'the mark to be removed'
        Assert (-not (Test-Path "$folder/events")) 'OneDrive is asked nothing'
    }
    'whether a window is open is told without a change' = {
        $ask = { param($code, $what) $q = Start-Script $window, '-IsOpen'; Assert-Code $q $code $what; $q.Out.Result }
        $null = & $ask 0 'the question without a mark'
        $gone = Start-Script $slot
        Assert-Code $gone 2 'a process that is gone'
        Set-Mark $gone.Id 1
        $said = & $ask 0 'the question about a window that is gone'
        Assert ($said -match 'stale' -and (Test-Path "$folder/measuring")) "it says stale, and leaves the mark: $said"
        Set-Mark $PID (Get-Process -Id $PID).StartTime.ToFileTimeUtc()
        $null = & $ask 1 'the question while a window is open'
        # Its window is gone and its guard is at work: the machine is not free yet.
        $me = @{ id = $gone.Id; started = 1; ran = $true; guard = $PID; guard_started = (Get-Process -Id $PID).StartTime.ToFileTimeUtc() }
        Set-Content "$folder/measuring" ($me | ConvertTo-Json -Compress)
        $null = & $ask 1 'the question while a guard is at work'
        Set-Content "$folder/measuring" 'opened by hand'
        $null = & $ask 1 'the question about a mark made by hand'
        $open = [IO.File]::Open("$folder/measuring", 'Open', 'Read', 'None')
        try { $null = & $ask 2 'the question about a mark that cannot be read' } finally { $open.Dispose() }
        Assert (-not (Get-Waits)) 'it took no place and waited for none'
    }
    'a guard that had ended before the mark was made does not count' = {
        Set-Drive -Stopped
        $gone = Start-Script $slot
        Assert-Code $gone 2 'a process that is gone'
        # No start could be read of a process that was not there any more, so the mark has 0.
        $text = @{ id = $gone.Id; started = 1; ran = $false; guard = $gone.Id; guard_started = 0 } | ConvertTo-Json -Compress
        foreach ($mark in $text, ($text -replace '"started":1', '"started":0')) {
            Set-Content "$folder/measuring" $mark
            Assert-Code (Start-Script $window, '-IsOpen') 0 "the question about $mark"
            Assert-Code (Start-Script $window, 'exit 0') 0 "the window after $mark"
        }
    }
    'each session of a window has a limit, and the window has none' = {
        $before = Set-Drive
        Set-Content "$folder/says-every" 1
        # The two that end by themselves run longer together than one may.
        $w = Start-Script $window, '-RunMinutes', '0.25', "& '$folder/parent.ps1' one", 'Start-Sleep 8', "Start-Sleep 8; Set-Content '$folder/ran-last' 1"
        Wait-Started one $w
        $left = Get-Started one
        Assert-Code $w 1 'the window with a session that hangs'
        Assert ($left.HasExited) 'what the session had started has ended'
        Assert ($w.Out.Result -match '3 of 3 sessions, 1 failed' -and $w.Out.Result -match 'ended with 124') "it says which: $($w.Out.Result)"
        Assert (Test-Path "$folder/ran-last") 'the last session ran to its end'
        $waits = Get-Waits
        Assert (@($waits -match 'session ended by its wrapper.*0.25 minutes.*parent').Count -eq 1) "it is written once: $waits"
        Assert ([bool]($waits -match 'session holds both places for \d+ s, with no limit: ')) "the window has no limit: $waits"
        $null = Assert-Again $before
        # A session that ends early gives no such line, and only a session may go without a limit.
        Assert-Code (Start-Script $slot, '-RunMinutes', 'none', '--', $pwsh, '-Version') 2 'a build without a limit'
        Assert-Code (Start-Script $window, '-RunMinutes', '0', 'exit 0') 1 'a window whose sessions may run for nought'
    }
    'a window that is asked to stop begins no other session' = {
        $before = Set-Drive
        $null = New-Item "$folder/window-stop" # of an earlier day: it is not for this window
        $w = Start-Script $window, "Set-Content '$folder/ran-one' 1; Set-Content '$folder/window-stop' ''", "Set-Content '$folder/ran-two' 1"
        Assert-Code $w 4 'the window that was asked to stop'
        Assert ((Test-Path "$folder/ran-one") -and -not (Test-Path "$folder/ran-two")) 'the first session ran and the second did not'
        Assert ($w.Out.Result -match '1 of 2 sessions') "it says how many ran: $($w.Out.Result)"
        Assert (-not (Test-Path "$folder/window-stop")) 'the file is gone, so that it does not stop the next window'
        $null = Assert-Again $before
    }
    'Ctrl+C ends a wrapper that waits' = {
        $a = Start-Hold a; $b = Start-Hold b
        Wait-Started a $a; Wait-Started b $b
        $c = Start-Script "$folder/ctrlc.ps1", $slot, '--', "$folder/hold.ps1", 'c'
        Assert-Code $c 130 'the wrapper'
        Assert (-not $a.HasExited -and -not $b.HasExited) 'both places are still taken'
        Assert (-not (Test-Started c)) 'the command did not run'
        Send-Go a; Send-Go b
        Assert-Code $a 0 a; Assert-Code $b 0 b
    }
    'nothing ended with Ctrl+C exits with 0' = {
        $before = Set-Drive
        $c = Start-Script "$folder/ctrlc.ps1", $window, "& '$folder/hold.ps1' session", 'exit 0'
        Wait-Until { $c.HasExited } 'the window to end'
        Assert ($c.ExitCode -ne 0) 'the exit code of the window is not 0'
        $null = Assert-Again $before
        Remove-Item "$folder/started-session"
        $c = Start-Script "$folder/ctrlc.ps1", $slot, '--', "$folder/hold.ps1", 'session'
        Wait-Until { $c.HasExited } 'the wrapper to end'
        Assert (Test-Started session) 'the command had started'
        Assert ($c.ExitCode -ne 0) 'the exit code of the wrapper is not 0'
    }
}

$chosen = @($tests.Keys | Where-Object { $_ -match $Only })
$chosen = @(for ($i = $Part - 1; $i -lt $chosen.Count; $i += $Of) { $chosen[$i] })
if (-not $chosen) { 'no such test'; exit 1 }
$red = 0
foreach ($round in 1..$Times) {
    foreach ($name in $chosen) {
        $env:KOJAST_SLOT_TEST = $null
        while ($true) { $null = & $pwsh -NoProfile -File $window -IsOpen; if (-not $LASTEXITCODE) { break }; Start-Sleep -Seconds 5 }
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
        $begun += @(Get-Process -Name OneDrive -ErrorAction Ignore | Where-Object Path -eq "$folder\OneDrive.exe")
        # Whatever a red test left, each by the handle it was started with or found by.
        foreach ($process in $begun) { if (-not $process.HasExited) { $process.Kill($true); $null = $process.WaitForExit(20000) } }
        foreach ($try in 1..100) {
            try { Remove-Item -Recurse -Force $folder; break } catch { Start-Sleep -Milliseconds 100 } # a program that is just ending
        }
    }
}
Remove-Item $standIn, $source
"$red red"
exit [int]($red -gt 0)
