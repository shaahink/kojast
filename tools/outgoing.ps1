<#
Searches what a push would send for things of the owner's machine: paths below a home folder, and
the names in a list that is kept outside the repository. The repository is public, so this runs
before every push. It looks at every commit by itself, as the push carries also a line that the next
commit takes away: at its added lines, the paths of its files and its message.

    pwsh tools/outgoing.ps1                              # origin/<phase branch>..HEAD of this checkout
    pwsh tools/outgoing.ps1 -Repo PATH -Range A..B

The list of names is one regular expression a line, in the file that KOJAST_PRIVATE_NAMES names,
or in .kojast/private-names.txt below the user's home folder. Lines that begin with # are skipped.
Without that file nothing is searched and the exit code is 2: a search that knows no names would
say "nothing found" about anything.

Exit codes: 0 nothing found, 1 something found (each line is printed), 2 it could not search.
#>
param(
    [string]$Repo = (Split-Path $PSScriptRoot -Parent),
    [string]$Range = ''
)
$ErrorActionPreference = 'Stop'
# git writes UTF-8. In a console of another code page a name in non-Latin letters would be read
# wrongly and not be found, and the search would still say "nothing found" (X-T2-1).
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$list = if ($env:KOJAST_PRIVATE_NAMES) { $env:KOJAST_PRIVATE_NAMES } else { Join-Path $HOME '.kojast/private-names.txt' }
if (-not (Test-Path -LiteralPath $list)) { "no list of names at ${list}: nothing was searched"; exit 2 }
$names = @(Get-Content -LiteralPath $list | Where-Object { $_.Trim() -and -not $_.StartsWith('#') })
if ($names.Count -eq 0) { "the list of names at ${list} is empty: nothing was searched"; exit 2 }

if (-not $Range) {
    $branch = git -C $Repo for-each-ref --format='%(refname:short)' 'refs/remotes/origin/phase-*' | Sort-Object | Select-Object -Last 1
    if (-not $branch) { 'no phase branch on origin, and no -Range given'; exit 2 }
    $Range = "$branch..HEAD"
}
# -m: a merge commit against each of its parents.
$log = 'log', '-m', '--no-renames', '--no-color', '--no-ext-diff', '--no-textconv'
$added = @(git -C $Repo @log -p --format= $Range | Where-Object { $_ -match '^\+' -and $_ -notmatch '^\+\+\+ ("?b/|/dev/null)' })
if ($LASTEXITCODE -ne 0) { "git could not give the commits $Range"; exit 2 }
$others = @(git -C $Repo -c core.quotePath=false @log --name-only --format= $Range | ForEach-Object { "a path: $_" })
if ($LASTEXITCODE -ne 0) { "git could not give the paths of $Range"; exit 2 }
$others += @(git -C $Repo log --format=%B $Range | ForEach-Object { "a message: $_" })
if ($LASTEXITCODE -ne 0) { "git could not give the messages of $Range"; exit 2 }

# A home folder, unless it is one that the documents and the hosted machines use as an example.
# Each is written in two halves, so that this file does not find itself; the brackets are needed,
# as a comma binds more tightly than a plus.
$homes = @(
    ('[A-Za-z]:\\Use' + 'rs\\(?!runneradmin|Public|<name>|me\b|you\b|user\b|USER)'),
    ('/ho' + 'me/(?!runner|user|<name>|kojast)'),
    ('/Use' + 'rs/(?!runner|<name>|user)')
)
$hits = foreach ($pattern in $homes + $names) {
    $added + $others | Select-String -Pattern $pattern | ForEach-Object {
        '{0}  <-  {1}' -f $pattern, $_.Line.Substring(0, [Math]::Min(160, $_.Line.Length))
    }
}
'{0} added lines searched in {1}, and {2} paths and lines of messages' -f $added.Count, $Range, $others.Count
if ($hits) { $hits; exit 1 }
'nothing of the owner found'
exit 0
