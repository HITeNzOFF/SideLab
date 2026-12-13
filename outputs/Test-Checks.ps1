$ErrorActionPreference='Stop'
function Confirm-LabResult($folder,$expected,$errors) {
    $caught=$false
    try { & "$PSScriptRoot/Check-Lab.ps1" -Guest -Path $folder } catch { $caught=$true }
    $r=& "$PSScriptRoot/Panel-Lab.ps1" Report -Full
    if ($r.status -ne $expected -or $r.errors -ne $errors -or $caught -ne ($expected -ne 'ok')) {throw "Unexpected result $($r.status), errors $($r.errors)"}
}
$dir=New-Item -ItemType Directory -Path (Join-Path $env:TEMP ('Lab-check-'+[guid]::NewGuid()))
try {
    Confirm-LabResult $dir.FullName empty 0
    Set-Content "$dir/Example.psc" 'Scriptname Wrong'
    Set-Content "$dir/test.xml" '<root>'
    Set-Content "$dir/options.json" '{]'
    Set-Content "$dir/bad.esp" 'INVALID'
    Confirm-LabResult $dir.FullName error 4
    Set-Content "$dir/Example.psc" 'Scriptname Example extends Quest'
    Set-Content "$dir/test.xml" '<root/>'
    Set-Content "$dir/options.json" '{}'
    Remove-Item -LiteralPath "$dir/bad.esp"
    Confirm-LabResult $dir.FullName ok 0
    $r=& "$PSScriptRoot/Panel-Lab.ps1" Report -Full
    $repeat=& "$PSScriptRoot/Check-Lab.ps1" -Guest -Path $dir.FullName
    if (!($repeat -match 'changes=0 cached=3')) {throw "Cache mismatch $repeat"}
    Set-Content "$dir/options.json" '{]'
    Confirm-LabResult $dir.FullName error 1
    $edited=& "$PSScriptRoot/Panel-Lab.ps1" Report -Full
    if ($edited.cached -ne 2) {throw 'Changed file skipped'}
    if ($r.profile -ne 'Skyrim' -or $r.changes.Count -ne 4) {throw 'Snapshot mismatch'}
} finally {
    foreach ($n in 'Example.psc','test.xml','options.json','bad.esp') {
        $p=Join-Path $dir.FullName $n
        if(Test-Path -LiteralPath $p){Remove-Item -LiteralPath $p}
    }
    [IO.Directory]::Delete($dir.FullName)
}



