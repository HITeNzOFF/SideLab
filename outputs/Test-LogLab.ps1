$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$false # Inspect expected nonzero exit codes explicitly.
$watch="$PSScriptRoot/Watch-Lab.ps1"
$options=@{Task='Test';Path=$PSScriptRoot;Local=$true}
$lines=@(& $watch @options -Run {1..1000; 'Error A';'Error A';'warning B';'Ошибок: 0'})
if ($lines.Count -ne 4 -or $lines[0] -ne 'lines=1004 errorLines=2 warningLines=1') {throw "Summary mismatch $lines"}
if (@(& $watch @options -Full -Run {1..1000}).Count -ne 1000) {throw 'Full output lost'}
$failed=$false
try { & $watch @options -Run {cmd.exe /c 'exit 9'} | Out-Null } catch { $failed=$_.Exception.Message -eq 'Exit 9' }
if (!$failed) {throw 'Exit lost'}
"PASS: 1004 -> $($lines.Count) lines, full, exit"
$path=Join-Path $env:TEMP "lab-$([guid]::NewGuid()).log"
try {
    Set-Content $path 'warning: fixture'
    $p=Start-Process "$env:SystemRoot/System32/WindowsPowerShell/v1.0/powershell.exe" -WindowStyle Hidden -ArgumentList '-NoProfile -Command "Start-Sleep 1; exit 7"' -PassThru
    $log=& "$PSScriptRoot/Log-Lab.ps1" -Path $path -WaitProcessId $p.Id -Seconds 10
    if ($log[0] -ne 'exit=7' -or $log[1] -notmatch 'warningLines=1'){throw "Wait failed $log"}
} finally { Remove-Item -LiteralPath $path }
$stream=@('private example','done' | & "$PSScriptRoot/Log-Lab.ps1" -Stream)
if ($stream[0].progress -ne 1 -or $stream[0].ContainsKey('text')) {throw 'Progress must default to counts'}
