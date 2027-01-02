$ErrorActionPreference = 'Stop'
if ($env:LUMUS_TEST_RUNNER -ne 'github-hosted' -and $env:LUMUS_DISPOSABLE_PROFILE -ne '1') {
    throw 'Use a disposable Windows user and set LUMUS_DISPOSABLE_PROFILE=1. This test deletes local app data and credentials.'
}
$dir = "$env:LOCALAPPDATA\Programs\Lumus"
$exe = "$dir\Lumus.exe"
$task = "Lumus-$env:USERDOMAIN-$env:USERNAME"
$keys = 'lumus', 'moodlemobile', 'lumus-notice', 'AppUserModelId\io.lumus.Desktop'
$silent = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG="{0}"'

trap {
    foreach ($log in 'target\setup.log', 'target\uninstall.log') {
        if (Test-Path $log) {
            Write-Host "=== $log ==="
            Get-Content $log | Write-Host
        }
    }
    break
}

function Invoke-Checked($path, $arguments) {
    $process = Start-Process $path -ArgumentList $arguments -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "$path exited with $($process.ExitCode)" }
}

$legacyTask = "CourseFlow-$env:USERDOMAIN-$env:USERNAME"
$action = New-ScheduledTaskAction -Execute "$env:LOCALAPPDATA\Programs\CourseFlow\CourseFlow.exe" -Argument '--remind'
$renamed = 'Lumus-PreviousComputer-TestUser'
$other = 'Lumus-Unrelated-Test'
Register-ScheduledTask -TaskName $renamed -Action (New-ScheduledTaskAction -Execute $exe -Argument '--remind') | Out-Null
Register-ScheduledTask -TaskName $other -Action (New-ScheduledTaskAction -Execute $exe -Argument '--preview') | Out-Null
Register-ScheduledTask -TaskName $legacyTask -Action $action | Out-Null
New-Item "$env:APPDATA\CourseFlow" -ItemType Directory -Force | Out-Null
Set-Content "$env:APPDATA\CourseFlow\upgrade-test" 'keep'
Invoke-Checked '.\target\Lumus-Setup.exe' ($silent -f "$PWD\target\setup.log")
if (!(Select-String -Path target\setup.log -Pattern 'WebView2 Runtime already installed' -Quiet)) { throw 'WebView2 check did not run' }
try {
    # Exercise the updater handoff while the installed app still holds AppMutex.
    $running = Start-Process $exe -PassThru
    try {
        for ($i = 0; $i -lt 60; $i++) {
            $running.Refresh()
            if ($running.MainWindowTitle -eq 'Lumus') { break }
            Start-Sleep -Milliseconds 250
        }
        if ($running.MainWindowTitle -ne 'Lumus') { throw 'Installed window did not open' }
        $log = "$PWD\target\repeat-setup.log"
        $upgrade = Start-Process '.\target\Lumus-Setup.exe' -ArgumentList ($silent -f $log) -PassThru
        Start-Sleep -Seconds 5
        if ($upgrade.HasExited) { throw 'Setup did not wait for the running app' }
        if (!$running.CloseMainWindow() -or !$running.WaitForExit(10000)) { throw 'Lumus did not close' }
        if (!$upgrade.WaitForExit(120000) -or $upgrade.ExitCode -ne 0) { throw 'Update failed after exit' }
        if (!(Select-String -Path $log -Pattern 'Found installed Lumus window' -Quiet)) {
            throw 'Setup did not recognize the installed app'
        }
    } finally {
        if (!$running.HasExited) { $running.Kill() }
    }
    if (Get-ScheduledTask -TaskName $renamed -ErrorAction SilentlyContinue) { throw 'Renamed task left behind' }
    if (Get-ScheduledTask -TaskName $legacyTask -ErrorAction SilentlyContinue) { throw 'Legacy task left behind' }
    if ((Get-Content "$env:APPDATA\Lumus\upgrade-test") -ne 'keep' -or
        (Test-Path "$env:APPDATA\CourseFlow\upgrade-test")) { throw 'Profile migration failed' }
    if (!(Test-Path $exe)) { throw 'Missing Lumus.exe' }
    if (!(Test-Path "$dir\lumus-portal.exe")) { throw 'Missing lumus-portal.exe' }
    python ../../scripts/command/check_package.py win32 $dir
    if ($LASTEXITCODE -ne 0) { throw 'Incomplete offline reader' }
    python windows/smoke-pdf.py $dir
    if ($LASTEXITCODE -ne 0) { throw 'Installed PDF tools failed' }
    # The build machine has the Visual C++ runtime, a user's Windows may not.
    if ([IO.File]::ReadAllText($exe) -match 'vcruntime140') { throw 'Needs the Visual C++ runtime' }
    foreach ($key in $keys) {
        if (!(Test-Path "HKCU:\Software\Classes\$key")) { throw "Missing $key" }
    }
    foreach ($scheme in $keys[0..2]) {
        $command = (Get-Item "HKCU:\Software\Classes\$scheme\shell\open\command").GetValue('')
        if ($command -cne ('"{0}" --activate "%1"' -f $exe)) { throw "Incorrect command for $scheme" }
    }
    $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Lumus.lnk'
    if (!(Test-Path $shortcut)) { throw 'Missing Start menu shortcut' }
    $job = Get-ScheduledTask -TaskName $task
    if ($job.Actions.Execute -ne $exe -or $job.Actions.Arguments -ne '--remind' -or
        $job.Principal.LogonType -ne 'Interactive' -or $job.Principal.RunLevel -ne 'Limited' -or
        $job.Settings.DisallowStartIfOnBatteries -or $job.Settings.StopIfGoingOnBatteries -or
        !$job.Settings.StartWhenAvailable -or
        'MSFT_TaskLogonTrigger' -notin $job.Triggers.CimClass.CimClassName -or
        'MSFT_TaskTimeTrigger' -notin $job.Triggers.CimClass.CimClassName -or
        $job.Triggers.Count -ne 2 -or 'PT5M' -notin $job.Triggers.Repetition.Interval) {
        throw 'Unexpected reminder task'
    }
    # The GUI executable also needs to support redirected MCP stdio.
    $start = [Diagnostics.ProcessStartInfo]::new($exe, '--mcp')
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    # Exercise an upgrade against isolated roaming and local folders.
    $profileRoot = Join-Path $PWD 'target\upgrade-profile'
    # A restored build cache brings back its empty folders, and an existing Lumus folder stops the move.
    Remove-Item $profileRoot -Recurse -Force -ErrorAction SilentlyContinue
    foreach ($key in @('APPDATA', 'LOCALAPPDATA')) {
        $root = Join-Path $profileRoot $key
        $start.EnvironmentVariables[$key] = $root
        New-Item -Path "$root\CourseFlow" -ItemType Directory -Force | Out-Null
        Set-Content "$root\CourseFlow\sentinel" 'preserved'
    }
    $mcp = [Diagnostics.Process]::Start($start)
    try {
        $mcp.StandardInput.WriteLine('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}')
        $mcp.StandardInput.Close()
        if (!$mcp.WaitForExit(10000)) { throw 'MCP did not exit on EOF' }
        foreach ($key in @('APPDATA', 'LOCALAPPDATA')) {
            if ((Get-Content "$profileRoot\$key\Lumus\sentinel") -ne 'preserved') {
                throw "Upgrade lost $key data"
            }
        }
        $reply = $mcp.StandardOutput.ReadToEnd() | ConvertFrom-Json
        if ($mcp.ExitCode -ne 0 -or $reply.result.serverInfo.name -ne 'lumus') { throw 'Invalid MCP handshake' }
    } finally {
        if (!$mcp.HasExited) { $mcp.Kill() }
        $mcp.Dispose()
    }

    Invoke-Checked $exe '--remind'
    foreach ($base in @($env:APPDATA, $env:LOCALAPPDATA)) {
        foreach ($name in @('Lumus', 'CourseFlow')) {
            $folder = Join-Path $base $name
            New-Item -Path $folder -ItemType Directory -Force | Out-Null
            Set-Content "$folder\uninstall-test" 'must be removed'
        }
    }

    $app = Start-Process $exe -ArgumentList '--preview' -PassThru -RedirectStandardError "$PWD\target\preview.log"
    try {
        Start-Sleep -Seconds 6
        $app.Refresh()
        if ($app.HasExited -or !$app.MainWindowHandle.ToInt64()) { throw 'Preview did not stay open' }
        Add-Type -AssemblyName System.Drawing
        Add-Type @'
using System;
using System.Runtime.InteropServices;
public struct Rect { public int Left, Top, Right, Bottom; }
public class Capture {
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
}
'@
        $rect = [Rect]::new()
        if (![Capture]::GetWindowRect($app.MainWindowHandle, [ref]$rect)) { throw 'Missing window' }
        Add-Type -AssemblyName System.Windows.Forms
        $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        Write-Host "Window $($rect.Left),$($rect.Top) to $($rect.Right),$($rect.Bottom) on $($screen.Width)x$($screen.Height)"
        if ([Math]::Abs($rect.Left + $rect.Right - $screen.Width) -gt 40 -or
            [Math]::Abs($rect.Top + $rect.Bottom - $screen.Height) -gt 60 -or
            $rect.Bottom -gt [Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom + 8) {
            throw 'Window is not centered above the taskbar'
        }
        $image = [Drawing.Bitmap]::new(($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top))
        $graphics = [Drawing.Graphics]::FromImage($image)
        $dc = $graphics.GetHdc()
        try {
            if (![Capture]::PrintWindow($app.MainWindowHandle, $dc, 2)) { throw 'Capture failed' }
        } finally {
            $graphics.ReleaseHdc($dc)
            $graphics.Dispose()
        }
        $image.Save("$PWD\target\preview.png", [Drawing.Imaging.ImageFormat]::Png)
        $image.Dispose()
    } finally {
        if (!$app.HasExited) {
            $null = $app.CloseMainWindow()
            if (!$app.WaitForExit(5000)) { $app.Kill() }
        }
    }
    # The build machine has no graphics card, so this is where the CPU fallback gets checked.
    if (!(Select-String -Path target\preview.log -Pattern 'CPU' -Quiet)) { throw 'Software graphics card not avoided' }
} finally {
    Register-ScheduledTask -TaskName $legacyTask -Action $action -Force | Out-Null
    Invoke-Checked "$dir\unins000.exe" ($silent -f "$PWD\target\uninstall.log")
}
if (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue) { throw 'Task left behind' }
foreach ($key in $keys) {
    if (Test-Path "HKCU:\Software\Classes\$key") { throw "Leftover $key" }
}
if (Test-Path $exe) { throw 'Executable left behind' }
if (Test-Path "$dir\pdf-tools") { throw 'PDF tools left behind' }
foreach ($base in @($env:APPDATA, $env:LOCALAPPDATA)) {
    foreach ($name in @('Lumus', 'CourseFlow')) {
        if (Test-Path (Join-Path $base $name)) { throw "Profile left behind in $base" }
    }
}
if (Select-String -Path target\uninstall.log -Pattern 'Lumus profile cleanup failed' -Quiet) { throw 'Cleanup failed' }
if (Get-ScheduledTask -TaskName $legacyTask -ErrorAction SilentlyContinue) { throw 'Legacy task survived uninstall' }
Get-ScheduledTask -TaskName $other | Unregister-ScheduledTask -Confirm:$false
