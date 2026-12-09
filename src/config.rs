use serde_json::Value;
use std::{fs, path::{Path, PathBuf}, io::{self, Write}, sync::atomic::{AtomicU64, Ordering}};
pub const VERSION: &str = "v11.69.679";
static TEMP_ID: AtomicU64 = AtomicU64::new(0);
pub fn defaults() -> Value { serde_json::from_str(include_str!("../assets/defaultConfig.json")).expect("embedded default config") }
pub fn default_theme() -> Value { serde_json::from_str(include_str!("../assets/defaultTheme.json")).expect("embedded default theme") }
pub fn base_dir() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) {"USERPROFILE"} else {"HOME"}).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Documents").join("nanoMIDIPlayer")
}
pub fn merge_missing(dst: &mut Value, src: &Value) {
    if let (Some(d), Some(s)) = (dst.as_object_mut(), src.as_object()) {
        for (k, v) in s { match d.get_mut(k) { Some(existing) => merge_missing(existing, v), None => {d.insert(k.clone(), v.clone());} } }
    }
}
/// Restore missing fields and invalid types without removing valid custom keys.
pub fn repair_schema(dst: &mut Value, src: &Value) -> bool {
    let valid = match src {
        Value::Object(_) => dst.is_object(), Value::Array(_) => dst.is_array(),
        Value::String(_) => dst.is_string(), Value::Number(_) => dst.is_number(),
        Value::Bool(_) => dst.is_boolean(), Value::Null => true,
    };
    if !valid { *dst = src.clone(); return true; }
    let mut changed = false;
    if let (Some(d), Some(s)) = (dst.as_object_mut(), src.as_object()) {
        for (k, v) in s {
            if let Some(existing) = d.get_mut(k) { changed |= repair_schema(existing, v); }
            else { d.insert(k.clone(), v.clone()); }
        }
    }
    changed
}
pub fn read_json(path: &Path) -> Result<Value, String> {
    const MAX: u64 = 32 * 1024 * 1024;
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path).map_err(|e| e.to_string())?.take(MAX+1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX {return Err("JSON exceeds 32 MiB".into());}
    // Accept UTF-8 BOM written by older Windows tools.
    serde_json::from_slice(bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&bytes)).map_err(|e| e.to_string())
}
pub fn write_json(path: &Path, value: &Value) -> io::Result<()> {
    if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
    let tmp = path.with_extension(format!("json.{}.{}.tmp", std::process::id(), TEMP_ID.fetch_add(1, Ordering::Relaxed)));
    let bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let result = (|| { let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?; file.write_all(&bytes)?; file.sync_all()?; drop(file); fs::rename(&tmp, path) })();
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    result
}
fn backup(dir: &Path, p: &Path) -> (Option<String>, bool) {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let backup = dir.join(format!("config.corrupt.{stamp}.json"));
    match fs::copy(p, &backup) {
        Ok(_) => (Some(format!("Invalid configuration repaired; original backed up to {}", backup.display())), true),
        Err(e) => (Some(format!("Invalid configuration; backup failed: {e}. Saving disabled to protect the original.")), false),
    }
}
/// Returns configuration, optional warning and whether saving is safe.
pub fn load_config(dir: &Path) -> (Value, Option<String>, bool) {
    let p = dir.join("config.json");
    let base = defaults();
    match read_json(&p) {
        Ok(mut v) => {
            let repaired = repair_schema(&mut v, &base);
            if repaired { let (message,writable) = backup(dir, &p); (v,message,writable) }
            else { (v,None,true) }
        },
        Err(_) if !p.exists() => (base, None, true),
        Err(_) => { let (message,writable) = backup(dir,&p); (base,message,writable) }
    }
}
pub fn b(v: &Value, key: &str) -> bool { v[key].as_bool().unwrap_or(false) }
pub fn n(v: &Value, key: &str, fallback: f64) -> f64 { v[key].as_f64().filter(|x| x.is_finite()).unwrap_or(fallback) }
pub fn s<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("") }
pub fn set(v: &mut Value, key: &str, value: Value) { if !v.is_object() { *v = Value::Object(Default::default()); } v[key] = value; }
