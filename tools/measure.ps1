<#
Measures Kojast: one command for one scenario, which ends with a log, a record beside it, and one
line in bench/results/index.jsonl. Nothing that exists is overwritten.

1. Build what is to be measured, each commit once, from its own sources and not from this folder:

     pwsh tools/measure.ps1 -Build 7c4512b            # target/baseline/7c4512b/kojast.exe and kojast (Linux)
     pwsh tools/measure.ps1 -Build HEAD [-System windows|linux|both]

2. Measure, with nothing else running (a tree of 5,500 entries took 4 minutes, so expect more):

     $b = 'target/baseline/7c4512b'
     pwsh tools/measure.ps1 -Scenario code -Bursts 6 -Everything -Old $b/kojast.exe -New $b/kojast.exe
     pwsh tools/measure.ps1 -Scenario whole-drive -Everything -Old $b/kojast.exe -New $b/kojast.exe
     pwsh tools/measure.ps1 -Scenario linux -Bursts 6 -Old $b/kojast -New $b/kojast

3. Judge and report:

     cargo xtask bench-compare RUN        # the old and the new build of one session
     cargo xtask bench-compare OLD NEW    # the new builds of two sessions
     cargo xtask bench-report             # bench/RESULTS.md

It refuses on battery, and when another program takes more than a tenth of a processor in a sample of
ten seconds, or programs that came and went in it take half of one. -Wait MINUTES samples again every
minute for so long, and then measures all the same; -InUse measures at once. Both mark the record as
in use. When the session has ended the machine is looked at once more; if it is busy then, the record
is marked as disturbed. A run with -Root, -Scratch, -Burst, -Recovery, -Rest, -Corpus or -Cache other
than the default is a trial. A record that is in use, disturbed, a trial, or has a section that failed
decides nothing: bench-compare says so and bench-report leaves it out. The names of busy programs go to
the screen and to the log, not to the record.

Before the session the Linux machine of Docker drops its file cache, two runs of `kojast index` bring
the tree into the system's, two minutes of rest follow, and the script runs in the foreground. Only
builds made by -Build are taken, because only for them is it known what they were built from.

It takes its places by itself (tools/slot.ps1) unless it was started inside them: one for -Build, and
both for a session, so that nothing is built meanwhile. A session inside a build place is refused.

Exit codes:  0  measured, and whole
             1  measured, and a section failed; the record says which
             2  refused, and nothing measured: busy, on battery, a log or record of this name is there,
                a build that is not known, wrong arguments, no place in time, under 10 GB free

  -Scenario     code, whole-drive (nothing is changed on the disk), linux (the corpus, in the
                container), linux-few-watches (only what the engine does with 10,000 watches allowed)
  -Everything   the running Everything 1.4 is asked in the same session
  -Bursts N     rounds with bursts and a loss of events, 2, 4, 6 or 8; as many begin with each build.
                A RUN THAT IS TO JUDGE NEEDS 6: bench-compare judges no ratio from fewer than 6 samples
                a side. 8 leaves room for a round that is set aside because the feed lost events.
                On a whole drive there are no bursts, and always 6 rounds
  -Cache unknown  no dropping, no warm-up and no rest: the cache is as it happens to be
  -RunId        in place of date-time-commit-scenario-system
  -Results      another folder than bench/results
