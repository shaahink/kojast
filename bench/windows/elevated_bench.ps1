<#
Elevated trial of NTFS file-table indexers on this machine. Read-only towards the disk:
nothing is installed, no service is created, and every process started here is stopped again.

  pwsh -File elevated_bench.ps1 -Out <results dir> -Repos <dir with goz and anything-hrsh builds> -Ev15 <Everything 1.5 exe>

Results: <Out>\bench.log plus one raw output file per step.
#>
param(
    [Parameter(Mandatory)] [string]$Out,
    [Parameter(Mandatory)] [string]$Repos,
    [string]$Ev15 = '',
    [string]$Ev14 = 'C:\Program Files\Everything\Everything.exe'
)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
$LogFile = Join-Path $Out 'bench.log'
function Log([string]$m) { $line = "[{0:HH:mm:ss}] {1}" -f (Get-Date), $m; Add-Content -Path $LogFile -Value $line -Encoding utf8; Write-Host $line }
function MB($b) { [math]::Round($b / 1MB, 1) }

function Get-Mem($p) {
    try { $p.Refresh(); "private {0} MB, working set {1} MB, peak working set {2} MB, peak paged {3} MB" -f (MB $p.PrivateMemorySize64), (MB $p.WorkingSet64), (MB $p.PeakWorkingSet64), (MB $p.PeakPagedMemorySize64) }
    catch { "memory unavailable: $_" }
}

function Invoke-OneShot([string]$name, [string]$exe, [string]$argLine, [int]$timeoutS = 600) {
    $o = Join-Path $Out "$name.out.txt"; $e = Join-Path $Out "$name.err.txt"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $exe -ArgumentList $argLine -PassThru -NoNewWindow -RedirectStandardOutput $o -RedirectStandardError $e
    $peakWS = 0; $peakPriv = 0
    while (-not $p.HasExited) {
        try { $p.Refresh(); $peakWS = [math]::Max($peakWS, $p.WorkingSet64); $peakPriv = [math]::Max($peakPriv, $p.PrivateMemorySize64) } catch {}
        if ($sw.Elapsed.TotalSeconds -gt $timeoutS) { try { $p.Kill() } catch {}; Log "$name TIMEOUT after $timeoutS s"; break }
        Start-Sleep -Milliseconds 100
    }
    $sw.Stop()
    Log ("{0}: wall {1} ms, exit {2}, peak private {3} MB, peak working set {4} MB" -f $name, $sw.ElapsedMilliseconds, $p.ExitCode, (MB $peakPriv), (MB $peakWS))
    Get-Content $o, $e -ErrorAction SilentlyContinue | Where-Object { $_ -match '\d' -and $_ -notmatch '^[A-Za-z]:\\' -and $_ -notmatch '\\' } | Select-Object -Last 15 | ForEach-Object { Log "   | $_" }
}

function Start-Daemon([string]$name, [string]$exe, [string]$argLine) {
    $o = Join-Path $Out "$name.daemon.out.txt"; $e = Join-Path $Out "$name.daemon.err.txt"
    Start-Process -FilePath $exe -ArgumentList $argLine -PassThru -WindowStyle Hidden -RedirectStandardOutput $o -RedirectStandardError $e
}

function Wait-Ready([string]$what, [scriptblock]$probe, [int]$timeoutS = 600) {
    # Parameter is not called $name: the probe blocks read the caller's $name.
    $waitClock = [Diagnostics.Stopwatch]::StartNew()
    while ($waitClock.Elapsed.TotalSeconds -lt $timeoutS) {
        if (& $probe) { Log "$what ready after $($waitClock.ElapsedMilliseconds) ms"; return $true }
        Start-Sleep -Milliseconds 250
    }
    Log "$what NOT ready after $timeoutS s"; return $false
}

