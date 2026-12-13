$ErrorActionPreference='Stop'
$lab=Join-Path $PSScriptRoot Invoke-Lab.ps1
$win=Join-Path $PSScriptRoot Window-Lab.ps1
& $lab -Background '~/.local/bin/lab-wine --version'
$list=& $win list
if (!($list | Where-Object title -eq 'Lab desktop')) {throw 'Expected Lab desktop'}
$blocked=$false
try {& $win tree 0x00000000 2} catch {$blocked=$_.Exception.Message -like 'Guest command failed*'}
if (!$blocked){throw 'Unknown window was accepted'}
'Window identity check passed'
