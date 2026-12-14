$ErrorActionPreference='Stop'
$root=[IO.Directory]::CreateTempSubdirectory('SideLab-test-')
$api="$PSScriptRoot/Desktop-Lab.ps1"
try {
    if ($env:SIDELAB_TEST_EXE) {
        $s=& $env:SIDELAB_TEST_EXE start "$PSHOME/pwsh.exe" -NoProfile -File "$PSScriptRoot/Test-HostLab.ps1" -Fixture -Separate | ConvertFrom-Json
        if ($LASTEXITCODE -or !$s.windows) {throw 'Native desktop unavailable'}
    } else {
    $s=& $api start -Path "$PSHOME/pwsh.exe" -Arguments '-NoProfile','-File',"$PSScriptRoot/Test-HostLab.ps1",'-Fixture','-Separate'
    }
    $app=Get-Process -Id $s.ProcessId
    Start-Sleep 2
    $w=& $api list -Desktop $s.Desktop -ProcessId $app.Id | Where-Object Title -eq "Lab UI test $($app.Id)"
    if ($env:SIDELAB_TEST_EXE) {
        if ($w.Window -notin $s.windows.Window) {throw 'Native HWND mismatch'}
        & $env:SIDELAB_TEST_EXE view-check $s.Desktop $app.Id $w.Window $s.started 8
        if ($LASTEXITCODE) {throw 'Native viewer failed'}
        & "$PSScriptRoot/View-Lab.ps1" -Check -Desktop $s.Desktop -Window $w.Window -ProcessId $app.Id -Seconds 3 -FrameSeconds 1
        'PASS native preview'
    }
    foreach ($write in $false,$true) {
        $file=Join-Path $root.FullName "$write.json"
        $null=& "$PSScriptRoot/../Connect-SideLab.ps1" -Rust:([bool]$env:SIDELAB_TEST_EXE) -Session $s -Window $w.Window -Config $file -AllowActions:$write -AllowImage:$write
        uv run --quiet --no-project --python 3.12 --script "$PSScriptRoot/../bridge/test_mcp.py" "$PSHOME/pwsh.exe" $file
        if ($LASTEXITCODE) {throw 'MCP test failed'}
    }
} finally {
    if ($app -and !$app.HasExited) {$app.Kill();$app.WaitForExit()}
    foreach ($file in 'True.json','False.json') {[IO.File]::Delete((Join-Path $root.FullName $file))}
    $root.Delete()
}
