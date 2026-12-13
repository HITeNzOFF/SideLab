$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$q=[Console]::In.ReadToEnd() | ConvertFrom-Json -AsHashtable
$d=$q.desktop
$app=Get-Process -Id $d.ProcessId
if ($app.StartTime.ToFileTimeUtc() -ne $d.started) {throw 'Session expired'}
$opts=@{Desktop=$d.Desktop;ProcessId=$app.Id;Window=$d.Window}
$api="$PSScriptRoot/../outputs/Desktop-Lab.ps1"
switch ($q.action) {
    tree {
        $rows=@(& $api tree @opts -Filter $q.filter | Select-Object -Skip $q.offset -First 21 -Property Control,Name,Type,Enabled,State,Editable,Invoke,NativePush,Toggle)
        @{controls=@($rows | Select-Object -First 20);more=$rows.Count -gt 20} | ConvertTo-Json -Depth 4 -Compress
    }
    shot {
        if ($d.image -ne $true) {throw 'Images disabled'}
        $null=& $api shot @opts -OutFile $q.path
    }
    default {
        if ($d.actions -ne $true -or $q.action -notin 'set','invoke','toggle') {throw 'Action disabled'}
        & $api $q.action @opts -Name $q.name -Control $q.control -Value $q.value | ConvertTo-Json -Compress
    }
}
