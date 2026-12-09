param([Parameter(Mandatory=$true)][string]$Project,[Parameter(Mandatory=$true)][string]$Exe,[Parameter(Mandatory=$true)][string]$Label)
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
    $p=Start-Process -FilePath $Exe -ArgumentList '--renderer=dx12' -WorkingDirectory $Project -PassThru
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
    Start-Sleep -Seconds 10;$p.Refresh();$w.Stop()
    $cpu=($p.TotalProcessorTime.TotalSeconds-$start)/$w.Elapsed.TotalSeconds/[Environment]::ProcessorCount*100
    $text=Get-Content -LiteralPath $l.FullName -Raw;$count2=([regex]::Matches($text,'out of range: 0')).Count
    if($count2-$count1 -lt 100 -or $text -match 'Playback stopped\.'){throw 'Playback did not continue throughout sample'}
    Write-Output ('{0}: PLAYBACK_CPU={1:F2}%; RAM={2:F1}MB; EVENTS_DURING_SAMPLE={3}; SECONDS={4:F2}' -f $Label,$cpu,($p.WorkingSet64/1MB),($count2-$count1),$w.Elapsed.TotalSeconds)
} finally {
    $env:USERPROFILE=$oldProfile;$env:LOCALAPPDATA=$oldLocal
    if($p -and -not $p.HasExited){$null=$p.CloseMainWindow();$null=$p.WaitForExit(5000)}
    Write-Output ('ISOLATED_TEST_DIR: '+$root)
}
