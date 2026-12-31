//! Finds installed skills and turns each SKILL.md into a gallery card. Only reads; never changes a skill.
use crate::store::{read_json, text, texts, write_json};
use crate::{Ctx, Res, date_of, today};
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const CATEGORIES: [(&str, &str); 7] = [
    ("motion", "Motion graphics"), ("video", "Video editing"), ("3d", "3D and VFX"), ("web", "Web and apps"),
    ("design", "Design"), ("docs", "Documents and data"), ("tools", "Tools"),
];
/// The first list with the most hits in a skill's name and description wins; "tools" is the fallback.
const WORDS: [(&str, &str); 6] = [
    ("motion", "motion animation animate animated explainer kinetic remotion lottie manim title"),
    ("video", "video footage clip clips captions subtitles upscale transcript editing documentary shorts audio voiceover"),
    ("3d", "3d three.js threejs blender webgl particles particle shader splats mesh glb"),
    ("web", "react vue svelte css html frontend website scroll browser javascript typescript api backend server"),
    ("design", "design ui figma logo brand poster typography layout redesign palette"),
    ("docs", "pdf docx xlsx pptx spreadsheet document slides presentation report resume data sql chart"),
];

/// Reads the simple `key: value` header of a SKILL.md, including folded (>) and literal (|) blocks.
pub fn frontmatter(source: &str) -> HashMap<String, String> {
    let mut out: Vec<(String, String)> = vec![];
    let mut lines = source.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim_end) != Some("---") { return HashMap::new(); }
    let mut closed = false;
    for line in lines {
        if line.starts_with("---") { closed = true; break }
        let top = line.split_once(':').filter(|(k, _)| k.starts_with(|c: char| c.is_ascii_alphabetic()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        if let Some((key, value)) = top {
            let value = value.trim();
            let block = value.starts_with(['>', '|']) && value[1..].chars().all(|c| c == '+' || c == '-' || c.is_ascii_digit());
            out.push((key.to_string(), if block { String::new() } else { value.to_string() }));
        } else if line.starts_with([' ', '\t']) && let Some((_, value)) = out.last_mut() {
            *value = format!("{value} {}", line.trim()).trim().to_string();
        }
    }
    if !closed { return HashMap::new(); }
    out.into_iter().map(|(k, v)| {
        let quoted = v.len() > 1 && (v.starts_with('"') && v.ends_with('"') || v.starts_with('\'') && v.ends_with('\''));
        (k, if quoted { v[1..v.len() - 1].to_string() } else { v })
    }).collect()
}

/// The first sentence, cut at a word when it is long.
pub fn short(source: &str) -> String {
    const LIMIT: usize = 130;
    let source = source.trim();
    let mut end = source.len();
    let mut marks = source.char_indices().peekable();
    while let Some((i, c)) = marks.next() {
        if ".!?。".contains(c) && marks.peek().is_some_and(|(_, n)| n.is_whitespace()) { end = i + c.len_utf8(); break }
    }
    let first = source[..end].trim_end_matches('.');
    if first.chars().count() <= LIMIT { return first.to_string(); }
    let cut: String = first.chars().take(LIMIT).collect();
    let cut = cut.rsplit_once(' ').map(|x| x.0).unwrap_or(&cut);
    format!("{}…", cut.trim_end_matches([',', ';', ':', '-']))
}

pub fn guess(name: &str, about: &str, allowed: Option<&HashSet<String>>) -> String {
    let all = format!("{name} {about}").to_lowercase().replace('-', " ");
    let found: HashSet<&str> = all.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).filter(|w| !w.is_empty()).collect();
    let mut best = ("tools", 0);
    for (cat, words) in WORDS {
        if allowed.is_some_and(|a| !a.contains(cat)) { continue }
        let score = words.split(' ').filter(|w| found.contains(w)).count();
        if score > best.1 { best = (cat, score); }
    }
    best.0.to_string()
}

#[derive(Clone, Debug)]
pub struct Folder {
    pub path: PathBuf,
    pub name: String,
    pub pattern: String,
    pub hide: Vec<String>,
    /// Added by the user in Settings, so it can be taken out there.
    pub own: bool,
}

