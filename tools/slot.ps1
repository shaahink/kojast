<#
Two builds at a time on this machine, and none while something is measured. Runs a command when a
place is free, in the caller's folder, and ends with the command's exit code:

    pwsh C:\Code\kojast\tools\slot.ps1 [-Minutes 60] -- cargo test --locked
    pwsh C:\Code\kojast\tools\slot.ps1 -Session [-Minutes 90] -- pwsh tools/quick-look.ps1 ...

There are two places, each a named mutex of the system. A build takes whichever is free. A session
takes both, always the first one first, so two sessions cannot each hold one and wait for the other.
The command sees KOJAST_SLOT, "build" or "session": what it calls through this script takes no place
again. A session inside a build place is refused, as it would wait for its own caller.

Every wait has a limit, -Minutes. Past it, and for whatever else stops this script before the
command has run, the exit code is 2 and the reason is on the error stream. Who waits, who took a
place after how long, and who gave it back is in target/run/waits.txt of the main checkout.

The places are never given back by hand: the system does it when this process ends, however it ends.
Ctrl+C gives 130. Then it also ends every program the command has started and left, so no build goes on without a
place. A container of Docker is not such a program and goes on when its wrapper is ended, so a session
that has both places is refused while a container of the builds' image runs: nobody holds a place for it.

KOJAST_SLOT_TEST is for tools/test-slot.ps1: a folder in place of target/run, and places of its own.
#>
# No param block: it would take the command's own "-m" or "-v" for this script's.
$ErrorActionPreference = 'Stop'
trap { [Console]::Error.WriteLine("slot: $_"); exit 2 }

# In the caller's own shell the places would be held until that shell is closed.
if ((Get-PSCallStack).Count -gt 1) { throw 'start it as a program: pwsh tools/slot.ps1 ...' }
# As this process was given them: in $args, "--target-dir=C:\x" has become two and lost its colon.
$given = [Environment]::GetCommandLineArgs()
$at = 1
while ($at -lt $given.Count -and $given[$at] -notmatch '(^|[\\/])slot\.ps1$') { $at++ }
$session, $minutes = $false, $null
$at++
while ($at -lt $given.Count -and $given[$at] -cne '--') {
    switch ($given[$at]) {
        '-Session' { $session = $true }
        '-Minutes' { $at++; $minutes = [double]$given[$at] }
        default { throw "$_ is not known here; usage: slot.ps1 [-Session] [-Minutes N] -- COMMAND" }
    }
    $at++
}
$words = @($given | Select-Object -Skip ($at + 1))
$command, $rest = $words[0], @($words | Select-Object -Skip 1)
if (-not $command) { throw 'no command; usage: slot.ps1 [-Session] [-Minutes N] -- COMMAND' }
$minutes ??= $session ? 90 : 60
if (-not ($minutes -ge 0 -and $minutes -le 1440)) { throw "a limit of $minutes minutes; it is 0 to 1440" }
if ($command -like '*.ps1') { $command, $rest = [Environment]::ProcessPath, (@('-NoProfile', '-File', $command) + $rest) }
$program = (Get-Command -Name $command -CommandType Application -TotalCount 1).Source

$run = $env:KOJAST_SLOT_TEST
if (-not $run) {
    $git = git -C $PSScriptRoot rev-parse --path-format=absolute --git-common-dir
    if ($LASTEXITCODE) { throw 'git does not say where the main checkout is' }
    $run = Join-Path (Split-Path $git) 'target/run'
}
$null = New-Item -ItemType Directory -Force $run

function Write-Wait([string]$what) {
    $line = '{0:yyyy-MM-dd HH:mm:ss}  pid {1}  {2} {3}: {4}' -f (Get-Date), $PID, $kind, $what, ("$command $rest" -replace '\s+', ' ').Trim()
    foreach ($try in 1..40) {
        try { [IO.File]::AppendAllText("$run/waits.txt", "$line`n"); return } catch { Start-Sleep -Milliseconds 50 }
    }
    [Console]::Error.WriteLine("slot: could not write to waits.txt: $line")
}

