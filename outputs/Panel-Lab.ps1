param([Parameter(Mandatory)][ValidateSet('Terminal','Toggle','Report','History')][string]$Mode,[switch]$Full,[switch]$Brief)
$ErrorActionPreference='Stop'
$lab=Join-Path $PSScriptRoot Invoke-Lab.ps1
switch ($Mode) {
    Terminal {
        & $lab -Task 'Debian terminal' -Command @'
w=$(xdotool search --classname "^labterm$" | head -1)
if test -n "$w"; then timeout 4 xdotool windowmap --sync "$w" windowactivate --sync "$w"
else nohup sh ~/.local/lab/terminal > ~/.local/lab/term.log 2>&1 </dev/null & fi
'@
    }
    Toggle { & $lab -Task 'Switch view' 'xdotool key --clearmodifiers super+d' }
    { $_ -in 'Report','History' } { $report=& $lab -Background "python3 ~/.local/lab/panel.py $($Mode.ToLowerInvariant())" | ConvertFrom-Json
        if ($Full -or !$Brief) {return $report}
        $report | Select-Object -First 5 | ForEach-Object {
            $when=[DateTimeOffset]::FromUnixTimeSeconds([long]$_.start).LocalDateTime.ToString('MM-dd HH:mm')
            "$when $($_.project) / $($_.task) $($_.status) done=$($_.done) errors=$($_.errors) skip=$($_.skip) changes=$($_.changes.Count)"
            if ($Mode -eq 'Report') { $_.issues | Select-Object -First 4 | ForEach-Object {$_ -join ' '} }
        }
    }
}




