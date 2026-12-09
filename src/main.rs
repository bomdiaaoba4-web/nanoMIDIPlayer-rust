#![cfg_attr(target_os="windows", windows_subsystem="windows")]
mod graphics;
#[cfg(windows)] mod dx11;
use graphics::{Backend,parse_backend};
use eframe::egui::{self,Color32,RichText,Vec2,TextureHandle,Rect,Pos2,FontId};
use global_hotkey::{GlobalHotKeyManager,GlobalHotKeyEvent,HotKeyState,hotkey::{HotKey,Code}};
use nanomidiplayer_rust::{config::{self,b,n,s},engine::{self,Mode,Worker,Command,Report},midi,online};
use serde_json::{Value,json};
use base64::Engine as _;
use std::{collections::{HashMap,VecDeque,HashSet},path::{Path,PathBuf},sync::{mpsc::{self,Sender,Receiver},Arc,atomic::{AtomicBool,Ordering}},thread,time::{Duration,Instant},io::Write};
const TABS:[(&str,&str,&str);7]=[("MIDI Player","piano","MidiPlayer"),("Drums Player","drum","DrumsMacro"),("MIDI Hub","piano","MIDIHub"),("MIDI To QWERTY","keyboard","MidiToQWERTY"),("Settings","cogwheel","Settings"),("Info","info","Settings"),("PERMISSIONS\nREQUIRED!","padlock","Settings")];
const HOTKEYS:[(&str,&str);5]=[("play","Play"),("pause","Pause"),("stop","Stop"),("speedup","Speed Up"),("slowdown","Slow Down")];
const THEMES:[(&str,&str);7]=[("Dark (Default)",include_str!("../assets/themes/dark.json")),("Discord",include_str!("../assets/themes/discord.json")),("Forest",include_str!("../assets/themes/forest.json")),("Halloween",include_str!("../assets/themes/halloween.json")),("Light",include_str!("../assets/themes/light.json")),("Oceanic Blue",include_str!("../assets/themes/oceanic.json")),("Red Velvet",include_str!("../assets/themes/redvelvet.json"))];
fn mode(tab:usize)->Option<Mode>{match tab{0=>Some(Mode::Piano),1=>Some(Mode::Drums),3=>Some(Mode::Live),_=>None}}
fn color(v:&Value,fallback:Color32)->Color32{let Some(t)=v.as_str().and_then(|t|t.strip_prefix('#')) else{return fallback;};if t.len()!=6{return fallback;}u32::from_str_radix(t,16).map(|c|Color32::from_rgb((c>>16) as u8,(c>>8) as u8,c as u8)).unwrap_or(fallback)}
fn tex(ctx:&egui::Context,name:&str,data:&[u8])->Option<TextureHandle>{let mut reader=image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok()?;let mut limits=image::Limits::default();limits.max_image_width=Some(4096);limits.max_image_height=Some(4096);limits.max_alloc=Some(80*1024*1024);reader.limits(limits);let img=reader.decode().ok()?.into_rgba8();Some(ctx.load_texture(name,egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()),egui::TextureOptions::LINEAR))}
fn hotkey_code(v:&str)->Option<Code>{use Code::*;Some(match v.to_ascii_lowercase().as_str(){"f1"=>F1,"f2"=>F2,"f3"=>F3,"f4"=>F4,"f5"=>F5,"f6"=>F6,"f7"=>F7,"f8"=>F8,"f9"=>F9,"f10"=>F10,"f11"=>F11,"f12"=>F12,"a"=>KeyA,"b"=>KeyB,"c"=>KeyC,"d"=>KeyD,"e"=>KeyE,"f"=>KeyF,"g"=>KeyG,"h"=>KeyH,"i"=>KeyI,"j"=>KeyJ,"k"=>KeyK,"l"=>KeyL,"m"=>KeyM,"n"=>KeyN,"o"=>KeyO,"p"=>KeyP,"q"=>KeyQ,"r"=>KeyR,"s"=>KeyS,"t"=>KeyT,"u"=>KeyU,"v"=>KeyV,"w"=>KeyW,"x"=>KeyX,"y"=>KeyY,"z"=>KeyZ,"0"=>Digit0,"1"=>Digit1,"2"=>Digit2,"3"=>Digit3,"4"=>Digit4,"5"=>Digit5,"6"=>Digit6,"7"=>Digit7,"8"=>Digit8,"9"=>Digit9,"space"=>Space,"tab"=>Tab,"esc"|"escape"=>Escape,"enter"=>Enter,"backspace"=>Backspace,"delete"=>Delete,"home"=>Home,"end"=>End,"pageup"=>PageUp,"pagedown"=>PageDown,"up"=>ArrowUp,"down"=>ArrowDown,"left"=>ArrowLeft,"right"=>ArrowRight,_=>return None})}
fn font(ctx:&egui::Context){let paths=if cfg!(target_os="windows"){vec!["C:/Windows/Fonts/consolab.ttf","C:/Windows/Fonts/consola.ttf"]}else if cfg!(target_os="macos"){vec!["/System/Library/Fonts/Menlo.ttc"]}else{vec!["/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf","/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"]};for path in paths{if let Ok(data)=std::fs::read(path){let mut fonts=egui::FontDefinitions::default();fonts.font_data.insert("nano".into(),egui::FontData::from_owned(data).into());for family in [egui::FontFamily::Monospace,egui::FontFamily::Proportional]{fonts.families.entry(family).or_default().insert(0,"nano".into());}ctx.set_fonts(fonts);break;}}}
#[derive(Default)]struct Player {worker:Option<Worker>,logs:VecDeque<String>,speed:f64,paused:bool,position:f64,total:f64,notes:Vec<u8>}
impl Player {fn new()->Self{Self{speed:100.0,..Self::default()}}}
enum Net { Hotkey(GlobalHotKeyEvent), Duration(Mode,String,Result<f64,String>), Hub(Result<Value,String>), Download(Result<PathBuf,String>), Cover(String,Result<Vec<u8>,String>), Info(String), Update(Result<Value,String>), RemoteConfig(Value), Themes(Value), Theme(Result<Value,String>), Devices(bool,Result<Vec<String>,String>) }
#[derive(Clone)]
struct NetSender { sender: Sender<Net>, ctx: egui::Context }
impl NetSender {
    fn send(&self, message: Net) -> Result<(), mpsc::SendError<Net>> {
        self.sender.send(message)?;
        self.ctx.request_repaint_of(egui::ViewportId::ROOT);
        Ok(())
    }
}
struct App {style_section:Option<&'static str>,topmost_applied:Option<bool>,software_renderer:bool,cfg:Value,theme:Value,dir:PathBuf,tab:usize,players:[Player;3],inputs:Vec<String>,outputs:Vec<String>,input:String,output:String,icons:HashMap<String,TextureHandle>,manager:Option<GlobalHotKeyManager>,hotkeys:Vec<(HotKey,String)>,edit_hotkey:Option<String>,hotkey_text:String,tx:NetSender,rx:Receiver<Net>,hub:Vec<Value>,hub_loaded:bool,hub_loading:bool,hub_error:String,search:String,applied_search:String,sort:String,page:usize,covers:HashMap<String,TextureHandle>,requested:HashSet<String>,download_pending:bool,info:String,remote_themes:HashMap<String,String>,notice:Option<String>,update:Option<String>,telemetry_stop:Arc<AtomicBool>,logfile:Option<std::io::BufWriter<std::fs::File>>,show_debug:bool,debug:VecDeque<String>,dirty:bool,last_save:Instant,safe_mode:bool,save_allowed:bool}
impl App {
    fn new(cc:&eframe::CreationContext<'_>,safe_mode:bool)->Self {
        let software=cc.wgpu_render_state.as_ref().is_some_and(|r|r.adapter.get_info().device_type==eframe::wgpu::DeviceType::Cpu);
        Self::new_for(&cc.egui_ctx,safe_mode,software)
    }
    fn new_for(ctx:&egui::Context,safe_mode:bool,software_renderer:bool)->Self {
        startup_log("Initializing configuration and fonts");if !safe_mode{font(ctx);}let dir=config::base_dir();let _=std::fs::create_dir_all(&dir);let (cfg,warning,save_allowed)=if safe_mode{(config::defaults(),Some("Safe mode: local config and theme ignored; network and global hotkeys disabled; changes will not be saved.".into()),false)}else{config::load_config(&dir)};let mut theme=if safe_mode{config::default_theme()}else{config::read_json(&dir.join("assets").join("activeTheme.json")).unwrap_or_else(|_|serde_json::from_str(include_str!("../assets/activeTheme.json")).unwrap_or_else(|_|config::default_theme()))};config::repair_schema(&mut theme,&config::default_theme());let (sender,rx)=mpsc::channel();let tx=NetSender{sender,ctx:ctx.clone()};if !safe_mode{let t=tx.clone();GlobalHotKeyEvent::set_event_handler(Some(move |ev:GlobalHotKeyEvent|{if ev.state==HotKeyState::Pressed{let _=t.send(Net::Hotkey(ev));}}));}let logdir=dir.join("logs");let _=std::fs::create_dir_all(&logdir);let mut old:Vec<_>=std::fs::read_dir(&logdir).into_iter().flatten().flatten().filter(|f|f.file_name().to_string_lossy().starts_with("nanoMIDIPlayer_")&&f.path().extension().is_some_and(|x|x=="log")).collect();old.sort_by_key(|x|x.metadata().and_then(|m|m.modified()).ok());let excess=old.len().saturating_sub(9);for f in old.into_iter().take(excess){let _=std::fs::remove_file(f.path());}let epoch=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();let logfile=std::fs::File::create(logdir.join(format!("nanoMIDIPlayer_{epoch}.log"))).ok().map(|f|std::io::BufWriter::with_capacity(16384,f));
        let mut app=Self{style_section:None,topmost_applied:None,software_renderer,cfg,theme,dir,tab:0,players:std::array::from_fn(|_|Player::new()),inputs:vec![],outputs:vec![],input:String::new(),output:String::new(),icons:HashMap::new(),manager:if safe_mode{None}else{GlobalHotKeyManager::new().map_err(|e|startup_log(&format!("Global hotkeys unavailable: {e}"))).ok()},hotkeys:vec![],edit_hotkey:None,hotkey_text:String::new(),tx,rx,hub:vec![],hub_loaded:false,hub_loading:false,hub_error:String::new(),search:String::new(),applied_search:String::new(),sort:"Newest".into(),page:0,covers:HashMap::new(),requested:HashSet::new(),download_pending:false,info:include_str!("../assets/INFO-offline.md").into(),remote_themes:HashMap::new(),notice:warning,update:None,telemetry_stop:Arc::new(AtomicBool::new(false)),logfile,show_debug:std::env::args().any(|a|a=="--debug"),debug:VecDeque::new(),dirty:save_allowed,last_save:Instant::now(),safe_mode,save_allowed};
        startup_log("Loading embedded theme icons");app.load_icons(ctx);if !safe_mode{app.register_hotkeys();app.refresh_devices(false);app.refresh_devices(true);app.fetch_startup();app.set_telemetry();for m in [Mode::Piano,Mode::Drums]{let file=s(&app.cfg[m.section()],"currentFile").to_owned();if !file.is_empty(){let t=app.tx.clone();thread::spawn(move||{let result=midi::load(Path::new(&file)).map(|song|song.duration.as_secs_f64());let _=t.send(Net::Duration(m,file,result));});}}}startup_log("Application initialized");app
    }
    fn idx(m:Mode)->usize{match m{Mode::Piano=>0,Mode::Drums=>1,Mode::Live=>2}}
    fn c(&self,section:&str,key:&str,fallback:Color32)->Color32{color(&self.theme["Theme"][section][key],fallback)}
    fn load_icons(&mut self,ctx:&egui::Context){self.icons.clear();for name in ["banner","piano","drum","keyboard","cogwheel","info","reset","search","download","padlock"]{if let Some(b64)=self.theme["Theme"]["Icons"][name].as_str(){if b64.len()>8*1024*1024{continue;}if let Ok(data)=base64::engine::general_purpose::STANDARD.decode(b64){if let Some(t)=tex(ctx,name,&data){self.icons.insert(name.into(),t);}}}}}
    fn log(&mut self,i:usize,text:String){let p=&mut self.players[i];p.logs.push_back(text.clone());let max=[8,14,13][i];while p.logs.len()>max{p.logs.pop_front();}self.debug.push_back(text.clone());while self.debug.len()>1000{self.debug.pop_front();}if let Some(f)=&mut self.logfile{let _=writeln!(f,"{text}");}}
    fn message(&mut self,text:String){self.notice=Some(text.clone());self.log(0,text);}
    fn save(&mut self){if self.dirty&&self.save_allowed{match config::write_json(&self.dir.join("config.json"),&self.cfg){Ok(())=>{self.dirty=false;self.last_save=Instant::now();},Err(e)=>{self.notice=Some(format!("Cannot save settings: {e}"));self.last_save=Instant::now();self.dirty=false;}}}}
    fn change(&mut self,section:&str,key:&str,value:Value){if self.cfg[section][key]!=value{self.cfg[section][key]=value;self.dirty=true;for m in [Mode::Piano,Mode::Drums,Mode::Live]{if section==m.section(){if let Some(w)=&self.players[Self::idx(m)].worker{w.send(Command::Options(self.cfg[section].clone()));}}}if section=="appUI"&&key=="sendTelemetry"{self.set_telemetry();}}}
    fn change_nested(&mut self,section:&str,parent:&str,key:&str,value:Value){let mut v=self.cfg[section][parent].clone();v[key]=value;self.change(section,parent,v);}
    fn refresh_devices(&self,input:bool){let t=self.tx.clone();thread::spawn(move||{let _=t.send(Net::Devices(input,engine::devices(input)));});}
    fn fetch_startup(&self){let t=self.tx.clone();let updates=b(&self.cfg["appUI"],"checkForUpdates");let force=b(&self.cfg["appUI"],"forceTheme");thread::spawn(move||{if let Ok(v)=online::json(&format!("{}defaultConfig.json",online::REPO_API)){let _=t.send(Net::RemoteConfig(v));}if let Ok(v)=online::json(&format!("{}theme.json",online::REPO_API)){if force{if let Some(url)=v["defaultTheme"].as_str().and_then(|name|v["availableThemes"].get(name)).and_then(Value::as_str){if url.starts_with("https://"){let _=t.send(Net::Theme(online::json(url)));}}}let _=t.send(Net::Themes(v));}if updates&&cfg!(windows){let _=t.send(Net::Update(online::json(&format!("{}version.json",online::REPO_API))));}if let Ok(data)=online::bytes(&format!("{}INFO.md",online::REPO_API),2*1024*1024){if let Ok(text)=String::from_utf8(data){let _=t.send(Net::Info(text));}}});}
    fn set_telemetry(&mut self){self.telemetry_stop.store(true,Ordering::Release);if !self.safe_mode&&b(&self.cfg["appUI"],"sendTelemetry"){let stop=Arc::new(AtomicBool::new(false));self.telemetry_stop=stop.clone();thread::spawn(move||{while !stop.load(Ordering::Acquire){let _=online::ping();for _ in 0..500{if stop.load(Ordering::Acquire){return;}thread::sleep(Duration::from_millis(100));}}});}}
    fn register_hotkeys(&mut self){if self.safe_mode{return;}if let Some(m)=&self.manager{for (k,_) in self.hotkeys.drain(..){let _=m.unregister(k);}let mut errors=Vec::new();for (k,_) in HOTKEYS{if let Some(code)=hotkey_code(s(&self.cfg["hotkeys"],k)){let h=HotKey::new(None,code);match m.register(h){Ok(())=>self.hotkeys.push((h,k.into())),Err(e)=>errors.push(format!("{k}: {e}"))}}}if !errors.is_empty(){self.log(0,format!("Global hotkey registration: {}",errors.join("; ")));}}else{self.log(0,"Global hotkeys unavailable on this desktop session".into());}}
    fn select(&mut self,m:Mode,path:PathBuf){let i=Self::idx(m);if self.players[i].worker.is_some(){self.message("Stop playback before selecting another MIDI file.".into());return;}match midi::load(&path){Ok(song)=>{let f=path.to_string_lossy().into_owned();let section=m.section();let mut list=self.cfg[section]["midiList"].as_array().cloned().unwrap_or_default();if !list.contains(&json!(f)){list.push(json!(f));}self.change(section,"currentFile",json!(f));self.change(section,"midiList",json!(list));self.players[i].position=0.;self.players[i].total=song.duration.as_secs_f64();self.log(i,format!("Selected MIDI File: {}",path.display()));},Err(e)=>self.message(e)}}
    fn choose_file(&mut self,m:Mode){if let Some(path)=rfd::FileDialog::new().add_filter("MIDI Files",&["mid","midi"]).pick_file(){self.select(m,path);}}
    fn start(&mut self,m:Mode){let i=Self::idx(m);if self.players[i].worker.is_some(){if m==Mode::Live{self.stop(m)}else if self.players[i].paused{self.players[i].worker.as_ref().unwrap().send(Command::Pause);}return;}if self.players.iter().enumerate().any(|(j,p)|j!=i&&p.worker.is_some()){self.message("Stop the other player or MIDI input before starting another session.".into());return;}let cfg=self.cfg[m.section()].clone();
        // Coalesce worker notifications; the renderer never controls MIDI timing.
        let ctx=self.tx.ctx.clone();
        // WARP redraws the entire window on the CPU. File players show whole seconds and a text console, not a continuous visualization.
        let interval=Duration::from_millis(if self.software_renderer {if m==Mode::Live{100}else{750}}else{25});
        let wake:engine::Wake=Arc::new(move |urgent|{if urgent{ctx.request_repaint_of(egui::ViewportId::ROOT);}else{ctx.request_repaint_after_for(interval,egui::ViewportId::ROOT);}});
        let w=if m==Mode::Live{if self.input.is_empty(){self.message("Select a MIDI input device first".into());return;}Worker::live_with_waker(cfg,self.input.clone(),wake)}else{let file=s(&cfg,"currentFile").to_owned();if file.is_empty(){self.message("Select MIDI File (.mid | .midi)".into());return;}let song=match midi::load(Path::new(&file)){Ok(s)=>s,Err(e)=>{self.message(e);return;}};let output=if m==Mode::Piano&&b(&cfg,"useMIDIOutput"){if self.output.is_empty(){self.message("Select a MIDI output device first".into());return;}Some(self.output.clone())}else{None};self.players[i].total=song.duration.as_secs_f64();self.players[i].position=0.;self.log(i,format!("Playing MIDI file: {file}"));Worker::song_with_waker(song,m,cfg,output,self.players[i].speed/100.,wake)};self.players[i].paused=false;self.players[i].worker=Some(w);}
    fn stop(&mut self,m:Mode){if let Some(w)=&self.players[Self::idx(m)].worker{w.stop();}}
    fn speed(&mut self,m:Mode,v:f64){let p=&mut self.players[Self::idx(m)];p.speed=if v.is_finite(){v.clamp(1.,500.)}else{100.};if let Some(w)=&p.worker{w.send(Command::Speed(p.speed/100.));}}
    fn action(&mut self,action:&str){if action=="stop"{for m in [Mode::Piano,Mode::Drums,Mode::Live]{self.stop(m);}return;}let active=[Mode::Piano,Mode::Drums,Mode::Live].into_iter().find(|m|self.players[Self::idx(*m)].worker.is_some());let Some(m)=active.or_else(||mode(self.tab)) else{return;};if m==Mode::Live{return;}let i=Self::idx(m);match action{"play"=>self.start(m),"pause"=>{if let Some(w)=&self.players[i].worker{w.send(Command::Pause);}},"stop"=>self.stop(m),"speedup"|"slowdown"=>{let delta=n(&self.cfg[m.section()],"decreaseSize",5.0)*if action=="speedup"{1.}else{-1.};self.speed(m,self.players[i].speed+delta);},_=>{}}}
    fn collect(&mut self,ctx:&egui::Context){for i in 0..3{let reports:Vec<_>=self.players[i].worker.as_ref().map(|w|w.drain_reports()).unwrap_or_default();for r in reports{match r{Report::Log(l)=>self.log(i,l),Report::Time(t,total)=>{self.players[i].position=t;self.players[i].total=total;},Report::Paused(p)=>self.players[i].paused=p,Report::Notes(notes)=>self.players[i].notes=notes,Report::Error(e)=>self.message(e),Report::Finished=>{self.players[i].worker.take();self.players[i].paused=false;self.players[i].notes.clear();self.log(i,"Playback stopped.".into());}}}}let messages:Vec<_>=self.rx.try_iter().collect();for r in messages{match r{Net::Hotkey(ev)=>{if self.edit_hotkey.is_none(){if let Some(action)=self.hotkeys.iter().find(|(k,_)|k.id()==ev.id).map(|(_,a)|a.clone()){self.action(&action);}}},Net::Duration(m,file,result)=>{if s(&self.cfg[m.section()],"currentFile")==file.as_str()&&self.players[Self::idx(m)].worker.is_none(){match result{Ok(duration)=>self.players[Self::idx(m)].total=duration,Err(e)=>self.log(Self::idx(m),format!("Saved MIDI unavailable: {e}"))}}},Net::Devices(input,result)=>match result{Ok(v)=>if input{if !v.contains(&self.input){self.input=v.first().cloned().unwrap_or_default();}self.inputs=v;}else{if !v.contains(&self.output){self.output=v.first().cloned().unwrap_or_default();}self.outputs=v;},Err(e)=>self.log(0,format!("MIDI device discovery: {e}"))},Net::Hub(result)=>{self.hub_loading=false;match result{Ok(v)=>{self.hub=v.as_array().cloned().unwrap_or_default();self.hub_loaded=true;self.hub_error.clear();},Err(e)=>self.hub_error=e}},Net::Download(result)=>{self.download_pending=false;match result{Ok(p)=>{self.select(Mode::Piano,p);self.tab=0;},Err(e)=>self.message(e)}},Net::Cover(name,result)=>if let Ok(bytes)=result{if let Some(t)=tex(ctx,&name,&bytes){if self.covers.len()>=80{if let Some(k)=self.covers.keys().next().cloned(){self.covers.remove(&k);self.requested.remove(&k);}}self.covers.insert(name,t);}},Net::Info(s)=>self.info=s,Net::Update(result)=>if let Ok(v)=result{let list=|k:&str|v[k].as_array().is_some_and(|a|a.iter().any(|x|x.as_str()==Some(config::VERSION)));if list("avoid"){self.update=Some(format!("Critical Update Required\n{}",s(&v,"alertMessage")));}else if !list("latest"){self.update=Some("A new version of nanoMIDIPlayer is available.".into());}},Net::RemoteConfig(v)=>{config::merge_missing(&mut self.cfg,&v);self.dirty=true;},Net::Themes(v)=>if let Some(m)=v["availableThemes"].as_object(){self.remote_themes=m.iter().filter_map(|(k,v)|v.as_str().filter(|x|x.starts_with("https://")).map(|x|(k.clone(),x.into()))).collect();},Net::Theme(result)=>match result{Ok(v)=>self.apply_theme(ctx,v),Err(e)=>self.message(e)}}}while let Ok(ev)=GlobalHotKeyEvent::receiver().try_recv(){if ev.state==HotKeyState::Pressed&&self.edit_hotkey.is_none(){if let Some(action)=self.hotkeys.iter().find(|(k,_)|k.id()==ev.id).map(|(_,a)|a.clone()){self.action(&action);}}}}
    fn apply_theme(&mut self,ctx:&egui::Context,mut v:Value){if !v["Theme"].is_object(){self.message("Invalid theme file".into());return;}config::repair_schema(&mut v,&config::default_theme());self.theme=v;self.style_section=None;self.load_icons(ctx);ctx.request_repaint();if !self.safe_mode{if let Err(e)=config::write_json(&self.dir.join("assets").join("activeTheme.json"),&self.theme){self.message(e.to_string());}}}
    fn load_hub(&mut self){let covers=&self.covers;self.requested.retain(|k|covers.contains_key(k));if self.safe_mode{self.hub_error="Online MIDI Hub disabled in safe mode.".into();return;}if self.hub_loading{return;}self.hub_loading=true;self.hub_error.clear();let t=self.tx.clone();thread::spawn(move||{let _=t.send(Net::Hub(online::json(online::HUB_URL)));});}
    fn toggle(&mut self,ui:&mut egui::Ui,section:&str,key:&str,label:&str,theme:&str){let mut value=b(&self.cfg[section],key);let r=switch(ui,&mut value,label,self.c(theme,"SwitchEnabled",Color32::DARK_GREEN),self.c(theme,"SwitchDisabled",Color32::RED),self.c(theme,"SwitchCircle",Color32::DARK_GRAY));let r=if b(&self.cfg["appUI"],"tooltip"){r.on_hover_text(match key{"sustain"=>"Simulates Pedal by Spacebar. Only works on supported games.","noDoubles"=>"Prevents overlapping notes from pressing the same key.","velocity"=>"Simulates MIDI note velocity.","88Keys"=>"Enables the 88-key mapping.","useMIDIOutput"=>"Simulates MIDI signals to the selected MIDI Output Device.","loopSong"=>"Repeat the current MIDI file.","releaseOnPause"=>"Release held keys when playback is paused.",_=>label})}else{r};if r.changed(){self.change(section,key,json!(value));}}
    fn hotkey_button(&mut self,ui:&mut egui::Ui,k:&str,label:&str){ui.horizontal(|ui|{ui.label(label);if ui.button(s(&self.cfg["hotkeys"],k).to_uppercase()).clicked(){self.edit_hotkey=Some(k.into());self.hotkey_text=s(&self.cfg["hotkeys"],k).into();}});}
    fn slider(&mut self,ui:&mut egui::Ui,section:&str,parent:Option<&str>,key:&str,label:&str,range:std::ops::RangeInclusive<f64>,step:f64,default:f64){let mut v=n(parent.map(|p|&self.cfg[section][p]).unwrap_or(&self.cfg[section]),key,default);ui.horizontal(|ui|{ui.label(label);let changed=ui.add(egui::Slider::new(&mut v,range).step_by(step).show_value(true)).changed();let reset=ui.button("↻").clicked();if reset{v=default;}if changed||reset{if let Some(p)=parent{self.change_nested(section,p,key,json!(v));}else{self.change(section,key,json!(v));}}});}
    fn nav(&mut self,ui:&mut egui::Ui){let nav="Navigation";ui.add_space(19.);ui.horizontal(|ui|{ui.add_space(20.);if let Some(t)=self.icons.get("banner"){ui.image((t.id(),Vec2::new(86.,26.)));}});ui.add_space(19.);for i in 0..5{let (label,icon,_)=TABS[i];let selected=self.tab==i;let fill=self.c(nav,if selected{"TabButtonSelectedColor"}else{"TabButtonColor"},Color32::BLACK);let (r,res)=ui.allocate_exact_size(Vec2::new(ui.available_width(),40.),egui::Sense::click());let fill=if res.hovered(){self.c(nav,"TabButtonHoverColor",fill)}else{fill};ui.painter().rect_filled(r,0.,fill);if let Some(t)=self.icons.get(icon){ui.painter().image(t.id(),Rect::from_min_size(r.min+Vec2::new(9.,10.),Vec2::splat(20.)),Rect::from_min_max(Pos2::ZERO,Pos2::new(1.,1.)),Color32::WHITE);}ui.painter().text(r.min+Vec2::new(35.,20.),egui::Align2::LEFT_CENTER,label,FontId::proportional(14.),self.c(nav,"TextColor",Color32::WHITE));if res.clicked(){self.tab=i;if i==2&&!self.hub_loaded{self.load_hub();}}}let space=(ui.available_height()-if cfg!(target_os="macos"){118.}else{78.}).max(0.);ui.add_space(space);for key in ["CustomThemeWatermarkLN1","CustomThemeWatermarkLN2"]{ui.label(RichText::new(s(&self.theme["Theme"][nav],key)).color(self.c(nav,"CustomWatermarkColor",Color32::DARK_GRAY)));}if cfg!(target_os="macos")&&ui.add_sized([ui.available_width(),40.],egui::Button::new("PERMISSIONS REQUIRED!").fill(Color32::DARK_RED)).clicked(){self.tab=6;}if ui.add_sized([ui.available_width(),40.],egui::Button::new(RichText::new(format!("nanoMIDIPlayer\n{}",config::VERSION)).color(self.c(nav,"WatermarkColor",Color32::GRAY))).fill(self.c(nav,"TabButtonColor",Color32::BLACK))).clicked(){self.tab=5;}}
    fn device_row(&mut self,ui:&mut egui::Ui,input:bool){ui.horizontal(|ui|{let list=if input{&self.inputs}else{&self.outputs};let selected=if input{&mut self.input}else{&mut self.output};egui::ComboBox::from_id_salt(if input{"input"}else{"output"}).width(310.).selected_text(if selected.is_empty(){"No MIDI devices"}else{selected.as_str()}).show_ui(ui,|ui|{for d in list{ui.selectable_value(selected,d.clone(),d);}});if ui.button("↻").clicked(){self.refresh_devices(input);}});}
    fn file_row(&mut self,ui:&mut egui::Ui,m:Mode){let section=m.section();ui.horizontal(|ui|{ui.label("MIDI File Path");if ui.add_enabled(self.players[Self::idx(m)].worker.is_none(),egui::Button::new("Select File")).clicked(){self.choose_file(m);}});let current=s(&self.cfg[section],"currentFile").to_owned();let items=self.cfg[section]["midiList"].as_array().cloned().unwrap_or_default();let mut selected=current.clone();egui::ComboBox::from_id_salt((section,"file")).width(350.).selected_text(if current.is_empty(){"Select MIDI File"}else{&current}).show_ui(ui,|ui|{for p in &items{if let Some(f)=p.as_str(){ui.selectable_value(&mut selected,f.into(),f);}}});if current!=selected{self.select(m,PathBuf::from(selected));}}
    fn console(&self,ui:&mut egui::Ui,m:Mode,width:f32,height:f32,section:&str){let p=&self.players[Self::idx(m)];egui::Frame::none().fill(self.c(section,"ConsoleBackground",Color32::BLACK)).inner_margin(3.).show(ui,|ui|{ui.set_min_size(Vec2::new(width,height));ui.set_max_width(width);if b(&self.cfg["appUI"],"console"){egui::ScrollArea::vertical().id_salt((section,"console")).max_height(height).auto_shrink([false,false]).animated(!self.software_renderer).stick_to_bottom(true).show(ui,|ui|{for l in &p.logs{ui.label(RichText::new(l).size(11.));}});}});}
    fn player(&mut self,ui:&mut egui::Ui,m:Mode){let i=Self::idx(m);let section=m.section();let theme=if m==Mode::Piano{"MidiPlayer"}else{"DrumsMacro"};ui.add_space(8.);if m==Mode::Piano{ui.horizontal(|ui|{ui.label("MIDI Output Device");self.toggle(ui,section,"useMIDIOutput","Use MIDI Output",theme);});self.device_row(ui,false);ui.add_space(8.);}self.file_row(ui,m);ui.add_space(8.);
        ui.horizontal_top(|ui|{ui.vertical(|ui|{ui.set_width(142.);if m==Mode::Piano{for (key,label) in [("sustain","Sustain"),("noDoubles","No Doubles"),("velocity","Velocity"),("88Keys","88 Keys")]{self.toggle(ui,section,key,label,theme);}ui.horizontal(|ui|{ui.label("Pitch");let mut v=n(&self.cfg[section],"pitchOffset",0.) as i32;egui::ComboBox::from_id_salt("pitch").width(75.).selected_text(match v{-24=>"Lowest",-12=>"Low",12=>"High",24=>"Highest",_=>"Middle"}).show_ui(ui,|ui|{for (x,label) in [(-24,"Lowest"),(-12,"Low"),(0,"Middle"),(12,"High"),(24,"Highest")]{ui.selectable_value(&mut v,x,label);}});self.change(section,"pitchOffset",json!(v));});ui.horizontal(|ui|{ui.label("Key");let names=["C","C#","D","D#","E","F","F#","G","G#","A","A#","B"];let mut v=(n(&self.cfg[section],"transposeOffset",0.) as usize).min(11);egui::ComboBox::from_id_salt("key").width(65.).selected_text(names[v]).show_ui(ui,|ui|{for (x,label) in names.iter().enumerate(){ui.selectable_value(&mut v,x,*label);}});self.change(section,"transposeOffset",json!(v));});}else{ui.add_space(55.);ui.label("♡\n- Drums Macro -\n- created by -\n>> fearsomeorc1406 <<");ui.add_space(72.);}});self.console(ui,m,200.,if m==Mode::Piano{155.}else{236.},theme);});
        ui.horizontal(|ui|{ui.vertical(|ui|{self.hotkey_button(ui,"play"," Play:");self.hotkey_button(ui,"pause","Pause:");self.hotkey_button(ui,"stop"," Stop:");});ui.vertical(|ui|{self.hotkey_button(ui,"speedup","Speed Up:");self.hotkey_button(ui,"slowdown","Slow Down:");});});ui.add_space(6.);
        let running=self.players[i].worker.is_some();let paused=self.players[i].paused;let label=if paused{"Paused"}else if running{"Playing"}else{"Play"};let play_color=self.c(theme,if paused{"PausedColor"}else if running{"PlayingColor"}else{"PlayColor"},Color32::DARK_GREEN);ui.horizontal(|ui|{if ui.add_sized([167.,32.],egui::Button::new(label).fill(play_color)).clicked(){if running{if let Some(w)=&self.players[i].worker{w.send(Command::Pause);}}else{self.start(m);}}if ui.add_enabled(running,egui::Button::new("Stop").fill(self.c(theme,"StopColor",Color32::DARK_RED)).min_size(Vec2::new(167.,32.))).clicked(){self.stop(m);}});
        let p=&self.players[i];let timeline=if b(&self.cfg["appUI"],"timestamp"){midi::format_time(p.position)}else{"X:XX:XX".into()};ui.label(format!("{} / {}",timeline,midi::format_time(p.total)));ui.add_space(5.);let mut fingers=n(&self.cfg[section],"fingerLimit",11.0);ui.horizontal(|ui|{ui.label("Fingers");if ui.add(egui::Slider::new(&mut fingers,1.0..=11.0).step_by(1.).show_value(false)).changed(){self.change(section,"fingerLimit",json!(fingers as u64));}ui.label(if fingers==11.0{"∞".into()}else{format!("{fingers:.0}")});if ui.button("↻").clicked(){self.change(section,"fingerLimit",json!(11));}});let mut speed=self.players[i].speed;ui.horizontal(|ui|{ui.label("Speed  ");if ui.add(egui::Slider::new(&mut speed,1.0..=500.0).step_by(1.)).changed(){self.speed(m,speed);}if ui.button("↻").clicked(){self.speed(m,100.);}});
    }
    fn live(&mut self,ui:&mut egui::Ui){let theme="MidiToQWERTY";let section="midiToQwerty";ui.label("MIDI Input Device");self.device_row(ui,true);ui.add_space(10.);ui.horizontal_top(|ui|{ui.vertical(|ui|{ui.set_width(142.);for (key,label) in [("sustain","Sustain"),("noDoubles","No Doubles"),("velocity","Velocity"),("88Keys","88 Keys")]{self.toggle(ui,section,key,label,theme);}});self.console(ui,Mode::Live,200.,224.,theme);});self.slider(ui,section,None,"sustainCutoff","Sustain Cutoff",0.0..=127.0,1.,63.);let mut enabled=b(&self.cfg[section]["customHoldLength"],"enabled");if switch(ui,&mut enabled,"Custom Hold Length",self.c(theme,"SwitchEnabled",Color32::DARK_GREEN),self.c(theme,"SwitchDisabled",Color32::RED),self.c(theme,"SwitchCircle",Color32::DARK_GRAY)).changed(){self.change_nested(section,"customHoldLength","enabled",json!(enabled));}self.slider(ui,section,Some("customHoldLength"),"noteLength","Note Length",0.0..=10.0,0.01,0.1);self.keyboard_module(ui,section);ui.add_space(6.);let running=self.players[2].worker.is_some();if ui.add_sized([350.,30.],egui::Button::new(if running{"Disable"}else{"Enable"}).fill(self.c(theme,if running{"StopColor"}else{"PlayColor"},Color32::DARK_GREEN))).clicked(){self.start(Mode::Live);}let notes=self.players[2].notes.clone();piano(ui,&notes,self.c(theme,"WhiteNoteColor",Color32::WHITE),self.c(theme,"WhiteNoteColorHeld",Color32::RED),self.c(theme,"BlackNoteColor",Color32::BLACK),self.c(theme,"BlackNoteColorHeld",Color32::RED));}
    fn keyboard_module(&mut self,ui:&mut egui::Ui,section:&str){let mut current=s(&self.cfg[section],"inputModule").to_owned();ui.horizontal(|ui|{ui.label("Keyboard Module");egui::ComboBox::from_id_salt((section,"module")).selected_text(&current).show_ui(ui,|ui|{for v in ["pynput","keyboard"]{ui.selectable_value(&mut current,v.into(),v);}});});self.change(section,"inputModule",json!(current));}
    fn settings(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){egui::ScrollArea::vertical().show(ui,|ui|{for (m,title) in [(Mode::Piano,"MIDI Player Settings"),(Mode::Drums,"Drums Macro Settings")]{let section=m.section();ui.heading(title);if m==Mode::Piano{for (k,l) in [("sustain","Sustain"),("noDoubles","No Doubles"),("velocity","Velocity"),("88Keys","88 Keys")]{self.toggle(ui,section,k,l,"Settings");}}self.toggle(ui,section,"loopSong","Loop Song","Settings");self.toggle(ui,section,"releaseOnPause","Release keys on Pause","Settings");if ui.button("Clear MIDI List").clicked(){self.change(section,"midiList",json!([]));self.change(section,"currentFile",json!(""));}for (parent,label) in [("customHoldLength","Custom Hold Length"),("randomFail","Random Fail")]{let mut v=b(&self.cfg[section][parent],"enabled");if switch(ui,&mut v,label,self.c("Settings","SwitchEnabled",Color32::DARK_GREEN),self.c("Settings","SwitchDisabled",Color32::RED),self.c("Settings","SwitchCircle",Color32::DARK_GRAY)).changed(){self.change_nested(section,parent,"enabled",json!(v));}if parent=="customHoldLength"{self.slider(ui,section,Some(parent),"noteLength","Note Length",0.0..=10.0,0.01,0.1);}else{self.slider(ui,section,Some(parent),"speed","Speed Fail %",0.0..=100.0,1.,5.);if m==Mode::Piano{self.slider(ui,section,Some(parent),"transpose","Transpose Fail %",0.0..=100.0,1.,5.);}}}self.slider(ui,section,None,"decreaseSize","Speed Hotkey Decrease Size",0.0..=100.0,1.,5.);self.keyboard_module(ui,section);if m==Mode::Piano{self.slider(ui,section,None,"sustainCutoff","Sustain Cutoff",0.0..=127.0,1.,63.);}ui.separator();}ui.heading("Appearance Settings");for (k,label) in [("topmost","Always on top"),("console","Console"),("tooltip","Tool Tip"),("timestamp","Timestamp"),("checkForUpdates","Check For Updates"),("sendTelemetry","Send Telemetry"),("forceTheme","Force API Theme")]{self.toggle(ui,"appUI",k,label,"Settings");}ui.horizontal(|ui|{if ui.button("Open Debug Console").clicked(){self.show_debug=true;}if ui.button("Close Debug Console").clicked(){self.show_debug=false;}});ui.heading("App Theme");let name=s(&self.theme,"Name").to_owned();let mut choice=name.clone();let mut list:Vec<_>=THEMES.iter().map(|(n,_)|n.to_string()).collect();list.extend(self.remote_themes.keys().cloned());list.sort();list.dedup();egui::ComboBox::from_id_salt("themes").selected_text(name).show_ui(ui,|ui|{for k in list{ui.selectable_value(&mut choice,k.clone(),k);}});if choice!=s(&self.theme,"Name"){self.change("appUI","forceTheme",json!(false));if let Some(url)=self.remote_themes.get(&choice){let t=self.tx.clone();let url=url.clone();thread::spawn(move||{let _=t.send(Net::Theme(online::json(&url)));});}else if let Some((_,data))=THEMES.iter().find(|(n,_)|*n==choice){if let Ok(v)=serde_json::from_str(data){self.apply_theme(ctx,v);}}}if ui.button("Import custom theme (JSON)").clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("JSON",&["json"]).pick_file(){match config::read_json(&path){Ok(v)=>self.apply_theme(ctx,v),Err(e)=>self.message(e)}}}ui.separator();ui.heading("Hotkey Settings");for (k,label) in HOTKEYS{self.hotkey_button(ui,k,label);}for m in [Mode::Piano,Mode::Live,Mode::Drums]{let section=m.section();ui.collapsing(format!("{} Keymap",section),|ui|{let field=if m==Mode::Drums{"drumsMap"}else{"pianoMap"};let mut map=self.cfg[section][field].clone();if keymap_editor(ui,&mut map,field){self.change(section,field,map);}});}});}
    fn hub_ui(&mut self,ui:&mut egui::Ui){ui.horizontal(|ui|{let response=ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search").desired_width(235.));if ui.button("Search").clicked()||response.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)){self.applied_search=self.search.to_lowercase();self.page=0;}egui::ComboBox::from_id_salt("sort").selected_text(&self.sort).show_ui(ui,|ui|{for v in ["Newest","Oldest","Downloads","Views"]{if ui.selectable_value(&mut self.sort,v.into(),v).clicked(){self.page=0;}}});});if self.hub_loading{ui.vertical_centered(|ui|{ui.add_space(140.);ui.heading("Please Wait...");ui.spinner();ui.label("Fetching from nanomidi.net...");});return;}if !self.hub_error.is_empty(){ui.heading("Couldn't reach nanomidi.net!");ui.label(&self.hub_error);if ui.button("Retry").clicked(){self.load_hub();}if ui.link("https://status.nanomidi.net").clicked(){let _=open::that("https://status.nanomidi.net");}return;}
        let mut filtered:Vec<_>=self.hub.iter().filter(|x|self.applied_search.is_empty()||[s(x,"name"),s(x,"artists")].iter().any(|v|v.to_lowercase().contains(&self.applied_search))).collect();let field=match self.sort.as_str(){"Downloads"=>"downloads","Views"=>"views",_=>"id"};filtered.sort_by_key(|x|x[field].as_i64().unwrap_or(0));if self.sort!="Oldest"{filtered.reverse();}let total=filtered.len().div_ceil(10);self.page=self.page.min(total.saturating_sub(1));let items:Vec<Value>=filtered.into_iter().skip(self.page*10).take(10).cloned().collect();egui::ScrollArea::vertical().max_height(475.).show(ui,|ui|{for entry in items{let cover=s(&entry,"imageFilename").to_owned();if !cover.is_empty()&&!self.requested.contains(&cover){self.requested.insert(cover.clone());let t=self.tx.clone();let name=cover.clone();thread::spawn(move||{let r=online::cover(&name);let _=t.send(Net::Cover(name,r));});}egui::Frame::none().fill(self.c("MIDIHub","MidiCardBackColor",Color32::BLACK)).inner_margin(5.).show(ui,|ui|{ui.horizontal_top(|ui|{if let Some(t)=self.covers.get(&cover){ui.image((t.id(),Vec2::splat(100.)));}ui.vertical(|ui|{ui.label(RichText::new(s(&entry,"name")).size(14.));ui.label(s(&entry,"artists"));ui.label(format!("Arr: {}",s(&entry,"arranger")));ui.label(format!("Uploader: {}",s(&entry,"uploader")));let filename=s(&entry,"midiFilename");if !filename.is_empty()&&ui.add_enabled(!self.download_pending,egui::Button::new("Download").fill(self.c("MIDIHub","DownloadButtonColor",Color32::DARK_GREEN))).clicked(){self.download_pending=true;let t=self.tx.clone();let name=filename.to_owned();let dir=self.dir.join("Midis");thread::spawn(move||{let _=t.send(Net::Download(online::download(&name,&dir)));});}});});});ui.add_space(5.);}});ui.horizontal(|ui|{if ui.add_enabled(self.page>0,egui::Button::new("Previous")).clicked(){self.page-=1;}ui.label(format!("Page {} / {}",if total==0{0}else{self.page+1},total));if ui.add_enabled(self.page+1<total,egui::Button::new("Next")).clicked(){self.page+=1;}});}
}
fn switch(ui:&mut egui::Ui,value:&mut bool,label:&str,on:Color32,off:Color32,circle:Color32)->egui::Response{
    let size=Vec2::new(36.,20.);let (rect,mut response)=ui.allocate_exact_size(Vec2::new(size.x+5.+ui.fonts(|f|f.layout_no_wrap(label.to_owned(),FontId::proportional(14.),Color32::WHITE).size().x),26.),egui::Sense::click());if response.clicked(){*value=!*value;response.mark_changed();}let track=Rect::from_min_size(rect.min+Vec2::new(0.,3.),size);ui.painter().rect_filled(track,10.,if *value{on}else{off});let x=if *value{track.right()-10.}else{track.left()+10.};ui.painter().circle_filled(Pos2::new(x,track.center().y),9.,circle);ui.painter().text(Pos2::new(track.right()+5.,rect.center().y),egui::Align2::LEFT_CENTER,label,FontId::proportional(14.),ui.visuals().text_color());response
}
fn piano(ui:&mut egui::Ui,notes:&[u8],white:Color32,white_held:Color32,black:Color32,black_held:Color32){let width=ui.available_width().min(350.);let (rect,_)=ui.allocate_exact_size(Vec2::new(width,55.),egui::Sense::hover());let is_black=|n:u8|matches!(n%12,1|3|6|8|10);let count=(21_u8..=108).filter(|n|!is_black(*n)).count() as f32;let w=width/count;let mut whites=0_f32;for n in 21_u8..=108{if !is_black(n){let x=rect.left()+whites*w;let r=Rect::from_min_size(Pos2::new(x,rect.top()),Vec2::new(w-0.5,55.));ui.painter().rect_filled(r,0.,if notes.contains(&n){white_held}else{white});whites+=1.;}}whites=0.;for n in 21_u8..=108{if is_black(n){let r=Rect::from_min_size(Pos2::new(rect.left()+whites*w-w*0.33,rect.top()),Vec2::new(w*0.66,34.));ui.painter().rect_filled(r,0.,if notes.contains(&n){black_held}else{black});}else{whites+=1.;}}}
fn keymap_editor(ui:&mut egui::Ui,map:&mut Value,id:&str)->bool{let mut changed=false;if let Some(items)=map.as_object_mut(){for (k,v) in items{let nested=format!("{id}/{k}");if v.is_object(){ui.collapsing(k,|ui|{changed|=keymap_editor(ui,v,&nested);});}else if let Some(text)=v.as_str(){let mut value=text.to_owned();ui.push_id(&nested,|ui|{ui.horizontal(|ui|{ui.label(k);if ui.add(egui::TextEdit::singleline(&mut value).desired_width(65.)).changed(){changed=true;}});});if changed&&value!=text{*v=json!(value);}}}}changed}
fn markdown(ui:&mut egui::Ui,text:&str){for line in text.lines(){let trimmed=line.trim();if trimmed.is_empty(){ui.add_space(4.);continue;}if trimmed.starts_with("<!--"){continue;}if trimmed.starts_with('#'){ui.label(RichText::new(trimmed.trim_start_matches('#').trim()).size(20.).color(Color32::GREEN));continue;}if trimmed.starts_with("|---")||trimmed.starts_with("| ---"){continue;}let mut rest=trimmed;ui.horizontal_wrapped(|ui|{while let Some(a)=rest.find('['){let after=&rest[a+1..];if let Some(b)=after.find("]("){let tail=&after[b+2..];if let Some(c)=tail.find(')'){if a>0{ui.label(&rest[..a]);}let label=&after[..b];let url=&tail[..c];if url.starts_with("https://")||url.starts_with("http://"){if ui.link(label).clicked(){let _=open::that(url);}}else{ui.label(label);}rest=&tail[c+1..];continue;}}break;}if !rest.is_empty(){ui.label(rest.replace("**","").replace("`",""));}});}}
impl App {
    fn background_tick(&mut self,ctx:&egui::Context){self.collect(ctx);if self.dirty&&self.last_save.elapsed()>Duration::from_millis(400){self.save();}if let Some(f)=&mut self.logfile{let _=f.flush();}}
    fn update_ui(&mut self,ctx:&egui::Context){self.collect(ctx);if self.dirty&&self.last_save.elapsed()>Duration::from_millis(400){self.save();}let topmost=b(&self.cfg["appUI"],"topmost");if self.topmost_applied!=Some(topmost){ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if topmost{egui::WindowLevel::AlwaysOnTop}else{egui::WindowLevel::Normal}));self.topmost_applied=Some(topmost);}let tab_before=self.tab;let nav=self.c("Navigation","BackColor",Color32::BLACK);let section=TABS[self.tab].2;let background=self.c(section,"BackgroundColor",Color32::from_rgb(10,10,10));let text=self.c(section,"TextColor",Color32::WHITE);let btn=self.c(section,"ButtonColor",Color32::from_rgb(26,26,26));let hover=self.c(section,"ButtonHoverColor",Color32::from_rgb(51,51,51));if self.style_section!=Some(section){let mut style=(*ctx.style()).clone();style.visuals=if text==Color32::BLACK{egui::Visuals::light()}else{egui::Visuals::dark()};style.visuals.override_text_color=Some(text);style.visuals.panel_fill=background;style.visuals.extreme_bg_color=self.c(section,"OptionBackColor",Color32::BLACK);style.visuals.widgets.inactive.bg_fill=btn;style.visuals.widgets.hovered.bg_fill=hover;style.visuals.widgets.active.bg_fill=hover;style.spacing.item_spacing=Vec2::new(5.,5.);style.spacing.interact_size.y=24.;style.spacing.slider_width=190.;if self.software_renderer{style.animation_time=0.0;}ctx.set_style(style);self.style_section=Some(section);}
        egui::SidePanel::left("navigation").exact_width(178.).resizable(false).frame(egui::Frame::none().fill(nav)).show(ctx,|ui|{self.nav(ui);});egui::CentralPanel::default().frame(egui::Frame::none().fill(background).inner_margin(12.)).show(ctx,|ui|{match self.tab{0=>self.player(ui,Mode::Piano),1=>self.player(ui,Mode::Drums),2=>self.hub_ui(ui),3=>self.live(ui),4=>self.settings(ui,ctx),5=>{egui::ScrollArea::vertical().show(ui,|ui|{markdown(ui,&self.info);});},6=>{ui.heading("Required Permissions for macOS");ui.label("Accessibility is required for keypress automation\n\nInput Monitoring is required for Play/Pause, etc hotkeys");if ui.button("Allow Accessibility Permission").clicked(){let _=open::that("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");}if ui.button("Allow Input Monitoring Permission").clicked(){let _=open::that("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent");}},_=>{}}});
        if let Some(key)=self.edit_hotkey.clone(){egui::Window::new("Set hotkey").collapsible(false).resizable(false).show(ctx,|ui|{ui.label("Press a key or enter a key name (F1, A, Space, etc.)");let candidate=ui.input(|i|i.events.iter().find_map(|e|match e{egui::Event::Key{key,pressed:true,repeat:false,..} if !matches!(key,egui::Key::Enter|egui::Key::Escape|egui::Key::Backspace)=>Some(format!("{key:?}").to_lowercase()),_=>None}));if let Some(c)=candidate{if hotkey_code(&c).is_some(){self.hotkey_text=c;}}ui.text_edit_singleline(&mut self.hotkey_text);ui.horizontal(|ui|{if ui.button("Save").clicked(){let v=self.hotkey_text.trim().to_ascii_lowercase();if hotkey_code(&v).is_none(){self.message("Unsupported hotkey".into());}else if HOTKEYS.iter().any(|(k,_)|*k!=key&&s(&self.cfg["hotkeys"],k)==v){self.message("Hotkey already assigned".into());}else{self.change("hotkeys",&key,json!(v));self.edit_hotkey=None;self.register_hotkeys();}}if ui.button("Cancel").clicked(){self.edit_hotkey=None;}});});}
        if let Some(msg)=self.notice.clone(){egui::Window::new("nanoMIDIPlayer").collapsible(false).resizable(true).show(ctx,|ui|{ui.label(msg);if ui.button("OK").clicked(){self.notice=None;}});}
        if let Some(msg)=self.update.clone(){egui::Window::new("Update Available").collapsible(false).show(ctx,|ui|{ui.label(msg);ui.label("The upstream executable is a Python application; it is not installed over this Rust port.");if ui.button("View upstream releases").clicked(){let _=open::that("https://github.com/NotHammer043/nanoMIDIPlayer/releases/latest");self.update=None;}if ui.button("Later").clicked(){self.update=None;}});}
        if self.show_debug{let mut opened=true;egui::Window::new("Debug Console").open(&mut opened).default_size([420.,240.]).show(ctx,|ui|{egui::ScrollArea::vertical().stick_to_bottom(true).show(ui,|ui|{for line in &self.debug{ui.monospace(line);}});if ui.button("Open log directory").clicked(){let _=open::that(self.dir.join("logs"));}});self.show_debug=opened;}
        // Only input, asynchronous reports and pending saves wake a static UI.
        if tab_before!=self.tab || self.topmost_applied!=Some(b(&self.cfg["appUI"],"topmost")){ctx.request_repaint();}
        if self.dirty && self.save_allowed{ctx.request_repaint_after(Duration::from_millis(400).saturating_sub(self.last_save.elapsed()));}
        if let Some(f)=&mut self.logfile{let _=f.flush();}
    }
}
impl eframe::App for App {fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){self.update_ui(ctx);}}
impl Drop for App {fn drop(&mut self){self.telemetry_stop.store(true,Ordering::Release);for p in &mut self.players{p.worker.take();}self.save();}}
fn startup_log_path()->PathBuf {
    let root=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    root.join("nanoMIDIPlayer").join("logs").join("startup.log")
}
fn startup_log(message:&str){
    let path=startup_log_path();
    if let Some(dir)=path.parent(){let _=std::fs::create_dir_all(dir);}
    if let Ok(mut file)=std::fs::OpenOptions::new().create(true).append(true).open(&path){let _=writeln!(file,"[{:?}] {message}",std::time::SystemTime::now());}
    let _=writeln!(std::io::stderr(),"{message}");
}
#[cfg(windows)]
fn startup_dialog(message:&str){
    #[link(name="user32")]
    extern "system" {fn MessageBoxW(hwnd:*mut std::ffi::c_void,text:*const u16,caption:*const u16,kind:u32)->i32;}
    let text:Vec<u16>=message.encode_utf16().chain(std::iter::once(0)).collect();
    let title:Vec<u16>="nanoMIDIPlayer - startup error".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe{MessageBoxW(std::ptr::null_mut(),text.as_ptr(),title.as_ptr(),0x10);}
}
#[cfg(not(windows))]
fn startup_dialog(message:&str){eprintln!("{message}");}
// A different exit code tells the supervisor that the native renderer failed
// before the application creator was called. Never retry application/runtime
// failures automatically, since those may have already changed user state.
const EXIT_GRAPHICS_INIT: i32 = 78;
static APP_CREATION_ENTERED: AtomicBool = AtomicBool::new(false);

