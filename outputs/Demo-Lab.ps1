$ErrorActionPreference='Stop'
$code=[Convert]::ToBase64String([IO.File]::ReadAllBytes("$PSScriptRoot/desktop/demo.py"))
& "$PSScriptRoot/Invoke-Lab.ps1" -Live -Task 'Демонстрация · 2 минуты' -Command "echo $code | base64 -d | python3 -u -"

