# Lists everything below a folder through .NET, for the W3 oracle (os_listing.rs).
# Prints UTF-16 records, each ended by a NUL: kind, tab, size, tab, modified time,
# tab, path. Kind is f, d, l, or u for a folder that could not be listed (which also
# has its d record). Time is in 100 ns units since 1970 UTC. Paths are relative.
# $Root must be in the \\?\ form, or .NET changes names such as "trail."
# (`dot_net_takes_a_dot_at_the_end_literally_only_in_the_long_form`).
# The tests named here are in tests/listing_facts.rs.
param([Parameter(Mandatory)][string]$Root)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$epoch = [DateTime]::UnixEpoch.Ticks
$records = [Text.StringBuilder]::new()
$folders = [Collections.Generic.Stack[string]]::new()
$folders.Push('')
while ($folders.Count -gt 0) {
    $folder = $folders.Pop()
    try {
        $found = [IO.DirectoryInfo]::new("$Root\$folder").GetFileSystemInfos()
    } catch [UnauthorizedAccessException] { # `dot_net_throws_for_a_folder_it_cannot_list`
        [void]$records.Append("u`t0`t0`t$folder`0")
        continue
    }
    foreach ($entry in $found) {
        $path = if ($folder) { "$folder\$($entry.Name)" } else { $entry.Name }
        # Opened by path: what the folder listing says can be out of date
        # (`dot_net_gives_the_size_a_file_has_now_when_asked_by_path`).
        $item = [IO.FileInfo]::new("$Root\$path")
        $attributes = $item.Attributes
        # `dot_net_tells_links_from_folders_and_gives_their_target`
        if ([int]$attributes -eq -1) { throw "disappeared while being listed: $path" }
        $size = 0
        if ($attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            if ($null -eq $item.LinkTarget) { throw "neither a link nor a junction: $path" }
            $kind = 'l'
        } elseif ($attributes.HasFlag([IO.FileAttributes]::Directory)) {
            $kind = 'd'
            $folders.Push($path)
        } else {
            $kind = 'f'
            $size = $item.Length
        }
        $time = $item.LastWriteTimeUtc.Ticks - $epoch
        [void]$records.Append("$kind`t$size`t$time`t$path`0")
    }
}

# Copied as raw 16-bit units: a text encoder would replace an unpaired one
# (`dot_net_encoders_replace_a_unit_that_stands_alone`).
$units = $records.ToString().ToCharArray()
$bytes = [byte[]]::new($units.Length * 2)
[Buffer]::BlockCopy($units, 0, $bytes, 0, $bytes.Length)
$out = [Console]::OpenStandardOutput()
$out.Write($bytes, 0, $bytes.Length)
$out.Flush()
