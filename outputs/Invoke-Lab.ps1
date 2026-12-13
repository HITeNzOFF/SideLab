param([Parameter(Mandatory)][string]$Command, [switch]$Background, [scriptblock]$Feed, [switch]$Live, [switch]$Full, [ValidateLength(1,48)][string]$Task='Выполняется команда')
$ErrorActionPreference='Stop'
$work = Join-Path (Split-Path $PSScriptRoot) work
if (!$Background) {
    $title=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($Task))
    if ($Live) {
        $encoded=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($Command))
        $Command = "python3 ~/.local/lab/session.py live $title $encoded"
        if ($Full) { $Command+=" --full" }
    }
    $Command = "echo $title | base64 -d > ~/.lab-task; $Command"
    $escaped = $Command.Replace("'", "'\''")
    $Command = "flock -o -w 30 ~/.codex-input.lock bash -c '$escaped'"
}
$connection=& "$PSScriptRoot/Start-Lab.ps1" -PassThru
try {
    Push-Location -LiteralPath $work
    try {
        $sshArgs=$connection.Target+"export DISPLAY=:0 XAUTHORITY=/home/lab/.Xauthority; $Command"
        if ($Feed) { & $Feed | ssh.exe @sshArgs } else { ssh.exe @sshArgs }
        if ($LASTEXITCODE) { throw "Guest command failed ($LASTEXITCODE)." }
    } finally { Pop-Location }
} finally {
    try { [IO.File]::SetLastWriteTimeUtc($connection.Handle.Name,[datetime]::UtcNow) }
    finally { $connection.Handle.Dispose() }
}

