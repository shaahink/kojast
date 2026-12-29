<#
Times `kojast index` on a whole drive, several runs one after another, without admin.
Read-only towards the disk, apart from the index file in the temp folder (deleted after
each run) and the two outputs:

  -Private  everything the program printed, with the path of every refused folder.
            It shows what is on this machine: keep it out of the repository.
  -Report   the same runs with the paths reduced to counts, fit to be published.

  cargo build --locked --release -p kojast
  pwsh -File bench/windows/plain_walk.ps1 -Private private/w6a -Report bench/results/raw/NAME.log
#>
param(
    [Parameter(Mandatory)] [string]$Private,
    [Parameter(Mandatory)] [string]$Report,
    [string]$Root = 'C:\',
    [int]$Runs = 5,
    [int]$TimeoutSeconds = 900
)
$ErrorActionPreference = 'Stop'
$repo = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$exe = Join-Path $repo 'target\release\kojast.exe'
New-Item -ItemType Directory -Force $Private, (Split-Path $Report) | Out-Null
$lines = [Collections.Generic.List[string]]::new()
function Say([string]$text) { $lines.Add($text); Write-Host $text }
function Seconds($value) { ([double]$value).ToString('F1', [cultureinfo]::InvariantCulture) }

# Folders that every Windows machine may have. Any other name could tell something about the owner.
$standard = '$Recycle.Bin', '$WinREAgent', 'Config.Msi', 'Documents and Settings', 'inetpub', 'PerfLogs',
    'Program Files', 'Program Files (x86)', 'ProgramData', 'Recovery', 'System Volume Information', 'Users', 'Windows'

