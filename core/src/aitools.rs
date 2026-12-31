//! Adds the connector to each AI tool's own settings, checks that its address is still right, and takes it out again.
use crate::store::{parse, text, write_file};
use crate::{Ctx, Res, stamp};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub const NAME: &str = "skill-hunter";

struct Tool { id: &'static str, folder: &'static str, file: &'static str, at: &'static [&'static str] }

/// Where each tool keeps its connectors, from its own documentation (checked 31 December 2026). `folder` shows that the tool is on this PC.
const TOOLS: [Tool; 7] = [
    Tool { id: "claude", folder: ".claude", file: ".claude.json", at: &["mcpServers"] },
    Tool { id: "codex", folder: ".codex", file: ".codex/config.toml", at: &["mcp_servers"] },
    Tool { id: "antigravity", folder: ".gemini", file: ".gemini/config/mcp_config.json", at: &["mcpServers"] },
    Tool { id: "cursor", folder: ".cursor", file: ".cursor/mcp.json", at: &["mcpServers"] },
    Tool { id: "copilot", folder: ".copilot", file: ".copilot/mcp-config.json", at: &["mcpServers"] },
    Tool { id: "opencode", folder: ".config/opencode", file: ".config/opencode/opencode.json", at: &["mcp", "servers"] },
    Tool { id: "devin", folder: "AppData/Roaming/devin", file: "AppData/Roaming/devin/mcp_config.json", at: &["mcpServers"] },
];

fn entry(id: &str, connector: &Path) -> Value {
    let c = connector.to_string_lossy();
    match id {
        "claude" | "cursor" => json!({"type": "stdio", "command": c, "args": []}),
        "copilot" => json!({"type": "stdio", "command": c, "args": [], "tools": ["*"]}),
        "opencode" => json!({"type": "local", "command": [c]}),
        _ => json!({"command": c, "args": []}),
    }
}

/// The text a person can add by hand.
pub fn snippet(id: &str, connector: &Path) -> String {
    if id == "codex" { return format!("[mcp_servers.{NAME}]\ncommand = '{}'\nargs = []", connector.display()); }
    let at = TOOLS.iter().find(|t| t.id == id).map(|t| t.at).unwrap_or(&["mcpServers"]);
    let whole = at.iter().rev().fold(json!({NAME: entry(id, connector)}), |v, k| json!({*k: v}));
    serde_json::to_string_pretty(&whole).unwrap_or_default()
}

fn tool(id: &str) -> Res<&'static Tool> { TOOLS.iter().find(|t| t.id == id).ok_or_else(|| "That AI tool is not in the list".into()) }

/// The program a tool would start now, if the connector is in its settings.
fn current(ctx: &Ctx, t: &Tool) -> Res<Option<String>> {
    let file = ctx.home.join(t.file);
    let Ok(bytes) = std::fs::read(&file) else { return Ok(None) };
    if t.id == "codex" {
        let doc: toml_edit::DocumentMut = String::from_utf8_lossy(&bytes).parse().map_err(|_| damaged(&file))?;
        return Ok(doc.get("mcp_servers").and_then(|s| s.get(NAME)).and_then(|s| s.get("command")).and_then(|c| c.as_str()).map(String::from));
    }
    let v = settings(&bytes, &file)?;
    let e = t.at.iter().fold(&v, |v, k| &v[*k]);
    let c = &e[NAME]["command"];
    Ok(c.as_str().or_else(|| c[0].as_str()).map(String::from))
}

fn damaged(file: &Path) -> String { format!("{} could not be read, so nothing was changed. It may hold comments or a mistake. Add the lines by hand instead", file.display()) }

fn settings(bytes: &[u8], file: &Path) -> Res<Value> {
    if bytes.iter().all(u8::is_ascii_whitespace) { return Ok(json!({})); }
    parse(bytes).ok().filter(Value::is_object).ok_or_else(|| damaged(file))
}

fn same_place(a: &str, b: &Path) -> bool { a.replace('/', "\\").eq_ignore_ascii_case(&b.to_string_lossy().replace('/', "\\")) }

pub fn list(ctx: &Ctx, connector: &Path) -> Vec<Value> {
    TOOLS.iter().map(|t| {
        let here = ctx.home.join(t.folder).is_dir();
        let (status, note) = match current(ctx, t) {
            Err(e) => ("unreadable", e),
            Ok(Some(c)) if same_place(&c, connector) => ("connected", String::new()),
            Ok(Some(c)) => ("moved", c),
            Ok(None) => (if here { "ready" } else { "absent" }, String::new()),
        };
        json!({"id": t.id, "status": status, "note": note, "file": ctx.home.join(t.file).to_string_lossy(), "config": snippet(t.id, connector)})
    }).collect()
}

/// Changes one entry and nothing else in the file. The old file is copied into the library first.
fn change(ctx: &Ctx, t: &Tool, connector: Option<&Path>) -> Res<()> {
    let file = ctx.home.join(t.file);
    // A settings file can itself be a link to another place. Write there, so the link stays.
    let real = dunce::canonicalize(&file).unwrap_or(file.clone());
    for _ in 0..4 {
        let before = std::fs::read(&real).unwrap_or_default();
        let after = if t.id == "codex" { codex(&before, &file, connector)? } else { plain(&before, &file, t, connector)? };
        if after == before { return Ok(()); }
        if !before.is_empty() { keep_copy(ctx, t, &real, &before)?; }
        // The tool may have saved its own settings a moment ago. Then start again from the new file.
        if std::fs::read(&real).unwrap_or_default() != before { continue }
        write_file(&real, &after)?;
        std::thread::sleep(std::time::Duration::from_millis(300));
        let now = current(ctx, t)?;
        if now.is_some() == connector.is_some() && connector.is_none_or(|c| now.is_some_and(|n| same_place(&n, c))) { return Ok(()); }
    }
    Err(format!("The tool keeps saving over {}. Close it completely, then try again", file.display()))
}

fn codex(before: &[u8], file: &Path, connector: Option<&Path>) -> Res<Vec<u8>> {
    let mut doc: toml_edit::DocumentMut = std::str::from_utf8(before).ok().and_then(|t| t.parse().ok()).ok_or_else(|| damaged(file))?;
    match connector {
        Some(c) => {
            let servers = doc.entry("mcp_servers").or_insert_with(|| { let mut t = toml_edit::Table::new(); t.set_implicit(true); toml_edit::Item::Table(t) });
            let servers = servers.as_table_like_mut().ok_or_else(|| damaged(file))?;
            let mut t = toml_edit::Table::new();
            t["command"] = toml_edit::value(c.to_string_lossy().as_ref());
            t["args"] = toml_edit::value(toml_edit::Array::new());
            servers.insert(NAME, toml_edit::Item::Table(t));
        }
        None => { if let Some(s) = doc.get_mut("mcp_servers").and_then(|s| s.as_table_like_mut()) { s.remove(NAME); } }
    }
    Ok(doc.to_string().into_bytes())
}

fn plain(before: &[u8], file: &Path, t: &Tool, connector: Option<&Path>) -> Res<Vec<u8>> {
    let mut v = settings(before, file)?;
    let mut spot = v.as_object_mut().ok_or_else(|| damaged(file))?;
    for k in t.at {
        if connector.is_none() && !spot.contains_key(*k) { return Ok(before.to_vec()); }
        spot = spot.entry(*k).or_insert_with(|| Value::Object(Map::new())).as_object_mut().ok_or_else(|| damaged(file))?;
    }
    match connector {
        Some(c) => { spot.insert(NAME.into(), entry(t.id, c)); }
        None => { if spot.shift_remove(NAME).is_none() { return Ok(before.to_vec()); } }
    }
    serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())
}

fn keep_copy(ctx: &Ctx, t: &Tool, file: &Path, data: &[u8]) -> Res<()> {
    let dir = ctx.lib.join("settings-copies");
    let end = file.extension().unwrap_or_default().to_string_lossy();
    write_file(&dir.join(format!("{}-{}.{end}", t.id, stamp())), data)?;
    let mut old: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|x| x.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{}-", t.id)))).collect();
    old.sort();
    while old.len() > 5 { let _ = std::fs::remove_file(old.remove(0)); }
    Ok(())
}

pub fn connect(ctx: &Ctx, id: &str, connector: &Path) -> Res<Value> {
    if !connector.is_file() { return Err("The connector program is missing. Install Skill Hunter again".into()); }
    change(ctx, tool(id)?, Some(connector))?;
    Ok(json!({"connected": id}))
}

pub fn disconnect(ctx: &Ctx, id: &str) -> Res<Value> { change(ctx, tool(id)?, None).map(|()| json!({"disconnected": id})) }

/// Used by the uninstaller.
pub fn disconnect_all(ctx: &Ctx) { for t in &TOOLS { if let Ok(Some(_)) = current(ctx, t) { let _ = change(ctx, t, None); } } }

/// Corrects the address in tools whose entry points at a program that is gone. Gives back their names.
pub fn repair(ctx: &Ctx, connector: &Path) -> Vec<&'static str> {
    if !connector.is_file() { return vec![]; }
    TOOLS.iter().filter(|t| matches!(current(ctx, t), Ok(Some(c)) if !same_place(&c, connector) && !Path::new(&c).is_file()) && change(ctx, t, Some(connector)).is_ok()).map(|t| t.id).collect()
}

