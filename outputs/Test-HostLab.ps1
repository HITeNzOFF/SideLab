#requires -Version 7.4
param([switch]$Fixture,[switch]$Separate)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
if ($Fixture) {
    Add-Type -ReferencedAssemblies ((Get-ChildItem "$PSHOME/ref/*.dll").FullName + @("System.Windows.Forms","System.Windows.Forms.Primitives","System.Drawing.Common","System.Private.Windows.Core","System.Private.Windows.GdiPlus")) -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class LabTestWindow : System.Windows.Forms.Form {
    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
    struct WC { public uint style; public IntPtr proc; public int cls,win; public IntPtr instance,icon,cursor,brush,menu; public IntPtr name; }
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool GetClassInfo(IntPtr instance,string name,out WC wc);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern ushort RegisterClass(ref WC wc);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern IntPtr GetModuleHandle(string name);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowEx(int ex,string cls,string text,int style,int x,int y,int w,int h,IntPtr parent,IntPtr id,IntPtr instance,IntPtr data);
    protected override void OnShown(EventArgs e) {
        base.OnShown(e);
        WC wc;
        if(!GetClassInfo(IntPtr.Zero,"Button",out wc)) throw new Exception("button");
        wc.name=Marshal.StringToHGlobalUni("TButton"); wc.instance=GetModuleHandle(null);
        if(RegisterClass(ref wc)==0 || CreateWindowEx(0,"TButton","Native test",0x50000000,180,60,150,42,Handle,(IntPtr)543,wc.instance,IntPtr.Zero)==IntPtr.Zero) throw new Exception("fixture");
    }
    protected override void WndProc(ref System.Windows.Forms.Message m) {
        if(m.Msg==0x111 && m.WParam.ToInt64()==543) Controls["Status"].Text="Native passed";
        base.WndProc(ref m);
    }
    protected override System.Windows.Forms.CreateParams CreateParams {
        get { var p=base.CreateParams; p.ExStyle|=0x08000000; return p; }
    }
    protected override bool ShowWithoutActivation { get {return true;} }
}
"@
    $form=[LabTestWindow]::new()
    $form.Text="Lab UI test $PID"
    $form.FormBorderStyle='None'
    $form.ShowInTaskbar=$false
    $form.StartPosition='Manual'
    $form.Bounds=[Drawing.Rectangle]::new(-2000,-1900,380,168)
    $form.BackColor=[Drawing.Color]::FromArgb(24,25,29)
    $form.ForeColor=[Drawing.Color]::White
    $form.Font=[Drawing.Font]::new('Segoe UI',11)
    $label=[Windows.Forms.Label]::new()
    $label.SetBounds(18,18,340,32)
    $label.Name='Status'
    $label.Text='Lab / Ready'
    $button=[Windows.Forms.Button]::new()
    $button.SetBounds(18,60,145,42)
    $button.Text='Run test'
    $button.Add_Click({$label.Text='Lab / Passed'})
    $box=[Windows.Forms.CheckBox]::new()
    $box.SetBounds(18,115,300,40)
    $box.Text='Preview'
    $box.Add_CheckedChanged({$label.Text='Preview '+$box.Checked})
    $form.Controls.AddRange(@($label,$button,$box))
    if ($Separate) {
        $form.Bounds=[Drawing.Rectangle]::new(40,40,380,230)
        $field=[Windows.Forms.TextBox]::new()
        $field.AccessibleName='Test field'
        $field.SetBounds(18,170,290,36)
        $field.Add_TextChanged({$label.Text=$field.Text})
        $form.Controls.Add($field)
    }
    $timer=[Windows.Forms.Timer]::new()
    $timer.Interval=30000
    $timer.Add_Tick({$form.Close()})
    $timer.Start()
    [Windows.Forms.Application]::Run($form)
    return
}
$api=Join-Path $PSScriptRoot Host-Lab.ps1
& $api list -ProcessId $PID |Out-Null
$initial=[LabHostWindows]::GetForegroundWindow()
$png=Join-Path $env:TEMP ("lab-"+[guid]::NewGuid()+".png")
$child=Start-Process (Get-Process -Id $PID).Path -WindowStyle Hidden -ArgumentList "-NoProfile -File `"$PSCommandPath`" -Fixture" -PassThru
try {
    for ($i=0;$i -lt 50;$i++) {
        $windows=@(& $api list -ProcessId $child.Id | Where-Object Title -eq "Lab UI test $($child.Id)")
        if ($windows.Count -eq 1){break}
        Start-Sleep -Milliseconds 150
    }
    if ($windows.Count -ne 1){throw 'No test window'}
    $argsLab=@{Window=$windows[0].Window;ProcessId=$child.Id}
    if ($env:SIDELAB_TEST_EXE) {
        $native=& $env:SIDELAB_TEST_EXE host $child.Id | ConvertFrom-Json
        if ($argsLab.Window -notin $native.Window) {throw 'Native window lookup'}
        $tree='{"action":"tree"}' | & $env:SIDELAB_TEST_EXE host $child.Id $argsLab.Window | ConvertFrom-Json
        if ('Run test' -notin $tree.controls.Name) {throw 'Native tree'}
        'PASS native host target'
    }
    $beforeView=[LabHostWindows]::GetForegroundWindow()
    & "$PSScriptRoot/View-Lab.ps1" @argsLab -Check
    "Preview check kept foreground: $($beforeView -eq [LabHostWindows]::GetForegroundWindow())"
    $nodes=& $api tree @argsLab
    if (!$nodes) { throw "No elements found" }
    $btn=$nodes|Where-Object Name -eq 'Run test'
    $cb=$nodes|Where-Object Name -eq 'Preview'
    if (!$btn.Invoke -or !$cb.Toggle){throw 'Patterns missing'}
    $ui="$PSScriptRoot/UI-Lab.ps1"
    $short=@(& $ui @argsLab)
    if ((& $ui @argsLab -Previous $short) -ne 'unchanged') {throw 'Delta failed'}
    $old=($nodes | ConvertTo-Json -Compress).Length
    "Window chars: $old -> $(($short -join [Environment]::NewLine).Length)"
    $recipe=@(
        @{Action='wait';Name='Lab / Ready'}
        @{Action='invoke';Name=$btn.Name;Control=$btn.Control;Expect='Lab / Passed'}
        @{Action='toggle';Name=$cb.Name;Control=$cb.Control;Expect='On'}
    )
    if ((& $ui @argsLab -Steps $recipe) -ne 'verified=3'){throw 'Batch failed'}
    $delta=@(& $ui @argsLab -Previous $short)
    if (!($delta -match 'toggle/On')) {throw 'Missing delta'}
    & $ui @argsLab -Steps @(@{Action='toggle';Name=$cb.Name;Control=$cb.Control;Expect='Off'})
    & $api shot @argsLab -Crop 18,18,200,30 -OutFile $png | Out-Null
    $crop=[Drawing.Bitmap]::new($png)
    try {if ($crop.Width -ne 200 -or $crop.Height -ne 30) {throw 'Crop failed'}} finally {$crop.Dispose()}
    Remove-Item -LiteralPath $png
    $denied=$false
    try { & $api invoke @argsLab -Name 'Wrong name' -Control $btn.Control } catch { $denied=$_.Exception.Message -like 'Require one exact*' }
    if (!$denied){throw 'Wrong target accepted'}
    $r=& $api invoke @argsLab -Name $btn.Name -Control $btn.Control
    if (!$r.Dispatched -or $r.FocusChanged -or 'Lab / Passed' -notin (& $api tree @argsLab).Name){throw 'Button test failed'}
    $r=& $api toggle @argsLab -Name $cb.Name -Control $cb.Control
    if (!$r.Dispatched -or $r.FocusChanged -or 'Preview True' -notin (& $api tree @argsLab).Name){throw 'Toggle test failed'}
    if (!$r.ToggleVerified){throw 'Toggle not verified'}
    $native=$nodes | Where-Object Name -eq 'Native test'
    if (!$native.NativePush -or $native.Invoke){throw "Missing native-only button $($native|ConvertTo-Json -Compress)"}
    $r=& $api invoke @argsLab -Name $native.Name -Control $native.Control
    if (!$r.Dispatched -or $r.FocusChanged -or 'Native passed' -notin (& $api tree @argsLab).Name){throw "TButton: $($r|ConvertTo-Json -Compress) $((& $api tree @argsLab).Name)"}
    'PASS: TButton without UIA Invoke'
    if ((& $api tree @argsLab | Where-Object Control -eq $cb.Control).State -ne 'On'){throw 'Missing toggle state'}
    & $api shot @argsLab -OutFile $png | Out-Null
    $image=[Drawing.Bitmap]::new($png)
    try {
        $pixels=0
        for ($y=18;$y -lt 50;$y++){for($x=18;$x -lt 250;$x++){if ($image.GetPixel($x,$y).R -gt 120){$pixels++}}}
        if ($pixels -lt 30){throw 'Blank capture'}
        "PASS: screenshot $($image.Width)x$($image.Height), label pixels $pixels"
    } finally { $image.Dispose() }
    "PASS: exact match, invoke, toggle, readback. Same foreground: $($initial -eq [LabHostWindows]::GetForegroundWindow())"
} finally {
    if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
    if (Test-Path -LiteralPath $png){Remove-Item -LiteralPath $png}
}