#>
[CmdletBinding(DefaultParameterSetName = 'Measure')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Build')] [string]$Build,
    [Parameter(ParameterSetName = 'Build')] [ValidateSet('windows', 'linux', 'both')] [string]$System = 'both',

    [Parameter(Mandatory, ParameterSetName = 'Measure')]
    [ValidateSet('code', 'whole-drive', 'linux', 'linux-few-watches')] [string]$Scenario,
    [Parameter(Mandatory, ParameterSetName = 'Measure')] [string]$New,
    [Parameter(ParameterSetName = 'Measure')] [string]$Old,
    [Parameter(ParameterSetName = 'Measure')] [switch]$Everything,
    [Parameter(ParameterSetName = 'Measure')] [switch]$InUse,
    [Parameter(ParameterSetName = 'Measure')] [ValidateRange(0, 600)] [int]$Wait = 0,
    [Parameter(ParameterSetName = 'Measure')] [ValidateSet('warm', 'unknown')] [string]$Cache = 'warm',
    [Parameter(ParameterSetName = 'Measure')] [ValidateSet(2, 4, 6, 8)] [int]$Bursts = 2,
    [Parameter(ParameterSetName = 'Measure')] [ValidatePattern('^[a-z0-9-]+$')] [string]$RunId,
    [Parameter(ParameterSetName = 'Measure')] [string]$Root,
    [Parameter(ParameterSetName = 'Measure')] [string]$Scratch,
    [Parameter(ParameterSetName = 'Measure')] [string]$Results,
    [Parameter(ParameterSetName = 'Measure')] [int]$Rest = 120,
    [Parameter(ParameterSetName = 'Measure')] [int]$Burst = 20000,
    [Parameter(ParameterSetName = 'Measure')] [int]$Recovery = 20000,
    [Parameter(ParameterSetName = 'Measure')] [string]$Corpus = 'ifs-corpus'
)
$ErrorActionPreference = 'Stop'
# Whatever stops this script by itself has left no record.
trap { [Console]::Error.WriteLine("REFUSED: $_"); exit 2 }
$PSNativeCommandUseErrorActionPreference = $false
$repository = Split-Path $PSScriptRoot
$image = 'ifs-bench:tools'
if ($env:KOJAST_SLOT -ne 'session' -and -not ($Build -and $env:KOJAST_SLOT)) {
    $again = foreach ($one in $PSBoundParameters.GetEnumerator()) {
        if ($one.Value -isnot [switch]) { "-$($one.Key)"; "$($one.Value)" } elseif ($one.Value) { "-$($one.Key)" }
    }
    & ([Environment]::ProcessPath) -NoProfile -File "$PSScriptRoot/slot.ps1" @(if (-not $Build) { '-Session' }) -- ([Environment]::ProcessPath) -NoProfile -File $PSCommandPath @again
    exit $LASTEXITCODE
}

function Stop-Refused([string]$why) {
    [Console]::Error.WriteLine("REFUSED: $why")
    exit 2
}

function Get-Commit([string]$name) {
    $commit = git -C $repository rev-parse --verify --quiet --short=7 "$name^{commit}"
    if ($LASTEXITCODE) { Stop-Refused "$name is no commit" }
    $commit
}

# A build and what is known of it, in a file beside it.
function New-Build([string]$commit, [string]$system) {
    $folder = Join-Path $repository "target/baseline/$commit"
    $name = $system -eq 'windows' ? 'kojast.exe' : 'kojast'
    $program = Join-Path $folder $name
    if (Test-Path "$program.json") { "$program is there already"; return }
    $source = Join-Path $folder 'source'
    # A new folder for what Cargo makes. In one shared by two commits it can take the older commit, whose
    # files bear an older time, for what it has built already, and give the other's program.
    $built = Join-Path $folder 'build'
    foreach ($left in $source, $built) { if (Test-Path $left) { Remove-Item -Recurse -Force $left } }
    $null = New-Item -ItemType Directory -Force $source
    git -C $repository archive --output "$folder/source.tar" $commit
    if ($LASTEXITCODE) { Stop-Refused "git archive ended with $LASTEXITCODE" }
    & "$env:SystemRoot\System32\tar.exe" -xf "$folder/source.tar" -C $source
    if ($LASTEXITCODE) { Stop-Refused "tar ended with $LASTEXITCODE" }
    Remove-Item "$folder/source.tar"
    if ($system -eq 'windows') {
        Push-Location $source # its own toolchain file and settings count
        try {
            cargo build --locked --release -p kojast --target-dir $built | Out-Host
            $code = $LASTEXITCODE
            $rustc = rustc --version
        } finally { Pop-Location }
        if ($code) { Stop-Refused "the build of $commit ended with $code" }
        Copy-Item "$built/release/kojast.exe" $program
        Remove-Item -Recurse -Force $built
    } else {
        $user = '/build/kojast-user'
        $target = "$user/baseline-$commit"
        $command = "install -d -o 1000 -g 1000 $user && rm -rf $target && cd /src && exec setpriv --reuid 1000 --regid 1000 " +
            "--clear-groups env HOME=$user CARGO_HOME=$user/cargo RUSTUP_HOME=$user/rustup " +
            "CARGO_TARGET_DIR=$target bash -c 'cargo build --locked --release -p kojast >&2 && " +
            "cp $target/release/kojast /out/kojast && rm -rf $target && rustc --version'"
        $rustc = docker run --rm -v "${source}:/src:ro" -v "${folder}:/out" -v ifs-build:/build $image bash -c $command
        if ($LASTEXITCODE) { Stop-Refused "the build of $commit in the container ended with $LASTEXITCODE" }
    }
    Remove-Item -Recurse -Force $source
    [ordered]@{ commit = $commit; rustc = "$rustc" -replace '^rustc '; bytes = (Get-Item $program).Length
        sha256 = (Get-FileHash $program).Hash.ToLower() } | ConvertTo-Json | Set-Content "$program.json"
    "$program is built"
}

