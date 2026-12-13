param([string]$Python)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$false # Inspect expected nonzero exit codes explicitly.
$Python=& "$PSScriptRoot/Resolve-Python.ps1" -Python $Python
& "$PSScriptRoot/Test-LogLab.ps1"
& $Python -E -s -X utf8 -B "$PSScriptRoot/desktop/test_formats.py"
if ($LASTEXITCODE) {throw 'Format tests failed'}

$tmp=[IO.Directory]::CreateTempSubdirectory('Lab-').FullName
try {
    $reports=Join-Path $tmp reports
    foreach ($profile in 'Files','Skyrim','RimWorld') {
        $folder=New-Item -ItemType Directory -Path "$tmp/$profile"
        if ($profile -eq 'Skyrim') {Set-Content "$folder/Example.psc" 'Scriptname Example'}
        elseif ($profile -eq 'Files') {Set-Content "$folder/project.json" '{"name":"Lab"}'}
        else {New-Item "$folder/About" -ItemType Directory | Out-Null; Set-Content "$folder/About/About.xml" '<ModMetaData><name>Проба</name></ModMetaData>'}
        $argsCheck=@{Path=$folder.FullName;Python=$Python;ReportRoot=$reports}
        if ($profile -eq 'Files') {
            Set-Content "$folder/unrelated.esp" 'INVALID'
            $argsCheck.Profile='Files'
        }
        $check="$PSScriptRoot/Check-Lab.ps1"
        & $check @argsCheck
        $result=& $check @argsCheck
        if (!($result -match 'changes=0 cached=1')) {throw "Cache failure $profile"}
        $report=Get-ChildItem $reports -Recurse -Filter current.json | ForEach-Object {Get-Content $_ -Raw | ConvertFrom-Json} | Where-Object project -eq $profile
        if ($report.profile -ne $profile -or $report.status -ne 'ok') {throw "Profile failure $profile"}
        Set-Content "$folder/bad.xml" '<wrong>'
        $failed=$false
        try {& $check @argsCheck | Out-Null} catch {$failed=$_.Exception.Message.StartsWith('Check failed (1)')}
        if (!$failed) {throw "Bad XML accepted $profile"}
        "PASS $profile"
    }
} finally {

    if ([IO.Path]::GetDirectoryName($tmp) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and (Split-Path $tmp -Leaf) -like 'Lab-*') {Remove-Item -LiteralPath $tmp -Recurse -Force}
}
# Check the actual guest lookup without loading Hyper-V or starting a VM.
& {
    $VmId=[guid]::NewGuid()
    $expected=$VmId
    function Get-VM([guid]$Id) {
        if ($Id -ne $expected) {throw 'Unexpected VM ID'}
        [pscustomobject]@{Name='Codex-Lab';State='Running'}
    }
    $ast=[Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot/Show-Lab.ps1",[ref]$null,[ref]$null)
    $lookup=$ast.Find({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Get-LabGuest'},$false)
    if (!$lookup -or (& $lookup.Body.GetScriptBlock()).State -ne 'Running') {throw 'VM lookup failed'}
    'PASS VM lookup (mock)'
}
$global:LASTEXITCODE=0
