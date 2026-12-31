<#
A quick look at two builds by turns: the first scan of `kojast watch` and a few questions.
It finds a slowdown before an official session is spent on it. It decides no gate and leaves no
record: for those, tools/measure.ps1.

    pwsh tools/measure.ps1 -Build OLD ; pwsh tools/measure.ps1 -Build NEW     # target/baseline/<commit>/
    pwsh tools/quick-look.ps1 -Builds OLD,NEW -Root DIR [-Rounds 4] [-Asks 15]

Each round starts each build once, waits until its first scan is over, takes the private memory,
and asks each question -Asks times. Printed: each round, then the medians and the ratio of the
second build to the first. Three or four rounds take a few minutes on 700,000 entries.
#>
param(
    [Parameter(Mandatory)][string[]]$Builds,
    [Parameter(Mandatory)][string]$Root,
    [int]$Rounds = 4,
    [int]$Asks = 15
)
$ErrorActionPreference = 'Stop'
# `-File` hands "a,b" over as one string.
$Builds = @($Builds | ForEach-Object { $_ -split ',' })
$baseline = Join-Path (Split-Path $PSScriptRoot -Parent) 'target/baseline'

function Ask([System.Diagnostics.Process]$engine, [string]$line) {
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $engine.StandardInput.WriteLine($line); $engine.StandardInput.Flush()
    $answer = $engine.StandardOutput.ReadLine()
    $watch.Stop()
    [pscustomobject]@{ Ms = $watch.Elapsed.TotalMilliseconds; Text = $answer }
}
function Median($values) { $sorted = @($values | Sort-Object); $sorted[[int][math]::Floor(($sorted.Count - 1) / 2)] }

$questions = [ordered]@{
    no_match  = 'search zzqqxxnomatchzz'
    e         = 'search e'
    e_by_size = '{"search":"e","sort":"size","limit":100}'
    e_tidy    = '{"search":"e","limit":100,"view":"tidy"}'
}
$all = @{}
foreach ($round in 1..$Rounds) {
    foreach ($build in $Builds) {
        $program = Join-Path $baseline "$build/kojast.exe"
        if (-not (Test-Path -LiteralPath $program)) { throw "no build at ${program}: pwsh tools/measure.ps1 -Build $build" }
        $start = [System.Diagnostics.ProcessStartInfo]::new($program, "watch --root `"$Root`"")
        $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true; $start.RedirectStandardError = $true; $start.UseShellExecute = $false
        $watch = [System.Diagnostics.Stopwatch]::StartNew()
        $engine = [System.Diagnostics.Process]::Start($start)
        $null = $engine.StandardOutput.ReadLine()
        # A tree with folders that refuse is never "complete": the scan is over when the state says so.
        do { Start-Sleep -Milliseconds 50; $status = Ask $engine 'status' } until ($status.Text -match '"state":"(live|behind|degraded)"' -or $watch.Elapsed.TotalSeconds -gt 300)
        $row = [ordered]@{ scan_s = $watch.Elapsed.TotalSeconds }
        $engine.Refresh(); $row.private_mb = $engine.PrivateMemorySize64 / 1MB
        foreach ($name in $questions.Keys) {
            $row[$name] = Median $(foreach ($n in 1..$Asks) { (Ask $engine $questions[$name]).Ms })
        }
        $engine.StandardInput.Close()
        if (-not $engine.WaitForExit(20000)) { Stop-Process -Id $engine.Id -Force }
        foreach ($key in $row.Keys) { $all["$build $key"] += , $row[$key] }
        "round $round $build  " + (($row.Keys | ForEach-Object { '{0} {1:N2}' -f $_, $row[$_] }) -join '  ')
    }
}
''
foreach ($key in @('scan_s', 'private_mb') + @($questions.Keys)) {
    $line = '{0,-11}' -f $key
    foreach ($build in $Builds) { $line += '  {0} {1,9:N2}' -f $build, (Median $all["$build $key"]) }
    if ($Builds.Count -eq 2) { $line += '  ratio {0:N2}' -f ((Median $all["$($Builds[1]) $key"]) / (Median $all["$($Builds[0]) $key"])) }
    $line
}
