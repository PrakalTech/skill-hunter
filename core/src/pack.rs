//! .skillpack files: a zip with pack.json, the skills that may be shared, and their demos.
use crate::insight::look;
use crate::library::{Library, new_id, slug};
use crate::scan::{hex, is_link};
use crate::store::{text, texts};
use crate::{Ctx, Res, files_in, safe_name};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

pub const FORMAT: u64 = 1;

pub fn downloads(ctx: &Ctx) -> PathBuf { Some(ctx.home.join("Downloads")).filter(|d| d.is_dir()).unwrap_or_else(|| ctx.lib.join("exports")) }

/// Saves into Downloads without replacing a file that is already there.
pub fn save_download(ctx: &Ctx, name: &str, data: &[u8]) -> Res<PathBuf> {
    if !safe_name(name) { return Err("That is not a file name".into()); }
    let (base, end) = name.rsplit_once('.').unwrap_or((name, ""));
    let dir = downloads(ctx);
    let path = (1..).map(|n| dir.join(if n == 1 { name.to_string() } else { format!("{base} ({n}).{end}") })).find(|p| !p.exists()).unwrap();
    crate::store::write_file(&path, data)?;
    Ok(path)
}

/// How each skill in a pack can travel: as files, as a link to its maker, or not at all.
/// Files only go along when the skill's own licence allows copying, or the user says it is theirs to share.
pub fn plan(ctx: &Ctx, pack: &str) -> Res<Value> {
    let lib = Library::open(ctx)?;
    let p = lib.list("packs").iter().find(|p| text(p, "id") == pack).ok_or("That pack is not here any more")?;
    let rows: Vec<Value> = texts(p, "skills").iter().filter_map(|id| lib.skill(id).ok()).map(|s| {
        let gone = s["missing"] == true;
        let l = if gone { json!({}) } else { look(Path::new(text(s, "path"))) };
        let how = if !gone && l["free"] == true { "files" } else if !text(s, "source").is_empty() { "link" } else if gone { "none" } else { "ask" };
        json!({"id": s["id"], "how": how, "licence": l["licence"], "size": l["size"], "source": s["source"]})
    }).collect();
    Ok(json!({"name": p["name"], "note": text(p, "note"), "file": format!("{}.skillpack", slug(text(p, "name"))), "skills": rows}))
}

/// `mine` names skills without a licence that the user says they may share.
pub fn export(ctx: &Ctx, pack: &str, clips: bool, remarks: bool, mine: &[String]) -> Res<PathBuf> {
    let plan = plan(ctx, pack)?;
    let lib = Library::open(ctx)?;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let opt = zip::write::SimpleFileOptions::default();
    let fail = |e: zip::result::ZipError| format!("Could not make the pack file: {e}");
    let (mut skills, mut cards, mut notes) = (vec![], Map::new(), Map::new());
    for row in plan["skills"].as_array().into_iter().flatten() {
        let id = text(row, "id");
        let s = lib.skill(id)?;
        let files = text(row, "how") == "files" || text(row, "how") == "ask" && mine.iter().any(|m| m == id);
        if !files && text(row, "source").is_empty() { continue }
        let mut mark = Sha256::new();
        if files {
            let root = PathBuf::from(text(s, "path"));
            for (f, _) in files_in(&root) {
                if crate::backup::private_name(&f) { continue }
                let data = std::fs::read(root.join(&f)).map_err(|e| format!("Could not read {f}: {e}"))?;
                if crate::backup::holds_key(&data).is_some() { return Err(format!("{f} in {id} looks like it holds a password or key, so the pack was not made")); }
                let f = if f == crate::scan::REST { "SKILL.md".to_string() } else { f };
                mark.update(f.as_bytes());
                mark.update(&data);
                zip.start_file(format!("skills/{id}/{f}"), opt).map_err(fail)?;
                zip.write_all(&data).map_err(|e| e.to_string())?;
            }
        }
        skills.push(json!({"name": id, "as": if files { "files" } else { "link" }, "source": s["source"], "check": if files { hex(&mark.finalize()) } else { String::new() }}));
        let mut card = json!({"what": s["what"], "when": s["when"], "prompt": s["prompt"], "tags": s["tags"], "source": s["source"], "category": lib.list("cats").iter().find(|c| c["id"] == lib.state["cat"][id] || lib.state["cat"][id].is_null() && c["id"] == s["cat"]).map(|c| c["name"].clone())});
        if clips && s["clip"].is_object() {
            let mut clip = json!({"src": "", "poster": "", "ratio": s["clip"]["ratio"]});
            for k in ["src", "poster"] {
                let name = crate::online::decode(text(&s["clip"], k).trim_start_matches("/media/").split('?').next().unwrap_or(""));
                if !safe_name(&name) { continue }
                let Ok(data) = std::fs::read(ctx.lib.join("media").join(&name)) else { continue };
                if zip.start_file(format!("demos/{name}"), opt).is_ok() { zip.write_all(&data).map_err(|e| e.to_string())?; }
                clip[k] = json!(name);
            }
            if clip["poster"] != "" { card["clip"] = clip; }
        }
        cards.insert(id.into(), card);
        if remarks && !lib.note(id).is_empty() { notes.insert(id.into(), json!(lib.note(id))); }
    }
    if skills.is_empty() { return Err("None of these skills can be shared yet. They have no licence and no link to their maker".into()); }
    let list = json!({"format": FORMAT, "made_with": format!("Skill Hunter {}", crate::VERSION), "name": plan["name"], "note": plan["note"], "skills": skills, "cards": cards, "remarks": notes});
    zip.start_file("pack.json", opt).map_err(fail)?;
    zip.write_all(&crate::store::pretty(&list)).map_err(|e| e.to_string())?;
    drop(lib);
    save_download(ctx, text(&plan, "file"), &zip.finish().map_err(fail)?.into_inner())
}

