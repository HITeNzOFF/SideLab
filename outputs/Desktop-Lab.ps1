#requires -Version 7.4
[CmdletBinding(SupportsShouldProcess)]
param([Parameter(Position=0,Mandatory)][ValidateSet('start','stream','batch','list','tree','shot','set','invoke','toggle','close')][string]$Action,
[ValidatePattern('^[0-9a-f]{32}\z')][string]$StreamId,[ValidateRange(1,5)][int]$Delay=1,
[ValidateRange(1,300)][int]$Seconds=15,[hashtable[]]$Steps,[string]$Path,[string[]]$Arguments=@(),[ValidatePattern('^CodexLab_[0-9a-f]{32}\z')][string]$Desktop,
[int]$ProcessId,[long]$Window,[string]$Control,[string]$Value,[string]$Name,[string]$OutFile,[int[]]$Crop,[string]$Filter,[switch]$Buttons)
$ErrorActionPreference='Stop'
if (!('LabDesktop' -as [type])) {
Add-Type @"
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
public static class LabDesktop {
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
    struct Startup {
        public int size;
        public string reserved,desktop,title;
        public int x,y,w,h,cols,rows,attrs,flags;
        public short show,count;
        public IntPtr bytes,input,output,error;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Info { public IntPtr process,thread; public int pid,tid; }
    [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
    static extern IntPtr CreateDesktop(string name,IntPtr device,IntPtr mode,int flags,int access,IntPtr security);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr h);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
    static extern bool CreateProcess(string file,StringBuilder cmd,IntPtr pa,IntPtr ta,bool inherit,int flags,IntPtr env,string dir,ref Startup si,out Info pi);
    [DllImport("user32.dll")] static extern bool EnumDesktopWindows(IntPtr desk,Callback cb,IntPtr data);
    delegate bool Callback(IntPtr h,IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int pid);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr OpenDesktop(string name,int flags,bool inherit,int access);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h,uint ms);
    static string Quote(string value) {
        var b=new StringBuilder(); b.Append((char)34);
        int n=0;
        foreach(char c in value) {
            if(c==0) throw new ArgumentException("NUL");
            if(c==92){ n++;continue; }
            b.Append((char)92,c==34?2*n+1:n).Append(c);
            n=0;
        }
        return b.Append((char)92,n*2).Append((char)34).ToString();
    }
    public static int Start(string name,string file,string dir,string[] args,bool worker,uint timeout=75000) {
        var cmd=new StringBuilder(Quote(file));
        foreach(string arg in args) cmd.Append(' ').Append(Quote(arg));
        var desk=worker?OpenDesktop(name,0,false,0x41):CreateDesktop(name,IntPtr.Zero,IntPtr.Zero,0,0xC3,IntPtr.Zero);
        if(desk==IntPtr.Zero) throw new Win32Exception();
        try {
            var si=new Startup{size=Marshal.SizeOf<Startup>(),desktop=name};
            Info pi;
            if(!CreateProcess(file,cmd,IntPtr.Zero,IntPtr.Zero,false,0x08000000,IntPtr.Zero,dir,ref si,out pi)) throw new Win32Exception();
            try {
                if(worker) {
                    if(WaitForSingleObject(pi.process,timeout)!=0) {
                        using(var child=System.Diagnostics.Process.GetProcessById(pi.pid)) {
                            child.Kill();
                            child.WaitForExit();
                        }
                        throw new TimeoutException("Worker timeout. Inspect before retrying.");
                    }
                } else {
                    bool found=false;
                    for(int i=0;i<200 && !found;i++) {
                        if(WaitForSingleObject(pi.process,50)==0) throw new Exception("App exited or redirected; inspect before retrying.");
                        EnumDesktopWindows(desk,delegate(IntPtr h,IntPtr data){
                            int id; GetWindowThreadProcessId(h,out id);
                            if(id==pi.pid) found=true;
                            return !found;
                        },IntPtr.Zero);
                    }
                    if(!found) throw new TimeoutException("No window confirmed. Do not retry blindly. PID "+pi.pid);
                }
                return pi.pid;
            } finally { CloseHandle(pi.thread); CloseHandle(pi.process); }
        } finally { CloseDesktop(desk); }
    }
}
"@
}
if ($Action -eq 'start') {
    $file=Get-Item -LiteralPath $Path
    if ($file.PSIsContainer -or $file.Extension -ne '.exe' -or $file.LinkType -or $file.FullName.StartsWith('\\')) {throw 'Expected a local EXE'}
    if (!$PSCmdlet.ShouldProcess($file.FullName,'Start on a separate Lab desktop')) {return}
    $desktop='CodexLab_'+[guid]::NewGuid().ToString('N')
    $idApp=[LabDesktop]::Start($desktop,$file.FullName,$file.DirectoryName,$Arguments,$false)
    [pscustomobject]@{Desktop=$desktop;ProcessId=$idApp}
    return
}
if ($Steps -and $Action -ne "batch") {throw "Use batch for steps"}
if (!$Desktop -or $ProcessId -le 0) {throw 'Provide Lab desktop and PID'}
if ($Action -ne 'list' -and !$Window) {throw 'Provide window ID'}
if ($Action -in 'batch','set','invoke','toggle','close' -and !$PSCmdlet.ShouldProcess("$ProcessId / $Window / $Name",$Action)) {return}
if ($Action -eq 'shot' -and ![IO.Path]::IsPathFullyQualified($OutFile)) {throw 'Expected absolute PNG path'}
$opts=@{ProcessId=$ProcessId}
foreach ($key in 'Steps','Window','Control','Value','Name','OutFile','Crop','Filter','Buttons') {
    if ($PSBoundParameters.ContainsKey($key)) { if ($key -eq "Buttons") {$opts[$key]=[bool]$Buttons} else {$opts[$key]=$PSBoundParameters[$key]} }
}
$reply=Join-Path $env:TEMP ("Lab-"+[guid]::NewGuid()+".json")
if ($Action -eq 'stream' -and !$StreamId) {throw 'Missing viewer pipe'}
$request=@{stream=$StreamId;delay=$Delay;seconds=$Seconds;desktop=$Desktop;action=$Action;options=$opts;reply=$reply;api="$PSScriptRoot/Host-Lab.ps1"}
$encoded=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($request|ConvertTo-Json -Depth 6 -Compress)))
$worker={
    $ErrorActionPreference='Stop'
    $q=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('PAYLOAD'))|ConvertFrom-Json -AsHashtable
    Add-Type -TypeDefinition "
    using System.Runtime.InteropServices;
    public class LabIdentity {
        [DllImport(`"kernel32.dll`")] public static extern uint GetCurrentThreadId();
        [DllImport(`"user32.dll`")] public static extern System.IntPtr GetThreadDesktop(uint id);
        [DllImport(`"user32.dll`",CharSet=CharSet.Unicode)] public static extern bool GetUserObjectInformation(System.IntPtr h,int index,System.Text.StringBuilder buf,int bytes,out int needed);
    }"
    $argsLab=$q.options
    try {
        $name=[Text.StringBuilder]::new(128)
        $needed=0
        $desk=[LabIdentity]::GetThreadDesktop([LabIdentity]::GetCurrentThreadId())
        if (![LabIdentity]::GetUserObjectInformation($desk,2,$name,256,[ref]$needed) -or $name.ToString() -cne $q.desktop) {throw 'Wrong desktop'}
        if ($q.action -eq 'stream') {
            $pipe=[IO.Pipes.NamedPipeClientStream]::new('.','SideLab-'+$q.stream,'Out')
            try {
                $pipe.Connect(5000)
                $writer=[IO.StreamWriter]::new($pipe,[Text.Encoding]::ASCII)
                $writer.AutoFlush=$true
                $clock=[Diagnostics.Stopwatch]::StartNew()
                do {
                    $writer.WriteLine([string](& $q.api shot @argsLab -AsBase64))
                    Start-Sleep -Seconds $q.delay
                } while ($clock.Elapsed.TotalSeconds -lt $q.seconds)
            } finally {$pipe.Dispose()}
        } elseif ($q.action -eq 'batch') {
            if (!$argsLab.Steps) {throw 'Expected steps'}
            $data=& (Join-Path (Split-Path $q.api) UI-Lab.ps1) @argsLab -Timeout 5
        } elseif ($q.action -eq 'close') {
            $w=@(& $q.api list -ProcessId $argsLab.ProcessId | Where-Object { $_.Window -eq $argsLab.Window -and $_.Title -ceq $argsLab.Name })
            if ($w.Count -ne 1 -or !$argsLab.Name) {throw 'Window changed'}
            $result=[IntPtr]::Zero
            $sent=[LabHostWindows]::SendMessageTimeout([IntPtr]$argsLab.Window,16,[IntPtr]::Zero,[IntPtr]::Zero,0x22,1500,[ref]$result)
            if (!$sent.ToInt64()) {throw 'Close unconfirmed. Inspect dialogs.'}
            $data=@{Dispatched=$true}
        } elseif ($q.action -eq 'shot') {
            $data=(& $q.api shot @argsLab).FullName
        } else { $data=& $q.api $q.action @argsLab }
        $reply=@{data=$data}
    } catch { $reply=@{error=$_.Exception.Message} }
    [IO.File]::WriteAllText($q.reply,($reply|ConvertTo-Json -Depth 6 -Compress))
}
$command=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($worker.ToString().Replace('PAYLOAD',$encoded)))
try {
    $timeout=if ($Action -eq 'stream') {15000+1000*$Seconds} else {75000}
    $null=[LabDesktop]::Start($Desktop,"$PSHOME/pwsh.exe",$PSScriptRoot,@('-NoProfile','-NonInteractive','-EncodedCommand',$command),$true,$timeout)
    $response=Get-Content -LiteralPath $reply -Raw | ConvertFrom-Json
    if ($response.error) {throw $response.error}
    if ($Action -in "list","tree") {foreach ($row in $response.data) {$row}} else {$response.data}
} finally {
    if (Test-Path -LiteralPath $reply) {Remove-Item -LiteralPath $reply}
}
