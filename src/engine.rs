//! Playback and input backends. One worker owns each connection and all held keys.
use crate::{config::{b,n,s},midi::{Message,Song}};
use crate::keyboard::Backend;
use midir::{MidiInput,MidiOutput,MidiOutputConnection,Ignore};
use serde_json::Value;
use std::{collections::{HashMap,HashSet}, sync::{mpsc::{self,Receiver,Sender,SyncSender,RecvTimeoutError}, Arc,atomic::{AtomicBool,Ordering}}, thread::{self,JoinHandle},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
#[derive(Debug,Clone,Copy,PartialEq,Eq)] pub enum Mode { Piano, Drums, Live }
impl Mode {pub fn section(self)->&'static str {match self{Self::Piano=>"midiPlayer",Self::Drums=>"drumsMacro",Self::Live=>"midiToQwerty"}}}
#[derive(Debug)] pub enum Command { Stop, Pause, Speed(f64), Options(Value), Input(Message) }
#[derive(Debug)] pub enum Report { Log(String), Time(f64,f64), Paused(bool), Notes(Vec<u8>), Finished, Error(String) }
// High-rate visual reports are bounded; terminal and error reports always arrive.
pub type Wake=Arc<dyn Fn(bool)+Send+Sync+'static>;
#[derive(Clone)]
struct Reporter { normal:SyncSender<Report>, critical:Sender<Report>, wake:Option<Wake>, pending:Arc<AtomicBool> }
impl Reporter {
    fn new(normal:SyncSender<Report>,critical:Sender<Report>,wake:Option<Wake>)->Self{
        Self{normal,critical,wake,pending:Arc::new(AtomicBool::new(false))}
    }
    fn send(&self,r:Report)->Result<(),()>{
        let urgent=matches!(&r,Report::Finished|Report::Error(_)|Report::Paused(_));
        if urgent{self.critical.send(r).map_err(|_|())?;}else{let _=self.normal.try_send(r);}
        if let Some(wake)=&self.wake{
            if urgent || !self.pending.swap(true,Ordering::AcqRel){wake(urgent);}
        }
        Ok(())
    }
}
pub struct Worker { pub tx: Sender<Command>, pub rx: Receiver<Report>, critical_rx:Receiver<Report>, pending:Arc<AtomicBool>, join: Option<JoinHandle<()>>, stop: Arc<AtomicBool> }
impl Worker {
    pub fn song(song:Song,mode:Mode,cfg:Value,device:Option<String>,speed:f64)->Self { Self::start(None,move |r,t,stop| run_song(song,mode,cfg,device,speed,r,t,stop)) }
    pub fn live(cfg:Value,device:String)->Self {Self::start(None,move |r,t,stop|run_live(cfg,device,r,t,stop))}
    pub fn song_with_waker(song:Song,mode:Mode,cfg:Value,device:Option<String>,speed:f64,wake:Wake)->Self{Self::start(Some(wake),move|r,t,stop|run_song(song,mode,cfg,device,speed,r,t,stop))}
    pub fn live_with_waker(cfg:Value,device:String,wake:Wake)->Self{Self::start(Some(wake),move|r,t,stop|run_live(cfg,device,r,t,stop))}
    fn start<F>(wake:Option<Wake>,f:F)->Self where F:FnOnce(Receiver<Command>,Reporter,Arc<AtomicBool>)+Send+'static {
        let (tx,r)=mpsc::channel();let (normal,rx)=mpsc::sync_channel(4096);let (critical,critical_rx)=mpsc::channel();let t=Reporter::new(normal,critical,wake);let pending=t.pending.clone();let stop=Arc::new(AtomicBool::new(false));let s=stop.clone();
        let join=thread::spawn(move||{if let Err(e)=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||f(r,t.clone(),s))) {let _=t.send(Report::Error(format!("Worker panic: {e:?}")));}let _=t.send(Report::Finished);});
        Self{tx,rx,critical_rx,pending,join:Some(join),stop}
    }
    pub fn drain_reports(&self)->Vec<Report>{
        // Reset before draining so a concurrent producer cannot lose its wakeup.
        self.pending.store(false,Ordering::Release);
        let mut reports:Vec<_>=self.rx.try_iter().take(4096).collect();
        reports.extend(self.critical_rx.try_iter());reports
    }
    pub fn send(&self,c:Command){let _=self.tx.send(c);}
    pub fn stop(&self){self.stop.store(true,Ordering::Release);self.send(Command::Stop);}
}
impl Drop for Worker {fn drop(&mut self){self.stop();if let Some(j)=self.join.take(){let _=j.join();}}}
pub fn devices(input:bool)->Result<Vec<String>,String>{
    if input {let midi=MidiInput::new("nanoMIDIPlayer").map_err(|e|e.to_string())?;Ok(midi.ports().iter().filter_map(|p|midi.port_name(p).ok()).collect())}
    else {let midi=MidiOutput::new("nanoMIDIPlayer").map_err(|e|e.to_string())?;Ok(midi.ports().iter().filter_map(|p|midi.port_name(p).ok()).collect())}
}
fn connect_output(name:&str)->Result<MidiOutputConnection,String>{let midi=MidiOutput::new("nanoMIDIPlayer").map_err(|e|e.to_string())?;let port=midi.ports().into_iter().find(|p|midi.port_name(p).ok().as_deref()==Some(name)).ok_or("MIDI output not found")?;midi.connect(&port,"nanoMIDIPlayer").map_err(|e|e.to_string())}
pub fn piano_key(cfg:&Value,note:i16)->Option<(String,Option<&'static str>)>{
    let m=&cfg["pianoMap"];let k=note.to_string();
    if let Some(v)=m["61keyMap"].get(&k).and_then(Value::as_str){
        if let Some(base)=match v{"!"=>Some("1"),"@"=>Some("2"),"#"=>Some("3"),"$"=>Some("4"),"%"=>Some("5"),"^"=>Some("6"),"&"=>Some("7"),"*"=>Some("8"),"("=>Some("9"),")"=>Some("0"),_=>None}{return Some((base.into(),Some("shift")));}
        if v.chars().any(char::is_uppercase){return Some((v.to_lowercase(),Some("shift")));}
        return Some((v.into(),None));
    }
    if b(cfg,"88Keys"){for group in ["lowNotes","highNotes"]{if let Some(v)=m["88keyMap"][group].get(&k).and_then(Value::as_str){return Some((v.to_lowercase(),Some("ctrl")));}}}None
}
pub fn drum_key(cfg:&Value,note:u8)->Option<String>{let field=match note{42=>"closed_Hi-Hat",44=>"closed_Hi-Hat2",46=>"open_Hi-Hat",48=>"tom1",50=>"tom1_2",60=>"tom",62=>"tom2_2",49=>"rightCrash",55=>"leftCrash",38=>"snare",40=>"snare2",37=>"snareSide",35=>"kick",36=>"kick2",51=>"ride",53=>"rideBell",39=>"cowbell",52=>"crashChina",57=>"splashCrash",45=>"lowTom",47=>"lowMidTom",_=>return None};cfg["drumsMap"][field].as_str().map(str::to_owned)}
pub fn velocity_key(cfg:&Value,velocity:u8)->Option<String>{let map=cfg["pianoMap"]["velocityMap"].as_object()?;let mut keys:Vec<u8>=map.keys().filter_map(|k|k.parse().ok()).collect();keys.sort_unstable();if keys.is_empty(){return None;}let(mut lo,mut hi)=(0_i32,keys.len() as i32-1);let mut i=0;while lo<=hi{i=((lo+hi)/2) as usize;if i==0||i==keys.len()-1{break;}if keys[i]<velocity{lo=i as i32+1}else{hi=i as i32-1}}map.get(&keys[i].to_string())?.as_str().map(str::to_owned)}
struct Random(u64);
impl Random {fn new()->Self{Self(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64|1)}fn unit(&mut self)->f64{self.0^=self.0<<13;self.0^=self.0>>7;self.0^=self.0<<17;(self.0>>11) as f64/(1_u64<<53) as f64}fn chance(&mut self,p:f64)->bool{self.unit()*100.0<p}}
#[derive(Clone)] struct Held {key:String,note:i16,deadline:Option<Instant>}
enum Output {Keys(Backend), Midi(MidiOutputConnection), #[cfg(test)] TestKeys(Vec<(String,bool)>)}
#[derive(Default)]
struct MappingCache{
    piano:HashMap<i16,Option<(String,Option<&'static str>)>>,
    drums:HashMap<u8,Option<String>>,
    velocity:HashMap<u8,Option<String>>,
}
struct Translator {mode:Mode,cfg:Value,mappings:MappingCache,output:Output,held:HashMap<(u8,i16),Held>,physical:HashSet<String>,midi_held:HashSet<(u8,u8)>,sustain:bool,sustain_channels:HashSet<u8>,midi_sources:HashMap<(u8,i16),u8>,rng:Random,report:Reporter}
impl Translator {
    fn new(mode:Mode,cfg:Value,device:Option<String>,report:Reporter)->Result<Self,String>{let output=match device{Some(d)=>Output::Midi(connect_output(&d)?),None=>Output::Keys(Backend::new(s(&cfg,"inputModule"))?)};Ok(Self{mode,cfg,mappings:MappingCache::default(),output,held:HashMap::new(),physical:HashSet::new(),midi_held:HashSet::new(),sustain:false,sustain_channels:HashSet::new(),midi_sources:HashMap::new(),rng:Random::new(),report})}
    fn piano_mapping(&mut self,note:i16)->&Option<(String,Option<&'static str>)>{self.mappings.piano.entry(note).or_insert_with(||piano_key(&self.cfg,note))}
    fn drum_mapping(&mut self,note:u8)->Option<String>{self.mappings.drums.entry(note).or_insert_with(||drum_key(&self.cfg,note)).clone()}
    fn velocity_mapping(&mut self,value:u8)->Option<String>{self.mappings.velocity.entry(value).or_insert_with(||velocity_key(&self.cfg,value)).clone()}
    fn log(&self,text:String){let _=self.report.send(Report::Log(text));}
    fn send_key(&mut self,k:&str,down:bool)->Result<(),String>{
        match &mut self.output{Output::Keys(e)=>e.send(k,down)?,Output::Midi(_)=>return Ok(()),#[cfg(test)] Output::TestKeys(events)=>events.push((k.into(),down))}
        if down{self.physical.insert(k.into());}else{self.physical.remove(k);}
        let mut keys:Vec<_>=self.physical.iter().cloned().collect();keys.sort();self.log(format!("{}: {}",if down{"press"}else{"release"},if keys.is_empty(){k.to_owned()}else{keys.join("+")}));Ok(())
    }
    fn midi_send(&mut self,msg:Message)->Result<(),String>{if let Output::Midi(ref mut c)=self.output{c.send(&msg.bytes()[..msg.len as usize]).map_err(|e|e.to_string())?;}Ok(())}
    fn release_note(&mut self,id:(u8,i16))->Result<(),String>{if let Some(h)=self.held.remove(&id){if !self.held.values().any(|v|v.key==h.key){self.send_key(&h.key,false)?;}}Ok(())}
    fn release_all(&mut self){let keys:Vec<_>=self.physical.iter().cloned().collect();for k in keys{let _=self.send_key(&k,false);}self.held.clear();let notes:Vec<_>=self.midi_held.drain().collect();for (ch,note) in notes{let _=self.midi_send(Message{status:0x80|ch,a:note,b:0,len:3});}let channels:Vec<_>=self.sustain_channels.drain().collect();for ch in channels{let _=self.midi_send(Message{status:0xb0|ch,a:64,b:0,len:3});}self.sustain=false;self.midi_sources.clear();self.report_notes();}
    fn report_notes(&self){if self.mode!=Mode::Live{return;}let mut notes:Vec<_>=self.held.values().filter_map(|h|u8::try_from(h.note).ok()).collect();notes.extend(self.midi_held.iter().map(|(_,n)|*n));notes.sort_unstable();notes.dedup();let _=self.report.send(Report::Notes(notes));}
    fn expire(&mut self,now:Instant)->Result<(),String>{let ids:Vec<_>=self.held.iter().filter_map(|(id,h)|h.deadline.filter(|t|*t<=now).map(|_|*id)).collect();let changed=!ids.is_empty();for id in ids{self.release_note(id)?;}if changed{self.report_notes();}Ok(())}
    fn next_release(&self)->Option<Instant>{self.held.values().filter_map(|h|h.deadline).min()}
    fn release_midi_source(&mut self,id:(u8,i16))->Result<(),String>{
        if let Some(note)=self.midi_sources.remove(&id){
            let ch=id.0;
            if !self.midi_sources.iter().any(|((c,_),n)|*c==ch&&*n==note){
                self.midi_send(Message{status:0x80|ch,a:note,b:0,len:3})?;
                self.midi_held.remove(&(ch,note));
            }
        }
        Ok(())
    }
    fn options(&mut self,cfg:Value)->Result<(),String>{
        if b(&self.cfg,"sustain")&&!b(&cfg,"sustain"){
            if self.sustain{self.send_key("space",false)?;self.sustain=false;}
            let channels:Vec<_>=self.sustain_channels.iter().copied().collect();
            if matches!(self.output,Output::Midi(_)){for ch in channels{self.midi_send(Message{status:0xb0|ch,a:64,b:0,len:3})?;}}
            self.sustain_channels.clear();
        }
        self.cfg=cfg;self.mappings=MappingCache::default();Ok(())
    }
    fn process(&mut self,mut msg:Message)->Result<(),String>{
        let kind=msg.status&0xf0;let ch=msg.channel();
        if kind==0xb0 && msg.a==64 && self.mode!=Mode::Drums {
            if b(&self.cfg,"sustain"){
                let cutoff=n(&self.cfg,"sustainCutoff",63.0).clamp(0.0,127.0);
                if msg.b as f64>cutoff{self.sustain_channels.insert(ch);}else{self.sustain_channels.remove(&ch);}
                if matches!(self.output,Output::Midi(_)){self.midi_send(msg)?;}
                else{let active=!self.sustain_channels.is_empty();if active!=self.sustain{self.send_key("space",active)?;self.sustain=active;}}
            }
            return Ok(());
        }
        if kind==0xb0 && matches!(msg.a,120|123){
            // MIDI All Sound Off / All Notes Off releases only this source channel.
            let ids:Vec<_>=self.held.keys().copied().filter(|id|id.0==ch).collect();for id in ids{self.release_note(id)?;}
            let ids:Vec<_>=self.midi_sources.keys().copied().filter(|id|id.0==ch).collect();for id in ids{self.release_midi_source(id)?;}
            self.report_notes();return Ok(());
        }
        if !msg.on()&&!msg.off(){return Ok(());}
        let original=msg.a;let id=(ch,original as i16);
        // Note-off must release the key/note actually emitted by note-on, not a newly
        // computed mapping (pitch, transposition or keymap may have changed since then).
        if msg.off(){self.release_note(id)?;self.release_midi_source(id)?;self.report_notes();return Ok(());}
        let mut note=original as i16;
        if self.mode==Mode::Piano&&b(&self.cfg["randomFail"],"enabled")&&self.rng.chance(n(&self.cfg["randomFail"],"transpose",0.0)){
            note+=(self.rng.unit()*25.0) as i16-12;
        }
        let adjusted=note+(n(&self.cfg,"pitchOffset",0.0).clamp(-127.0,127.0) as i16)+(n(&self.cfg,"transposeOffset",0.0).clamp(-127.0,127.0) as i16);
        if matches!(self.output,Output::Midi(_)) {
            if self.piano_mapping(adjusted).is_none()||!(0..=127).contains(&note){self.log(format!("out of range: {adjusted}"));return Ok(());}
            msg.a=note as u8;
            if self.midi_sources.get(&id)==Some(&msg.a)&&b(&self.cfg,"noDoubles"){return Ok(());}
            self.release_midi_source(id)?;
            let shared=self.midi_held.contains(&(ch,msg.a));
            if !b(&self.cfg,"velocity"){msg.b=78;}
            if !shared||!b(&self.cfg,"noDoubles"){self.midi_send(msg)?;}
            self.midi_held.insert((ch,msg.a));self.midi_sources.insert(id,msg.a);
            self.log(format!("MIDI {:02X} {} {}",msg.status,msg.a,msg.b));self.report_notes();return Ok(());
        }
        let mapping=if self.mode==Mode::Drums {self.drum_mapping(original).map(|k|(k,None))}else{self.piano_mapping(adjusted).clone()};
        let Some((base,modifier))=mapping else{if self.mode!=Mode::Drums{self.log(format!("out of range: {adjusted}"));}return Ok(());};
        self.release_note(id)?;
        if self.mode!=Mode::Drums&&b(&self.cfg,"velocity"){if let Some(v)=self.velocity_mapping(msg.b){
            let held=self.physical.contains(&v);let alt_held=self.physical.contains("alt");
            if held{self.send_key(&v,false)?;}if !alt_held{self.send_key("alt",true)?;}
            self.send_key(&v,true)?;self.send_key(&v,false)?;
            if !alt_held{self.send_key("alt",false)?;}if held{self.send_key(&v,true)?;}
        }}
        if b(&self.cfg,"noDoubles")||self.mode==Mode::Drums||modifier==Some("ctrl") {let ids:Vec<_>=self.held.iter().filter_map(|(id,h)|(h.key==base).then_some(*id)).collect();for id in ids{self.release_note(id)?;}}
        let limit=n(&self.cfg,"fingerLimit",11.0).clamp(1.0,11.0) as usize;
        if limit<=10&&self.held.len()>=limit&&!self.held.contains_key(&id){self.log(format!("Finger limit ({limit}) reached, skipping note"));return Ok(());}
        if let Some(m)=modifier{self.send_key(m,true)?;}self.send_key(&base,true)?;if let Some(m)=modifier{self.send_key(m,false)?;}
        let deadline=if b(&self.cfg["customHoldLength"],"enabled"){Some(Instant::now()+Duration::from_secs_f64(n(&self.cfg["customHoldLength"],"noteLength",0.1).clamp(0.0,10.0)))}else{None};self.held.insert(id,Held{key:base,note:adjusted,deadline});self.report_notes();Ok(())
    }
}
impl Drop for Translator{fn drop(&mut self){self.release_all();}}
fn run_song(song:Song,mode:Mode,cfg:Value,device:Option<String>,mut speed:f64,rx:Receiver<Command>,tx:Reporter,stop:Arc<AtomicBool>){
    let result=(||->Result<(),String>{
        let mut tr=Translator::new(mode,cfg,device,tx.clone())?;let _=tx.send(Report::Log("nanoMIDI Mid2VK Translator v3.0".into()));
        let mut paused=false;let mut index=0;let mut pos=0_f64;let mut last=Instant::now();let total=song.duration.as_secs_f64();let mut shown_second=0_u64;let mut target=song.events.first().map(|e|e.at.as_secs_f64()).unwrap_or(total);speed=if speed.is_finite(){speed.clamp(0.01,5.0)}else{1.0};
        while !stop.load(Ordering::Acquire){
            let now=Instant::now();if !paused{pos+=now.duration_since(last).as_secs_f64()*speed;}last=now;tr.expire(now)?;
            let current_second=pos.min(total).max(0.0) as u64;
            if !paused&&current_second!=shown_second{let _=tx.send(Report::Time(pos.min(total),total));shown_second=current_second;}
            let pending=match rx.try_recv(){Ok(c)=>Some(Ok(c)),Err(mpsc::TryRecvError::Disconnected)=>break,Err(mpsc::TryRecvError::Empty)=>None};
            if pending.is_none() && !paused && index<song.events.len() && pos>=target {
                let e=&song.events[index];tr.process(e.message)?;index+=1;
                let next=song.events.get(index).map(|x|x.at.as_secs_f64()).unwrap_or(total);let gap=(next-e.at.as_secs_f64()).max(0.0);
                let factor=if b(&tr.cfg["randomFail"],"enabled")&&tr.rng.chance(n(&tr.cfg["randomFail"],"speed",0.0)){0.5+tr.rng.unit()}else{1.0};target+=gap*factor;continue;
            }
            if pending.is_none()&&!paused&&index==song.events.len()&&pos>=target{let _=tx.send(Report::Time(total,total));tr.release_all();if b(&tr.cfg,"loopSong")&&total>0.0{index=0;pos=0.0;shown_second=0;let _=tx.send(Report::Time(0.0,total));target=song.events.first().map(|e|e.at.as_secs_f64()).unwrap_or(total);last=Instant::now();}else{break;}}
            let mut delay=if paused{Duration::from_secs(1)}else{
                let event_wait=((target-pos)/speed).clamp(0.0,1.0);
                let clock_wait=((shown_second.saturating_add(1) as f64-pos)/speed).clamp(0.0,1.0);
                Duration::from_secs_f64(event_wait.min(clock_wait))
            };if let Some(t)=tr.next_release(){delay=delay.min(t.saturating_duration_since(Instant::now()));}
            let command=pending.unwrap_or_else(||rx.recv_timeout(delay));let changed_at=Instant::now();if !paused{pos+=changed_at.duration_since(last).as_secs_f64()*speed;}last=changed_at;match command{Ok(Command::Stop)|Err(RecvTimeoutError::Disconnected)=>break,Ok(Command::Pause)=>{paused=!paused;let _=tx.send(Report::Time(pos.min(total),total));if paused&&b(&tr.cfg,"releaseOnPause"){tr.release_all();}let _=tx.send(Report::Paused(paused));tr.log(if paused{"Playback paused."}else{"Playback resumed."}.into());last=Instant::now();},Ok(Command::Speed(v))=>{speed=if v.is_finite(){v.clamp(0.01,5.0)}else{1.0};tr.log(format!("Speed: {:.0}%",speed*100.0));},Ok(Command::Options(v))=>tr.options(v)?,_=>{}}
        }Ok(())})();if let Err(e)=result{let _=tx.send(Report::Error(e));}
}
fn run_live(cfg:Value,device:String,rx:Receiver<Command>,tx:Reporter,stop:Arc<AtomicBool>){
    let result=(||->Result<(),String>{let mut tr=Translator::new(Mode::Live,cfg,None,tx.clone())?;let mut midi=MidiInput::new("nanoMIDIPlayer").map_err(|e|e.to_string())?;midi.ignore(Ignore::None);let port=midi.ports().into_iter().find(|p|midi.port_name(p).ok().as_deref()==Some(device.as_str())).ok_or("MIDI input not found")?;
        let (it,ir)=mpsc::sync_channel::<Message>(4096);let overflow=Arc::new(AtomicBool::new(false));let o=overflow.clone();let _connection=midi.connect(&port,"nanoMIDIPlayer",move |_,data,_|{if let Some(m)=Message::from_bytes(data){if it.try_send(m).is_err(){o.store(true,Ordering::Release);}}},()).map_err(|e|e.to_string())?;tr.log(format!("Connected: {device}"));
        while !stop.load(Ordering::Acquire){if overflow.load(Ordering::Acquire){return Err("MIDI input queue overflow; released keys and stopped safely".into());}tr.expire(Instant::now())?;match rx.try_recv(){Ok(Command::Stop)|Err(mpsc::TryRecvError::Disconnected)=>break,Ok(Command::Options(v))=>tr.options(v)?,_=>{}}let delay=tr.next_release().map(|x|x.saturating_duration_since(Instant::now())).unwrap_or(Duration::from_millis(10)).min(Duration::from_millis(10));match ir.recv_timeout(delay){Ok(m)=>tr.process(m)?,Err(RecvTimeoutError::Disconnected)=>break,_=>{}}}Ok(())})();if let Err(e)=result{let _=tx.send(Report::Error(e));}
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn translator()->Translator{
        let (normal,_)=mpsc::sync_channel(16);let (critical,_)=mpsc::channel();
        Translator{mode:Mode::Piano,cfg:crate::config::defaults()["midiPlayer"].clone(),mappings:MappingCache::default(),output:Output::TestKeys(Vec::new()),held:HashMap::new(),physical:HashSet::new(),midi_held:HashSet::new(),sustain:false,sustain_channels:HashSet::new(),midi_sources:HashMap::new(),rng:Random::new(),report:Reporter::new(normal,critical,None)}
    }
    fn message(status:u8,a:u8,b:u8)->Message{Message{status,a,b,len:3}}
    #[test] fn note_off_releases_original_key_after_keymap_change(){
        let mut tr=translator();tr.process(message(0x90,60,100)).unwrap();assert!(tr.physical.contains("t"));
        let mut cfg=tr.cfg.clone();cfg["pitchOffset"]=json!(12);cfg["pianoMap"]["61keyMap"]["60"]=json!("x");tr.options(cfg).unwrap();
        tr.process(message(0x80,60,0)).unwrap();assert!(tr.physical.is_empty());assert!(tr.held.is_empty());
    }
    #[test] fn sustain_ignores_other_cc_and_releases_at_cutoff_after_last_channel(){
        let mut tr=translator();tr.cfg["sustain"]=json!(true);
        tr.process(message(0xb0,7,127)).unwrap();assert!(!tr.sustain);
        tr.process(message(0xb0,64,127)).unwrap();tr.process(message(0xb1,64,127)).unwrap();assert!(tr.sustain);
        tr.process(message(0xb0,64,63)).unwrap();assert!(tr.sustain);
        tr.process(message(0xb1,64,63)).unwrap();assert!(!tr.sustain);assert!(!tr.physical.contains("space"));
    }
    #[test] fn all_notes_off_releases_only_its_channel(){
        let mut tr=translator();tr.process(message(0x90,60,80)).unwrap();tr.process(message(0x91,62,80)).unwrap();
        tr.process(message(0xb0,123,0)).unwrap();assert!(!tr.physical.contains("t"));assert!(tr.physical.contains("y"));
        tr.release_all();assert!(tr.physical.is_empty());
    }
    #[test] fn cached_mappings_refresh_with_options(){
        let mut tr=translator();
        assert_eq!(tr.piano_mapping(60).as_ref().unwrap().0,"t");
        let mut cfg=tr.cfg.clone();cfg["pianoMap"]["61keyMap"]["60"]=json!("z");
        tr.options(cfg).unwrap();
        assert_eq!(tr.piano_mapping(60).as_ref().unwrap().0,"z");
    }
    #[test] fn file_players_do_not_send_unused_note_visualizations(){
        let mut tr=translator();
        let (normal,rx)=mpsc::sync_channel(16);let (critical,_)=mpsc::channel();
        tr.report=Reporter::new(normal,critical,None);
        tr.process(message(0x90,60,100)).unwrap();
        assert!(rx.try_iter().all(|r|!matches!(r,Report::Notes(_))));
        tr.mode=Mode::Live;tr.report_notes();
        assert!(matches!(rx.try_recv(),Ok(Report::Notes(_))));
    }
    #[test] fn visual_wakeups_are_coalesced_but_terminal_reports_wake_immediately(){
        let (normal,_rx)=mpsc::sync_channel(8);let (critical,_critical_rx)=mpsc::channel();
        let count=Arc::new(std::sync::atomic::AtomicUsize::new(0));let c=count.clone();
        let wake:Wake=Arc::new(move |urgent|{c.fetch_add(if urgent{10}else{1},Ordering::Relaxed);});
        let reporter=Reporter::new(normal,critical,Some(wake));
        reporter.send(Report::Log("a".into())).unwrap();reporter.send(Report::Log("b".into())).unwrap();
        assert_eq!(count.load(Ordering::Relaxed),1);
        reporter.pending.store(false,Ordering::Release);reporter.send(Report::Time(1.,2.)).unwrap();
        reporter.send(Report::Finished).unwrap();assert_eq!(count.load(Ordering::Relaxed),12);
    }
    #[test] fn full_visual_queue_does_not_drop_terminal_reports(){
        let (normal,rx)=mpsc::sync_channel(1);let (critical,critical_rx)=mpsc::channel();let reporter=Reporter::new(normal,critical,None);
        reporter.send(Report::Log("a".into())).unwrap();reporter.send(Report::Log("b".into())).unwrap();reporter.send(Report::Finished).unwrap();
        assert!(matches!(rx.try_recv(),Ok(Report::Log(_))));assert!(matches!(critical_rx.try_recv(),Ok(Report::Finished)));
    }
}