struct GraphicsLogger;
static GRAPHICS_LOGGER: GraphicsLogger = GraphicsLogger;
static GRAPHICS_LOG_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
impl log::Log for GraphicsLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Warn &&
            ["wgpu", "egui_wgpu", "glutin", "eframe", "egui_glow"].iter().any(|prefix| metadata.target().starts_with(*prefix))
    }
    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            let count = GRAPHICS_LOG_COUNT.fetch_add(1, Ordering::Relaxed);
            if count < 120 {
                startup_log(&format!("[{}] {}: {}", record.level(), record.target(), record.args()));
            } else if count == 120 {
                startup_log("Further graphics warnings suppressed to limit log size.");
            }
        }
    }
    fn flush(&self) {}
}

fn app_viewport()->egui::ViewportBuilder {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("nanoMIDIPlayer").with_inner_size([600.,560.]).with_resizable(false);
    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icons/integrated/icon.png")) {
        let img = img.into_rgba8();
        viewport = viewport.with_icon(egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() });
    }
    viewport
}
fn run_gui(safe_mode: bool, backend: Backend) -> Result<(),String> {
    use eframe::wgpu;
    if matches!(backend,Backend::Dx11|Backend::Dx11Warp) {
        #[cfg(windows)] {return dx11::run(safe_mode,backend==Backend::Dx11Warp);}
        #[cfg(not(windows))] {return Err("Direct3D 11 is Windows-only".into());}
    }
    let mut options = eframe::NativeOptions { viewport:app_viewport(), ..Default::default() };
    match backend {
        Backend::Dx11 | Backend::Dx11Warp => unreachable!(),
        Backend::OpenGl => options.renderer = eframe::Renderer::Glow,
        Backend::Dx12 | Backend::Vulkan => {
            options.renderer = eframe::Renderer::Wgpu;
            // Use one backend only: never initialize the broken WGL path during a DX12 attempt.
            options.wgpu_options.supported_backends = match backend {
                Backend::Dx12 => wgpu::Backends::DX12,
                Backend::Vulkan => wgpu::Backends::VULKAN,
                Backend::OpenGl | Backend::Dx11 | Backend::Dx11Warp => unreachable!(),
            };
            // The application is a small 2D UI. Ask for downlevel limits and
            // keep full texture resolution support, rather than requiring a
            // high-end GPU's default compute/storage limits.
            options.wgpu_options.device_descriptor = Arc::new(|adapter| {
                let info = adapter.get_info();
                startup_log(&format!("Selected GPU: {}", eframe::egui_wgpu::adapter_info_summary(&info)));
                let mut limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());
                limits.max_texture_dimension_2d = limits.max_texture_dimension_2d.min(8192);
                wgpu::DeviceDescriptor {
                    label: Some("nanoMIDIPlayer graphics"),
                    required_features: wgpu::Features::empty(),
                    required_limits: limits,
                    memory_hints: wgpu::MemoryHints::default(),
                }
            });
            options.wgpu_options.power_preference = wgpu::PowerPreference::None;
        }
    }
    eframe::run_native("nanoMIDIPlayer", options, Box::new(move |cc| {
        APP_CREATION_ENTERED.store(true, Ordering::Release);
        startup_log(&format!("Graphics initialized: {}", backend.as_str()));
        Ok(Box::new(App::new(cc,safe_mode)))
    })).map_err(|e|e.to_string())
}