# What is known of a build, if it is still the file that was built.
function Read-Build([string]$program, [bool]$inContainer) {
    if (-not (Test-Path -PathType Leaf $program)) { Stop-Refused "there is no $program" }
    if (-not (Test-Path "$program.json")) {
        Stop-Refused "nobody knows what $program was built from: use pwsh tools/measure.ps1 -Build COMMIT"
    }
    if ($inContainer -eq $program.EndsWith('.exe')) { Stop-Refused "$program is a build for the other system" }
    $facts = Get-Content -Raw "$program.json" | ConvertFrom-Json
    if ((Get-FileHash $program).Hash -ne $facts.sha256) { Stop-Refused "$program is not the file that was built" }
    $facts
}

# Processor time by process, also of those that Get-Process may not look into, and of the processors as a whole.
function Get-ProcessorTime {
    $times = @{}
    foreach ($process in Get-CimInstance Win32_PerfRawData_PerfProc_Process) {
        if ($process.Name -notin '_Total', 'Idle') {
            $times[$process.IDProcess] = @(($process.Name -replace '#\d+$'), $process.PercentProcessorTime)
        }
    }
    $processors = @(Get-CimInstance Win32_PerfRawData_PerfOS_Processor | Where-Object Name -ne '_Total')
    $still = $processors | ForEach-Object { $_.PercentIdleTime + $_.PercentInterruptTime + $_.PercentDPCTime } |
        Measure-Object -Sum
    # In units of 100 ns, of one processor.
    @{ byProcess = $times; still = $still.Sum
        whole = ($processors | Measure-Object -Sum Timestamp_Sys100NS).Sum }
}

function Get-BusyProgram([int]$seconds = 10) {
    $before = Get-ProcessorTime
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $seconds
    $after = Get-ProcessorTime
    $elapsed = $clock.Elapsed.TotalSeconds * 1e7
    $used = @{}
    $known = 0
    foreach ($id in $after.byProcess.Keys) {
        $name, $time = $after.byProcess[$id]
        # One that started meanwhile, or took over the id of another, counts from nought.
        $was = $before.byProcess[$id]
        if ($was -and $was[0] -eq $name) { $time -= $was[1] }
        $known += $time
        if ($id -ne $PID) { $used[$name] += $time / $elapsed }
    }
    # A build is many short programs: what the processors did and no program that is still there accounts for.
    $worked = ($after.whole - $before.whole) - ($after.still - $before.still)
    $gone = ($worked - $known) / $elapsed
    Write-Verbose ('unaccounted for: {0:N2} of a processor' -f $gone)
    $used.GetEnumerator() | Where-Object Value -gt 0.1 | Sort-Object Value -Descending |
        ForEach-Object { '{0} {1:P0} of a processor' -f $_.Key, $_.Value }
    if ($gone -gt 0.5) { 'programs that came and went {0:P0} of a processor' -f $gone }
}