/// One file for normal chats in the Claude desktop app. It holds the connector itself.
pub fn extension(ctx: &Ctx, connector: &Path) -> Res<PathBuf> {
    use std::io::Write;
    let program = std::fs::read(connector).map_err(|_| "The connector program is missing. Install Skill Hunter again")?;
    let exe = connector.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let manifest = json!({"manifest_version": "0.3", "name": NAME, "display_name": "Skill Hunter", "version": crate::VERSION, "description": "Find, read and file the AI skills in your Skill Hunter library",
        "author": {"name": "Prakal", "url": "https://github.com/PrakalTech"}, "homepage": "https://github.com/PrakalTech/skill-hunter", "license": "MIT",
        "server": {"type": "binary", "entry_point": format!("server/{exe}"), "mcp_config": {"command": format!("${{__dirname}}/server/{exe}"), "args": [], "env": {}}},
        "compatibility": {"platforms": [if cfg!(windows) { "win32" } else if cfg!(target_os = "macos") { "darwin" } else { "linux" }]}});
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let opt = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
    for (name, data) in [("manifest.json".to_string(), manifest.to_string().into_bytes()), (format!("server/{exe}"), program)] {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(&data).map_err(|e| e.to_string())?;
    }
    crate::pack::save_download(ctx, "skill-hunter.mcpb", &zip.finish().map_err(|e| e.to_string())?.into_inner())
}

pub fn known(id: &str) -> bool { TOOLS.iter().any(|t| t.id == id) }
pub fn status_of(ctx: &Ctx, connector: &Path, id: &str) -> String { list(ctx, connector).iter().find(|t| text(t, "id") == id).map(|t| text(t, "status").to_string()).unwrap_or_default() }
