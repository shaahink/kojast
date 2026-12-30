<#
Measures Kojast: one command for one scenario, which ends with a log, a record beside it, and one
line in bench/results/index.jsonl. Nothing that exists is overwritten.

1. Build what is to be measured, each commit once, from its own sources and not from this folder:

     pwsh tools/measure.ps1 -Build 7c4512b            # target/baseline/7c4512b/kojast.exe and kojast (Linux)
     pwsh tools/measure.ps1 -Build HEAD [-System windows|linux|both]

2. Measure, with nothing else running (a tree of 5,500 entries took 4 minutes, so expect more):

     $b = 'target/baseline/7c4512b'
     pwsh tools/measure.ps1 -Scenario code -Everything -Old $b/kojast.exe -New $b/kojast.exe
     pwsh tools/measure.ps1 -Scenario whole-drive -Everything -Old $b/kojast.exe -New $b/kojast.exe
     pwsh tools/measure.ps1 -Scenario linux -Old $b/kojast -New $b/kojast

3. Judge and report:

     cargo xtask bench-compare RUN        # the old and the new build of one session
     cargo xtask bench-compare OLD NEW    # the new builds of two sessions
     cargo xtask bench-report             # bench/RESULTS.md

It refuses on battery, and when another program takes more than a tenth of a processor in a sample of
ten seconds. -InUse goes on all the same and marks the record: such a record decides no gate and is
left out of the report. The names of busy programs go to the screen and to the log, not to the record.
Then the Linux machine of Docker drops its file cache, two runs of `kojast index` bring the tree into
the system's, two minutes of rest follow, and the script runs in the foreground.

Only builds made by -Build are taken, because only for them is it known what they were built from.

  -Scenario     code, whole-drive (nothing is changed on the disk), linux (the corpus, in the
                container), linux-few-watches (only what the engine does with 10,000 watches allowed)
  -Everything   the running Everything 1.4 is asked in the same session
  -Bursts N     rounds with bursts and a loss of events, 1 to 3; there are three rounds
  -Cache unknown  no dropping, no warm-up and no rest: the cache is as it happens to be
  -RunId        in place of date-time-commit-scenario-system
  For trying out: -Root, -Scratch, -Results, -Rest, -Burst, -Recovery, -Corpus.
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
    [Parameter(ParameterSetName = 'Measure')] [ValidateSet('warm', 'unknown')] [string]$Cache = 'warm',
    [Parameter(ParameterSetName = 'Measure')] [ValidateRange(1, 3)] [int]$Bursts = 1,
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
$PSNativeCommandUseErrorActionPreference = $false
$repository = Split-Path $PSScriptRoot
$image = 'ifs-bench:tools'

