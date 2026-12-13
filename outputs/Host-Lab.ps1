#requires -Version 7.4
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory,Position=0)][ValidateSet('list','tree','shot','set','invoke','toggle')][string]$Action,
    [long]$Window,[int]$ProcessId,[string]$ProcessName,
    [string]$Control,[string]$Value,[string]$Name,[string]$OutFile,[int[]]$Crop,[string]$Filter,[switch]$Buttons,[switch]$AsBase64
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Drawing
if (!('LabHostWindows' -as [type])) {
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class LabHostWindows {
    delegate bool Callback(IntPtr h,IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback,IntPtr param);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int pid);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,[Out] int[] rect);
    [DllImport("user32.dll",SetLastError=true)] public static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,IntPtr wp,IntPtr lp,uint flags,uint timeout,out IntPtr result);
    [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h,int field);
    [DllImport("user32.dll")] public static extern bool IsChild(IntPtr parent,IntPtr child);
    public static Dictionary<long,int> Windows(int filter) {
        var result=new Dictionary<long,int>();
        EnumWindows(delegate(IntPtr h,IntPtr p){
            int id;
            GetWindowThreadProcessId(h,out id);
            if ((filter==0 || filter==id) && IsWindowVisible(h)) result[h.ToInt64()]=id;
            return true;
        },IntPtr.Zero);
        return result;
    }
}
"@
}
function Confirm-LabWindow {
    if ($Window -le 0 -or $ProcessId -le 0 -or [LabHostWindows]::Windows($ProcessId)[$Window] -ne $ProcessId) {
        throw 'Window not found or PID mismatch. Refresh list.'
    }
}
$element=[Windows.Automation.AutomationElement]
if ($Action -eq 'list') {
    if (!$ProcessName -and $ProcessId -le 0) {throw 'Specify the exact process name or PID.'}
    $ids=if ($ProcessId -gt 0) {$ProcessId} else { (Get-Process | Where-Object ProcessName -eq $ProcessName).Id }
    foreach ($id in $ids) {
        $p=Get-Process -Id $id -ErrorAction SilentlyContinue
        if (!$p -or ($ProcessName -and $p.ProcessName -ne $ProcessName)) {continue}
        foreach ($h in [LabHostWindows]::Windows($id).Keys) {
            $info=$element::FromHandle([IntPtr]$h).Current
            [pscustomobject]@{Window=$h;ProcessId=$id;Process=$p.ProcessName;Title=$info.Name;Class=$info.ClassName}
        }
    }
    return
}
Confirm-LabWindow
$h=[IntPtr]$Window
if ($Action -eq 'shot') {
    if (!$AsBase64 -and (!$OutFile -or $OutFile -notlike '*.png' -or (Test-Path -LiteralPath $OutFile))){throw 'Choose a new PNG path.'}
    if ([LabHostWindows]::IsIconic($h)){throw 'Cannot capture a minimized window without restoring it.'}
    $rect=[int[]]::new(4)
    if (![LabHostWindows]::GetWindowRect($h,$rect)){throw 'Window bounds unavailable.'}
    $width=$rect[2]-$rect[0]
    $height=$rect[3]-$rect[1]
    if ($width -le 0 -or $height -le 0 -or $width*$height -gt 36000000){throw 'Invalid capture size.'}
    $bitmap=[Drawing.Bitmap]::new($width,$height)
    try {
        $g=[Drawing.Graphics]::FromImage($bitmap)
        try {
            $dc=$g.GetHdc()
            try { $ok=[LabHostWindows]::PrintWindow($h,$dc,2) }
            finally { $g.ReleaseHdc($dc) }
        } finally { $g.Dispose() }
        Confirm-LabWindow
        if (!$ok){throw 'Window capture unsupported. No desktop fallback.'}
        if ($Crop) {
            if ($Crop.Count -ne 4) {throw 'Expected X,Y,width,height'}
            $x,$y,$w,$heightCrop=$Crop
            if ($x -lt 0 -or $y -lt 0 -or $w -lt 1 -or $heightCrop -lt 1 -or $w -gt $width-$x -or $heightCrop -gt $height-$y) {throw 'Outside window'}
            $area=[Drawing.Rectangle]::new($x,$y,$w,$heightCrop)
            $piece=$bitmap.Clone($area,$bitmap.PixelFormat)
            $bitmap.Dispose()
            $bitmap=$piece
        }
        if ($AsBase64) {
            $memory=[IO.MemoryStream]::new()
            try {
                $bitmap.Save($memory,[Drawing.Imaging.ImageFormat]::Png)
                return [Convert]::ToBase64String($memory.ToArray())
            } finally {$memory.Dispose()}
        }
        $path=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutFile)
        $file=[IO.File]::Open($path,'CreateNew','Write')
        try {$bitmap.Save($file,[Drawing.Imaging.ImageFormat]::Png)} finally {$file.Dispose()}
        Get-Item -LiteralPath $path
    } finally {$bitmap.Dispose()}
    return
}
$root=$element::FromHandle($h)
if ($root.Current.ProcessId -ne $ProcessId){throw 'UI Automation PID mismatch.'}
$buttonClass='^(Button|WindowsForms\d+\.BUTTON\..*|TButton|TBitBtn|TCheckBox|TRadioButton)$'
$invoke=[Windows.Automation.InvokePattern]::Pattern
$toggle=[Windows.Automation.TogglePattern]::Pattern
$valuePattern=[Windows.Automation.ValuePattern]::Pattern
$condition=[Windows.Automation.PropertyCondition]::new($element::ProcessIdProperty,$ProcessId)
$nodes=$root.FindAll([Windows.Automation.TreeScope]::Descendants,$condition)
function Test-LabPushButton($info) {
    if (!$info.NativeWindowHandle -or $info.ClassName -notmatch '^(Button|TButton|TBitBtn|WindowsForms\d+\.BUTTON\..*)$') {return $false}
    $style=[LabHostWindows]::GetWindowLong([IntPtr]$info.NativeWindowHandle,-16)
    return ($style -ne 0 -and ($style -band 15) -in 0,1 -and [LabHostWindows]::IsChild($h,[IntPtr]$info.NativeWindowHandle))
}
$found=@()
foreach ($node in $nodes) {
    $id=$node.GetRuntimeId() -join '.'
    if ($Action -ne 'tree' -and $id -cne $Control){continue}
    $info=$node.Current
    if ($info.IsPassword){continue}
    if ($Action -eq 'tree') {
        if ($Buttons -and $info.ClassName -notmatch $buttonClass) {continue}
        if ($Filter -and !$info.Name.Contains($Filter,[StringComparison]::OrdinalIgnoreCase)) {continue}
        $patterns=$node.GetSupportedPatterns()
        $state=if ($toggle -in $patterns){$node.GetCurrentPattern($toggle).Current.ToggleState.ToString()}
        [pscustomobject]@{Control=$id;Type=$info.ControlType.ProgrammaticName.Split('.')[-1];Name=$info.Name;Class=$info.ClassName;Editable=($info.ControlType -eq [Windows.Automation.ControlType]::Edit -and $valuePattern -in $patterns -and !$node.GetCurrentPattern($valuePattern).Current.IsReadOnly);ButtonCandidate=($info.NativeWindowHandle -ne 0 -and $info.ClassName -match $buttonClass);State=$state;AutomationId=$info.AutomationId;Enabled=$info.IsEnabled;Offscreen=$info.IsOffscreen;NativePush=(Test-LabPushButton $info);Invoke=$invoke -in $patterns;Toggle=$toggle -in $patterns}
    } elseif ($Name -and $info.Name -ceq $Name) { $found+=$node }
}
if ($Action -eq 'tree'){return}
if ($found.Count -ne 1){throw 'Require one exact control ID and nonempty name from a fresh tree.'}
$target=$found[0]
if ($Action -eq 'set') {
    if (!$Value -or $Value.Length -gt 1024 -or $Value -match '[\x00-\x1F]') {throw 'Expected one short line'}
    if (!$PSCmdlet.ShouldProcess("PID $ProcessId / HWND $Window / $Name",'Replace text')) {return}
    Confirm-LabWindow
    $info=$target.Current
    if ($info.ProcessId -ne $ProcessId -or $info.Name -cne $Name -or $info.ControlType -ne [Windows.Automation.ControlType]::Edit -or !$info.IsEnabled -or $info.IsOffscreen -or $info.IsPassword -or [LabHostWindows]::IsIconic($h)) {throw 'Invalid edit field'}
    $pattern=$target.GetCurrentPattern($valuePattern)
    if ($pattern.Current.IsReadOnly) {throw 'Read-only field'}
    $before=[LabHostWindows]::GetForegroundWindow()
    $pattern.SetValue($Value)
    Confirm-LabWindow
    $verified=($target.GetCurrentPattern($valuePattern).Current.Value -ceq $Value)
    [pscustomobject]@{Verified=$verified;FocusChanged=($before -ne [LabHostWindows]::GetForegroundWindow())}
    return
}
$pattern=if ($Action -eq 'invoke'){$invoke}else{$toggle}
$nativeOnly=$pattern -notin $target.GetSupportedPatterns()
if ($nativeOnly -and ($Action -ne 'invoke' -or !(Test-LabPushButton $target.Current))) {throw 'Unsupported control action.'}
if ($Action -eq 'invoke' -and $toggle -in $target.GetSupportedPatterns()) {throw 'Use toggle for stateful controls.'}
$oldState=if ($Action -eq 'toggle') {$target.GetCurrentPattern($toggle).Current.ToggleState.ToString()}
if (!$PSCmdlet.ShouldProcess("PID $ProcessId / HWND $Window / $Name",$Action)){return}
Confirm-LabWindow
$info=$target.Current
if ($info.ProcessId -ne $ProcessId -or $info.Name -cne $Name -or !$info.IsEnabled -or $info.IsOffscreen -or $info.IsPassword -or [LabHostWindows]::IsIconic($h)){throw 'Control changed, disabled or offscreen.'}
$before=[LabHostWindows]::GetForegroundWindow()
$button=[IntPtr]$info.NativeWindowHandle
if ($button -eq [IntPtr]::Zero -or $info.ClassName -notmatch $buttonClass -or ![LabHostWindows]::IsChild($h,$button)) {throw "No background support for $($info.ClassName)"}
$current=$element::FromHandle($button)
if ($current.Current.ProcessId -ne $ProcessId -or ($current.GetRuntimeId() -join '.') -cne $Control) {throw 'Button identity changed.'}
if ($current.Current.Name -cne $Name -or ($nativeOnly -and !(Test-LabPushButton $current.Current))) { throw 'Target changed.' }
$result=[IntPtr]::Zero
if ([LabHostWindows]::SendMessageTimeout($button,0xF5,[IntPtr]::Zero,[IntPtr]::Zero,0x22,1500,[ref]$result) -eq [IntPtr]::Zero) {throw 'Button outcome unknown; inspect before retrying.'}
Start-Sleep -Milliseconds 250
$changed=($before -ne [LabHostWindows]::GetForegroundWindow())
$open=[LabHostWindows]::Windows($ProcessId)[$Window] -eq $ProcessId
$newState=$null
if ($open -and $Action -eq 'toggle') {
    try {
        $fresh=$element::FromHandle($button)
        if ($fresh.Current.ProcessId -eq $ProcessId -and ($fresh.GetRuntimeId() -join '.') -ceq $Control -and $fresh.Current.Name -ceq $Name) {
            $newState=$fresh.GetCurrentPattern($toggle).Current.ToggleState.ToString()
        }
    } catch { $newState=$null }
}
[pscustomobject]@{Dispatched=$true;Action=$Action;Control=$Control;FocusChanged=$changed;WindowOpen=$open;Before=$oldState;After=$newState;ToggleVerified=($null -ne $newState -and $newState -ne $oldState)}
