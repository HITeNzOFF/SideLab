$ErrorActionPreference='Stop'
$lab="$PSScriptRoot/Invoke-Lab.ps1"
$app="$PSScriptRoot/App-Lab.ps1"
$id='LabTest'+[guid]::NewGuid().ToString('N')
$dir=New-Item -ItemType Directory -Path "$PSScriptRoot/../work/$id"
try {
    $blocked=$false
    try { & $app import $id -Root $dir.FullName -Files '../invalid' } catch { $blocked=$_.Exception.Message -like 'Invalid or sensitive*' }
    if (!$blocked) {throw 'Traversal accepted'}
    $data=& $lab -Background 'base64 -w0 ~/.local/share/codex-lab/win64/drive_c/windows/system32/cmd.exe'
    [IO.File]::WriteAllBytes("$dir/cmd.exe",[Convert]::FromBase64String($data))
    Set-Content "$dir/тест 1.txt" 'OK'
    $result=& $app import $id -Root $dir.FullName -Files 'cmd.exe','тест 1.txt'
    if ($result.verified -ne 2) {throw 'Copy failed'}
    $job=& $app run $id -Exe cmd.exe -Arguments '/c','exit 17'
    $state=& $app status $job.job
    $final=& $app wait $job.job
    if ($final.exit -ne 17) {throw "Unexpected exit $($final.exit)"}
    'PASS: app import, checksum, launch, status and exit 17'
} finally {
    if ($dir.FullName -eq (Join-Path (Resolve-Path "$PSScriptRoot/../work").Path $id)) { Remove-Item -LiteralPath $dir.FullName -Recurse -Force }
    if ($final.state -eq 'finished' -and $job.job -cmatch "^$id-[a-z0-9_]{8}\z") {
        & $lab -Background "cd ~/.local/lab/runs/$($job.job) && rm -- exit pid output.log && cd .. && rmdir $($job.job)"
    }
    if ($result.verified -eq 2) {
        & $lab -Background "cd ~/.local/share/codex-lab/win64/drive_c/Lab/$id && rm -- cmd.exe 'тест 1.txt' && cd .. && rmdir $id"
    }
}

