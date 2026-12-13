param([Parameter(Mandatory)][ValidateSet('list','tree','watch','focus','shot','click','type','key','scroll','drag','close')][string]$Action,
[string]$Window,[int]$ProcessId,[string[]]$Values=@(),[string]$OutFile)
$ErrorActionPreference='Stop'
$lab=Join-Path $PSScriptRoot Invoke-Lab.ps1
$cmd="cd ~/.local/lab && ./access-env python3 window.py $Action"
if ($Action -eq 'list') {
    # wmctrl may crash when only the Lab desktop is mapped.
    $probe='w=$(xdotool search --onlyvisible --name .); if test "$(xdotool getwindowname "$w" 2>/dev/null)" = "Lab desktop"; then echo "$w"; else '+$cmd+'; fi'
    $result=& $lab -Background $probe
    if ($result -match '^\d+$') {
        [pscustomobject]@{id=('0x{0:x8}' -f [int]$result);pid=0;app='tk.Tk';title='Lab desktop';size=@('1920','1080')}
    } else { $result | ConvertFrom-Json }
    return
}
if ($Window -notmatch '^(0x[\da-fA-F]+|\d+)$' -or $ProcessId -le 1) {throw 'Provide window ID and PID from list'}
$cmd+=" $Window $ProcessId"
foreach($v in $Values){$cmd+=" '"+$v.Replace("'","'\''")+"'"}
if($Action -in 'tree','watch'){ & $lab -Background $cmd; return }
if($Action -eq 'close'){ & $lab -Task 'Closing window' $cmd; return }
if(!$OutFile){throw 'Provide a new PNG path for the result'}
$path=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutFile)
if((Test-Path -LiteralPath $path) -or $path -notlike '*.png'){throw 'Choose a new PNG file'}
$png=& $lab -Task "Debian window · $Action" $cmd
$bytes=[Convert]::FromBase64String($png)
$file=[IO.File]::Open($path,'CreateNew','Write')
try {$file.Write($bytes,0,$bytes.Length)} finally {$file.Dispose()}
Get-Item -LiteralPath $path

