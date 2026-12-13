param([switch]$Check,[string]$Lease,[guid]$VmId,[ValidateRange(1,120)][int]$IdleMinutes=5)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
$display = [Windows.Forms.Screen]::AllScreens | Where-Object { !$_.Primary } | Select-Object -First 1
if (!$display) { throw 'No secondary monitor.' }
$r = $display.WorkingArea
if ($Check) { $r; return }
if (!$Lease -or !$VmId -or $VmId -eq [guid]::Empty) { throw 'Use Start-Lab.ps1' }
function Get-LabGuest {
$vm = Get-VM -Id $VmId -ErrorAction Stop
if ($vm.Name -ne 'Codex-Lab') { throw 'Wrong VM' }
return $vm
}
function Start-LabGuest {
$vm=Get-LabGuest
if ($vm.State -eq 'Paused') { Resume-VM -VM $vm }
if ($vm.State -in 'Off','Saved') { Start-VM -VM $vm }
}

$seen=[IO.File]::GetLastWriteTimeUtc("$Lease.request")
Start-LabGuest
while ($true) {
    Start-Sleep 2
    if (![IO.File]::Exists($Lease)) { break }
    $stamp=[IO.File]::GetLastWriteTimeUtc($Lease)
    $request=[IO.File]::GetLastWriteTimeUtc("$Lease.request")
    if ($request -ne $seen) {
        $seen=$request
        $vm=Get-LabGuest
        if ($vm.State -in 'Off','Saved','Paused') { Start-LabGuest }
    }
    if ($retry -gt [datetime]::UtcNow) { continue }
    if (([DateTime]::UtcNow-$stamp).TotalMinutes -lt $IdleMinutes) { continue }
    # Shared handles protect even silent and concurrent commands. Hold exclusive access through save.
    try { $idle=[IO.File]::Open($Lease,'Open','Read','None') }
    catch [IO.IOException] { continue }
    try {
        if ([IO.File]::GetLastWriteTimeUtc($Lease) -ne $stamp) { continue }
        $vm=Get-LabGuest
        if ($vm.State -eq 'Running') {
            try { Save-VM -VM $vm }
            catch { $retry=[datetime]::UtcNow.AddSeconds(30); continue }
        }

        break
    } finally { $idle.Dispose() }
}
