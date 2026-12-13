#requires -Version 7.4
[CmdletBinding(SupportsShouldProcess)]
param([Parameter(Mandatory)][long]$Window,[Parameter(Mandatory)][int]$ProcessId,
      [string]$Filter,[switch]$Buttons,[string[]]$Previous,[hashtable[]]$Steps,
      [ValidateRange(1,120)][int]$Timeout=10,[ValidateRange(1,100)][int]$Limit=20,
      [ValidateRange(0,100000)][int]$Skip=0)
$ErrorActionPreference='Stop'
$api="$PSScriptRoot/Host-Lab.ps1"
$target=@{Window=$Window;ProcessId=$ProcessId}
if (!$Steps) {
    $rows=@(& $api tree @target -Filter $Filter -Buttons:$Buttons | ForEach-Object {
        $mode=if (!$_.Enabled -or $_.Offscreen) {'off'} elseif ($_.ButtonCandidate -and $_.Toggle) {"toggle/$($_.State)"} elseif ($_.ButtonCandidate -and ($_.Invoke -or $_.NativePush)) {'invoke'} else {$_.Class}
        $label=$_.Name -replace '[\r\n\t]',' '
        if ($label.Length -gt 100) {$label=$label.Substring(0,100)+'…'}
        "$($_.Control) $mode $label"
    })
    if ($Previous -and ($rows.Count -gt $Limit -or $Previous -match '^total=' -or $Skip)) {throw 'Use a complete filtered selection for comparison'}
    if ($Previous -and $rows) {
        $diff=@(Compare-Object $Previous $rows -CaseSensitive | ForEach-Object {"$($_.SideIndicator) $($_.InputObject)"})
        if (!$diff) {'unchanged';return}
        $rows=$diff
    } elseif (!$rows) {
        if ($Previous) { $Previous | ForEach-Object {"<= $_"} } else {'empty'}
        return
    }
    $rows | Select-Object -Skip $Skip -First $Limit
    if ($rows.Count -gt $Skip+$Limit) {"total=$($rows.Count) next=$($Skip+$Limit)"}
    return
}
if ($Steps.Count -gt 12) {throw 'Max 12 steps'}
foreach ($step in $Steps) {
    if ($step.Name -isnot [string] -or !$step.Name -or $step.Action -notin 'wait','invoke','toggle') {throw 'Expected action and exact name'}
    if ($step.Action -ne 'wait' -and (!$step.Control -or !$step.Expect)) {throw 'Expected control ID and postcondition'}
    if ($step.Action -eq 'toggle' -and $step.Expect -notin 'On','Off') {throw 'Specify On or Off'}
}
$owner=Get-Process -Id $ProcessId
& $api list -ProcessId $ProcessId | Out-Null
$focus=[LabHostWindows]::GetForegroundWindow()
$index=0
foreach ($step in $Steps) {
    $index++
    if ($owner.HasExited -or $focus -ne [LabHostWindows]::GetForegroundWindow()) {throw "Step $index stopped: focus or process changed"}
    $name=$step.Name
    if ($step.Action -ne 'wait') {
        $nodes=@(& $api tree @target)
        $item=@($nodes | Where-Object { $_.Control -ceq $step.Control -and $_.Name -ceq $name })
        if ($item.Count -ne 1 -or !$item[0].ButtonCandidate -or !$item[0].Enabled -or $item[0].Offscreen) {throw "Step $index unavailable"}
        if ($step.Action -eq 'toggle' -and !$item[0].Toggle) {throw 'Not a toggle'}
        if ($step.Action -eq 'toggle' -and $item[0].State -eq $step.Expect) {continue}
        if ($step.Action -eq 'invoke' -and $step.Expect -cin $nodes.Name) {throw 'Expected result already present'}
        if (!$PSCmdlet.ShouldProcess("$ProcessId / $Window / $name",$step.Action)) {return}
        if ($focus -ne [LabHostWindows]::GetForegroundWindow()) {throw 'Focus changed'}
        $r=& $api $step.Action @target -Control $step.Control -Name $name
        if (!$r.Dispatched -or $r.FocusChanged -or !$r.WindowOpen) {throw "Inspect step $index before retrying"}
        if ($step.Action -eq 'toggle') {
            if (!$r.ToggleVerified -or $r.After -ne $step.Expect) {throw 'Toggle not verified'}
            continue
        }
        $name=$step.Expect
    }
    $timer=[Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        if ($owner.HasExited -or $focus -ne [LabHostWindows]::GetForegroundWindow()) {throw "Step $index interrupted"}
        $hits=@(& $api tree @target -Filter $name | Where-Object { $_.Name -ceq $name -and !$_.Offscreen })
        if ($hits.Count -eq 1) {break}
        if ($hits.Count -gt 1 -or $timer.Elapsed.TotalSeconds -ge $Timeout) {throw "Step $index unconfirmed; inspect before retrying"}
        Start-Sleep -Milliseconds 500
    }
}
"verified=$index"

