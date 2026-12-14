param([ValidatePattern('^CodexLab_[0-9a-f]{32}\z')][string]$Desktop,[switch]$Check,[ValidateRange(1,5)][int]$FrameSeconds=1,[ipaddress]$Address,[int]$GuardId,[long]$Window,[int]$ProcessId,[ValidateRange(1,300)][int]$Seconds=15)
$ErrorActionPreference='Stop'
$settingsScript="$PSScriptRoot/Display-Lab.ps1"
$settingsFile=Join-Path (Split-Path (Split-Path $settingsScript)) 'work/display.json'
$script:stamp=[IO.File]::GetLastWriteTimeUtc($settingsFile)
$display=& $settingsScript
if ($display.mode -eq 'Headless') {return}
if (!$PSBoundParameters.ContainsKey('FrameSeconds')) {$FrameSeconds=$display.frameSeconds}
$screen=$display.screen
if ($Desktop -and ($Window -le 0 -or $ProcessId -le 0)) {throw 'Expected Lab window and PID'}
if (!('LabScreen' -as [type])) {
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
 [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h,int attr,ref int value,int size);
 protected override void OnHandleCreated(EventArgs e){
  base.OnHandleCreated(e);int dark=1;DwmSetWindowAttribute(Handle,20,ref dark,4);
 }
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
  Disposed+=delegate {timer.Dispose();DwmUnregisterThumbnail(thumb);};
 }
 void Render(){
  Rect a,b; GetWindowRect(source,out a);GetWindowRect(child,out b);
  int w=b.r-b.l,h=b.b-b.t;
  if(w<=0||h<=0)return;
  var p=new Props();p.visible=1;p.opacity=255;
  p.src=new Rect{l=b.l-a.l,t=b.t-a.t,r=b.r-a.l,b=b.b-a.t};
  int Width=ClientSize.Width,Height=ClientSize.Height;
  double scale=Math.Min((double)Width/w,(double)Height/h);
  int x=(Width-(int)Math.Round(w*scale))/2,y=(Height-(int)Math.Round(h*scale))/2;
  p.dst=new Rect{l=x,t=y,r=Width-x,b=Height-y};
  p.flags=15;
  Marshal.ThrowExceptionForHR(DwmUpdateThumbnailProperties(thumb,ref p));
 }
}
"@
}
if ($Window -and !$Desktop) {
    if ($ProcessId -le 0 -or $Window -le 0) {throw 'Expected process id'}
    $match=& "$PSScriptRoot/Host-Lab.ps1" list -ProcessId $ProcessId | Where-Object Window -eq $Window
    if (!$match -or [LabHostWindows]::IsIconic([IntPtr]$Window)) {throw 'Invalid or minimized target'}
    $vm=@{MainWindowHandle=[IntPtr]$Window}
} else {
if (!$Check -and !$Desktop -and (!$Address -or !$GuardId)) { throw "Use Start-Lab.ps1" }
}
$form=[LabScreen]::new()
$form.Text='SideLab — View'
if ($Window) {
    $form.Text='SideLab — Preview'
}
$form.StartPosition='Manual'
function Set-LabLayout {
    param($display)
    $screen=$display.screen
    if ($display.mode -eq 'Headless') {$form.Close();return}
    if ($form.WindowState -eq 'Maximized') {$form.WindowState='Normal'}
    if ($display.mode -eq 'Second') {
        $form.FormBorderStyle='None'
        $form.Bounds=$screen.Bounds
    } else {
        $form.FormBorderStyle='Sizable'
        $r=$screen.WorkingArea
        $compact=$display.mode -eq 'Compact'
        $width=if ($compact) {480} else {1080}
        $width=[Math]::Min($width,[Math]::Min($r.Width-48,[int](($r.Height-80)*16/9)))
        $form.ClientSize=[Drawing.Size]::new($width,[int]($width*9/16))
        if ($compact) {
            $form.Location=[Drawing.Point]::new(($r.Right-$form.Width-12),($r.Bottom-$form.Height-12))
        } else {
            $form.Location=[Drawing.Point]::new(($r.Left+($r.Width-$form.Width)/2),($r.Top+($r.Height-$form.Height)/2))
        }
    }
}
if ($Window -and $display.mode -eq 'Second') {$form.ShowInTaskbar=$false}
Set-LabLayout $display
$monitorTimer=[Windows.Forms.Timer]::new()
$monitorTimer.Interval=1000
function Update-LabLayout {
    $stamp=[IO.File]::GetLastWriteTimeUtc($settingsFile)
    if ($script:stamp -eq $stamp -and $script:screen.DeviceName -in [Windows.Forms.Screen]::AllScreens.DeviceName) {return}
    try {$next=& $settingsScript} catch {return}
    $script:stamp=$stamp
    if ($next.mode -ne $script:display.mode -or $next.screen.DeviceName -ne $script:screen.DeviceName) {
        $script:display=$next
        $script:screen=$next.screen
        Set-LabLayout $next
    }
}
$monitorTimer.Add_Tick({Update-LabLayout})
$form.Add_Disposed({$monitorTimer.Dispose()})
if (!$Check) {$monitorTimer.Start()}
$menu=[Windows.Forms.ContextMenuStrip]::new()
$menu.BackColor=[Drawing.Color]::FromArgb(32,33,38)
$menu.ForeColor=[Drawing.Color]::Gainsboro
$menu.ShowImageMargin=$false
$settingsText='Display settings'
$closeText='Close viewer    Esc'
if ((Get-UICulture).TwoLetterISOLanguageName -eq 'ru') {
    $settingsText='Настройки'
    $closeText='Закрыть просмотр    Esc'
}
function Show-LabSettings {
    $monitorTimer.Stop()
    try { & $settingsScript -Edit -Owner $form }
    finally {if (!$form.IsDisposed) {$monitorTimer.Start(); Update-LabLayout}}
}
$menu.Items.Add($settingsText+"    Ctrl+,").Add_Click({Show-LabSettings})
if (!$Window -or $Desktop) {
    $gear=[Windows.Forms.Button]::new()
    $gear.AccessibleName=$settingsText
    $gear.Text=[char]0x2699
    $gear.Font=[Drawing.Font]::new('Segoe UI Symbol',15)
    $gear.FlatStyle='Flat'
    $gear.FlatAppearance.BorderSize=0
    $gear.BackColor=[Drawing.Color]::FromArgb(28,30,34)
    $gear.ForeColor=[Drawing.Color]::Gainsboro
    $gear.SetBounds(($form.ClientSize.Width-48),8,40,38)
    $gear.Anchor='Top,Right'
    $gear.Add_Click({Show-LabSettings})
    $form.Controls.Add($gear)
}
$menu.Items.Add($closeText).Add_Click({ $form.Close() })
$form.ContextMenuStrip=$menu
if ($Check -and !$Window -and !$Address) {
    try {
        if (!$screen.Bounds.Contains($form.Bounds) -or !$gear.AccessibleName) {throw 'Invalid viewer layout'}
        return $display.mode
    } finally {$form.Dispose()}
}
$form.BackColor=[Drawing.Color]::Black
$form.KeyPreview=$true
$form.Add_KeyDown({
    if ($_.KeyCode -eq 'Escape') {$form.Close()}
    if ($_.Control -and $_.KeyCode -eq 'Oemcomma') {$_.SuppressKeyPress=$true; Show-LabSettings}
})
if (!$Window -or $Desktop) {
    $native=Join-Path (Split-Path (Split-Path $settingsScript)) 'SideLab.exe'
    $nativePreview=$Desktop -and (Test-Path -LiteralPath $native -PathType Leaf)
    if ($nativePreview) {
        $started=(Get-Process -Id $ProcessId).StartTime.ToFileTimeUtc()
        $psi=[Diagnostics.ProcessStartInfo]::new($native)
        $psi.UseShellExecute=$false
        $psi.CreateNoWindow=$true
        $psi.RedirectStandardOutput=$true
        foreach ($arg in 'stream',$Desktop,$ProcessId,$Window,$started,$Seconds,$FrameSeconds) {$psi.ArgumentList.Add([string]$arg)}
        $stream=[Diagnostics.Process]::Start($psi)
        $reader=$stream.StandardOutput
    } elseif ($Desktop) {
        $id=[guid]::NewGuid().ToString('N')
        $pipe=[IO.Pipes.NamedPipeServerStream]::new("SideLab-$id",'In',1,'Byte','Asynchronous,CurrentUserOnly')
        $connect=$pipe.WaitForConnectionAsync()
        $options=@{Desktop=$Desktop;ProcessId=$ProcessId;Window=$Window;StreamId=$id;Delay=$FrameSeconds;Seconds=$Seconds}
        $job=Start-ThreadJob -ArgumentList "$PSScriptRoot/Desktop-Lab.ps1",$options -ScriptBlock {
            param($api,$opts)
            & $api stream @opts
        }
        $reader=[IO.StreamReader]::new($pipe,[Text.Encoding]::ASCII)
    } else {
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
    $reader=$stream.StandardOutput
    }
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
                if (!$Desktop -and ($frame.Width -ne 1920 -or $frame.Height -ne 1080)) {throw 'Unexpected display size'}
                $old=$form.BackgroundImage
                $form.BackgroundImage=[Drawing.Bitmap]::new($frame)
                if ($old) {$old.Dispose()}
            } finally {$frame.Dispose()}
        } finally {$buffer.Dispose()}
        $script:pending=$reader.ReadLineAsync()
        $script:lastFrame=[datetime]::UtcNow
    }
    $timer.Add_Tick({
        try {
            if ((!$Desktop -and ($guard.HasExited -or $stream.HasExited)) -or ([datetime]::UtcNow-$script:lastFrame).TotalSeconds -gt 8) {$form.Close(); return}
            if ($script:pending.IsCompleted) { Read-LabFrame }
        } catch { $form.Close() }
    })
    try {
        if ($Desktop -and !$nativePreview -and !$connect.Wait(10000)) {throw 'Desktop connection timeout'}
        $script:pending=$reader.ReadLineAsync()
        if (!$script:pending.Wait(8000)) {throw 'Lab display timeout'}
        Read-LabFrame
        if ($Check -and $Desktop) {
            if (!$script:pending.Wait(8000)) {throw 'Missing second frame'}
            Read-LabFrame
        }
        $timer.Start()
        if (!$Check) {[Windows.Forms.Application]::Run($form)}
    } finally {
        $timer.Dispose()
        $reader.Dispose()
        if ($Desktop -and !$nativePreview) {
            $pipe.Dispose()
            $null=Wait-Job $job -Timeout ($FrameSeconds+2)
            Remove-Job $job -Force
        } else {
            if (!$stream.HasExited) {$stream.Kill()}
            $stream.Dispose()
        }
        if ($form.BackgroundImage) {$form.BackgroundImage.Dispose()}
        $form.Dispose()
    }
    return
}
$form.Connect($vm.MainWindowHandle,$true)
if ($Window) {

    $timer=[Windows.Forms.Timer]::new()
    $timer.Interval=$Seconds*1000
    $timer.Add_Tick({$form.Close()})
    if (!$Check) {$timer.Start()}
}
try {
    if (!$Check) {[Windows.Forms.Application]::Run($form)}
} finally {
    $timer.Dispose()
    $form.Dispose()
}
