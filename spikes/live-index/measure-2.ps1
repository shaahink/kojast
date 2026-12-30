<#
The second experiment (W24a), all of it: every measurement of its six points for one
system, one tree or all, one JSON record for each part in bench/results/raw/.

  pwsh spikes/live-index/measure-2.ps1 -System windows|linux
      [-Tree code|whole-drive|corpus|ten-million|non-latin | -All] [-Part <name>...] [-Again] [-Trial]

  -Part   only these: fill, questions, changes-memory, changes-questions, threads, listed-again
  -Again  records the scan anew and makes the files made from it anew
  -Trial  the same on a small made-up tree; the records stay under target/, marked as trials

The files a scan is replayed from hold names of the disk. They stay under
spikes/live-index/target/ (Windows) and in the build volume (Linux).
Nothing else may run on the machine meanwhile. A record is never written over.
#>
param(
    [Parameter(Mandatory)] [ValidateSet('windows', 'linux')] [string]$System,
    [ValidateSet('code', 'whole-drive', 'corpus', 'ten-million', 'non-latin')] [string]$Tree,
    [switch]$All,
    [ValidateSet('fill', 'questions', 'changes-memory', 'changes-questions', 'threads', 'listed-again')] [string[]]$Part,
    [switch]$Again,
    [switch]$Trial
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$spike = $PSScriptRoot
$repository = Split-Path (Split-Path $spike)

$real = if ($System -eq 'windows') { [ordered]@{ code = 'C:\Code'; 'whole-drive' = 'C:\' } } else { [ordered]@{ corpus = '/corpus' } }
$known = @($real.Keys) + 'non-latin', 'ten-million'
if ($All -eq [bool]$Tree) { throw 'Say either -Tree or -All.' }
$trees = @(if ($All) { $known } else { $Tree })
foreach ($one in $trees) { if ($one -notin $known) { throw "There is no tree $one on $System." } }
# What the made-up trees are made from.
$sources = @{ 'non-latin' = @($real.Keys)[0]; 'ten-million' = @($real.Keys)[-1] }

$commit = git -C $repository rev-parse --short=7 HEAD
$isDirty = [bool](git -C $repository status --porcelain -- spikes/live-index crates)
if ($isDirty -and -not $Trial) { throw 'There are changes that are not committed; a record could not say what it measured.' }

# Paths as the program sees them; $records as this script sees them.
$records = if ($Trial) { "$spike\target\w24a\trial\records" } else { "$repository\bench\results\raw" }
$null = New-Item -ItemType Directory -Force $records
$leaf = if ($Trial) { 'w24a/trial' } else { 'w24a' }
if ($System -eq 'windows') {
    $work = "$spike\target\w24a" + $(if ($Trial) { '\trial' })
    $program = "$spike\target\release\live-index-spike.exe"
}
else {
    $user = '/build/kojast-user'
    $work = "$user/target-w24a/work/$leaf"
    $program = "$user/target-w24a/release/live-index-spike"
}

# Runs one command where the system is. In the container as an ordinary user, as the gate.
function Invoke-There([string[]]$command, [string]$facts = '') {
    if ($System -eq 'windows') {
        $env:FACTS = $facts
        & $command[0] $command[1..($command.Count - 1)]
    }
    else {
        $env:FACTS = $facts
        # The command goes in as arguments, so that nothing in it is read by the shell.
        docker run --rm -e FACTS -v "${repository}:/src:ro" -v "${records}:/records" -v ifs-build:/build `
            -v ifs-corpus:/corpus:ro ifs-bench:tools bash -c `
            'install -d -o 1000 -g 1000 "$0" "$0/target-w24a" && exec setpriv --reuid 1000 --regid 1000 --clear-groups env HOME="$0" CARGO_HOME="$0/cargo" RUSTUP_HOME="$0/rustup" CARGO_TARGET_DIR="$0/target-w24a" "$@"' `
            $user @command
    }
    if ($LASTEXITCODE -ne 0) { throw "exit code $LASTEXITCODE of: $($command[1..3])" }
}

function Test-There([string]$file) {
    if ($System -eq 'windows') { return Test-Path $file }
    docker run --rm -v ifs-build:/build:ro ifs-bench:tools test -e $file
    $LASTEXITCODE -eq 0
}

function Get-FreeMemory {
    if ($System -eq 'windows') { return [long](Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory * 1024 }
    $line = docker run --rm ifs-bench:tools grep MemAvailable /proc/meminfo
    [long]($line -replace '\D') * 1024
}

$times = [System.Collections.Generic.List[string]]::new()
function Measure-Step([string]$name, [scriptblock]$do) {
    "== $name"
    $watch = [Diagnostics.Stopwatch]::StartNew()
    & $do
    $times.Add(('{0,8:n1} s  {1}' -f $watch.Elapsed.TotalSeconds, $name))
    "   took $([math]::Round($watch.Elapsed.TotalSeconds, 1)) s"
}

$manifest = if ($System -eq 'windows') { "$spike\Cargo.toml" } else { '/src/spikes/live-index/Cargo.toml' }
$toolchain = (Select-String -Path "$repository\rust-toolchain.toml" -Pattern 'channel = "(.+)"').Matches[0].Groups[1].Value
Measure-Step 'build' {
    # From the repository, so that its pinned compiler is taken.
    Push-Location $repository
    try { Invoke-There @('cargo', "+$toolchain", 'build', '--release', '--locked', '--manifest-path', $manifest) } finally { Pop-Location }
}
$rustc = if ($System -eq 'windows') { rustc "+$toolchain" --version } else { Invoke-There @('rustc', "+$toolchain", '--version') }

function Get-Facts([string]$one, [string]$name) {
    Add-Type -AssemblyName System.Windows.Forms
    $power = [System.Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus
    $admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    $load = (1..3 | ForEach-Object { (Get-CimInstance Win32_Processor).LoadPercentage; Start-Sleep -Milliseconds 500 } | Measure-Object -Average).Average
    $facts = [ordered]@{
        run = $name; commit = $commit; scripts_commit = $commit; dirty = $isDirty
        rustc = "$rustc" -replace '^rustc '; scenario = $one
        power = if ($power -eq 'Online') { 'mains' } else { 'battery' }
        elevated = $admin; free_memory = Get-FreeMemory; cache = 'not used: the index is in memory'
        # What else keeps the processors busy, just before the part.
        in_use = $load -gt 15; load_before = [int]$load; system = $System
        tree = if ($Trial) { "made up, small ($one)" } elseif ($real.Contains($one)) { $real[$one] } else { "made up ($one)" }
        script = 'spikes/live-index/measure-2.ps1'
    }
    if ($System -eq 'linux') { $facts.image = 'ifs-bench:tools' }
    if ($Trial) { $facts.trial = $true }
    ($facts | ConvertTo-Json -Compress).Trim('{', '}')
}

$separator = if ($System -eq 'windows') { '\' } else { '/' }
function Get-Work([string]$one) { "$work$separator$one" }

function New-Folder([string]$folder) {
    if ($System -eq 'windows') { $null = New-Item -ItemType Directory -Force $folder } else { Invoke-There @('mkdir', '-p', $folder) }
}

# A scan of a real tree, or in a trial of a small one made here.
function Initialize-Scan([string]$one) {
    $folder = Get-Work $one
    $scan = "$folder${separator}scan"
    if ((Test-There $scan) -and -not $Again) { "   the scan of $one is there"; return }
    New-Folder $folder
    $root = $real[$one]
    if ($Trial) {
        $root = "$folder${separator}tree"
        if (-not (Test-There $root)) { Invoke-There @($program, 'make-tree', $root, '4000') }
    }
    Measure-Step "$one, scan" { Invoke-There @($program, 'record', $root, $scan) }
}

function Initialize-Tree([string]$one) {
    $folder = Get-Work $one
    $changes = if ($Trial) { '500' } else { '100000' }
    if ($real.Contains($one)) {
        Initialize-Scan $one
        if (-not (Test-There "$folder${separator}changes") -or $Again) {
            Measure-Step "$one, sorted file and two million changes" { Invoke-There @($program, 'prepare', $folder, '20', $changes) }
        }
        return
    }
    if ((Test-There "$folder${separator}sorted") -and -not $Again) { return }
    $source = $sources[$one]
    if (-not (Test-There "$(Get-Work $source)${separator}scan")) { Initialize-Scan $source }
    New-Folder $folder
    $what = if ($one -eq 'non-latin') { 'non-latin' } else { 'many' }
    $entries = if ($one -eq 'non-latin') { '0' } elseif ($Trial) { '20000' } else { '10000000' }
    Measure-Step "$one, made up" {
        Invoke-There @($program, 'make-up', $what, "$(Get-Work $source)${separator}scan", "$folder${separator}scan", $entries)
        Invoke-There @($program, 'prepare', $folder, '0', '0')
    }
}

$parts = @{
    real          = 'fill', 'questions', 'changes-memory', 'changes-questions', 'threads', 'listed-again'
    'non-latin'   = 'fill', 'questions'
    'ten-million' = 'fill', 'questions', 'threads'
}
# At ten million the map takes a second or more for a question and 2.6 GB.
$told = @{
    'non-latin'   = @('non_latin=1')
    'ten-million' = @('repeats=1', 'few=1', 'map_every=20')
}
# The most memory a part needs, with what must stay free beside it.
$needed = @{ 'ten-million' = 5.5e9; 'whole-drive' = 4e9 }

foreach ($one in $trees) {
    if (-not $Trial -and $needed[$one] -and (Get-FreeMemory) -lt $needed[$one]) {
        throw "$one needs $($needed[$one] / 1e9) GB of free memory; there are $([math]::Round((Get-FreeMemory) / 1e9, 1))."
    }
    Initialize-Tree $one
    $mine = if ($real.Contains($one)) { $parts.real } else { $parts[$one] }
    foreach ($what in $mine) {
        if ($Part -and $what -notin $Part) { continue }
        $name = "$(Get-Date -Format 'yyyy-MM-dd-HHmmss')-$commit-prototype-$what-$one-$System"
        if (Test-Path "$records\$name.json") { throw "$name.json is there already." }
        $record = if ($System -eq 'windows') { "$records\$name.json" } else { "/records/$name.json" }
        $more = @($told[$one] | Where-Object { $_ })
        if ($Trial -and $what -like 'changes-*') { $more += 'changes=500' }
        if ($Trial -and $what -eq 'threads') { $more += 'samples=104' }
        $facts = Get-Facts $one $name
        Measure-Step "$one, $what" { Invoke-There (@($program, 'part', $what, (Get-Work $one), $record) + $more) $facts }
    }
}
''
'TIMES'
$times
"Records in $records"
