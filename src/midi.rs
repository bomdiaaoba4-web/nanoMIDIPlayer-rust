//! Standard MIDI file parsing: stable track merge, tempo changes and SMPTE timing.
use midly::{Smf, TrackEventKind, MetaMessage, Timing, Format};
use std::{path::Path, fs, io::Read, time::Duration};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message { pub status: u8, pub a: u8, pub b: u8, pub len: u8 }
impl Message {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let status = *bytes.first()?;
        if !(0x80..0xf0).contains(&status) {return None;}
        let len = if matches!(status & 0xf0, 0xc0 | 0xd0) {2} else {3};
        if bytes.len() < len || bytes[1..len].iter().any(|b| *b >= 128) {return None;}
        Some(Self { status, a: bytes[1], b: if len == 3 {bytes[2]} else {0}, len: len as u8 })
    }
    pub fn bytes(&self) -> [u8;3] { [self.status,self.a,self.b] }
    pub fn on(&self) -> bool { self.status & 0xf0 == 0x90 && self.b != 0 }
    pub fn off(&self) -> bool { self.status & 0xf0 == 0x80 || (self.status & 0xf0 == 0x90 && self.b == 0) }
    pub fn channel(&self) -> u8 {self.status & 15}
}
#[derive(Clone, Debug)]
pub struct Event {pub at: Duration, pub message: Message}
#[derive(Clone, Debug)]
pub struct Song {pub events: Vec<Event>, pub duration: Duration}
#[derive(Clone, Copy)]
enum Kind {Midi(Message), Tempo(u32), End}
pub fn load(path: &Path) -> Result<Song,String> {
    const MAX: u64 = 128 * 1024 * 1024;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e|e.to_string())?.len() > MAX {return Err("MIDI file exceeds 128 MiB safety limit".into());}
    let mut data=Vec::new();file.take(MAX+1).read_to_end(&mut data).map_err(|e|e.to_string())?;
    if data.len() as u64>MAX{return Err("MIDI file exceeds 128 MiB safety limit".into());}
    parse(&data)
}
pub fn parse(bytes: &[u8]) -> Result<Song,String> {
    if bytes.len()>128*1024*1024{return Err("MIDI file exceeds 128 MiB safety limit".into());}
    let smf = Smf::parse(bytes).map_err(|e| format!("Invalid MIDI: {e}"))?;
    if smf.header.format == Format::Sequential { return Err("SMF type 2 contains independent sequences (original player also rejects it)".into()); }
    let mut raw = Vec::new();
    for (track_index, track) in smf.tracks.iter().enumerate() {
        let mut tick = 0_u64;
        for (index, event) in track.iter().enumerate() {
            tick = tick.checked_add(event.delta.as_int() as u64).ok_or("MIDI tick overflow")?;
            let k = match event.kind {
                TrackEventKind::Midi {channel, message} => {
                    use midly::MidiMessage::*;
                    let ch = channel.as_int();
                    let (status,a,b,len) = match message {
                        NoteOff {key,vel} => (0x80,key.as_int(),vel.as_int(),3),
                        NoteOn {key,vel} => (0x90,key.as_int(),vel.as_int(),3),
                        Aftertouch {key,vel} => (0xa0,key.as_int(),vel.as_int(),3),
                        Controller {controller,value} => (0xb0,controller.as_int(),value.as_int(),3),
                        ProgramChange {program} => (0xc0,program.as_int(),0,2),
                        ChannelAftertouch {vel} => (0xd0,vel.as_int(),0,2),
                        PitchBend {bend} => {let value = bend.as_int() as i32 + 8192; (0xe0,(value & 127) as u8,((value >> 7)&127) as u8,3)}
                    };
                    Kind::Midi(Message{status:status|ch,a,b,len})
                },
                TrackEventKind::Meta(MetaMessage::Tempo(t)) => Kind::Tempo(t.as_int()),
                _ => Kind::End,
            };
            raw.push((tick,track_index,index,k));
        }
    }
    raw.sort_unstable_by_key(|x| (x.0,x.1,x.2));
    let mut events = Vec::new(); let mut previous=0; let mut us=0_f64; let mut tempo=500000_u32;
    for (tick,_,_,kind) in raw {
        let delta = (tick-previous) as f64; previous=tick;
        us += match smf.header.timing {
            Timing::Metrical(tpq) => {let tpq=tpq.as_int(); if tpq==0{return Err("Zero ticks per quarter note".into());} delta*tempo as f64 / tpq as f64},
            Timing::Timecode(fps,sub) => {if sub==0{return Err("Zero SMPTE subframes".into());} delta*1_000_000.0/(fps.as_f32() as f64*sub as f64)},
        };
        if !us.is_finite() || us > 604_800_000_000.0 {return Err("MIDI duration exceeds seven days".into());}
        match kind {Kind::Tempo(t)=>tempo=t,Kind::Midi(message)=>events.push(Event{at:Duration::from_secs_f64(us/1e6),message}),Kind::End=>{}}
    }
    Ok(Song {events,duration:Duration::from_secs_f64(us/1e6)})
}
pub fn format_time(t: f64) -> String { let t=t.max(0.0) as u64; format!("{}:{:02}:{:02}",t/3600,(t/60)%60,t%60) }
