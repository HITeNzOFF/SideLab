$ErrorActionPreference='Stop'
$code=[Convert]::ToBase64String([IO.File]::ReadAllBytes("$PSScriptRoot/desktop/demo.py"))
& "$PSScriptRoot/Invoke-Lab.ps1" -Live -Task 'Demo · 2 minutes' -Command "echo $code | base64 -d | python3 -u -"

