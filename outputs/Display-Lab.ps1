param([switch]$Edit,[switch]$Check,[string]$File=(Join-Path (Split-Path $PSScriptRoot) 'work/display.json'),
      [object[]]$Screens,[object]$Owner)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
if (!$Screens) {$Screens=[Windows.Forms.Screen]::AllScreens}
$primary=$Screens | Where-Object Primary | Select-Object -First 1
$secondary=$Screens | Where-Object {!$_.Primary} | Select-Object -First 1
$modes=@('Auto','Second','Window','Compact','Headless')
$cfg=@{mode='Auto';idleMinutes=5;frameSeconds=1}
if (Test-Path -LiteralPath $File) {
    $settings=Get-Content -LiteralPath $File -Raw | ConvertFrom-Json -AsHashtable
    if ($settings -isnot [hashtable]) {throw 'Expected display settings object'}
    foreach ($key in $settings.Keys) {
        $v=$settings[$key]
        if ($key -eq 'mode') {
            if ($v -isnot [string] -or $v -notin $modes) {throw 'Invalid display mode'}
            $cfg.mode=($modes | Where-Object {$_ -eq $v})
            continue
        }
        if ($v -isnot [long] -and $v -isnot [int]) {throw "Expected integer for $key"}
        switch ($key) {
            idleMinutes {if ($v -lt 1 -or $v -gt 120) {throw 'idleMinutes must be 1..120'}}
            frameSeconds {if ($v -lt 1 -or $v -gt 5) {throw 'frameSeconds must be 1..5'}}
            default {throw "Unknown display setting $key"}
        }
        $cfg[$key]=$v
    }
}
function Save-LabDisplay {
    param($File,$cfg)
    [void][IO.Directory]::CreateDirectory((Split-Path $File))
    $tmp="$File.$([guid]::NewGuid()).tmp"
    try {
        $cfg | ConvertTo-Json | Set-Content -LiteralPath $tmp -Encoding utf8NoBOM
        [IO.File]::Move($tmp,$File,$true)
    } finally { [IO.File]::Delete($tmp) }
}
if ($Edit) {
    $ru=(Get-UICulture).TwoLetterISOLanguageName -eq 'ru'
    $form=[Windows.Forms.Form]::new()
    $form.Text='SideLab   /   Display'
    $form.ClientSize=[Drawing.Size]::new(486,306)
    $form.FormBorderStyle='FixedDialog'
    $form.StartPosition=if ($Owner) {'CenterParent'} else {'CenterScreen'}
    $form.MaximizeBox=$false
    $form.BackColor=[Drawing.Color]::FromArgb(24,25,29)
    $form.ForeColor=[Drawing.Color]::Gainsboro
    $form.Font=[Drawing.Font]::new('Segoe UI',10)
    function Add-LabField($type,$text,$x,$y,$w) {
        $item=New-Object "System.Windows.Forms.$type"
        $item.SetBounds($x,$y,$w,30)
        $item.Text=$text
        $item.ForeColor=$form.ForeColor
        $item.BackColor=if ($type -eq 'Label') {$form.BackColor} else {[Drawing.Color]::FromArgb(44,46,54)}
        $form.Controls.Add($item)
        $item
    }
    $null=Add-LabField Label 'Display mode' 24 20 430
    $mode=Add-LabField ComboBox '' 24 48 438
    $mode.DropDownStyle='DropDownList'
    $mode.FlatStyle='Flat'
    $mode.Items.AddRange(@('Auto   /   Second screen or compact','Second screen   /   Window if disconnected','Window   /   Resizable','Compact   /   Bottom right','Headless   /   No viewer'))
    $mode.SelectedIndex=$modes.IndexOf($cfg.mode)
    $null=Add-LabField Label 'Frame delay (seconds)' 24 100 300
    $null=Add-LabField Label 'VM idle timeout (minutes)' 24 142 300
    $frame=Add-LabField NumericUpDown '' 352 96 110
    $idle=Add-LabField NumericUpDown '' 352 138 110
    $frame.Minimum=1;$frame.Maximum=5;$frame.Value=$cfg.frameSeconds
    $idle.Minimum=1;$idle.Maximum=120;$idle.Value=$cfg.idleMinutes
    $null=Add-LabField Label 'Mode applies now. Timers apply next session.' 24 194 440
    $save=Add-LabField Button 'Save' 342 246 120
    $save.DialogResult='OK'
    $cancel=Add-LabField Button 'Cancel' 210 246 120
    $cancel.DialogResult='Cancel'
    $form.AcceptButton=$save
    $form.CancelButton=$cancel
    if ($ru) {
        $form.Text='SideLab   /   Настройки'
        $form.Controls[0].Text='Режим просмотра'
        $mode.Items.Clear()
        $mode.Items.AddRange(@('Авто   /   Второй экран или компактное окно','Второй экран   /   Если недоступен — окно','Окно   /   Изменяемый размер','Компактный   /   Внизу справа','Фоновый   /   Без окна'))
        $mode.SelectedIndex=$modes.IndexOf($cfg.mode)
        $form.Controls[2].Text='Интервал между кадрами, с'
        $form.Controls[3].Text='Сон ВМ после простоя, мин'
        $form.Controls[6].Text='Режим меняется сразу, таймеры — при запуске.'
        $save.Text='Сохранить'
        $cancel.Text='Отмена'
    }
    $save.FlatStyle=$cancel.FlatStyle='Flat'
    if (!('LabDarkTitle' -as [type])) {
        Add-Type 'public class LabDarkTitle { [System.Runtime.InteropServices.DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(System.IntPtr h,int attr,ref int value,int size); }'
    }
    $dark=1
    [void][LabDarkTitle]::DwmSetWindowAttribute($form.Handle,20,[ref]$dark,4)
    try {
        if ($Check) {
            if ($mode.SelectedIndex -lt 0 -or $mode.Items.Count -ne 5) {throw 'Invalid mode selector'}
            return
        }
        $answer=if ($Owner) {$form.ShowDialog($Owner)} else {$form.ShowDialog()}
        if ($answer -eq 'OK') {
            $cfg.mode=$modes[$mode.SelectedIndex]
            $cfg.frameSeconds=[int]$frame.Value
            $cfg.idleMinutes=[int]$idle.Value
            Save-LabDisplay $File $cfg
        }
    } finally {$form.Dispose()}
    return
}
if ($cfg.mode -eq 'Auto') {$cfg.mode=if ($secondary) {'Second'} else {'Compact'}}
if ($cfg.mode -eq 'Second' -and !$secondary) {$cfg.mode='Window'}
$cfg.screen=if ($cfg.mode -eq 'Second') {$secondary} else {$primary}
[pscustomobject]$cfg
