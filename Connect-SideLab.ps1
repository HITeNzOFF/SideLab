#requires -Version 7.4
param([ValidateSet('Claude','Codex','VSCode','JSON')][string]$Client='JSON',
      [switch]$Rust,[string]$Config="$HOME/.sidelab/config.json",
      [string]$Project,[string]$Log,
      [object]$Session,[long]$Window,[switch]$AllowActions,[switch]$AllowImage,
      [ValidateSet('Files','Auto','Skyrim','RimWorld')][string]$Profile='Files',
      [ValidateRange(1,20)][int]$Limit=4,[switch]$Details)
$ErrorActionPreference='Stop'
$exe=if ($Rust) {(Get-Item -LiteralPath "$PSScriptRoot/SideLab.exe").FullName} else {(Get-Command uv.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source}
$Config=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Config)
if (($Session -or $Window -or $AllowActions -or $AllowImage) -and (!$Session -or $Window -le 0)) {throw 'Provide a session and window together'}
if (!(Test-Path -LiteralPath $Config)) {
    $settings=@{projects=@{};logs=@{};limit=$Limit;details=[bool]$Details;timeout=90}
    if ($Session) {
        $app=Get-Process -Id $Session.ProcessId
        $selected=& "$PSScriptRoot/outputs/Desktop-Lab.ps1" list -Desktop $Session.Desktop -ProcessId $app.Id | Where-Object Window -eq $Window
        if (!$selected -or $app.HasExited) {throw 'Window unavailable'}
        $settings.desktop=@{Desktop=$Session.Desktop;ProcessId=$app.Id;Window=$Window;started=$app.StartTime.ToFileTimeUtc();actions=[bool]$AllowActions;image=[bool]$AllowImage}
    }
    if ($Project) {
        $p=Get-Item -LiteralPath $Project
        if (!$p.PSIsContainer -or !$p.Parent -or $p.LinkType) {throw 'Choose a project folder'}
        $settings.projects.main=@{path=$p.FullName;profile=$Profile}
    }
    if ($Log) {
        $f=Get-Item -LiteralPath $Log
        if ($f.PSIsContainer -or $f.LinkType -or $f.Extension -notin '.log','.txt','.out') {throw 'Choose a text log'}
        $settings.logs.build=@{path=$f.FullName}
    }
    [void][IO.Directory]::CreateDirectory((Split-Path $Config))
    $stream=[IO.File]::Open($Config,'CreateNew','Write')
    try {$stream.Write([Text.Encoding]::UTF8.GetBytes(($settings|ConvertTo-Json -Depth 5)))} finally {$stream.Dispose()}
} elseif ($Session -or $Project -or $Log -or $PSBoundParameters.ContainsKey('Details') -or $PSBoundParameters.ContainsKey('Limit') -or $PSBoundParameters.ContainsKey('Profile')) {
    throw "Settings already exist. Edit $Config or choose another -Config."
}
$argv=@('run','--quiet','--no-project','--python','3.12','--script',"$PSScriptRoot/bridge/sidelab.py",$Config,"$PSHOME/pwsh.exe")
if ($Rust) {$argv=@('mcp',$Config)}
$server=@{command=$exe;args=$argv}
$quoted=(@($exe)+$argv | ForEach-Object {"'"+$_.Replace("'","''")+"'"}) -join ' '
switch ($Client) {
    Claude { "claude mcp add --transport stdio --scope local sidelab -- $quoted" }
    Codex { "codex mcp add sidelab -- $quoted" }
    VSCode { $server.type='stdio'; @{servers=@{sidelab=$server}} | ConvertTo-Json -Depth 6 }
    JSON { @{mcpServers=@{sidelab=$server}} | ConvertTo-Json -Depth 6 }
}
