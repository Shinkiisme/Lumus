# Embedded in Lumus. Match the installed command, not just an account-dependent name.
$ErrorActionPreference = 'Stop'
$current = 'Lumus-' + $env:USERDOMAIN + '-' + $env:USERNAME
$legacy = Join-Path $env:LOCALAPPDATA 'Programs\CourseFlow\CourseFlow.exe'
function Get-LumusReminder {
    Get-ScheduledTask -TaskPath '\' -ErrorAction SilentlyContinue | Where-Object {
        $_.TaskPath -eq '\' -and $_.TaskName -match '^(Lumus|CourseFlow)-' -and
        $_.Actions.Count -eq 1 -and $_.Actions[0].Arguments -eq '--remind' -and
        ($_.Actions[0].Execute -ieq $env:LUMUS_EXE -or $_.Actions[0].Execute -ieq $legacy)
    }
}
$jobs = @(Get-LumusReminder)
if ($env:LUMUS_MODE -eq 'remove') {
    $keep = $null
} else {
    $installed = @($jobs | Where-Object { $_.Actions[0].Execute -ieq $env:LUMUS_EXE })
    $keep = $current
    if ($current -notin $installed.TaskName) {
        if ($env:LUMUS_MODE -eq 'install') { throw 'Missing installed reminder' }
        # After a rename, preserve the working job until the next install.
        if (!$installed.Count) { return }
        $keep = $installed[0].TaskName
    }
}
foreach ($job in $jobs) {
    if ($job.TaskName -eq $keep) { continue }
    if ($job.State -eq 'Running') { Stop-ScheduledTask -InputObject $job }
    Unregister-ScheduledTask -InputObject $job -Confirm:$false
}
$left = @(Get-LumusReminder)
if ($keep) {
    if ($left.Count -ne 1 -or $left[0].TaskName -ne $keep) { throw 'Unexpected reminder tasks' }
} elseif ($left.Count) { throw 'Reminder left behind' }
