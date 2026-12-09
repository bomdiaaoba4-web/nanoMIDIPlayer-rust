//! Native keyboard alternatives. "pynput" and "keyboard" remain legacy config names.
use enigo::{Direction,Enigo,Key,Keyboard,Settings};

pub enum Backend {
    Desktop(Enigo),
    #[cfg(target_os="linux")]
    Linux(evdev::uinput::VirtualDevice),
    #[cfg(target_os="windows")]
    Windows,
}
impl Backend {
    pub fn new(module:&str)->Result<Self,String>{
        if module=="keyboard" {
            #[cfg(target_os="linux")]
            {
                use evdev::{AttributeSet,Key as K,uinput::VirtualDeviceBuilder};
                let mut keys=AttributeSet::<K>::new();
                for key in 1..=88 {keys.insert(K::new(key));}
                let device=VirtualDeviceBuilder::new().and_then(|b|b.name("nanoMIDIPlayer").with_keys(&keys)).and_then(|b|b.build()).map_err(|e|format!("Linux uinput keyboard: {e}. Check /dev/uinput permissions."))?;
                return Ok(Self::Linux(device));
            }
            #[cfg(target_os="windows")]
            {return Ok(Self::Windows);}
        }
        Enigo::new(&Settings::default()).map(Self::Desktop).map_err(|e|format!("Keyboard initialization failed: {e:?}"))
    }
    pub fn send(&mut self,name:&str,down:bool)->Result<(),String>{
        match self {
            Self::Desktop(e)=>{
                let k=match name.to_ascii_lowercase().as_str(){"shift"=>Key::Shift,"alt"=>Key::Alt,"ctrl"|"control"=>Key::Control,"space"|" "=>Key::Space,v if v.chars().count()==1=>Key::Unicode(v.chars().next().unwrap()),_=>return Err(format!("Unsupported desktop key: {name}"))};
                e.key(k,if down{Direction::Press}else{Direction::Release}).map_err(|e|format!("Keyboard: {e:?}"))
            }
            #[cfg(target_os="linux")]
            Self::Linux(d)=>{
                use evdev::{InputEvent,EventType};
                let code=linux_code(name).ok_or_else(||format!("Unsupported uinput key: {name}"))?;
                d.emit(&[InputEvent::new(EventType::KEY,code,if down{1}else{0})]).map_err(|e|e.to_string())
            }
            #[cfg(target_os="windows")]
            Self::Windows=>win_send(name,down),
        }
    }
}
#[cfg(target_os="linux")]
fn linux_code(name:&str)->Option<u16>{
    Some(match name.to_ascii_lowercase().as_str(){"esc"|"escape"=>1,"1"=>2,"2"=>3,"3"=>4,"4"=>5,"5"=>6,"6"=>7,"7"=>8,"8"=>9,"9"=>10,"0"=>11,"-"=>12,"="=>13,"backspace"=>14,"tab"=>15,"q"=>16,"w"=>17,"e"=>18,"r"=>19,"t"=>20,"y"=>21,"u"=>22,"i"=>23,"o"=>24,"p"=>25,"["=>26,"]"=>27,"enter"=>28,"ctrl"|"control"=>29,"a"=>30,"s"=>31,"d"=>32,"f"=>33,"g"=>34,"h"=>35,"j"=>36,"k"=>37,"l"=>38,";"=>39,"'"=>40,"`"=>41,"shift"=>42,"\\"=>43,"z"=>44,"x"=>45,"c"=>46,"v"=>47,"b"=>48,"n"=>49,"m"=>50,","=>51,"."=>52,"/"=>53,"alt"=>56,"space"|" "=>57,"f1"=>59,"f2"=>60,"f3"=>61,"f4"=>62,"f5"=>63,"f6"=>64,"f7"=>65,"f8"=>66,"f9"=>67,"f10"=>68,"f11"=>87,"f12"=>88,_=>return None})
}
#[cfg(target_os="windows")]
#[link(name="user32")]
extern "system" {fn SendInput(count:u32,inputs:*const WinInput,size:i32)->u32;fn VkKeyScanW(ch:u16)->i16;fn MapVirtualKeyW(code:u32,kind:u32)->u32;}
#[cfg(windows)]
#[repr(C)]
#[derive(Copy,Clone)]
struct WinMouseInput{dx:i32,dy:i32,mouse_data:u32,flags:u32,time:u32,extra:usize}
#[cfg(windows)]
#[repr(C)]
#[derive(Copy,Clone)]
struct WinKeyInput{vk:u16,scan:u16,flags:u32,time:u32,extra:usize}
#[cfg(windows)]
#[repr(C)]
#[derive(Copy,Clone)]
struct WinHardwareInput{msg:u32,param_l:u16,param_h:u16}
#[cfg(windows)]
#[repr(C)]
union WinInputData{mouse:WinMouseInput,key:WinKeyInput,hardware:WinHardwareInput}
#[cfg(windows)]
#[repr(C)]
struct WinInput{kind:u32,data:WinInputData}
#[cfg(target_os="windows")]
fn win_send(name:&str,down:bool)->Result<(),String>{
    let vk=match name.to_ascii_lowercase().as_str(){"shift"=>0x10,"ctrl"|"control"=>0x11,"alt"=>0x12,"space"|" "=>0x20,"enter"=>0x0d,"tab"=>0x09,"backspace"=>0x08,"esc"|"escape"=>0x1b,s if s.starts_with('f')&&s.len()>1=>{let i=s[1..].parse::<u8>().map_err(|_|format!("Unknown key {name}"))?;if !(1..=12).contains(&i){return Err(format!("Unknown key {name}"));}0x6f+i},s if s.chars().count()==1=>{let c=s.chars().next().unwrap();if c as u32>65535{return Err("Unsupported key".into());}let code=unsafe{VkKeyScanW(c as u16)};if code==-1{return Err(format!("Unknown key {name}"));}code as u8},_=>return Err(format!("Unknown key {name}"))};
    // SendInput reports failure and supports scan codes for physical/game keys.
    let scan=unsafe{MapVirtualKeyW(vk as u32,0)} as u16;
    let (vk,flags)=if scan==0{(vk as u16,0)}else{(0,0x0008)};
    let input=WinInput{kind:1,data:WinInputData{key:WinKeyInput{vk,scan,flags:flags|if down{0}else{0x0002},time:0,extra:0}}};
    if unsafe{SendInput(1,&input,std::mem::size_of::<WinInput>() as i32)}!=1{
        return Err(format!("Windows keyboard injection failed for {name}: {}. Check foreground application permissions (UIPI).",std::io::Error::last_os_error()));
    }
    Ok(())
}