fn attempt_renderer(safe_mode: bool, backend: Backend, child: bool) -> i32 {
    startup_log(&format!("Trying renderer={} (safe mode: {safe_mode})", backend.as_str()));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_gui(safe_mode, backend)));
    let error = match result {
        Ok(Ok(())) => { startup_log("Normal shutdown"); return 0; }
        Ok(Err(e)) => format!("GUI initialization/runtime error: {e:?}"),
        Err(_) => "Unexpected application panic. See startup.log for details.".into(),
    };
    startup_log(&format!("Renderer {} failed: {error}", backend.as_str()));
    if child && !APP_CREATION_ENTERED.load(Ordering::Acquire) {
        return EXIT_GRAPHICS_INIT;
    }
    startup_dialog(&format!("{error}\n\nRenderer: {}\nLog: {}\n\nUse iniciar.bat for automatic renderer selection, or try --renderer=dx11 / --renderer=dx11-warp / --renderer=dx12 / --renderer=vulkan / --renderer=opengl. If the application initialized, try --safe-mode.", backend.as_str(), startup_log_path().display()));
    1
}

#[cfg(windows)]
fn run_windows_auto(args: &[String]) -> i32 {
    // Winit may only create one event loop per process. Use a separate child
    // for each graphics backend, not a second run_native in the same process.
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => { startup_log(&format!("Cannot locate executable: {e}")); startup_dialog(&format!("Cannot locate executable: {e}")); return 1; }
    };
    for backend in graphics::WINDOWS_BACKENDS {
        startup_log(&format!("Automatic graphics attempt: {}", backend.as_str()));
        let status = std::process::Command::new(&exe)
            .args(args.iter().filter(|a| !a.starts_with("--renderer=")))
            .arg(format!("--renderer={}", backend.as_str()))
            .arg("--graphics-child")
            .status();
        match status {
            Ok(status) if status.success() => return 0,
            Ok(status) if status.code() == Some(EXIT_GRAPHICS_INIT) => {
                startup_log(&format!("Renderer {} unavailable; trying next backend.", backend.as_str()));
            }
            Ok(status) => {
                startup_log(&format!("Renderer child exited with {status}; no automatic retry after application/runtime failure."));
                // A controlled application error has already shown its dialog.
                if status.code() != Some(1) {
                    startup_dialog(&format!("The application process exited unexpectedly ({status}).\nLog: {}\nTry forcing Vulkan with iniciar_vulkan.bat.", startup_log_path().display()));
                }
                return 1;
            }
            Err(e) => {
                startup_log(&format!("Cannot launch renderer child: {e}"));
                startup_dialog(&format!("Cannot launch the application: {e}\nLog: {}", startup_log_path().display()));
                return 1;
            }
        }
    }
    startup_log("All graphics backends failed before application initialization.");
    startup_dialog(&format!("No compatible graphics renderer could be initialized.\nDirectX 11 hardware, DirectX 11 WARP (CPU), DirectX 12, Vulkan and OpenGL were tried.\n\nLog: {}\n\nInstall the official GPU driver and, if using Remote Desktop or a virtual machine, try a local session or enable graphics acceleration. Do not delete your settings.", startup_log_path().display()));
    1
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let child = args.iter().any(|a| a == "--graphics-child");
    let safe_mode = args.iter().any(|a| a == "--safe-mode");
    let log_path = startup_log_path();
    if !child && std::fs::metadata(&log_path).is_ok_and(|m| m.len() > 1024*1024) {
        let _ = std::fs::remove_file(&log_path);
    }
    startup_log(&format!("Starting {} - CPU optimization R6 (safe mode: {safe_mode}, child: {child})", config::VERSION));
    std::panic::set_hook(Box::new(|info| startup_log(&format!("PANIC: {info}\n{}", std::backtrace::Backtrace::force_capture()))));
    if log::set_logger(&GRAPHICS_LOGGER).is_ok() { log::set_max_level(log::LevelFilter::Warn); }
    let selected = match parse_backend(&args) {
        Ok(selected) => selected,
        Err(e) => { startup_log(&e); startup_dialog(&e); std::process::exit(2); }
    };
    let code = if let Some(backend) = selected {
        attempt_renderer(safe_mode, backend, child)
    } else if child {
        // Prevent accidental recursive child launches.
        startup_log("Graphics child missing explicit renderer.");
        2
    } else {
        #[cfg(windows)]
        { run_windows_auto(&args) }
        #[cfg(not(windows))]
        { attempt_renderer(safe_mode, Backend::OpenGl, false) }
    };
    if code != 0 { std::process::exit(code); }
}
