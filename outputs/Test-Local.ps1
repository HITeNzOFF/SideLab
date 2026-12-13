param([string]$Python='python')
$ErrorActionPreference='Stop'
& "$PSScriptRoot/Test-LogLab.ps1"
& $Python -E -s -X utf8 -B "$PSScriptRoot/desktop/test_formats.py"
if ($LASTEXITCODE) {throw 'Format tests failed'}
$old=$env:LOCALAPPDATA
$tmp=[IO.Directory]::CreateTempSubdirectory('Lab-').FullName
try {
    $env:LOCALAPPDATA=$tmp
    foreach ($profile in 'Files','Skyrim','RimWorld') {
        $folder=New-Item -ItemType Directory -Path "$tmp/$profile"
        if ($profile -eq 'Skyrim') {Set-Content "$folder/Example.psc" 'Scriptname Example'}
        elseif ($profile -eq 'Files') {Set-Content "$folder/project.json" '{"name":"Lab"}'}
        else {New-Item "$folder/About" -ItemType Directory | Out-Null; Set-Content "$folder/About/About.xml" '<ModMetaData><name>Проба</name></ModMetaData>'}
        $argsCheck=@{Path=$folder.FullName;Python=$Python}
        $check="$PSScriptRoot/Check-Lab.ps1"
        & $check @argsCheck
        $result=& $check @argsCheck
        if (!($result -match 'changes=0 cached=1')) {throw "Cache failure $profile"}
        $report=Get-ChildItem "$tmp/Codex-Lab/checks" -Recurse -Filter current.json | ForEach-Object {Get-Content $_ -Raw | ConvertFrom-Json} | Where-Object project -eq $profile
        if ($report.profile -ne $profile -or $report.status -ne 'ok') {throw "Profile failure $profile"}
        Set-Content "$folder/bad.xml" '<wrong>'
        $failed=$false
        try {& $check @argsCheck | Out-Null} catch {$failed=$_.Exception.Message.StartsWith('Check failed (1)')}
        if (!$failed) {throw "Bad XML accepted $profile"}
        "PASS $profile"
    }
} finally {
    $env:LOCALAPPDATA=$old
    if ([IO.Path]::GetDirectoryName($tmp) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and (Split-Path $tmp -Leaf) -like 'Lab-*') {Remove-Item -LiteralPath $tmp -Recurse -Force}
}
$global:LASTEXITCODE=0
