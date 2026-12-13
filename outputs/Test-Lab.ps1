$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
if (!('FocusCheck' -as [type])) {
 Add-Type 'using System; using System.Runtime.InteropServices; public class FocusCheck { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); }'
}
$test=@'
set -eu
d=$(mktemp -d)
xterm -bg "#111418" -fg "#c6c9cc" -fa monospace -fs 13 -title "Input-TOKEN" -geometry 54x8+160+240 -e timeout 15 sh -c 'head -n 6 > "$1"' sh "$d/result" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; rm -f "$d/result" "$d/expected"; rmdir "$d"' EXIT
w=$(timeout 6 xdotool search --sync --onlyvisible --name "^Input-TOKEN$" | head -1)
test -n "$w"
xdotool windowactivate --sync "$w"
echo "start TOKEN $(date +%s%N)"
for i in 1 2 3 4 5 6; do
    test "$(xdotool getactivewindow)" = "$w"
    xdotool mousemove --window "$w" "$((40+i*42))" "$((20+i*14))" click 1
    test "$(xdotool getactivewindow)" = "$w"
    echo "LAB-TOKEN-$i" >> "$d/expected"
    xdotool type --delay 18 "LAB-TOKEN-$i"
    xdotool key Return
done
wait "$pid"
cmp "$d/expected" "$d/result"
echo "pass TOKEN $(date +%s%N)"
'@
$runner=Join-Path $PSScriptRoot Invoke-Lab.ps1
foreach ($count in 1,2) {
    $jobs=foreach ($i in 1..$count) {
        $command=$test.Replace('TOKEN',[guid]::NewGuid().ToString('N').Substring(0,8)).Replace("`r",'')
        Start-ThreadJob -ArgumentList $runner,$command -ScriptBlock {param($file,$cmd) & $file $cmd -Task "Input isolation test"}
    }
    $focus=[FocusCheck]::GetForegroundWindow()
    $cursor=[Windows.Forms.Cursor]::Position
    $viewers=@(Get-Process pwsh,vmconnect -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like 'Codex-Lab *' -or $_.MainWindowTitle -eq 'SideLab — View' } | Select-Object -ExpandProperty MainWindowHandle)
    $samples=$changes=$moves=$viewerActivations=0
    try {
        do {
            Start-Sleep -Milliseconds 20
            $now=[FocusCheck]::GetForegroundWindow()
            $point=[Windows.Forms.Cursor]::Position
            if ($now -ne $focus) { $changes++; if ($now -in $viewers) { $viewerActivations++ } }
            if ($point -ne $cursor) { $moves++ }
            $focus=$now
            $cursor=$point
            $samples++
        } while ($jobs.State -contains 'Running' -or $jobs.State -contains 'NotStarted')
        $lines=@($jobs | Receive-Job)
        if ((& "$PSScriptRoot/Display-Lab.ps1").mode -ne 'Headless' -and @(Get-Process pwsh | Where-Object MainWindowTitle -eq 'SideLab — View').Count -ne 1) { throw 'Expected one Lab viewer' }
        $lines
        if (@($lines -match '^pass ').Count -ne $count) { throw 'Input mismatch' }
        $order=$lines | Sort-Object { [long]($_.Split(' ')[2]) } | ForEach-Object { $_.Split(' ')[0] }
        if (($order -join ' ') -ne (('start pass '*$count).Trim())) { throw 'Overlapping input' }
        "Jobs=$count samples=$samples WindowsFocusChanges=$changes WindowsCursorChanges=$moves ViewerActivations=$viewerActivations"
    } finally { $jobs | Remove-Job -Force }
}
