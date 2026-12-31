<#
One burst of new files below a watched tree, by turns for each build: how long after the last
file is the index right? Without -Flood the engine is hardly asked (status five times a second,
one search when it says live). With -Flood one client asks without pause, which is what a program
that polls does. The difference between the two is what questions cost the changes.

    pwsh tools/burst.ps1 -Builds OLD,NEW -Root DIR [-Rounds 3] [-Files 20000] [-Flood]

The builds are those of `pwsh tools/measure.ps1 -Build COMMIT`. The files are made below
target/measure-burst of this checkout, which must lie below -Root, and are removed again.
It decides no gate and leaves no record: for those, tools/measure.ps1.
#>
param(
    [Parameter(Mandatory)][string[]]$Builds,
    [Parameter(Mandatory)][string]$Root,
    [int]$Rounds = 3,
    [int]$Files = 20000,
    [switch]$Flood
)
$ErrorActionPreference = 'Stop'
# `-File` hands "a,b" over as one string.
$Builds = @($Builds | ForEach-Object { $_ -split ',' })
$checkout = Split-Path $PSScriptRoot -Parent
$baseline = Join-Path $checkout 'target/baseline'
$made = Join-Path $checkout 'target/measure-burst'
$below = [IO.Path]::GetFullPath($Root).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
if (-not [IO.Path]::GetFullPath($made).StartsWith($below, [StringComparison]::OrdinalIgnoreCase)) {
    throw "$made is not below ${Root}: the engine would not see the files"
}

function Ask($engine, [string]$line) {
    $engine.StandardInput.WriteLine($line); $engine.StandardInput.Flush()
    $engine.StandardOutput.ReadLine()
}
foreach ($round in 1..$Rounds) {
    foreach ($build in $Builds) {
        $program = Join-Path $baseline "$build/kojast.exe"
        if (-not (Test-Path -LiteralPath $program)) { throw "no build at ${program}: pwsh tools/measure.ps1 -Build $build" }
        if (Test-Path -LiteralPath $made) { Remove-Item -LiteralPath $made -Recurse -Force -Confirm:$false }
        $start = [System.Diagnostics.ProcessStartInfo]::new($program, "watch --root `"$Root`"")
        $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true; $start.RedirectStandardError = $true; $start.UseShellExecute = $false
        $engine = [System.Diagnostics.Process]::Start($start)
        $null = $engine.StandardOutput.ReadLine()
        do { Start-Sleep -Milliseconds 100; $status = Ask $engine 'status' } until ($status -match '"state":"(live|degraded)"' -and $status -match '"pending":0,')
        # A word that no other name holds, so that the total counts these files and their folder only.
        $word = "burstq7x$round$($build.Substring(0, [math]::Min(3, $build.Length)))"
        $folder = Join-Path $made $word
        $null = New-Item -ItemType Directory -Force $folder
        $bytes = [byte[]](1..16)
        $watch = [System.Diagnostics.Stopwatch]::StartNew()
        foreach ($n in 1..$Files) { [IO.File]::WriteAllBytes("$folder\$word-$n.txt", $bytes) }
        $madeIn = $watch.Elapsed.TotalSeconds
        $asked = 0
        $search = '{"search":"' + $word + '","limit":1}'
        while ($watch.Elapsed.TotalSeconds -lt 180) {
            if ($Flood) { $answer = Ask $engine $search; $asked++ }
            else {
                $status = Ask $engine 'status'; $asked++
                if ($status -notmatch '"state":"(live|degraded)"' -or $status -notmatch '"pending":0,') { Start-Sleep -Milliseconds 200; continue }
                $answer = Ask $engine $search
            }
            if ($answer -match ('"total":' + ($Files + 1) + ',')) { break }
            if (-not $Flood) { Start-Sleep -Milliseconds 200 }
        }
        $right = $watch.Elapsed.TotalSeconds
        'round {0} {1}  made in {2,6:N2} s  right {3,6:N2} s after the last file  ({4} questions)' -f $round, $build, $madeIn, ($right - $madeIn), $asked
        $engine.StandardInput.Close()
        if (-not $engine.WaitForExit(20000)) { Stop-Process -Id $engine.Id -Force }
        Remove-Item -LiteralPath $made -Recurse -Force -Confirm:$false
    }
}
