#requires -Version 7.4
param([Parameter(Mandatory)][string]$Path,[ValidateSet('Auto','Skyrim','RimWorld','Files')][string]$Profile='Auto',[hashtable]$Originals=@{},[switch]$Guest,[string]$Python,[string]$ReportRoot,[string]$SummaryFile,[switch]$Full)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$false # Inspect expected nonzero exit codes explicitly.
$root=Get-Item -LiteralPath $Path
if (!$root.PSIsContainer -or $root.Parent -eq $null -or $root.LinkType) { throw 'Choose a specific local project directory.' }
$base=$root.FullName
$options=[IO.EnumerationOptions]::new()
$options.AttributesToSkip='Hidden,System,ReparsePoint'
$options.IgnoreInaccessible=$false
$options.RecurseSubdirectories=$true
$items=@($root.EnumerateFiles('*',$options) | Where-Object {
    ($_.Extension -in '.xml','.json' -or
      ($Profile -in 'Auto','Skyrim' -and $_.Extension -in '.esp','.esm','.esl','.psc') -or
      ($Profile -in 'Auto','Skyrim' -and ($_.Extension -in '.swf','.dll' -or $_.FullName -match '[\\/]translations[\\/][^\\/]+\.txt$'))) -and
    $_.FullName.Substring($base.Length) -notmatch '[\\/](node_modules|bin|obj|venv|dist|build|vendor|target|__pycache__)[\\/]|[\\/][^\\/]*(secret|credential|password|token|private.key|appsettings)[^\\/]*$'
})
if ($items.Count -gt 15000) { throw 'Select a smaller project directory.' }
if ($Profile -eq 'Auto') {
    $Profile=if ($items.Extension -match '^\.(esp|esm|esl|psc|swf|txt)$') {'Skyrim'} elseif ($items.FullName -match '[\\/]About[\\/]About.xml$') {'RimWorld'} else {'Files'}
}
$id=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($base.ToLowerInvariant()+$Profile)))
$tables=@{}
foreach ($file in $items) {if($file.Extension -eq '.txt'){$tables[$file.FullName]=$file}}
foreach ($key in $Originals.Keys) {
    $target=@($tables.Values | Where-Object Name -eq $key)
    if ($target.Count -ne 1) {throw "Expected one translation file: $key"}
    $source=Get-Item -LiteralPath $Originals[$key]
    if ($source.Extension -ne '.txt' -or $source.LinkType -or $source.Length -gt 8MB -or $source.FullName -eq $target[0].FullName) {throw 'Invalid translation reference'}
    $tables[$target[0].FullName]=$source
}
$feed={
    @{project=$root.Name;profile=$Profile;id=$id;count=$items.Count} | ConvertTo-Json -Compress
    foreach($item in $items) {
        $entry=[ordered]@{path=[IO.Path]::GetRelativePath($base,$item.FullName).Replace('\','/')}
        if ($item.Length -gt 8MB -and $item.Extension -notin '.esm','.esp','.esl','.dll') { $entry.skip='Exceeds 8 MiB' }
        else {
            $stream=[IO.File]::OpenRead($item.FullName)
            try {
                $entry.hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream))
                $stream.Position=0
                $entry.size=$stream.Length
                $size=if ($item.Extension -eq '.dll') {[Math]::Min(4096L,$stream.Length)} elseif ($item.Extension -in '.esm','.esp','.esl') { [Math]::Min(24L,$stream.Length) } else { $stream.Length }
                $buf=[byte[]]::new($size)
                $stream.ReadExactly($buf,0,$buf.Length)
                $entry.data=[Convert]::ToBase64String($buf)
            } finally { $stream.Dispose() }
        }
        if ($item.Extension -eq '.txt' -and !$entry.skip -and $item.Name -notmatch '_english\.txt$') {
            $ref=if ($Originals.ContainsKey($item.Name)) { $tables[$item.FullName] }
            elseif($item.Name -match '_russian\.txt$') { $tables[($item.FullName -replace '_russian\.txt$','_english.txt')] }
            if ($ref -and $ref.Length -le 8MB) { $entry.reference=[Convert]::ToBase64String([IO.File]::ReadAllBytes($ref.FullName)) }
        }
        $entry | ConvertTo-Json -Compress
    }
}.GetNewClosure()
if (!$Guest) {
    $Python=& "$PSScriptRoot/Resolve-Python.ps1" -Python $Python
    if (!$ReportRoot) {$ReportRoot=Join-Path $env:LOCALAPPDATA 'Codex-Lab/checks'}
    $outDir=Join-Path $ReportRoot $id
    $flags=@(if ($Full) {'--full'})
    $mutex=[Threading.Mutex]::new($false,"Local\LabCheck$id")
    try {
        try {$locked=$mutex.WaitOne(0)} catch [Threading.AbandonedMutexException] {$locked=$true}
        if (!$locked) {throw 'Already checking this project'}
        $current=Join-Path $outDir 'current.json'
        $before=if (Test-Path -LiteralPath $current) {(Get-Item -LiteralPath $current).LastWriteTimeUtc}
        & $feed | & $Python -E -s -X utf8 -B "$PSScriptRoot/desktop/session.py" local $outDir @flags
        if ($SummaryFile -and (Test-Path -LiteralPath $current) -and (Get-Item -LiteralPath $current).LastWriteTimeUtc -ne $before) {
            [IO.File]::Copy($current,$SummaryFile,$false)
        }
        if ($LASTEXITCODE) {throw "Check failed ($LASTEXITCODE): $outDir"}
    } finally {
        if ($locked) {$mutex.ReleaseMutex()}
        $mutex.Dispose()
    }
    return
}
& "$PSScriptRoot/Invoke-Lab.ps1" -Task "File validation · $Profile" -Feed $feed -Command ("python3 ~/.local/lab/session.py check"+$(if ($Full) {" --full"}))
