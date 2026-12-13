#requires -Version 7.4
param([Parameter(Mandatory)][ValidateSet('import','run','status','wait')][string]$Action,
      [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9][A-Za-z0-9_-]{0,63}\z')][string]$Name,
      [string]$Root,[string[]]$Files,[string]$Exe,[string[]]$Arguments=@())
$ErrorActionPreference='Stop'
$Action=$Action.ToLowerInvariant()
$spec=@{}
$feed=$null
if ($Action -eq 'import') {
    if ($Name.Length -gt 48 -or !$Files -or !$Root -or $Files.Count -gt 5000) {throw 'Specify a folder and selected files'}
    $base=Get-Item -LiteralPath $Root -Force
    if (!$base.PSIsContainer -or !$base.Parent -or $base.LinkType) {throw 'Choose a specific app folder'}
    $items=foreach ($rel in $Files) {
        if ($rel -match '(^|[\\/])\.|:|^[\\/]|secret|credential|password|token|private.key|appsettings|\.(pem|key|pfx|ess|skse)$') {throw 'Invalid or sensitive path'}
        $item=$base
        foreach ($part in ($rel -split '[\\/]')) {
            if (!$part -or !$item.PSIsContainer) {throw 'Invalid file path'}
            $item=Get-Item -LiteralPath (Join-Path $item.FullName $part) -Force
            if ($item.Attributes -band [IO.FileAttributes]'ReparsePoint,Hidden,System') {throw 'Links or hidden files not supported'}
        }
        if ($item.PSIsContainer) {throw 'Select files, not folders'}
        $item
    }
    $spec=@{count=$Files.Count;size=($items | Measure-Object Length -Sum).Sum}
    $feed={
        $buf=[byte[]]::new(192KB)
        foreach ($file in $items) {
            $stream=[IO.File]::OpenRead($file.FullName)
            $hash=[Security.Cryptography.IncrementalHash]::CreateHash('SHA256')
            try {
                ConvertTo-Json -Compress -InputObject @([IO.Path]::GetRelativePath($base.FullName,$file.FullName).Replace('\','/'),$stream.Length)
                while (($n=$stream.Read($buf,0,$buf.Length)) -gt 0) {
                    $hash.AppendData($buf,0,$n)
                    [Convert]::ToBase64String($buf,0,$n)
                }
                [Convert]::ToHexString($hash.GetHashAndReset())
            } finally { $hash.Dispose(); $stream.Dispose() }
        }
        'END'
    }.GetNewClosure()
} elseif ($Action -eq 'run') {
    if (!$Exe -or $Exe -notlike '*.exe') {throw 'Specify a relative EXE'}
    $spec=@{exe=$Exe.Replace('\','/');args=@($Arguments)}
}
$data=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($spec|ConvertTo-Json -Compress)))
$code=[Convert]::ToBase64String([IO.File]::ReadAllBytes("$PSScriptRoot/desktop/apps.py"))
$cmd="python3 -c 'import base64,sys;exec(base64.b64decode(sys.argv.pop(1)))' $code $Action $Name $data"
& "$PSScriptRoot/Invoke-Lab.ps1" -Command $cmd -Feed $feed -Background:($Action -in 'status','wait') -Task "Wine · $Action" | ConvertFrom-Json



