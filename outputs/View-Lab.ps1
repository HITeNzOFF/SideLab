param([switch]$Check,[ValidateRange(1,5)][int]$FrameSeconds=1,[ipaddress]$Address,[int]$GuardId,[long]$Window,[int]$ProcessId,[ValidateRange(1,300)][int]$Seconds=15)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies ((Get-ChildItem "$PSHOME/ref/*.dll").FullName + @("System.Windows.Forms","System.Windows.Forms.Primitives","System.Drawing.Common","System.Private.Windows.Core","System.Private.Windows.GdiPlus")) -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public class LabScreen : Form {
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int l,t,r,b; }
 [StructLayout(LayoutKind.Sequential)] public struct Props {
  public uint flags; public Rect dst,src; public byte opacity; public int visible,client;
 }
 delegate bool Callback(IntPtr h,IntPtr p);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Callback cb, IntPtr p);
 [DllImport("user32.dll")] static extern int GetClassName(IntPtr h,System.Text.StringBuilder s,int n);
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] static extern bool IsWindow(IntPtr h);
 [DllImport("dwmapi.dll")] static extern int DwmRegisterThumbnail(IntPtr dest,IntPtr src,out IntPtr thumb);
 [DllImport("dwmapi.dll")] static extern int DwmUpdateThumbnailProperties(IntPtr t,ref Props p);
 [DllImport("dwmapi.dll")] static extern int DwmUnregisterThumbnail(IntPtr t);
 public LabScreen(){DoubleBuffered=true;}
 protected override bool ShowWithoutActivation { get {return true;} }
 IntPtr thumb,source,child;
 public void Connect(IntPtr h,bool whole){
  source=h;
  child=h;
  Marshal.ThrowExceptionForHR(DwmRegisterThumbnail(Handle,h,out thumb));
  Render();
  var timer=new Timer();timer.Interval=1000;
  timer.Tick+=delegate {if(!IsWindow(source)||!IsWindow(child)||!IsWindowVisible(source)){timer.Stop();Close();}else Render();};
  timer.Start();
  FormClosed+=delegate {timer.Dispose();DwmUnregisterThumbnail(thumb);};
 }
 void Render(){
  Rect a,b; GetWindowRect(source,out a);GetWindowRect(child,out b);
  int w=b.r-b.l,h=b.b-b.t;
  if(w<=0||h<=0)return;
  var p=new Props();p.visible=1;p.opacity=255;
  p.src=new Rect{l=b.l-a.l,t=b.t-a.t,r=b.r-a.l,b=b.b-a.t};
  double scale=Math.Min((double)Width/w,(double)Height/h);
  int x=(Width-(int)Math.Round(w*scale))/2,y=(Height-(int)Math.Round(h*scale))/2;
  p.dst=new Rect{l=x,t=y,r=Width-x,b=Height-y};
  p.flags=15;
  Marshal.ThrowExceptionForHR(DwmUpdateThumbnailProperties(thumb,ref p));
 }
}
"@
$screen=[Windows.Forms.Screen]::AllScreens | Where-Object { !$_.Primary } | Select-Object -First 1
if(!$screen){throw 'No second monitor'}
if ($Window) {
    if ($ProcessId -le 0 -or $Window -le 0) {throw 'Expected process id'}
    $match=& "$PSScriptRoot/Host-Lab.ps1" list -ProcessId $ProcessId | Where-Object Window -eq $Window
    if (!$match -or [LabHostWindows]::IsIconic([IntPtr]$Window)) {throw 'Invalid or minimized target'}
    $vm=@{MainWindowHandle=[IntPtr]$Window}
} else {
if (!$Address -or !$GuardId) { throw "Use Start-Lab.ps1" }
}
$form=[LabScreen]::new()
$form.Text='SideLab — View'
if ($Window) {
    $form.Text='SideLab — Preview'
    $form.ShowInTaskbar=$false
}
$form.FormBorderStyle='None'
$form.StartPosition='Manual'
$form.Bounds=$screen.Bounds
$form.BackColor=[Drawing.Color]::Black
$form.KeyPreview=$true
$form.Add_KeyDown({if($_.KeyCode -eq 'Escape'){$form.Close()}})
if (!$Window) {
    $guard=Get-Process -Id $GuardId
    $work=Join-Path (Split-Path $PSScriptRoot) work
    $psi=[Diagnostics.ProcessStartInfo]::new((Get-Command ssh.exe).Source)
    $psi.UseShellExecute=$false
    $psi.CreateNoWindow=$true
    $psi.RedirectStandardOutput=$true
    $psi.WorkingDirectory=$work
    $cmd='export DISPLAY=:0 XAUTHORITY=/home/lab/.Xauthority; while :; do scrot --format jpg -q 92 -o - | base64 -w0 || break; echo; sleep ' + $FrameSeconds + '; done'
    foreach ($arg in @('-n','-i','./labkey','-o','IdentitiesOnly=yes','-o','BatchMode=yes','-o','ConnectTimeout=5','-o','HostKeyAlias=codex-lab','-o','UserKnownHostsFile=./lab_host','-o','StrictHostKeyChecking=yes',"lab@$Address",$cmd)) { $psi.ArgumentList.Add($arg) }
    $stream=[Diagnostics.Process]::Start($psi)
    $form.BackgroundImageLayout='Zoom'
    $form.BackColor=[Drawing.Color]::FromArgb(14,15,17)
    $timer=[Windows.Forms.Timer]::new()
    $timer.Interval=125
    function Read-LabFrame {
        $line=$script:pending.GetAwaiter().GetResult()
        if (!$line) {throw 'No frame'}
        $buffer=[IO.MemoryStream]::new([Convert]::FromBase64String($line))
        try {
            $frame=[Drawing.Image]::FromStream($buffer)
            try {
                if ($frame.Width -ne 1920 -or $frame.Height -ne 1080) {throw 'Unexpected display size'}
                $old=$form.BackgroundImage
                $form.BackgroundImage=[Drawing.Bitmap]::new($frame)
                if ($old) {$old.Dispose()}
            } finally {$frame.Dispose()}
        } finally {$buffer.Dispose()}
        $script:pending=$stream.StandardOutput.ReadLineAsync()
        $script:lastFrame=[datetime]::UtcNow
    }
    $timer.Add_Tick({
        try {
            if ($guard.HasExited -or $stream.HasExited -or ([datetime]::UtcNow-$script:lastFrame).TotalSeconds -gt 8) {$form.Close(); return}
            if ($script:pending.IsCompleted) { Read-LabFrame }
        } catch { $form.Close() }
    })
    try {
        $script:pending=$stream.StandardOutput.ReadLineAsync()
        if (!$script:pending.Wait(8000)) {throw 'Lab display timeout'}
        Read-LabFrame
        $timer.Start()
        if (!$Check) {[Windows.Forms.Application]::Run($form)}
    } finally {
        $timer.Dispose()
        if (!$stream.HasExited) {$stream.Kill()}
        $stream.Dispose()
        $form.Dispose()
    }
    return
}
$form.Connect($vm.MainWindowHandle,$true)
if ($Window) {

    $timer=[Windows.Forms.Timer]::new()
    $timer.Interval=$Seconds*1000
    $timer.Add_Tick({$form.Close()})
    $timer.Start()
}
if($Check){$form.Dispose(); return}
[Windows.Forms.Application]::Run($form)