# Runs a command several times; logs the wall-clock median and the tool's own last status line.
function Time-Query([string]$label, [scriptblock]$cmd, [int]$runs = 5) {
    $times = @(); $tail = ''
    for ($i = 0; $i -lt $runs; $i++) {
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $lines = & $cmd 2>&1
        $sw.Stop(); $times += $sw.Elapsed.TotalMilliseconds
        $tail = ($lines | ForEach-Object { "$_" } | Where-Object { $_ -match 'ms|matches|µs|us\b' -and $_ -notmatch '^[A-Za-z]:\\' } | Select-Object -Last 3) -join ' || '
    }
    $sorted = @($times | Sort-Object)
    Log ("   {0,-46} wall median {1,7:N1} ms (min {2:N1}, max {3:N1}) {4}" -f $label, $sorted[[int][math]::Floor($sorted.Count / 2)], $sorted[0], $sorted[-1], $tail)
}

function Stop-Proc($p, [string]$name) { if ($p -and -not $p.HasExited) { try { $p.Kill(); $p.WaitForExit(10000) | Out-Null } catch {}; Log "$name stopped" } }

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
Log "=== start; elevated=$isAdmin; host $((Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()); free RAM $(MB ((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory * 1KB)) MB"
if (-not $isAdmin) { Log 'not elevated: stopping'; exit 2 }

# ---------------------------------------------------------------- 0. volume facts
Log '--- 0. NTFS and change-journal facts (before)'
fsutil usn queryjournal C: | ForEach-Object { Log "   usn  | $_" }
fsutil fsinfo ntfsinfo C: | Where-Object { $_ -match 'Mft Valid Data Length|Bytes Per FileRecord|Bytes Per Cluster|Total Clusters|Mft Zone' } | ForEach-Object { Log "   ntfs | $_" }
# How far back does the journal reach? Read only its oldest record.
$first = (fsutil usn queryjournal C: | Where-Object { $_ -match 'First Usn' }) -replace '.*:\s*', ''
$stamp = fsutil usn readjournal C: startusn=$first | Where-Object { $_ -match 'Time Stamp' } | Select-Object -First 1
Log "   oldest journal record: $stamp   (now $(Get-Date -Format 'dd/MM/yyyy HH:mm:ss'))"

# ---------------------------------------------------------------- 1. installed Everything 1.4 (your filtered index)
Log '--- 1. installed Everything 1.4 (index with your exclusion list)'
$evp = Get-Process Everything | Sort-Object WorkingSet64 -Descending | Select-Object -First 1
Log "   client process: $(Get-Mem $evp)"
$evQueries = @('kernel32', 'e', 'ext:dll', '*.dll', 'report 2026', 'regex:^test.*\.py$', 'size:>100mb ext:mp4', 'zzqqxxyyzz')
foreach ($q in $evQueries) { Time-Query "es -n 5 $q" { es -n 5 $q } }
Time-Query 'es -n 5 -sort size-descending ext:dll' { es -n 5 -sort size-descending ext:dll }
Time-Query 'es -n 5 -sort date-modified-descending e' { es -n 5 -sort date-modified-descending e }

