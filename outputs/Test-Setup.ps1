#requires -Version 7.4
$ErrorActionPreference='Stop'
$root=[IO.Directory]::CreateTempSubdirectory('SideLab setup ').FullName
try {
    $config=Join-Path $root 'settings.json'
    $setup="$PSScriptRoot/../Connect-SideLab.ps1"
    $json=& $setup -Config $config -Project $root -Client JSON | ConvertFrom-Json
    $vscode=& $setup -Config $config -Client VSCode | ConvertFrom-Json
    if ($vscode.servers.sidelab.type -ne 'stdio' -or ($json.mcpServers.sidelab.args -join '|') -ne ($vscode.servers.sidelab.args -join '|')) {throw 'Configuration mismatch'}
    foreach ($client in 'Claude','Codex') {
        $command=& $setup -Config $config -Client $client
        if (!$command.StartsWith($client.ToLower()+' mcp add') -or !$command.Contains($config)) {throw 'Invalid registration'}
    }
    $blocked=$false
    try { & $setup -Config $config -Details } catch {$blocked=$_.Exception.Message -like 'Settings already exist*'}
    if (!$blocked) {throw 'Settings overwritten'}
    $work=New-Item -ItemType Directory -Path "$root/work"
    $out=New-Item -ItemType Directory -Path "$root/outputs"
    Copy-Item "$PSScriptRoot/Start-Lab.ps1" $out
    foreach ($n in 'labkey','lab_host') {Set-Content "$work/$n" 'test'}
    Set-Content "$work/vm.id" ([guid]::NewGuid().ToString())
    Set-Content "$work/vm.mac" '00-00-00-00-00-00'
    Set-Content "$work/display.json" '{"idleMinutes":10,"frameSeconds":0}'
    $blocked=$false
    try {& "$out/Start-Lab.ps1"} catch {$blocked=$_.Exception.Message -like 'frameSeconds must*'}
    if (!$blocked) {throw 'Invalid frame interval accepted'}
    'PASS client settings, no overwrite, invalid display interval'
} finally {
    if ((Split-Path $root -Leaf) -like 'SideLab setup *' -and (Split-Path $root) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath())) {Remove-Item -LiteralPath $root -Recurse -Force}
}
