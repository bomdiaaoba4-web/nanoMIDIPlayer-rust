param([Parameter(Mandatory=$true)][string]$Project,[Parameter(Mandatory=$true)][string]$Exe,[Parameter(Mandatory=$true)][string]$Label,[ValidateSet("dx11","dx12","vulkan","opengl")][string]$Renderer="dx11",[switch]$Stress,[switch]$Capture,[switch]$Minimized)
$ErrorActionPreference='Stop'
if(Get-Process nanoMIDIPlayer,nanomidiplayer-rust -ErrorAction SilentlyContinue){throw 'Another player is open; refusing to interfere.'}
$root=Join-Path $env:TEMP ('nanoMIDIPlayer-visual-benchmark-'+[Guid]::NewGuid().ToString('N'))
$docs=Join-Path $root 'Documents\nanoMIDIPlayer';$local=Join-Path $root 'Local'
New-Item -ItemType Directory -Path $docs,$local -Force|Out-Null
$midi=Join-Path $root 'silent-out-of-range.mid'
$track=New-Object 'System.Collections.Generic.List[byte]'
for($i=0;$i -lt 600;$i++){
    $delta=if($i -eq 0){0}else{24}
    $track.AddRange([byte[]]@($delta,0x90,0,100,24,0x80,0,0))
}
$track.AddRange([byte[]]@(0,0xff,0x2f,0))
$n=$track.Count
$head=[byte[]]@(77,84,104,100,0,0,0,6,0,0,0,1,1,224,77,84,114,107,($n -shr 24 -band 255),($n -shr 16 -band 255),($n -shr 8 -band 255),($n -band 255))
[IO.File]::WriteAllBytes($midi,[byte[]]($head+$track.ToArray()))
$cfg=Get-Content -Raw -LiteralPath (Join-Path $Project 'assets\defaultConfig.json')|ConvertFrom-Json
$cfg.midiPlayer.currentFile=$midi;$cfg.midiPlayer.midiList=@($midi);$cfg.midiPlayer.useMIDIOutput=$false
$cfg.midiPlayer.'88Keys'=$false;$cfg.midiPlayer.randomFail.enabled=$false
$cfg.midiPlayer.loopSong=$false;$cfg.midiPlayer.velocity=$false
$cfg.midiPlayer|Add-Member -NotePropertyName pitchOffset -NotePropertyValue 0 -Force
$cfg.midiPlayer|Add-Member -NotePropertyName transposeOffset -NotePropertyValue 0 -Force
if($null -ne $cfg.midiPlayer.pianoMap.'61keyMap'.'0'){throw 'Probe note is mapped: refusing test'}
$cfg.appUI.console=$true;$cfg.appUI.timestamp=$true;$cfg.appUI.tooltip=$true;$cfg.appUI.topmost=$false
$cfg.appUI.checkForUpdates=$false;$cfg.appUI.forceTheme=$false;$cfg.appUI.sendTelemetry=$false
$cfg.hotkeys.play='f11';$cfg.hotkeys.pause='';$cfg.hotkeys.stop='';$cfg.hotkeys.speedup='';$cfg.hotkeys.slowdown=''
[IO.File]::WriteAllText((Join-Path $docs 'config.json'),($cfg|ConvertTo-Json -Depth 90),(New-Object System.Text.UTF8Encoding($false)))
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ProbeWindow {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)]
 public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after,string cls,string title);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint pid);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
 [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hwnd);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd,int command);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd,out RECT rect);
 [StructLayout(LayoutKind.Sequential)] public struct RECT{public int Left,Top,Right,Bottom;}
 public static void MouseMotion(IntPtr h,int seconds){
    var timer=System.Diagnostics.Stopwatch.StartNew();int i=0;
    while(timer.Elapsed.TotalSeconds<seconds){
        int x=190+((i*17)%380), y=45+((i*23)%490);
        PostMessage(h,0x0200,IntPtr.Zero,(IntPtr)((y<<16)|x));
        i++;System.Threading.Thread.Sleep(33);
    }
 }
 public static IntPtr ForProcess(uint pid){
   IntPtr h=IntPtr.Zero;
   while((h=FindWindowEx(IntPtr.Zero,h,"global_hotkey_app",null))!=IntPtr.Zero){
     uint p;GetWindowThreadProcessId(h,out p);if(p==pid)return h;
   }
   return IntPtr.Zero;
 }
}
'@
$p=$null;$oldProfile=$env:USERPROFILE;$oldLocal=$env:LOCALAPPDATA
try{
    $env:USERPROFILE=$root;$env:LOCALAPPDATA=$local
    $p=Start-Process -FilePath $Exe -ArgumentList ('--renderer='+$Renderer) -WorkingDirectory $Project -PassThru
    $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
    Start-Sleep -Seconds 8;$p.Refresh()
    if($p.HasExited -or $p.MainWindowHandle -eq 0){throw 'GUI not running'}
    $h=[ProbeWindow]::ForProcess([uint32]$p.Id)
    if($h -eq [IntPtr]::Zero){throw 'Test hotkey window missing'}
    $l=Get-ChildItem (Join-Path $docs 'logs') -Filter 'nanoMIDIPlayer_*.log' | Select-Object -First 1
    if(-not $l){throw 'Isolated test log missing'}
    if((Get-Content -LiteralPath $l.FullName -Raw) -match 'Global hotkey registration:'){throw 'Test hotkey registration failed'}
    if(-not [ProbeWindow]::PostMessage($h,0x0312,[IntPtr]170,[IntPtr]0)){throw 'Test Play message failed'}
    Start-Sleep -Seconds 4
    $text=Get-Content -LiteralPath $l.FullName -Raw
    if($text -notmatch 'Playing MIDI file:' -or $text -notmatch 'out of range: 0'){throw ('Silent playback not confirmed: '+$text)}
    $count1=([regex]::Matches($text,'out of range: 0')).Count
    $p.Refresh();$start=$p.TotalProcessorTime.TotalSeconds;$w=[Diagnostics.Stopwatch]::StartNew()
    if([ProbeWindow]::IsIconic($p.MainWindowHandle)){throw 'Unexpected minimized benchmark window'}
    if($Stress){[ProbeWindow]::MouseMotion($p.MainWindowHandle,10)}else{Start-Sleep -Seconds 10}
    $p.Refresh();$w.Stop()
    $cpu=($p.TotalProcessorTime.TotalSeconds-$start)/$w.Elapsed.TotalSeconds/[Environment]::ProcessorCount*100
    $text=Get-Content -LiteralPath $l.FullName -Raw;$count2=([regex]::Matches($text,'out of range: 0')).Count
    if($count2-$count1 -lt 100 -or $text -match 'Playback stopped\.'){throw 'Playback did not continue throughout sample'}
    $startup=Join-Path $local 'nanoMIDIPlayer\logs\startup.log'
    if(Test-Path -LiteralPath $startup){Get-Content -LiteralPath $startup|Where-Object{$_ -match 'Selected GPU:|Graphics initialized:'}|ForEach-Object{Write-Output $_}}
    if($Capture){
        Add-Type -AssemblyName System.Drawing
        $rect=New-Object ProbeWindow+RECT
        $null=[ProbeWindow]::GetClientRect($p.MainWindowHandle,[ref]$rect)
        if($rect.Right -gt 0 -and $rect.Bottom -gt 0){
            $bmp=[Drawing.Bitmap]::new($rect.Right,$rect.Bottom)
            $g=[Drawing.Graphics]::FromImage($bmp);$dc=$g.GetHdc()
            try{$ok=[ProbeWindow]::PrintWindow($p.MainWindowHandle,$dc,3)}finally{$g.ReleaseHdc($dc);$g.Dispose()}
            $img=Join-Path $root ($Label+'-client.png')
            $bmp.Save($img,[Drawing.Imaging.ImageFormat]::Png);$bmp.Dispose()
            Write-Output ('CAPTURE='+$img+' SUCCESS='+$ok)
        }
    }
    Write-Output ('{0}: PLAYBACK_CPU={1:F2}%; RAM={2:F1}MB; EVENTS_DURING_SAMPLE={3}; SECONDS={4:F2}' -f $Label,$cpu,($p.WorkingSet64/1MB),($count2-$count1),$w.Elapsed.TotalSeconds)
    if($Minimized){
        $hwnd=$p.MainWindowHandle
        $null=[ProbeWindow]::ShowWindow($hwnd,6)
        Start-Sleep -Seconds 2
        if(-not [ProbeWindow]::IsIconic($hwnd)){throw 'Minimize did not succeed'}
        $p.Refresh();$before=$p.TotalProcessorTime.TotalSeconds;$clock=[Diagnostics.Stopwatch]::StartNew()
        Start-Sleep -Seconds 5;$p.Refresh();$clock.Stop()
        $mincpu=($p.TotalProcessorTime.TotalSeconds-$before)/$clock.Elapsed.TotalSeconds/[Environment]::ProcessorCount*100
        Write-Output ('MINIMIZED_CPU={0:F2}%' -f $mincpu)
        $null=[ProbeWindow]::ShowWindow($hwnd,9);Start-Sleep -Seconds 2
        $p.Refresh();if($p.HasExited -or [ProbeWindow]::IsIconic($hwnd)){throw 'Restore failed'}
        Write-Output ('RESTORED_RESPONDING='+$p.Responding)
    }
} finally {
    $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
    if($p -and -not $p.HasExited){$null=$p.CloseMainWindow();$null=$p.WaitForExit(5000)}
    Write-Output ('ISOLATED_TEST_DIR: '+$root)
}