# Counts the "  refused: PATH: ERROR" lines (or the "failed" ones) per top-level folder and per error.
function Get-Reduced([string[]]$printed, [string]$what) {
    $prefix = "  ${what}: "
    $problems = @($printed | Where-Object { $_.StartsWith($prefix) } | ForEach-Object { $_.Substring($prefix.Length) })
    $folders = $problems | ForEach-Object {
        $top = ($_.Trim('"').Substring($Root.Length) -split '\\|: ')[0]
        if ($top -in $standard) { "$Root$top" } else { 'other top-level names (withheld)' }
    }
    $errors = $problems | ForEach-Object { if ($_ -match ': ([^:\\]+ \(os error \d+\))$') { $Matches[1] } else { 'another error (text withheld)' } }
    foreach ($group in $folders | Group-Object | Sort-Object Count -Descending) { "  $what in $($group.Name): $($group.Count)" }
    foreach ($group in $errors | Group-Object | Sort-Object Count -Descending) { "  $what with `"$($group.Name)`": $($group.Count)" }
}

function Get-BusyProcesses {
    $before = @{}
    Get-Process | ForEach-Object { $before[$_.Id] = $_.CPU }
    Start-Sleep -Seconds 10
    Get-Process | Where-Object { $_.Id -ne $PID -and $before.ContainsKey($_.Id) } |
        Select-Object Name, @{ n = 'Used'; e = { $_.CPU - $before[$_.Id] } } |
        Sort-Object Used -Descending | Select-Object -First 5 |
        ForEach-Object { '{0} {1} s' -f $_.Name, (Seconds $_.Used) }
}

$os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$cpu = Get-CimInstance Win32_Processor
$volume = Get-Volume -DriveLetter $Root[0]
$disk = Get-Partition -DriveLetter $Root[0] | Get-Disk | Get-PhysicalDisk
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')
$defender = try { $s = Get-MpComputerStatus; "real-time protection $($s.RealTimeProtectionEnabled), mode $($s.AMRunningMode)" } catch { 'not readable without admin' }
$plan = (powercfg /getactivescheme) -join '' -replace '^.*\((.*)\).*$', '$1'
Add-Type -AssemblyName System.Windows.Forms
$power = [Windows.Forms.SystemInformation]::PowerStatus

Say "Plain walk of $Root with kojast, $Runs runs"
Say ''
Say 'HOW THIS FILE WAS REDUCED'
Say 'Written by bench/windows/plain_walk.ps1. The program also prints the full path of every folder'
Say 'it was refused and every entry that failed. Here those lines are replaced by counts per top-level'
Say 'folder and per error (function Get-Reduced), top-level names that are not standard on Windows are'
Say 'withheld, and the temp folder is written %TEMP%. Every other line is as printed. The full output'
Say 'is kept privately on the machine where it was measured.'
Say ''
Say 'MACHINE'
Say "started         $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz')"
Say "windows         build $($os.CurrentBuild).$($os.UBR) ($($os.DisplayVersion))"
Say "cpu             $($cpu.Name.Trim()), $($cpu.NumberOfCores) cores, $($cpu.NumberOfLogicalProcessors) threads"
Say "ram             $(Seconds ((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)) GiB"
Say "drive           $($disk.FriendlyName), $($disk.BusType) $($disk.MediaType), $($volume.FileSystemType), $(Seconds ($volume.Size / 1GB)) GiB, $(Seconds ($volume.SizeRemaining / 1GB)) GiB free"
Say "power           mains $($power.PowerLineStatus), plan `"$plan`""
Say "defender        $defender"
Say "elevated        $admin"
Say "up since        $((Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToString('yyyy-MM-dd HH:mm'))"
Say "kojast          commit $(git -C $repo rev-parse HEAD), cargo build --locked --release -p kojast"
Say "changed sources $(@(git -C $repo status --porcelain -- crates Cargo.toml Cargo.lock).Count) files"
Say "toolchain       $(Push-Location $repo; rustc --version; Pop-Location)"
Say "file cache      state unknown before run 1; it cannot be dropped without admin, so no run is called cold"
Say "busiest         in the 10 s before run 1, processor time: $((Get-BusyProcesses) -join ', ')"

$results = foreach ($run in 1..$Runs) {
    # A new name each time: NTFS gives a file that takes a just-deleted name the old creation time.
    $index = Join-Path $env:TEMP "kojast-w6a-$run-$([guid]::NewGuid().ToString('N')).kojast-index"
    $out = Join-Path $Private "run-$run.stdout.txt"
    $err = Join-Path $Private "run-$run.stderr.txt"
    $free = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB
    Say ''
    Say "RUN $run"
    Say "command: target\release\kojast.exe index --root $Root --index-file $($index.Replace($env:TEMP, '%TEMP%'))"
    Say "started $(Get-Date -Format 'HH:mm:ss'), $(Seconds $free) GiB RAM free"
    try {
        $begin = [DateTime]::UtcNow
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $process = Start-Process $exe -ArgumentList "index --root $Root --index-file `"$index`"" -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err
        $null = $process.Handle # or the exit code is lost
        $ended = $process.WaitForExit($TimeoutSeconds * 1000)
        $clock.Stop()
        if (-not $ended) { $process.Kill(); $process.WaitForExit(); Say "STOPPED after $TimeoutSeconds s"; break }
        $wall = $clock.Elapsed.TotalSeconds
        Say "wall time $(Seconds $wall) s, exit code $($process.ExitCode), $((Get-Content $err).Count) lines on stderr"
        if ($process.ExitCode -ne 0) { Say 'FAILED'; break }
        $file = Get-Item $index
        $saving = ($file.CreationTimeUtc - $begin).TotalSeconds
        Say "index file $($file.Length) bytes; created $(Seconds $saving) s after the start, which is when the walk was over and saving began"
    }
    finally {
        Get-ChildItem $env:TEMP -Filter "$(Split-Path $index -Leaf)*" | Remove-Item
    }
    $printed = @(Get-Content $out -Encoding utf8)
    Say 'printed:'
    foreach ($line in $printed) {
        if ($line -match '^  (refused|failed): ') { continue }
        Say "  $($line.Replace($env:TEMP.Replace('\', '\\'), '%TEMP%'))"
    }
    foreach ($what in 'refused', 'failed') { Get-Reduced $printed $what | ForEach-Object { Say $_ } }
    $status = $printed -match '^status: '
    [pscustomobject]@{
        Wall    = $wall
        Saving  = $saving
        Entries = [long]($printed[0] -replace '\D.*$')
        Refused = if ("$status" -match 'refused: (\d+)') { [int]$Matches[1] } else { 0 }
        Failed  = if ("$status" -match 'failed: (\d+)') { [int]$Matches[1] } else { 0 }
    }
}

Say ''
Say 'SUMMARY'
foreach ($name in 'Wall', 'Saving', 'Entries', 'Refused', 'Failed') {
    $sorted = @($results.$name | Sort-Object)
    $shown = if ($name -in 'Wall', 'Saving') { $sorted | ForEach-Object { Seconds $_ } } else { $sorted }
    $label = @{ Wall = 'wall time, s'; Saving = 'walk until saving, s'; Entries = 'entries'; Refused = 'refused folders'; Failed = 'failed entries' }[$name]
    $spread = Seconds (100 * ($sorted[-1] - $sorted[0]) / [math]::Max(1, $sorted[[int][math]::Floor($sorted.Count / 2)]))
    Say ('{0,-21} median {1}, min {2}, max {3}, spread {4}% of the median, {5} runs' -f $label, @($shown)[[int][math]::Floor($sorted.Count / 2)], @($shown)[0], @($shown)[-1], $spread, $sorted.Count)
}
Say "ended $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz'), mains $([Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus)"
Set-Content $Report $lines -Encoding utf8