# ---------------------------------------------------------------- 2. second Everything instances, no exclusions
function Test-EverythingInstance([string]$name, [string]$exe) {
    if (-not (Test-Path $exe)) { Log "--- $name skipped: $exe not found"; return }
    Log "--- $name full index of all NTFS volumes, fresh settings ($((Get-Item $exe).VersionInfo.FileVersion))"
    $dir = Join-Path $Out $name; New-Item -ItemType Directory -Force $dir | Out-Null
    $ini = Join-Path $dir 'Everything.ini'; $db = Join-Path $dir 'Everything.db'
    $argLine = "-instance $name -config `"$ini`" -db `"$db`" -startup"
    $p = Start-Process -FilePath $exe -ArgumentList $argLine -PassThru
    $ok = Wait-Ready "$name (first index build)" { $r = es -instance $name -timeout 600000 -n 1 zzqqxxyyzz 2>&1; $LASTEXITCODE -eq 0 -and "$r" -notmatch 'Error' } 300
    Start-Sleep -Seconds 5
    $real = Get-Process -Name Everything* | Where-Object { $_.StartTime -ge $p.StartTime.AddSeconds(-1) -and $_.Id -ne $evp.Id } | Sort-Object WorkingSet64 -Descending | Select-Object -First 1
    if (-not $real) { $real = $p }
    Log "   $name after build: $(Get-Mem $real)"
    if ($ok) {
        $list = Join-Path $dir 'all.txt'
        $sw = [Diagnostics.Stopwatch]::StartNew(); es -instance $name -export-txt $list; $sw.Stop()
        $count = 0; foreach ($l in [IO.File]::ReadLines($list)) { $count++ }
        $bytes = (Get-Item $list).Length; Remove-Item $list -Force
        $real.Refresh()
        Log ("   {0} entries {1:N0} (export of all paths {2} ms, {3} MB of text); private bytes per entry {4:N1}" -f $name, $count, $sw.ElapsedMilliseconds, (MB $bytes), ($real.PrivateMemorySize64 / [math]::Max(1, $count)))
        foreach ($q in $evQueries) { Time-Query "es -instance $name -n 5 $q" { es -instance $name -n 5 $q } }
        Time-Query "es -instance $name -n 5 -sort size-descending ext:dll" { es -instance $name -n 5 -sort size-descending ext:dll }
        Time-Query "es -instance $name -n 5 -sort date-modified-descending e" { es -instance $name -n 5 -sort date-modified-descending e }
        Log "   $name after queries: $(Get-Mem $real)"
    }
    # Ask it to exit so it saves its database, then make sure it is gone.
    Start-Process -FilePath $exe -ArgumentList "-instance $name -exit" -Wait
    if (-not $real.WaitForExit(30000)) { Stop-Proc $real $name }
    if (Test-Path $db) { Log "   $name database on disk: $(MB (Get-Item $db).Length) MB" } else { Log "   $name wrote no database" }
    # Restart from the saved database: time until it answers again.
    if (Test-Path $db) {
        $p2 = Start-Process -FilePath $exe -ArgumentList $argLine -PassThru
        Wait-Ready "$name (restart from saved database)" { $r = es -instance $name -timeout 600000 -n 1 zzqqxxyyzz 2>&1; $LASTEXITCODE -eq 0 -and "$r" -notmatch 'Error' } 300 | Out-Null
        Start-Process -FilePath $exe -ArgumentList "-instance $name -exit" -Wait
        $real2 = Get-Process -Name Everything* | Where-Object { $_.Id -ne $evp.Id -and $_.StartTime -ge $p2.StartTime.AddSeconds(-1) }
        Start-Sleep -Seconds 3
        $real2 | ForEach-Object { if (-not $_.HasExited) { Stop-Proc $_ $name } }
    }
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}
Test-EverythingInstance 'ifs14' $Ev14
if ($Ev15) { Test-EverythingInstance 'ifs15' $Ev15 }