# Why this is no moment to measure; nothing if it is one.
function Get-Disturbance {
    if ([Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus -ne 'Online') { 'the machine is on battery' }
    Get-BusyProgram
}

# A full drive once took Docker's data disk with it (X33).
$free = (Get-Item -LiteralPath $repository).PSDrive.Free
if ($free -lt 10GB) { Stop-Refused "only $([math]::Round($free / 1GB, 1)) GB free on the drive of the repository; it wants 10 (X33)" }

if ($Build) {
    $commit = Get-Commit $Build
    foreach ($one in 'windows', 'linux') { if ($System -in $one, 'both') { New-Build $commit $one } }
    exit 0
}

$inContainer = $Scenario -like 'linux*'
$systemName = $inContainer ? 'linux' : 'windows'
if ($inContainer -and $Everything) { Stop-Refused 'Everything does not run on Linux' }
if ($Scenario -eq 'linux-few-watches' -and $Old) { Stop-Refused 'linux-few-watches takes one build, -New' }
$builds = [ordered]@{}
if ($Old) { $builds.old = Read-Build $Old $inContainer; $Old = (Resolve-Path $Old).Path }
$builds.new = Read-Build $New $inContainer
if ($Old -and $builds.old.commit -ne $builds.new.commit -and $builds.old.sha256 -eq $builds.new.sha256) {
    Stop-Refused "$($builds.old.commit) and $($builds.new.commit) are one and the same file, so one of the two is not what it says"
}
$New = (Resolve-Path $New).Path
if (-not $Results) { $Results = Join-Path $repository 'bench/results' }
$null = New-Item -ItemType Directory -Force "$Results/raw"
$Results = (Resolve-Path $Results).Path
if (-not $RunId) { $RunId = "$(Get-Date -Format 'yyyy-MM-dd-HHmm')-$($builds.new.commit)-$Scenario-$systemName" }
foreach ($kind in 'log', 'json') {
    if (Test-Path "$Results/raw/$RunId.$kind") { Stop-Refused "$RunId.$kind is there already; nothing is overwritten" }
}
if ($inContainer) {
    $null = docker volume inspect $Corpus
    if ($LASTEXITCODE) { Stop-Refused "Docker has no volume $Corpus" }
}

Add-Type -AssemblyName System.Windows.Forms
$waited = [Diagnostics.Stopwatch]::StartNew()
while ($true) {
    $why = @(Get-Disturbance)
    if (-not $why) { break }
    $why = $why -join ', '
    if ($InUse) { "not quiet, and measured all the same: $why"; break }
    if ($waited.Elapsed.TotalMinutes -ge $Wait) {
        if (-not $Wait) { Stop-Refused "the machine is busy: $why; -Wait waits, -InUse measures and marks the record" }
        "not quiet after $Wait minutes, so measured with the record marked as in use: $why"
        $InUse = $true
        break
    }
    "waiting for a quiet machine, $([int]$waited.Elapsed.TotalMinutes) of $Wait minutes: $why"
    Start-Sleep -Seconds 50 # and ten for the sample
}

if (-not $inContainer) {
    $usualRoot = $Scenario -eq 'code' ? 'C:\Code' : 'C:\'
    if (-not $Root) { $Root = $usualRoot }
}
$isTrial = ($Root -and $Root -ne $usualRoot) -or $Scratch -or $Burst -ne 20000 -or $Recovery -ne 20000 -or
    $Rest -ne 120 -or $Corpus -ne 'ifs-corpus' -or $Cache -ne 'warm'
$windows = Get-CimInstance Win32_OperatingSystem
$processor = @(Get-CimInstance Win32_Processor)
$status = git -C $repository status --porcelain -- bench tools ':!bench/results' ':!bench/RESULTS.md' ':!bench/targets.toml'
$principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
$run = [ordered]@{
    run            = $RunId
    commit         = $builds.new.commit
    scripts_commit = Get-Commit 'HEAD'
    dirty          = [bool]$status
    rustc          = $builds.new.rustc
    scenario       = $Scenario
    power          = [Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus -eq 'Online' ? 'mains' : 'battery'
    elevated       = $principal.IsInRole('Administrators')
    free_memory    = $windows.FreePhysicalMemory * 1024
    machine        = [ordered]@{ processor = $processor[0].Name.Trim()
        logical_processors = [int]($processor | Measure-Object -Sum NumberOfLogicalProcessors).Sum
        memory = $windows.TotalVisibleMemorySize * 1024 }
    cache          = $Cache
    in_use         = [bool]$InUse
    trial          = [bool]$isTrial
    subjects       = $builds
}
if ($inContainer) {
    $run.tree = "the volume $Corpus"
    $run.image = docker image inspect --format '{{.Id}}' $image
}

if ($Cache -eq 'warm') {
    # After a build in the container this holds some gigabytes. Only if it runs: asking would start it.
    if (((wsl --list --running --quiet) -replace "`0") -contains 'docker-desktop') {
        wsl -d docker-desktop sh -c 'sync; echo 3 > /proc/sys/vm/drop_caches; echo 1 > /proc/sys/vm/compact_memory'
        if ($LASTEXITCODE) { Stop-Refused "Docker's machine did not drop its file cache" }
    }
} else { $Rest = -1 }

# The script writes here. What it wrote is moved to where it stays when the machine was looked at once more.
$staged = Join-Path $repository "target/measure/results-$PID"
$null = New-Item -ItemType Directory -Force "$staged/raw"

$env:KOJAST_RUN = $run | ConvertTo-Json -Compress -Depth 5
$arguments = @('--rest', $Rest, '--burst', $Burst, '--recovery', $Recovery,
    '--bursts', ($Scenario -eq 'whole-drive' ? 0 : $Bursts))
Push-Location $repository
try {
    if ($inContainer) {
        $mounts = @('-v', "${repository}:/src:ro", '-v', "${staged}:/results", '-v', "${Corpus}:/watched/corpus:ro",
            '-v', '/watched/burst', '-v', "${New}:/builds/new:ro")
        $arguments += @('--root', '/watched', '--results', '/results', '--scratch', '/watched/burst/bench',
            '--temporary', '/tmp', '--new', '/tmp/new/kojast')
        if ($Old) {
            $mounts += @('-v', "${Old}:/builds/old:ro")
            $arguments += @('--old', '/tmp/old/kojast')
        }
        $prefix = ''
        if ($Scenario -eq 'linux-few-watches') {
            $mounts += @('--security-opt', 'seccomp=unconfined', '--security-opt', 'systempaths=unconfined')
            $prefix = 'unshare --user --map-root-user '
            $arguments += @('--low-limit', 10000)
        }
        # The builds are copied to the container's own disk: starting one from Windows' takes longer.
        # The runtime folder is where an engine that serves makes its socket.
        $command = 'install -d -o 1000 -g 1000 /watched/burst && ' +
            'install -d -o 1000 -g 1000 -m 700 /tmp/runtime && for b in /builds/*; do ' +
            'install -D -m 755 $b /tmp/$(basename $b)/kojast; done && cd /src && ' +
            'exec setpriv --reuid 1000 --regid 1000 --clear-groups env HOME=/tmp XDG_RUNTIME_DIR=/tmp/runtime ' +
            'PYTHONDONTWRITEBYTECODE=1 ' +
            "${prefix}python3 bench/linux/kojast_engine.py $arguments"
        docker run --rm -e KOJAST_RUN @mounts $image bash -c $command
    } else {
        if (-not $Scratch) { $Scratch = Join-Path $repository 'target/measure' }
        $temporary = Join-Path $repository 'target/measure'
        $null = New-Item -ItemType Directory -Force $temporary
        $arguments += @('--root', $Root, '--results', $staged, '--scratch', $Scratch, '--temporary', $temporary,
            '--new', $New) + @(if ($Old) { '--old', $Old }) + @(if ($Everything) { '--everything' })
        python bench/windows/kojast_vs_everything.py @arguments
    }
    $code = $LASTEXITCODE
} finally {
    Pop-Location
    $env:KOJAST_RUN = $null
}

$record, $log = "$staged/raw/$RunId.json", "$staged/raw/$RunId.log"
if (-not (Test-Path $record)) { Stop-Refused 'the script left no record' }
Start-Sleep -Seconds 15 # for what the session itself set going
$why = @(Get-Disturbance)
$text = [IO.File]::ReadAllText($record)
$open = '"disturbed": null'
if (($text -split $open, 0, 'SimpleMatch').Count -ne 2) { Stop-Refused "the record in $staged has no open mark" }
[IO.File]::WriteAllText($record, $text.Replace($open, """disturbed"": $(($why.Count -gt 0).ToString().ToLower())"))
$said = 'after the session: ' + ($why ? "DISTURBED, $($why -join ', ')" : 'the machine is quiet')
[IO.File]::AppendAllText($log, "$said`n")
# Move is an error if the file is there.
foreach ($file in $log, $record) { [IO.File]::Move($file, "$Results/raw/$(Split-Path -Leaf $file)") }
$done = $text | ConvertFrom-Json -DateKind String
$line = [ordered]@{ run = $done.run; started = $done.started; commit = $done.commit; scenario = $done.scenario
    system = $done.system; record = "raw/$RunId.json" } | ConvertTo-Json -Compress
[IO.File]::AppendAllText("$Results/index.jsonl", "$line`n")
Remove-Item -Recurse $staged
$said
"record: $RunId"
exit $code
