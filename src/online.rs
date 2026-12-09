use serde_json::Value;
use std::{path::{Path,PathBuf}, io::Read,time::Duration};
pub const HUB_URL:&str="https://api.nanomidi.net/api/midiData";
pub const REPO_API:&str="https://raw.githubusercontent.com/NotHammer043/nanoMIDIPlayer/refs/heads/main/api/";
fn client() -> Result<reqwest::blocking::Client,String> {reqwest::blocking::Client::builder().timeout(Duration::from_secs(15)).connect_timeout(Duration::from_secs(5)).user_agent("nanoMIDIPlayer-Rust/0.1").build().map_err(|e|e.to_string())}
pub fn json(url:&str)->Result<Value,String>{let bytes=bytes(url,32*1024*1024)?;serde_json::from_slice(&bytes).map_err(|e|e.to_string())}
pub fn bytes(url:&str,max:usize)->Result<Vec<u8>,String>{let res=client()?.get(url).send().and_then(|r|r.error_for_status()).map_err(|e|e.to_string())?;if res.content_length().is_some_and(|n|n>max as u64){return Err("Response too large".into());}let mut data=Vec::new();res.take(max as u64+1).read_to_end(&mut data).map_err(|e|e.to_string())?;if data.len()>max{return Err("Response too large".into());}Ok(data)}
fn safe_name(name:&str)->Result<&str,String>{
    if name.is_empty()||name=="."||name==".."||name.ends_with(['.',' '])||name.contains(['/', '\\', ':','?','#','%','<','>','"','|','*'])||name.chars().any(char::is_control){return Err("Invalid remote filename".into());}
    let stem=name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    if matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9"){return Err("Reserved device filename".into());}
    Ok(name)
}
pub fn cover(name:&str)->Result<Vec<u8>,String>{let name=safe_name(name)?;bytes(&format!("https://api.nanomidi.net/api/v2/images/{name}?size=100x100"),4*1024*1024)}
pub fn download(name:&str,dir:&Path)->Result<PathBuf,String>{let name=safe_name(name)?;let data=bytes(&format!("https://api.nanomidi.net/api/midis/{name}"),128*1024*1024)?;crate::midi::parse(&data)?;std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;let path=dir.join(name);let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();let tmp=path.with_extension(format!("midi.{}.{stamp}.part",std::process::id()));let result=(||->std::io::Result<()>{use std::io::Write;let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;file.write_all(&data)?;file.sync_all()?;drop(file);std::fs::rename(&tmp,&path)})();if let Err(e)=result{let _=std::fs::remove_file(&tmp);return Err(e.to_string());}Ok(path)}
pub fn ping()->Result<(),String>{client()?.post("https://api.nanomidi.net/api/nanomidiplayer/statistics/ping").json(&serde_json::json!({})).send().and_then(|r|r.error_for_status()).map(|_|()).map_err(|e|e.to_string())}

#[cfg(test)]
mod tests {
    use super::safe_name;
    #[test] fn reject_unsafe_and_windows_reserved_names(){
        for name in ["../escape.mid","CON.mid","nul","LPT1.mid","bad.mid ","a:b.mid","a\\b.mid","a?.mid"]{assert!(safe_name(name).is_err(),"{name}");}
        assert!(safe_name("My song.mid").is_ok());
    }
}
