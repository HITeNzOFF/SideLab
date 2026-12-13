param([string]$Python)
$ErrorActionPreference='Stop'
if (!$Python) {
    $cmd=Get-Command python.exe -CommandType Application -ErrorAction Ignore | Select-Object -First 1
    if ($cmd -and $cmd.Source -notlike '*\Microsoft\WindowsApps\*') { $Python=$cmd.Source }
    else {
        $Python=Get-ChildItem "$env:LOCALAPPDATA/Python/pythoncore-*/python.exe","$env:LOCALAPPDATA/Programs/Python/Python*/python.exe" -ErrorAction Ignore |
            Sort-Object { $_.VersionInfo.FileMajorPart*100+$_.VersionInfo.FileMinorPart } -Descending |
            Select-Object -First 1 -ExpandProperty FullName
    }
}
if (!$Python) {throw 'Python 3.11+ required. Specify -Python with the full path to python.exe.'}
$exe=& $Python -I -B -X utf8 -c 'import sys; sys.exit(1) if sys.version_info < (3,11) else print(sys.executable)'
if ($LASTEXITCODE -or !$exe -or !(Test-Path -LiteralPath $exe -PathType Leaf)) {throw 'Expected Python 3.11+.'}
$exe
