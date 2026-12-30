<#
Keeps Windows from going to sleep while a long run works with nobody at the machine. It asks the
system every 50 seconds to stay awake, for -Hours hours, and then ends. The display may still
turn off. Start it hidden and note its process id, which is how it is ended early:

    $p = Start-Process pwsh -ArgumentList '-NoProfile','-File','tools/keep-awake.ps1','-Hours','12' -WindowStyle Hidden -PassThru
    $p.Id
#>
param([double]$Hours = 12)
Add-Type -Namespace Win -Name Power -MemberDefinition '[DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint flags);'
$until = (Get-Date).AddHours($Hours)
# ES_CONTINUOUS | ES_SYSTEM_REQUIRED
while ((Get-Date) -lt $until) { [void][Win.Power]::SetThreadExecutionState(0x80000001); Start-Sleep -Seconds 50 }