# One of these mutexes, or an error at the limit. It waits in steps, as Ctrl+C is only heard between them.
function Get-Place([Threading.WaitHandle[]]$places) {
    $take = {
        param([int]$milliseconds)
        try { [Threading.WaitHandle]::WaitAny($places, $milliseconds) }
        # The usual way to get one: its last holder has ended without giving it back.
        catch [Threading.AbandonedMutexException] { $_.Exception.GetBaseException().MutexIndex }
    }
    $got = & $take 0
    if ($got -eq [Threading.WaitHandle]::WaitTimeout) {
        Write-Wait 'waits'
        do {
            $left = $minutes * 60000 - $clock.ElapsedMilliseconds
            $got = & $take ([math]::Max(0, [math]::Min(1000, $left)))
        } while ($got -eq [Threading.WaitHandle]::WaitTimeout -and $left -gt 1000)
    }
    if ($got -eq [Threading.WaitHandle]::WaitTimeout) {
        Write-Wait ('gave up after {0:N0} s' -f $clock.Elapsed.TotalSeconds)
        throw "no place within $minutes minutes; who holds them is in $run/waits.txt"
    }
}

# The containers of the builds' image. If Docker does not run there are none.
function Get-Container {
    $docker = Get-Command docker -CommandType Application -TotalCount 1 -ErrorAction Ignore
    if (-not $docker) { return }
    $ask = [Diagnostics.ProcessStartInfo]::new($docker.Source)
    foreach ($one in 'ps', '--quiet', '--filter', 'ancestor=ifs-bench:tools') { $ask.ArgumentList.Add($one) }
    $ask.UseShellExecute = $false
    $ask.RedirectStandardOutput = $ask.RedirectStandardError = $true
    $asked = [Diagnostics.Process]::Start($ask)
    $answer, $null = $asked.StandardOutput.ReadToEndAsync(), $asked.StandardError.ReadToEndAsync()
    if (-not $asked.WaitForExit(60000)) {
        $asked.Kill()
        throw 'Docker did not say within 60 s whether a build still runs in it'
    }
    $answer.Result.Trim() -split '\s+' -ne ''
}

$kind = $session ? 'session' : 'build'
$inside = $env:KOJAST_SLOT
$over = $false
try {
    if ($inside) {
        if ($session -and $inside -ne 'session') { throw 'a session inside a build place would wait for its own caller; use slot.ps1 -Session outside' }
    } else {
        $name = $env:KOJAST_SLOT_TEST ? (Split-Path -Leaf $env:KOJAST_SLOT_TEST) : 'kojast'
        $first, $second = 1, 2 | ForEach-Object { [Threading.Mutex]::new($false, "Global\$name-build-place-$_") }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        if ($session) { Get-Place $first; Get-Place $second } else { Get-Place $first, $second }
        if ($session -and ($left = @(Get-Container))) {
            throw "a container runs for which nobody holds a place: $left. When its work is not wanted: docker stop $left"
        }
        Write-Wait ('took {0} after {1:N0} s' -f ($session ? 'both places' : 'a place'), $clock.Elapsed.TotalSeconds)
        $env:KOJAST_SLOT = $kind
    }

    # This process joins a job that ends all its members when the last handle to it is closed, and this
    # process holds the only one. What it starts is in the job from its first instruction on.
    Add-Type -Namespace Kojast -Name Job -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr CreateJobObject(IntPtr security, IntPtr name);
[DllImport("kernel32.dll", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr job, int kind, byte[] limits, int length);
[DllImport("kernel32.dll", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
[DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
public static void Join() {
    // JOBOBJECT_EXTENDED_LIMIT_INFORMATION of 64 bits; LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    var limits = new byte[144];
    BitConverter.GetBytes(0x2000).CopyTo(limits, 16);
    IntPtr job = CreateJobObject(IntPtr.Zero, IntPtr.Zero);
    if (job == IntPtr.Zero || !SetInformationJobObject(job, 9, limits, limits.Length) || !AssignProcessToJobObject(job, GetCurrentProcess()))
        throw new System.ComponentModel.Win32Exception();
}
'@
    [Kojast.Job]::Join()

    $start = [Diagnostics.ProcessStartInfo]::new($program)
    $start.UseShellExecute = $false
    $start.WorkingDirectory = $PWD.ProviderPath
    foreach ($one in $rest) { $start.ArgumentList.Add($one) }
    $process = [Diagnostics.Process]::Start($start)
    $process.WaitForExit()
    if (-not $inside) { Write-Wait "ended with $($process.ExitCode), its place is free" }
    $over = $true
    exit $process.ExitCode
} catch {
    $over = $true
    [Console]::Error.WriteLine("slot: $_")
    exit 2
} finally {
    # Ctrl+C comes only here; without this the code would be left to pwsh.
    if (-not $over) { [Environment]::Exit(130) }
}