fn demo_names(card: &Value) -> Vec<String> { ["src", "poster"].iter().map(|k| text(&card["clip"], k).to_string()).filter(|n| safe_name(n) && [".mp4", ".jpg", ".png", ".gif"].iter().any(|e| n.ends_with(e))).collect() }

pub(crate) fn unpack_demos<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, stage: &Path, pack: &Value) -> Res<()> {
    let dir = stage.join("demos");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for n in pack["cards"].as_object().into_iter().flat_map(|c| c.values()).flat_map(demo_names) {
        if let Ok(f) = zip.by_name(&format!("demos/{n}")) && f.size() < 60_000_000 {
            let mut out = std::fs::File::create(dir.join(&n)).map_err(|e| e.to_string())?;
            std::io::copy(&mut f.take(60_000_000), &mut out).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Copies the card of a skill from a pack, keeping only what a card may hold.
pub(crate) fn take_card(ctx: &Ctx, stage: &Path, name: &str, from: &Map<String, Value>, card: &mut Map<String, Value>) -> Res<()> {
    let from = Value::Object(from.clone());
    for k in ["what", "prompt"] { if !text(&from, k).is_empty() { card.insert(k.into(), json!(text(&from, k).chars().take(600).collect::<String>())); } }
    for k in ["when", "tags"] { if !texts(&from, k).is_empty() { card.insert(k.into(), json!(texts(&from, k).into_iter().take(20).collect::<Vec<_>>())); } }
    if is_link(text(&from, "source")) { card.insert("source".into(), from["source"].clone()); }
    let names = demo_names(&from);
    if names.is_empty() { return Ok(()); }
    let mut clip = json!({"src": "", "poster": "", "ratio": from["clip"]["ratio"].as_f64().unwrap_or(0.5625).clamp(0.4, 2.2)});
    for k in ["src", "poster"] {
        let n = text(&from["clip"], k);
        let file = stage.join("demos").join(n);
        if n.is_empty() || !names.iter().any(|x| x == n) || !file.is_file() { continue }
        let to = format!("demo-{name}.{}", n.rsplit('.').next().unwrap_or("jpg"));
        std::fs::create_dir_all(ctx.lib.join("media")).and_then(|()| std::fs::copy(&file, ctx.lib.join("media").join(&to))).map_err(|e| format!("Could not save a demo: {e}"))?;
        clip[k] = json!(format!("/media/{}?{}", crate::online::encode(&to), crate::now()));
    }
    if clip["poster"] != "" { card.insert("clip".into(), clip); }
    Ok(())
}

pub(crate) fn add_pack(lib: &mut Library, pack: &Value, names: &[&String]) -> Value {
    let title: String = text(pack, "name").trim().chars().take(50).collect();
    let title = if title.is_empty() { "Shared pack".to_string() } else { title };
    let id = new_id(&title, lib.list("packs"));
    let list = lib.state["packs"].as_array_mut().expect("open() makes sure of this");
    for p in list.iter_mut() { if let Some(a) = p["skills"].as_array_mut() { a.retain(|x| !names.iter().any(|n| x == n.as_str())); } }
    list.push(json!({"id": id, "name": title, "note": text(pack, "note").chars().take(140).collect::<String>(), "skills": names}));
    json!(id)
}
