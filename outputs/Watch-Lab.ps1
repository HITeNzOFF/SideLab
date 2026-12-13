#requires -Version 7.4
param([Parameter(Mandatory)][string]$Path,[Parameter(Mandatory)][ValidateLength(1,48)][string]$Task,[Parameter(Mandatory)][scriptblock]$Run,[switch]$Full,[switch]$Local,[switch]$ProgressText)
$ErrorActionPreference='Stop'
$root=Get-Item -LiteralPath $Path
if (!$root.PSIsContainer) { throw 'Expected project directory' }
$name=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($root.Name))
$title=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($Task))
$summary="$PSScriptRoot/Log-Lab.ps1"
$execute={
    $global:LASTEXITCODE=0
    if ($Full) { & $Run 2>&1 }
    else { & $Run 2>&1 | & $summary -Stream:(!$Local) -ProgressText:$ProgressText }
}.GetNewClosure()
if ($Local) {
    Push-Location -LiteralPath $root.FullName
    try {
        & $execute
        if ($LASTEXITCODE) {throw "Exit $LASTEXITCODE"}
    } finally { Pop-Location }
    return
}
$feed={
    Push-Location -LiteralPath $root.FullName
    try {
        & $execute | ForEach-Object {
            if (!$Full -and $_ -is [hashtable]) { $_ | ConvertTo-Json -Compress }
            else { @{line=$_.ToString()} | ConvertTo-Json -Compress }
        }
        @{exit=$LASTEXITCODE} | ConvertTo-Json -Compress
    } catch {
        @{line=$_.Exception.Message} | ConvertTo-Json -Compress
        '{"exit":1}'
    } finally { Pop-Location }
}.GetNewClosure()
& "$PSScriptRoot/Invoke-Lab.ps1" -Task $Task -Feed $feed -Command "python3 ~/.local/lab/session.py host $name $title"