/// The Claude folder, then the folders in config.json, then the shared folder when it exists. Each of those is a path, or an object:
/// {"path": "...", "name": "...", "pattern": "*/SKILL.md", "hide": ["pattern of skills to leave out"]}
pub fn folders(ctx: &Ctx) -> Vec<Folder> {
    let plain = |path: PathBuf, name: &str| Folder { path, name: name.into(), pattern: "*/SKILL.md".into(), hide: vec![], own: false };
    let mut out = vec![plain(ctx.skills_dir(), "Claude folder")];
    let config = read_json(&ctx.lib.join("config.json"), json!({}));
    for f in config["folders"].as_array().into_iter().flatten() {
        let Some(path) = f.as_str().or_else(|| f["path"].as_str()) else { continue };
        let path = ctx.expand(path);
        let name = Some(text(f, "name")).filter(|n| !n.is_empty()).map(String::from).unwrap_or_else(|| path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned());
        let pattern = Some(text(f, "pattern")).filter(|p| !p.is_empty()).unwrap_or("*/SKILL.md").to_string();
        out.push(Folder { path, name, pattern, hide: texts(f, "hide"), own: true });
    }
    // Last, because it may hold links to skills from the folders above, and the first folder wins.
    if ctx.shared_dir().is_dir() && !out.iter().any(|f| f.path == ctx.shared_dir()) { out.push(plain(ctx.shared_dir(), "Shared folder")); }
    out
}

/// `*` and `?` as on the command line, without looking at upper and lower case.
pub fn wild(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.to_lowercase().chars().collect(), name.to_lowercase().chars().collect());
    let (mut i, mut j, mut star, mut mark) = (0, 0, None, 0);
    while j < n.len() {
        if i < p.len() && p[i] == '*' { star = Some(i); mark = j; i += 1; }
        else if i < p.len() && (p[i] == '?' || p[i] == n[j]) { i += 1; j += 1; }
        else if let Some(s) = star { i = s + 1; mark += 1; j = mark; }
        else { return false }
    }
    p[i..].iter().all(|c| *c == '*')
}

fn glob(root: &Path, pattern: &str) -> Vec<(String, PathBuf)> {
    if pattern.starts_with(['/', '\\']) || pattern.contains("..") || pattern.contains(':') { return vec![]; }
    let mut found = vec![(String::new(), root.to_path_buf())];
    for part in pattern.split('/').filter(|p| !p.is_empty()) {
        let mut next = vec![];
        for (inside, dir) in found {
            let add = |name: &str| if inside.is_empty() { name.to_string() } else { format!("{inside}/{name}") };
            if part.contains(['*', '?']) {
                for item in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    let name = item.file_name().to_string_lossy().into_owned();
                    if wild(part, &name) { next.push((add(&name), item.path())); }
                }
            } else if dir.join(part).exists() { next.push((add(part), dir.join(part))); }
        }
        found = next;
    }
    found.retain(|(_, p)| p.is_file());
    found.sort();
    found
}

/// A resting skill keeps its folder; only its main file has this other name, so no AI tool loads it.
pub const REST: &str = "SKILL.resting.md";

pub struct Found {
    pub resting: bool,
    pub folder: usize,
    pub id: String,
    pub file: PathBuf,
    pub hidden: bool,
}

/// Every SKILL.md on disk. The first folder wins when a name repeats.
pub fn find(folders: &[Folder]) -> Vec<Found> {
    let (mut seen, mut out) = (HashSet::new(), vec![]);
    for (n, folder) in folders.iter().enumerate() {
        let resting = folder.pattern.strip_suffix("SKILL.md").map(|p| glob(&folder.path, &format!("{p}{REST}"))).unwrap_or_default();
        let awake = glob(&folder.path, &folder.pattern).into_iter().map(|f| (f, false));
        for ((inside, file), resting) in awake.chain(resting.into_iter().map(|f| (f, true))) {
            let Some(id) = file.parent().and_then(Path::file_name).map(|x| x.to_string_lossy().into_owned()) else { continue };
            if seen.contains(&id) { continue }
            let inside = inside.rsplit_once('/').map(|x| x.0).unwrap_or("");
            let hidden = folder.hide.iter().any(|h| wild(h, inside));
            if !hidden { seen.insert(id.clone()); }
            out.push(Found { resting, folder: n, id, file, hidden });
        }
    }
    out
}

/// A short code that changes when a skill or a card is added, edited or removed. Cheap enough to ask every few seconds.
pub fn version(ctx: &Ctx) -> String { mark(ctx, &["config.json", "gallery.json", "connector.json", "backup.json"]) }
/// The same without the files that change by themselves, so a backup never causes the next one.
pub fn version_without_backup(ctx: &Ctx) -> String { mark(ctx, &["gallery.json"]) }

fn mark(ctx: &Ctx, own: &[&str]) -> String {
    let mut files: Vec<PathBuf> = own.iter().map(|f| ctx.lib.join(f)).collect();
    files.extend(glob(&ctx.lib, "cards/*.json").into_iter().map(|x| x.1));
    files.extend(find(&folders(ctx)).into_iter().filter(|f| !f.hidden).map(|f| f.file));
    let mut mark = Sha1::new();
    for file in files {
        let Ok(m) = file.metadata() else { continue };
        let when = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
        mark.update(format!("{}|{when}|{}\n", file.display(), m.len()));
    }
    hex(&mark.finalize())[..16].to_string()
}

pub fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

