#requires -Version 7.4
[CmdletBinding(DefaultParameterSetName='pipe')]
param([Parameter(Mandatory,ParameterSetName='file')][string]$Path,
      [Parameter(ValueFromPipeline,ParameterSetName='pipe')][AllowEmptyString()][string]$Line,
            [Parameter(ParameterSetName='file')][ValidateRange(1,2147483647)][int]$WaitProcessId,
      [Parameter(ParameterSetName='file')][ValidateRange(1,86400)][int]$Seconds=300,
      [switch]$Stream,[switch]$ProgressText,
      [ValidateRange(1,20)][int]$Limit=4)
begin {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $counts=@{lines=0;errors=0;warnings=0;last=''}
    $errorsFound=[Collections.Generic.List[string]]::new()
    $warningsFound=[Collections.Generic.List[string]]::new()
    function Read-LabLine([string]$text) {
        $text=$text.Trim()
        if (!$text) {return}
        $counts.lines++
        $counts.last=$text.Substring(0,[Math]::Min(200,$text.Length))
        if ($Stream -and ($counts.lines -eq 1 -or $timer.ElapsedMilliseconds -ge 1000)) {
            $update=@{progress=$counts.lines}
            if ($ProgressText) { $update.text=$counts.last }
            $update
            $timer.Restart()
        }
        $text=$text -replace '\b(0|no) (errors?|warnings?|failures?)\b|\b(errors?|warnings?|failed|ошибок|предупреждений)\s*[:=]\s*0\b',''
        if ($text -match '\b(error(s)?|fatal|fail(ed|ure|ures)?|exception|ошиб\w*|сбой)\b') {
            $counts.errors++; $list=$errorsFound
        } elseif ($text -match '\b(warn(ing|ings)?|предупрежд\w*)\b') {
            $counts.warnings++; $list=$warningsFound
        } else {return}
        if ($list.Count -lt $Limit -and !$list.Contains($counts.last)) { $list.Add($counts.last) }
    }
}
process { if ($PSCmdlet.ParameterSetName -eq 'pipe') { Read-LabLine $Line } }
end {
    if ($PSCmdlet.ParameterSetName -eq 'file') {
        $file=Get-Item -LiteralPath $Path
        if ($file.PSIsContainer -or $file.LinkType -or $file.Extension -notin '.txt','.log','.out') {throw 'Choose one text log'}
        if ($WaitProcessId) {
            $process=Get-Process -Id $WaitProcessId
            $null=$process.Handle
            if (!$process.WaitForExit($Seconds*1000)) {throw 'Timeout. Process left running.'}
            if ($null -eq $process.ExitCode) {"exit=unknown"} else {"exit=$($process.ExitCode)"}
        }
        foreach ($row in [IO.File]::ReadLines($file.FullName)) { Read-LabLine $row }
    }
    "lines=$($counts.lines) errorLines=$($counts.errors) warningLines=$($counts.warnings)"
    @($errorsFound.ToArray()+$warningsFound.ToArray()) | Select-Object -First $Limit
    if ($counts.last -and !$errorsFound.Contains($counts.last) -and !$warningsFound.Contains($counts.last)) { $counts.last }
}




