<#
The gate on both systems: `cargo xtask check` on Windows, and the same in the container
for Linux, as "Running on both systems" in TRACKER.md has it. What the gate checks is in
xtask/src/check.rs, not here. Exits with 1 if either system was red.

  pwsh tools/gate.ps1 [-System windows|linux|both] [-Quick]
#>
param(
    [ValidateSet('windows', 'linux', 'both')] [string]$System = 'both',
    [switch]$Quick
)
$ErrorActionPreference = 'Stop'
# A red exit code is judged below, and must not stop the other system from running.
$PSNativeCommandUseErrorActionPreference = $false
$repository = Split-Path $PSScriptRoot
$check = @('cargo', 'xtask', 'check') + @(if ($Quick) { '--quick' })
$codes = [ordered]@{}

# A full drive once took Docker's data disk with it (X33): nothing is built when little is left.
$free = (Get-Item -LiteralPath $repository).PSDrive.Free
if ($free -lt 10GB) {
    throw "only $([math]::Round($free / 1GB, 1)) GB free on the drive of the repository; the gate wants 10 (X33)"
}

if ($System -ne 'linux') {
    Push-Location $repository
    try { & $check[0] $check[1..($check.Count - 1)] } finally { Pop-Location }
    $codes.windows = $LASTEXITCODE
}
if ($System -ne 'windows') {
    # As an ordinary user: root can read every folder, and the tests of folders that
    # cannot be read then fail on purpose.
    $user = '/build/kojast-user'
    # A target folder for each checkout. Every checkout is mounted at /src, and cargo tells
    # by a file's time whether to build it again: with one folder for all, a worktree could
    # be judged by another worktree's build (found in W41: 20 of 20 runs of old code).
    $leaf = (Split-Path $repository -Leaf) -replace '[^A-Za-z0-9_-]', '_'
    $target = if ($leaf -eq 'kojast') { "$user/target" } else { "$user/target-$leaf" }
    $command = "install -d -o 1000 -g 1000 $user /tmp/kojast && cd /src && " +
        'exec setpriv --reuid 1000 --regid 1000 --clear-groups env ' +
        "HOME=$user CARGO_HOME=$user/cargo RUSTUP_HOME=$user/rustup " +
        "CARGO_TARGET_DIR=$target TMPDIR=/tmp/kojast $check"
    docker run --rm -v "${repository}:/src:ro" -v ifs-build:/build -v /tmp/kojast ifs-bench:tools bash -c $command
    $codes.linux = $LASTEXITCODE
}

''
foreach ($name in $codes.Keys) { "gate on ${name}: exit code $($codes[$name])" }
exit [int](@($codes.Values | Where-Object { $_ -ne 0 }).Count -gt 0)
