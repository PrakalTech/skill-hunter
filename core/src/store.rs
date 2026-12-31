//! Safe reading and writing of the library, shared by the gallery and every running connector.
use crate::{Ctx, Res};
use serde_json::{Map, Value, json};
use std::fs::{self, File, OpenOptions};
use std::path::Path;
use std::time::{Duration, Instant};

/// Reads a file as JSON. A missing or damaged file, or one of another type, gives the default.
pub fn read_json(path: &Path, default: Value) -> Value {
    match fs::read(path).ok().and_then(|b| parse(&b).ok()) {
        Some(v) if std::mem::discriminant(&v) == std::mem::discriminant(&default) => v,
        _ => default,
    }
}

/// Some editors put an invisible mark in front of the text; JSON readers do not accept it.
pub fn parse(bytes: &[u8]) -> Result<Value, serde_json::Error> { serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)) }

pub fn pretty(v: &Value) -> Vec<u8> {
    let mut out = vec![];
    let mut s = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b" "));
    serde::Serialize::serialize(v, &mut s).expect("a JSON value can always be written");
    out
}

/// Writes next to the file first and then swaps, so a power cut never leaves half a file.
pub fn write_file(path: &Path, data: &[u8]) -> Res<()> {
    let fail = |e: std::io::Error| format!("Could not save {}: {e}", path.display());
    if let Some(dir) = path.parent() { fs::create_dir_all(dir).map_err(fail)?; }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let tmp = path.with_file_name(name);
    fs::write(&tmp, data).map_err(fail)?;
    for left in (0..=40).rev() {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            // Windows refuses while another program is reading the file
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && left > 0 => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => { let _ = fs::remove_file(&tmp); return Err(fail(e)); }
        }
    }
    unreachable!()
}

pub fn write_json(path: &Path, v: &Value) -> Res<()> { write_file(path, &pretty(v)) }

/// One writer at a time, across all programs. The system frees the lock if a program stops.
pub struct Lock(#[allow(dead_code)] File);

pub fn lock(ctx: &Ctx) -> Res<Lock> {
    let fail = |e: std::io::Error| format!("Could not open the library in {}: {e}", ctx.lib.display());
    fs::create_dir_all(&ctx.lib).map_err(fail)?;
    let f = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(ctx.lib.join(".lock")).map_err(fail)?;
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(Lock(f)),
            Err(_) if Instant::now() > end => return Err("Another program is using the Skill Hunter library. Try again in a moment".into()),
            Err(_) => std::thread::sleep(Duration::from_millis(15)),
        }
    }
}

/// Remarks, favourites, categories and packs. Stops when the file is damaged, so nothing gets saved over it.
pub fn read_state(ctx: &Ctx) -> Res<Map<String, Value>> {
    let file = ctx.lib.join("state.json");
    if !file.exists() { return Ok(Map::new()); }
    let data = fs::read(&file).map_err(|e| format!("Could not read {}: {e}", file.display()))?;
    match parse(&data) {
        Ok(Value::Object(m)) => Ok(m),
        _ => Err(format!("Skill Hunter could not read {}. The file is damaged, so nothing was saved over it", file.display())),
    }
}

pub fn rev(state: &Map<String, Value>) -> u64 { state.get("rev").and_then(Value::as_u64).unwrap_or(0) }

/// Call while holding the lock. The number goes up at every save, so an open page can tell that something changed.
pub fn write_state(ctx: &Ctx, state: &mut Map<String, Value>) -> Res<u64> {
    let next = rev(state) + 1;
    state.insert("rev".into(), json!(next));
    write_json(&ctx.lib.join("state.json"), &Value::Object(state.clone()))?;
    Ok(next)
}

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str { v.get(key).and_then(Value::as_str).unwrap_or("") }
pub fn texts(v: &Value, key: &str) -> Vec<String> {
    v.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}
