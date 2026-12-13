$ErrorActionPreference='Stop'
$root=[IO.Directory]::CreateTempSubdirectory('SideLab-test-')
$api="$PSScriptRoot/Desktop-Lab.ps1"
try {
    $s=& $api start -Path "$PSHOME/pwsh.exe" -Arguments '-NoProfile','-File',"$PSScriptRoot/Test-HostLab.ps1",'-Fixture','-Separate'
    $app=Get-Process -Id $s.ProcessId
    Start-Sleep 2
    $w=& $api list -Desktop $s.Desktop -ProcessId $app.Id | Where-Object Title -eq "Lab UI test $($app.Id)"
    foreach ($write in $false,$true) {
        $file=Join-Path $root.FullName "$write.json"
        $null=& "$PSScriptRoot/../Connect-SideLab.ps1" -Session $s -Window $w.Window -Config $file -AllowActions:$write -AllowImage:$write
        uv run --quiet --no-project --python 3.12 --script "$PSScriptRoot/../bridge/test_mcp.py" "$PSHOME/pwsh.exe" $file
        if ($LASTEXITCODE) {throw 'MCP test failed'}
    }
} finally {
    if ($app -and !$app.HasExited) {$app.Kill();$app.WaitForExit()}
    foreach ($file in 'True.json','False.json') {[IO.File]::Delete((Join-Path $root.FullName $file))}
    $root.Delete()
}