pub fn is_link(s: &str) -> bool { (s.starts_with("https://") || s.starts_with("http://")) && !s.contains(char::is_whitespace) && s.len() > 8 }

/// The written part of a card, cards/<skill>.json. Anything of the wrong type is ignored.
pub fn own_text(ctx: &Ctx, id: &str) -> Map<String, Value> {
    let card = read_json(&ctx.lib.join("cards").join(format!("{id}.json")), json!({}));
    let mut out = Map::new();
    for k in ["cat", "what", "prompt", "source", "cover", "kind", "origin", "commit"] { if card[k].is_string() { out.insert(k.into(), card[k].clone()); } }
    for k in ["tags", "when"] { if card[k].is_array() { out.insert(k.into(), json!(texts(&card, k))); } }
    if !is_link(card["source"].as_str().unwrap_or("")) { out.remove("source"); }
    let clip = &card["clip"];
    if clip["ratio"].is_number() && clip["src"].is_string() && clip["poster"].is_string() { out.insert("clip".into(), clip.clone()); }
    out
}

/// Builds the whole gallery; call while holding the lock. known.json remembers each skill seen, so a removed one keeps its card and its remarks.
pub fn scan(ctx: &Ctx) -> Res<Value> {
    let code = version(ctx); // taken first: a change during the scan then shows up at the next check
    let gallery = read_json(&ctx.lib.join("gallery.json"), json!({}));
    let categories = gallery["categories"].as_array().filter(|c| !c.is_empty()).cloned()
        .unwrap_or_else(|| CATEGORIES.iter().map(|(id, name)| json!({"id": id, "name": name})).collect());
    let allowed: HashSet<String> = categories.iter().map(|c| text(c, "id").to_string()).collect();
    let known_file = ctx.lib.join("known.json");
    let first_run = !known_file.exists();
    let before = read_json(&known_file, json!({}));
    let mut known = before.as_object().cloned().unwrap_or_default();
    let (mut skills, mut hidden, mut count) = (vec![], HashSet::new(), HashMap::new());
    let places = folders(ctx);
    for f in find(&places) {
        if f.hidden { hidden.insert(f.id); continue }
        let (Ok(bytes), Ok(meta)) = (std::fs::read(&f.file), f.file.metadata()) else { continue };
        *count.entry(f.folder).or_insert(0) += 1;
        let source = String::from_utf8_lossy(&bytes);
        let about = frontmatter(&source).remove("description").unwrap_or_default();
        let old = known.get(&f.id).cloned().unwrap_or(Value::Null);
        let pick = |k: &str, new: String| Some(text(&old, k)).filter(|x| !x.is_empty()).map(String::from).unwrap_or(new);
        let added = pick("added", if first_run { meta.modified().map(date_of).unwrap_or_else(|_| today()) } else { today() });
        let what = Some(short(&about)).filter(|x| !x.is_empty()).unwrap_or_else(|| "No description yet".into());
        let entry = json!({"what": what, "about": about, "from": format!("f{}", f.folder), "path": f.file.parent().unwrap_or(&f.file).to_string_lossy(),
            "cat": pick("cat", guess(&f.id, &about, Some(&allowed))), "added": added});
        let mut card = entry.as_object().cloned().unwrap();
        if f.resting { card.insert("resting".into(), json!(true)); }
        known.insert(f.id.clone(), entry);
        skills.push((f.id, card));
    }
    let here: HashSet<String> = skills.iter().map(|s| s.0.clone()).collect();
    for (id, k) in &known {
        if here.contains(id) || hidden.contains(id) { continue }
        let mut card = k.as_object().cloned().unwrap_or_default();
        card.insert("missing".into(), json!(true));
        skills.push((id.clone(), card));
    }
    if first_run || before != Value::Object(known.clone()) { write_json(&known_file, &Value::Object(known))?; }
    let skills: Vec<Value> = skills.into_iter().map(|(id, base)| {
        let mut s = json!({"id": id, "what": "", "about": "", "cat": "tools", "added": today(), "from": "", "path": "", "tags": [], "when": [], "source": "", "clip": null,
            "prompt": format!("Use the {id} skill for this")}).as_object().cloned().unwrap();
        s.extend(base);
        let own = own_text(ctx, &id);
        s.insert("described".into(), json!(own.contains_key("what")));
        s.extend(own);
        Value::Object(s)
    }).collect();
    let sources: Vec<Value> = places.iter().enumerate().map(|(n, f)| json!({"id": format!("f{n}"), "name": f.name, "path": f.path.to_string_lossy(),
        "count": count.get(&n).unwrap_or(&0), "found": f.path.is_dir(), "own": f.own})).collect();
    let list = |k: &str| gallery[k].as_array().cloned().unwrap_or_default();
    Ok(json!({"version": code, "categories": categories, "skills": skills, "themes": list("themes"), "packs": list("packs"), "sources": sources}))
}
