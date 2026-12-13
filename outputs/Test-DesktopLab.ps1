$ErrorActionPreference='Stop'
$api="$PSScriptRoot/Host-Lab.ps1"
& $api list -ProcessId $PID | Out-Null
$initial=[LabHostWindows]::GetForegroundWindow()
$lab=& "$PSScriptRoot/Desktop-Lab.ps1" start -Path (Get-Process -Id $PID).Path -Arguments '-NoProfile','-File',"$PSScriptRoot/Test-HostLab.ps1",'-Fixture','-Separate'
$app=Get-Process -Id $lab.ProcessId
$arg=@{Desktop=$lab.Desktop;ProcessId=$app.Id}
try {
    Start-Sleep 2
    if ($app.HasExited){throw "Fixture exited $($app.ExitCode)"}
    if (& $api list -ProcessId $app.Id) {throw 'Visible on main desktop'}
    $api="$PSScriptRoot/Desktop-Lab.ps1"
    $w=& $api list @arg | Where-Object Title -eq "Lab UI test $($app.Id)"
    if (!$w){throw 'No separate window'}
    $arg.Window=$w.Window
    & "$PSScriptRoot/View-Lab.ps1" @arg -Seconds 3 -FrameSeconds 1 -Check
    $nodes=& $api tree @arg
    $btn=$nodes | Where-Object Name -eq 'Run test'
    if (!$btn){throw 'No test button'}
    $blocked=$false
    try { & $api invoke @arg -Name 'Wrong' -Control $btn.Control } catch { $blocked=$_.Exception.Message -like 'Require one exact*' }
    if (!$blocked) {throw 'Wrong target accepted'}
    $result=& $api invoke @arg -Name $btn.Name -Control $btn.Control
    if (!$result.Dispatched -or 'Lab / Passed' -notin (& $api tree @arg).Name){throw 'Readback failed'}
    $cb=$nodes|Where-Object Name -eq Preview
    $r=& $api toggle @arg -Name Preview -Control $cb.Control
    if (!$r.ToggleVerified) {throw 'Toggle failed'}
    $field=$nodes|Where-Object Editable
    if (!$field){throw "No edit field: $($nodes.Name)"}
    $r=& $api set @arg -Control $field.Control -Name $field.Name -Value 'Тест Lab 123'
    if (!$r.Verified -or 'Тест Lab 123' -notin (& $api tree @arg).Name){throw 'Text readback failed'}
    $png=Join-Path $env:TEMP ("Lab-test-"+[guid]::NewGuid()+".png")
    try {
        $null=& $api shot @arg -OutFile $png
        $img=[Drawing.Bitmap]::new($png)
        try {
            $pixels=0
            for ($y=18;$y -lt 50;$y++){for($x=18;$x -lt 250;$x++){if ($img.GetPixel($x,$y).R -gt 120){$pixels++}}}
            if ($pixels -lt 30) {throw 'Blank image'}
        } finally {$img.Dispose()}
    } finally {if (Test-Path $png) {Remove-Item -LiteralPath $png}}
    $steps=@(@{Action='wait';Name='Тест Lab 123'},@{Action='toggle';Control=$cb.Control;Name='Preview';Expect='Off'})
    if ((& $api batch @arg -Steps $steps) -ne 'verified=2') {throw 'Batch failed'}
    $null=& $api close @arg -Name $w.Title
    if (!$app.WaitForExit(3000)) {throw 'Still running'}
    'PASS: checkbox, Unicode text, pixels, normal close'
    "PASS: independent window, click and readback. Foreground unchanged: $($initial -eq [LabHostWindows]::GetForegroundWindow())"
} finally {
    if (!$app.HasExited) {$app.Kill();$app.WaitForExit()}
}