# ---------------------------------------------------------------- 3. HrshD1eux/anything
$any = Join-Path $Repos 'anything-hrsh\target\release'
if (Test-Path "$any\anything-cli.exe") {
    Log '--- 3. anything (HrshD1eux) v0.8.3: one-shot scan of C: plus one query'
    Invoke-OneShot 'anything-scan' "$any\anything-cli.exe" '--scan C -n 5 "ext:dll kernel"'
    Log '--- 3b. anything daemon in console mode (no service installed)'
    $snap = Join-Path $Out 'anything.snapshot'
    $d = Start-Daemon 'anything' "$any\anything-service.exe" "--console --snapshot `"$snap`""
    $ok = Wait-Ready 'anything daemon' { $s = & "$any\anything-cli.exe" --status 2>&1 | Out-String; $s -match 'indexed: [1-9]' -and $s -match 'indexing: false' } 600
    Start-Sleep -Seconds 5
    Log "   status: $((& "$any\anything-cli.exe" --status 2>&1 | Out-String).Trim())"
    Log "   daemon process: $(Get-Mem $d)"
    if ($ok) {
        $q = @(@('kernel32'), @('e'), @('ext:dll'), @('*.dll'), @('report', '2026'), @('--regex', '^test.*\.py$'), @('zzqqxxyyzz'), @('--sort', 'size', '--desc', 'ext:dll'), @('--sort', 'modified', '--desc', 'e'), @('--fuzzy', 'kernl32'))
        foreach ($a in $q) { Time-Query "anything-cli -n 5 $($a -join ' ')" { & "$any\anything-cli.exe" -n 5 @a } }
        # Repeats return a cached time, so also run distinct queries once each.
        foreach ($w in 'system', 'config', 'readme', 'index', 'test') { Time-Query "anything-cli -n 5 $w (single run)" { & "$any\anything-cli.exe" -n 5 $w } 1 }
        Log "   daemon after queries: $(Get-Mem $d)"
    }
    Stop-Proc $d 'anything daemon'
    if (Test-Path $snap) { Log "   snapshot on disk: $(MB (Get-Item $snap).Length) MB"; Remove-Item $snap -Force } else { Log '   no snapshot file written' }
}

# ---------------------------------------------------------------- 4. goz
$goz = Join-Path $Repos 'goz\target\release'
if (Test-Path "$goz\gozd.exe") {
    Log '--- 4. goz v0.9.0 (patched to leave the change journal size alone): one-shot scan'
    Invoke-OneShot 'goz-scan' "$goz\gozd.exe" 'scan kernel32'
    Log '--- 4b. goz daemon in console mode (no service installed)'
    $env:RUST_LOG = 'info'
    $d = Start-Daemon 'goz' "$goz\gozd.exe" 'run --console'
    Wait-Ready 'goz daemon (phase=live)' { (& "$goz\goz.exe" --status 2>&1 | Out-String) -match 'phase=live' } 600 | Out-Null
    $ok = Wait-Ready 'goz daemon (metadata complete)' { $s = & "$goz\goz.exe" --status 2>&1 | Out-String; $s -match 'phase=live' -and $s -notmatch 'metadata pending|waiting to join' } 600
    Start-Sleep -Seconds 5
    (& "$goz\goz.exe" --status 2>&1) | ForEach-Object { Log "   status | $_" }
    Log "   daemon process: $(Get-Mem $d)"
    $env:GOZ_TIMING = '1'
    $q = @(@('kernel32'), @('e'), @('ext:dll'), @('*.dll'), @('report', '2026'), @('regex:^test.*\.py$'), @('size:>100mb', 'ext:mp4'), @('zzqqxxyyzz'), @('-sort', 'size', 'ext:dll'), @('-sort', 'date-modified', 'e'))
    foreach ($a in $q) { Time-Query "goz -n 5 $($a -join ' ')" { & "$goz\goz.exe" -n 5 @a } }
    Remove-Item Env:\GOZ_TIMING, Env:\RUST_LOG -ErrorAction SilentlyContinue
    Log "   daemon after queries: $(Get-Mem $d)"
    Stop-Proc $d 'goz daemon'
}

# ---------------------------------------------------------------- 5. verify nothing was left behind
Log '--- 5. after'
fsutil usn queryjournal C: | Where-Object { $_ -match 'Maximum Size|Usn Journal ID' } | ForEach-Object { Log "   usn  | $_" }
Get-Service | Where-Object { $_.Name -match 'goz|anything' } | ForEach-Object { Log "   LEFTOVER SERVICE: $($_.Name) $($_.Status)" }
Get-Process | Where-Object { $_.Name -match '^(gozd|goz|anything-service|anything-cli)$' } | ForEach-Object { Log "   LEFTOVER PROCESS: $($_.Name) $($_.Id)" }
Get-Process Everything* | ForEach-Object { Log "   Everything process still running: pid $($_.Id), $(MB $_.WorkingSet64) MB (expected: your own two)" }
Log '=== done'
