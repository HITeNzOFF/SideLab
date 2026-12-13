param([switch]$PassThru)
$ErrorActionPreference='Stop'
$work=Join-Path (Split-Path $PSScriptRoot) work
foreach ($file in 'labkey','lab_host','vm.id','vm.mac') {
    if (!(Test-Path -LiteralPath "$work/$file" -PathType Leaf)) {throw "Guest not configured: work/$file. See README.md"}
}
$vmId=[guid]::Parse((Get-Content "$work/vm.id" -Raw).Trim()).ToString()
$mac=(Get-Content "$work/vm.mac" -Raw).Trim()
if ($mac -notmatch '^[0-9a-f]{2}(-[0-9a-f]{2}){5}$') {throw 'Invalid VM MAC'}
$idleMinutes=5
$frameSeconds=1
if (Test-Path -LiteralPath "$work/display.json") {
    $settings=Get-Content -LiteralPath "$work/display.json" -Raw | ConvertFrom-Json -AsHashtable
    if ($settings -isnot [hashtable]) {throw 'Expected display settings object'}
    foreach ($key in $settings.Keys) {
        $v=$settings[$key]
        if ($v -isnot [long] -and $v -isnot [int]) {throw "Expected integer for $key"}
        switch ($key) {
            idleMinutes {if ($v -lt 1 -or $v -gt 120) {throw 'idleMinutes must be 1..120'}; $idleMinutes=$v}
            frameSeconds {if ($v -lt 1 -or $v -gt 5) {throw 'frameSeconds must be 1..5'}; $frameSeconds=$v}
            default {throw "Unknown display setting $key"}
        }
    }
}
$lease="$work\lab.active"
$session="$work\lab.session"
$mutex=[Threading.Mutex]::new($false,'Local\CodexLabLaunch')
$locked=$false
$jobHandle=$null
try {
    try { $locked=$mutex.WaitOne(120000) } catch [Threading.AbandonedMutexException] { $locked=$true }
    if (!$locked) { throw 'Lab startup timeout' }
    $deadline=[datetime]::UtcNow.AddSeconds(90)
    $saving=$false
    while (!$jobHandle) {
        try { $jobHandle=[IO.File]::Open($lease,'OpenOrCreate','ReadWrite','ReadWrite') }
        catch [IO.IOException] {
            if ([datetime]::UtcNow -gt $deadline) { throw }
            $saving=$true
            Start-Sleep -Milliseconds 500
        }
    }
    if ($saving) { Start-Sleep 1 }
    [IO.File]::SetLastWriteTimeUtc($lease,[datetime]::UtcNow)
    [IO.File]::WriteAllText("$lease.request","")
    $guard=$null
    if (Test-Path -LiteralPath $session) {
        $idGuard,$ticks=Get-Content -LiteralPath $session
        $guard=Get-Process -Id $idGuard -ErrorAction Ignore
        if ($guard.ProcessName -ne 'powershell' -or $guard.StartTime.Ticks -ne $ticks) { $guard=$null }
    }
    $newSession=!$guard
    if (!$guard) {
        $source=Get-Content -LiteralPath "$PSScriptRoot/Show-Lab.ps1" -Raw
        $source="& { $source } -IdleMinutes $idleMinutes -VmId '$vmId' -Lease '$($lease.Replace("'","''"))'"
        $encoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($source))
        $guard=Start-Process "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -ArgumentList "-NoProfile -NonInteractive -EncodedCommand $encoded" -WindowStyle Hidden -Verb RunAs -PassThru
        Set-Content -LiteralPath $session -Value $guard.Id,$guard.StartTime.Ticks
    }
    $options=@('-i',"$work\labkey",'-o','IdentitiesOnly=yes','-o','BatchMode=yes','-o','ConnectTimeout=4','-o','HostKeyAlias=codex-lab','-o','UserKnownHostsFile="./lab_host"','-o','StrictHostKeyChecking=yes')
    $deadline=[datetime]::UtcNow.AddSeconds(75)
    Push-Location -LiteralPath $work
    try {
        do {
            if ($guard.HasExited) { throw 'Lab session stopped during startup. Check Hyper-V and monitor.' }
                $ip=@(Get-NetNeighbor -AddressFamily IPv4 -LinkLayerAddress $mac -ErrorAction Ignore | Where-Object State -ne Unreachable | Select-Object -ExpandProperty IPAddress -Unique)
                if ($ip.Count -eq 1) {
                    $target=$options+"lab@$($ip[0])"
                    $probe='export DISPLAY=:0 XAUTHORITY=/home/lab/.Xauthority; xdotool getdisplaygeometry'
                    if ($newSession -or !$PassThru) {
                        $probe+=' && cd ~/.local/lab && python3 -c "import panel; panel.reveal()"'
                    }
                    ssh.exe @target $probe *> $null
                    if (!$LASTEXITCODE) { break }
                }
            if ([datetime]::UtcNow -gt $deadline) { throw 'Lab, pinned SSH or X11 unavailable' }
            Start-Sleep 1
        } while ($true)
    } finally { Pop-Location }

    if (!('LabViewWindow' -as [type])) {
        Add-Type @"
using System;
using System.Runtime.InteropServices;
public class LabViewWindow {
 [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h,int cmd);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);
}
"@
    }
    $viewer=Get-Process pwsh | Where-Object MainWindowTitle -eq 'SideLab — View' | Select-Object -First 1
    if (!$viewer) {
        $viewer=Start-Process (Get-Process -Id $PID).Path -WindowStyle Hidden -ArgumentList "-NoProfile -File `"$PSScriptRoot\View-Lab.ps1`" -Address $($ip[0]) -GuardId $($guard.Id) -FrameSeconds $frameSeconds" -PassThru
        for ($i=0; $i -lt 100; $i++) {
            Start-Sleep -Milliseconds 200
            $viewer.Refresh()
            if ($viewer.HasExited -or $viewer.MainWindowTitle -eq 'SideLab — View') { break }
        }
    }
    if ($viewer.HasExited -or $viewer.MainWindowTitle -ne 'SideLab — View') { throw 'Lab viewer unavailable' }
    $h=$viewer.MainWindowHandle
    if ([LabViewWindow]::IsIconic($h)) { [void][LabViewWindow]::ShowWindowAsync($h,4) }
    if (![LabViewWindow]::SetWindowPos($h,[IntPtr]::Zero,0,0,0,0,0x53)) { throw 'Cannot show Lab viewer' }
    if ($PassThru) {
        [pscustomobject]@{Handle=$jobHandle;Target=$target}
        $jobHandle=$null
    }
} finally {
    if ($jobHandle) { $jobHandle.Dispose() }
    if ($locked) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
}