function Stop-Refused([string]$why) {
    [Console]::Error.WriteLine("REFUSED: $why")
    exit 1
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
    if (Test-Path $source) { Remove-Item -Recurse -Force $source }
    $null = New-Item -ItemType Directory -Force $source
    git -C $repository archive --output "$folder/source.tar" $commit
    if ($LASTEXITCODE) { Stop-Refused "git archive ended with $LASTEXITCODE" }
    & "$env:SystemRoot\System32\tar.exe" -xf "$folder/source.tar" -C $source
    if ($LASTEXITCODE) { Stop-Refused "tar ended with $LASTEXITCODE" }
    Remove-Item "$folder/source.tar"
    if ($system -eq 'windows') {
        Push-Location $source # its own toolchain file and settings count
        try {
            cargo build --locked --release -p kojast --target-dir "$repository/target/baseline/build" | Out-Host
            $code = $LASTEXITCODE
            $rustc = rustc --version
        } finally { Pop-Location }
        if ($code) { Stop-Refused "the build of $commit ended with $code" }
        Copy-Item "$repository/target/baseline/build/release/kojast.exe" $program
    } else {
        $user = '/build/kojast-user'
        $command = "install -d -o 1000 -g 1000 $user && cd /src && exec setpriv --reuid 1000 --regid 1000 " +
            "--clear-groups env HOME=$user CARGO_HOME=$user/cargo RUSTUP_HOME=$user/rustup " +
            "CARGO_TARGET_DIR=$user/baseline bash -c 'cargo build --locked --release -p kojast >&2 && " +
            "cp $user/baseline/release/kojast /out/kojast && rustc --version'"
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

# Processor time by program, for all processes, also those that Get-Process may not look into.
function Get-ProcessorTime {
    $times = @{}
    foreach ($process in Get-CimInstance Win32_PerfRawData_PerfProc_Process) {
        if ($process.Name -notin '_Total', 'Idle' -and $process.IDProcess -ne $PID) {
            $times[$process.IDProcess] = @(($process.Name -replace '#\d+$'), $process.PercentProcessorTime)
        }
    }
    $times
}

function Get-BusyProgram([int]$seconds = 10) {
    $before = Get-ProcessorTime
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $seconds
    $after = Get-ProcessorTime
    $elapsed = $clock.Elapsed.TotalSeconds
    $used = @{}
    foreach ($id in $after.Keys) {
        $name, $time = $after[$id]
        # One that started meanwhile, or took over the id of another, counts from nought.
        if ($before.ContainsKey($id) -and $before[$id][0] -eq $name) { $time -= $before[$id][1] }
        $used[$name] += $time / 1e7 / $elapsed
    }
    $used.GetEnumerator() | Where-Object Value -gt 0.1 | Sort-Object Value -Descending |
        ForEach-Object { '{0} {1:P0} of a processor' -f $_.Key, $_.Value }
}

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
$onMains = [Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus -eq 'Online'
if (-not $onMains -and -not $InUse) { Stop-Refused 'the machine is on battery; -InUse measures and marks the record' }
$busy = @(Get-BusyProgram)
if ($busy) {
    if (-not $InUse) {
        Stop-Refused "the machine is busy: $($busy -join ', '); -InUse measures and marks the record"
    }
    "busy, and measured all the same: $($busy -join ', ')"
}

$status = git -C $repository status --porcelain -- bench tools ':!bench/results' ':!bench/RESULTS.md' ':!bench/targets.toml'
$principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
$run = [ordered]@{
    run            = $RunId
    commit         = $builds.new.commit
    scripts_commit = Get-Commit 'HEAD'
    dirty          = [bool]$status
    rustc          = $builds.new.rustc
    scenario       = $Scenario
    power          = $onMains ? 'mains' : 'battery'
    elevated       = $principal.IsInRole('Administrators')
    free_memory    = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory * 1024
    cache          = $Cache
    in_use         = [bool]$InUse
    subjects       = $builds
}
if ($inContainer) { $run.image = docker image inspect --format '{{.Id}}' $image }

if ($Cache -eq 'warm') {
    # After a build in the container this holds some gigabytes. Only if it runs: asking would start it.
    if (((wsl --list --running --quiet) -replace "`0") -contains 'docker-desktop') {
        wsl -d docker-desktop sh -c 'sync; echo 3 > /proc/sys/vm/drop_caches; echo 1 > /proc/sys/vm/compact_memory'
        if ($LASTEXITCODE) { Stop-Refused "Docker's machine did not drop its file cache" }
    }
} else { $Rest = -1 }

$env:KOJAST_RUN = $run | ConvertTo-Json -Compress -Depth 5
$arguments = @('--rest', $Rest, '--burst', $Burst, '--recovery', $Recovery,
    '--bursts', ($Scenario -eq 'whole-drive' ? 0 : $Bursts))
Push-Location $repository
try {
    if ($inContainer) {
        $mounts = @('-v', "${repository}:/src:ro", '-v', "${Results}:/results", '-v', "${Corpus}:/watched/corpus:ro",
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
        if (-not $Root) { $Root = $Scenario -eq 'code' ? 'C:\Code' : 'C:\' }
        if (-not $Scratch) { $Scratch = Join-Path $repository 'target/measure' }
        $temporary = Join-Path $repository 'target/measure'
        $null = New-Item -ItemType Directory -Force $temporary
        $arguments += @('--root', $Root, '--results', $Results, '--scratch', $Scratch, '--temporary', $temporary,
            '--new', $New) + @(if ($Old) { '--old', $Old }) + @(if ($Everything) { '--everything' })
        python bench/windows/kojast_vs_everything.py @arguments
    }
    exit $LASTEXITCODE
} finally {
    Pop-Location
    $env:KOJAST_RUN = $null
}
