#requires -Version 7.4
$ErrorActionPreference='Stop'
$root=[IO.Directory]::CreateTempSubdirectory('SideLab setup ').FullName
try {
    $config=Join-Path $root 'settings.json'
    $setup="$PSScriptRoot/../Connect-SideLab.ps1"
    $json=& $setup -Config $config -Project $root -Client JSON | ConvertFrom-Json
    if (Test-Path "$PSScriptRoot/../SideLab.exe") {
        $native=& $setup -Rust -Config $config -Client JSON | ConvertFrom-Json
        if ($native.mcpServers.sidelab.args[0] -ne 'mcp' -or $native.mcpServers.sidelab.args[1] -ne $config) {throw 'Native registration failed'}
    }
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
    Copy-Item "$PSScriptRoot/Start-Lab.ps1","$PSScriptRoot/Display-Lab.ps1","$PSScriptRoot/View-Lab.ps1" $out
    foreach ($n in 'labkey','lab_host') {Set-Content "$work/$n" 'test'}
    Set-Content "$work/vm.id" ([guid]::NewGuid().ToString())
    Set-Content "$work/vm.mac" '00-00-00-00-00-00'
    Set-Content "$work/display.json" '{"idleMinutes":10,"frameSeconds":0}'
    $blocked=$false
    try {& "$out/Start-Lab.ps1"} catch {$blocked=$_.Exception.Message -like 'frameSeconds must*'}
    if (!$blocked) {throw 'Invalid frame interval accepted'}
    $one=@([pscustomobject]@{Primary=$true})
    $two=$one+@([pscustomobject]@{Primary=$false})
    foreach ($mode in 'Auto','Second','Compact','Window','Headless') {
        @{mode=$mode} | ConvertTo-Json | Set-Content "$work/display.json"
        & "$out/Display-Lab.ps1" -Edit -Check
        $view=& "$out/View-Lab.ps1" -Check
        $expectedView=(& "$out/Display-Lab.ps1").mode
        if ($mode -eq 'Headless') {if ($view) {throw 'Unexpected viewer'}}
        elseif ($view -ne $expectedView) {throw "Viewer mode mismatch $view"}
        $single=& "$out/Display-Lab.ps1" -Screens $one
        $dual=& "$out/Display-Lab.ps1" -Screens $two
        $expected=if ($mode -eq 'Auto') {'Compact'} elseif ($mode -eq 'Second') {'Window'} else {$mode}
        if (!$single.screen.Primary -or $single.mode -ne $expected -or ($dual.screen.Primary -eq ($mode -in 'Auto','Second'))) {throw "Mode failure $mode"}
    }
    & {
        $settingsScript="$out/Display-Lab.ps1"
        $settingsFile="$work/display.json"
        foreach ($scriptName in 'Display','View') {
            $ast=[Management.Automation.Language.Parser]::ParseFile("$out/$scriptName-Lab.ps1",[ref]$null,[ref]$null)
            foreach ($fn in $ast.FindAll({param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -in 'Set-LabLayout','Update-LabLayout','Save-LabDisplay'},$false)) {
                Set-Item -Path "Function:$($fn.Name)" -Value $fn.Body.GetScriptBlock()
            }
        }
        $form=[Windows.Forms.Form]::new()
        try {
            $script:display=& $settingsScript
            foreach ($choice in 'Window','Compact','Headless') {
                Save-LabDisplay $settingsFile @{mode=$choice;frameSeconds=3;idleMinutes=8}
                $script:stamp=[datetime]::MinValue
                Update-LabLayout
                if ($script:display.mode -ne $choice -or $script:display.frameSeconds -ne 3 -or $script:display.idleMinutes -ne 8) {throw 'Save failed'}
                if ($choice -eq 'Compact' -and $form.ClientSize.Width -ne 480) {throw 'Resize failed'}
            }
            if (!$form.IsDisposed) {throw 'Viewer still open'}
        } finally {$form.Dispose()}
    }
    'PASS save, compact resize, headless close'
    'PASS one and two monitors, five modes'
    'PASS client settings, no overwrite, invalid display interval'
} finally {
    if ((Split-Path $root -Leaf) -like 'SideLab setup *' -and (Split-Path $root) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath())) {Remove-Item -LiteralPath $root -Recurse -Force}
}
