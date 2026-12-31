//! Looks inside skills before they are installed, installs, updates, rests and removes them.
use crate::insight::look;
use crate::library::{Library, edit_card};
use crate::online::{download, head};
use crate::scan::{REST, folders, frontmatter};
use crate::store::{lock, read_json, text, texts, write_json};
use crate::{Ctx, Res, copy_dir, files_in, is_link, now, safe_name, stamp};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

const MOST: u64 = 700_000_000;

#[derive(Debug, PartialEq, Clone)]
pub enum Source {
    GitHub { repo: String, branch: String, path: String, skill: String },
    Local(PathBuf),
}

/// Understands GitHub and skills.sh links, `owner/repo`, an `npx skills add` line, and folders or files on this PC.
pub fn source(ctx: &Ctx, given: &str) -> Res<Source> {
    let mut s = given.trim().trim_matches(['"', '\'']).trim().to_string();
    let mut skill = String::new();
    if let Some(at) = s.find("skills add ") {
        let parts: Vec<String> = s[at + 11..].split_whitespace().map(String::from).collect();
        if let Some(i) = parts.iter().position(|p| p == "--skill" || p == "-s") { skill = parts.get(i + 1).cloned().unwrap_or_default(); }
        s = parts.into_iter().find(|p| !p.starts_with('-')).unwrap_or_default();
    }
    let local = ctx.expand(&s);
    if local.is_absolute() {
        return if local.exists() { Ok(Source::Local(local)) } else { Err("There is no folder or file at that place on this PC".into()) };
    }
    let bare = s.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("git@").trim_start_matches("www.").replacen("github.com:", "github.com/", 1);
    let bare = bare.split(['?', '#']).next().unwrap_or("").trim_matches('/').to_string();
    let (host, rest) = match bare.split_once('/') {
        Some((h, r)) if h.contains('.') => (h.to_lowercase(), r.to_string()),
        _ if bare.contains('/') => (String::new(), bare.clone()),
        _ => return Err("Paste a GitHub link, a skills.sh link, or a folder on this PC".into()),
    };
    if !["", "github.com", "skills.sh"].contains(&host.as_str()) { return Err("Only GitHub and skills.sh links can be installed. Use Try later to keep other links".into()); }
    let parts: Vec<&str> = rest.split('/').collect();
    let ok = |x: &str| !x.is_empty() && x != ".." && x.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if parts.len() < 2 || !ok(parts[0]) || !ok(parts[1]) { return Err("That link does not point to a repository. It should look like github.com/name/repository".into()); }
    let repo = format!("{}/{}", parts[0], parts[1].trim_end_matches(".git"));
    let (mut branch, mut path) = (String::new(), String::new());
    if host == "github.com" && parts.len() > 3 && ["tree", "blob"].contains(&parts[2]) {
        if parts[3] != "HEAD" { branch = parts[3].into(); }
        path = parts[4..].join("/").trim_end_matches("SKILL.md").trim_matches('/').into();
    } else if host != "github.com" && parts.len() > 2 { skill = parts[2].into(); }
    if path.split('/').any(|p| p == "..") || !(branch.is_empty() || ok(&branch)) { return Err("That link could not be read".into()); }
    Ok(Source::GitHub { repo, branch, path, skill })
}

fn staging(ctx: &Ctx) -> PathBuf { ctx.lib.join(".staging") }

/// Throws away looks that were never installed.
pub fn tidy(ctx: &Ctx) {
    for item in fs::read_dir(staging(ctx)).into_iter().flatten().flatten() {
        let old = item.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 6 * 3600);
        if old { let _ = if item.path().is_dir() { fs::remove_dir_all(item.path()) } else { fs::remove_file(item.path()) }; }
    }
}

fn new_stage(ctx: &Ctx) -> Res<(String, PathBuf)> {
    tidy(ctx);
    let mut n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    loop {
        let token = format!("{:x}{:x}", n, std::process::id());
        let dir = staging(ctx).join(&token);
        fs::create_dir_all(staging(ctx)).map_err(|e| e.to_string())?;
        if fs::create_dir(&dir).is_ok() { return Ok((token, dir)); }
        n += 1;
    }
}

struct Item { dir: String, name: String }

/// Unpacks the wanted skill folders of a zip. `top` is the folder GitHub puts around everything.
fn unpack<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, stage: &Path, strip_top: bool, want: impl Fn(&str, &str) -> bool, root_name: &str) -> Res<Vec<Item>> {
    let bad = |e: zip::result::ZipError| format!("That file could not be unpacked: {e}");
    let mut entries = vec![];
    let mut total = 0;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(bad)?;
        if f.is_dir() || f.is_symlink() { continue }
        let Some(p) = f.enclosed_name() else { continue };
        let p = p.to_string_lossy().replace('\\', "/");
        let p = if strip_top { match p.split_once('/') { Some((_, r)) => r.to_string(), None => continue } } else { p };
        entries.push((i, p, f.size()));
    }
    let mut items: Vec<Item> = vec![];
    for (i, p, _) in &entries {
        let Some(dir) = (if p == "SKILL.md" { Some("") } else { p.strip_suffix("/SKILL.md") }) else { continue };
        if dir.split('/').any(|x| x == "node_modules" || x.starts_with(".git")) { continue }
        let mut head = String::new();
        let _ = zip.by_index(*i).map_err(bad)?.take(200_000).read_to_string(&mut head);
        let folder = if dir.is_empty() { root_name } else { dir.rsplit('/').next().unwrap_or(dir) };
        let title = frontmatter(&head).remove("name").unwrap_or_default();
        let plain = !title.is_empty() && title.len() < 65 && title.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        let name = if plain { title } else { folder.to_string() };
        if !want(dir, &name) && !want(dir, folder) { continue }
        if !safe_name(&name) || items.iter().any(|x| x.name == name) { continue }
        items.push(Item { dir: dir.into(), name });
    }
    items.sort_by(|a, b| a.dir.cmp(&b.dir));
    // The same skill is often stored twice, for example once for each AI tool. Keep the first.
    items.truncate(200);
    for (n, item) in items.iter().enumerate() {
        let inside = if item.dir.is_empty() { String::new() } else { format!("{}/", item.dir) };
        for (i, p, size) in entries.iter().filter(|e| e.1.starts_with(&inside)) {
            total += size;
            if total > MOST { return Err("That is too large to look into (over 700 MB)".into()); }
            let rel = &p[inside.len()..];
            if rel.split('/').any(|x| x == ".git" || x == "node_modules" || x == ".." || x.contains(':')) { continue }
            let target = stage.join(n.to_string()).join(rel);
            fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
            let mut out = fs::File::create(&target).map_err(|e| format!("Could not unpack {rel}: {e}"))?;
            std::io::copy(&mut zip.by_index(*i).map_err(bad)?, &mut out).map_err(|e| format!("Could not unpack {rel}: {e}"))?;
        }
    }
    Ok(items)
}

/// Fetches a skill into a waiting area and reports what is inside. Nothing is installed and nothing in it runs.
pub fn inspect(ctx: &Ctx, given: &str) -> Res<Value> {
    let src = source(ctx, given)?;
    let (token, stage) = new_stage(ctx)?;
    let done = inspect_into(ctx, &src, &token, &stage);
    if done.is_err() { let _ = fs::remove_dir_all(&stage); }
    done
}

fn inspect_into(ctx: &Ctx, src: &Source, token: &str, stage: &Path) -> Res<Value> {
    let mut info = json!({"token": token});
    let mut pack = Value::Null;
    let items = match src {
        Source::GitHub { repo, branch, path, skill } => {
            let commit = if branch.is_empty() { head(ctx, repo)? } else { String::new() };
            let file = stage.join("download.zip");
            let which = if branch.is_empty() { commit.clone() } else { format!("refs/heads/{branch}") };
            download(&format!("{}/{repo}/zip/{which}", ctx.github_zip), &file, MOST)?;
            let mut zip = zip::ZipArchive::new(fs::File::open(&file).map_err(|e| e.to_string())?).map_err(|_| "That download could not be read. Try again")?;
            let root = repo.split('/').nth(1).unwrap_or("skill");
            let want = |dir: &str, name: &str| (path.is_empty() || dir == path || dir.starts_with(&format!("{path}/"))) && (skill.is_empty() || name.eq_ignore_ascii_case(skill));
            let mut items = unpack(&mut zip, stage, true, want, root)?;
            if items.is_empty() && !skill.is_empty() {
                info["note"] = json!(format!("{skill} was not found under that name, so here is everything in {repo}."));
                items = unpack(&mut zip, stage, true, |_, _| true, root)?;
            }
            drop(zip);
            let _ = fs::remove_file(file);
            info["repo"] = json!(repo);
            info["commit"] = json!(commit);
            info["branch"] = json!(branch);
            info["link"] = json!(format!("https://github.com/{repo}"));
            items
        }
        Source::Local(p) if p.is_file() => {
            let mut zip = zip::ZipArchive::new(fs::File::open(p).map_err(|e| format!("Could not open that file: {e}"))?).map_err(|_| "That is not a pack file or a zip")?;
            if let Ok(f) = zip.by_name("pack.json") {
                pack = serde_json::from_reader(f.take(5_000_000)).map_err(|_| "The list inside this pack is damaged")?;
                if pack["format"].as_u64().is_none_or(|n| n > crate::pack::FORMAT) { return Err("This pack was made with a newer Skill Hunter. Update the app first".into()); }
            }
            let root = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let items = unpack(&mut zip, stage, false, |_, _| true, &root)?;
            if !pack.is_null() { crate::pack::unpack_demos(&mut zip, stage, &pack)?; }
            info["file"] = json!(p.display().to_string());
            items
        }
        Source::Local(p) => {
            let mut items = vec![];
            let mut found: Vec<PathBuf> = if p.join("SKILL.md").is_file() { vec![p.clone()] } else {
                files_in(p).into_iter().filter_map(|(f, _)| f.strip_suffix("/SKILL.md").map(|d| p.join(d))).collect()
            };
            found.truncate(200);
            for dir in found {
                let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if !safe_name(&name) || items.iter().any(|x: &Item| x.name == name) { continue }
                copy_dir(&dir, &stage.join(items.len().to_string()))?;
                items.push(Item { dir: dir.strip_prefix(p).unwrap_or(&dir).to_string_lossy().replace('\\', "/"), name });
            }
            info["folder"] = json!(p.display().to_string());
            items
        }
    };
    if items.is_empty() && pack.is_null() { return Err("There is no skill in there. A skill is a folder with a SKILL.md file".into()); }
    let lib = Library::open(ctx)?;
    let skills: Vec<Value> = items.iter().enumerate().map(|(n, item)| {
        let mut v = look(&stage.join(n.to_string()));
        let mine = lib.skills.iter().find(|s| s["missing"] != true && text(s, "id").eq_ignore_ascii_case(&item.name));
        v["name"] = json!(item.name);
        v["dir"] = json!(item.dir);
        v["have"] = json!(mine.is_some());
        if let Some(m) = mine {
            let d = differ(Path::new(text(m, "path")), &stage.join(n.to_string()));
            v["same"] = json!(d["total"] == 0);
            v["changes"] = d;
        }
        if mine.is_none() {
            let near: Vec<Value> = lib.rank(&format!("{} {}", item.name.replace('-', " "), text(&v, "what"))).into_iter().take(3).map(|(_, s, _)| json!({"id": s["id"], "what": s["what"]})).collect();
            v["similar"] = json!(near);
        }
        v
    }).collect();
    drop(lib);
    info["skills"] = json!(skills);
    if !pack.is_null() { info["pack"] = pack; }
    write_json(&stage.join("stage.json"), &info)?;
    Ok(info)
}

/// What an update would change, file by file, and the lines of SKILL.md.
pub fn differ(old: &Path, new: &Path) -> Value {
    let read = |root: &Path| -> BTreeMap<String, PathBuf> { files_in(root).into_iter().map(|(f, _)| (if f == REST { "SKILL.md".into() } else { f.clone() }, root.join(f))).collect() };
    let (a, b) = (read(old), read(new));
    let same = |x: &Path, y: &Path| {
        let (x, y) = (fs::read(x).unwrap_or_default(), fs::read(y).unwrap_or_default());
        // Git may have changed the line endings on the way
        x == y || (x.len() < 2_000_000 && String::from_utf8_lossy(&x).replace("\r\n", "\n") == String::from_utf8_lossy(&y).replace("\r\n", "\n"))
    };
    let added: Vec<&String> = b.keys().filter(|k| !a.contains_key(*k)).collect();
    let removed: Vec<&String> = a.keys().filter(|k| !b.contains_key(*k)).collect();
    let changed: Vec<&String> = b.iter().filter(|(k, p)| a.get(*k).is_some_and(|o| !same(o, p))).map(|x| x.0).collect();
    let lines = |m: &BTreeMap<String, PathBuf>| -> Vec<String> { m.get("SKILL.md").and_then(|p| fs::read(p).ok()).map(|t| String::from_utf8_lossy(&t).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default() };
    let (la, lb) = (lines(&a), lines(&b));
    let only = |x: &[String], y: &[String]| x.iter().filter(|l| !y.contains(l)).take(12).cloned().collect::<Vec<_>>();
    json!({"added": added, "removed": removed, "changed": changed, "total": added.len() + removed.len() + changed.len(), "new_lines": only(&lb, &la), "old_lines": only(&la, &lb)})
}

fn token_dir(ctx: &Ctx, token: &str) -> Res<PathBuf> {
    let ok = !token.is_empty() && token.bytes().all(|b| b.is_ascii_hexdigit());
    let dir = staging(ctx).join(token);
    if ok && dir.join("stage.json").is_file() { Ok(dir) } else { Err("Look inside the skill again first. The last look is too old".into()) }
}

/// Puts looked-at skills into place. `picks` are their names; an existing skill is only replaced when `replace` is set, and its old version is kept.
pub fn install(ctx: &Ctx, token: &str, picks: &[String], options: &Value, who: &str) -> Res<Value> {
    let stage = token_dir(ctx, token)?;
    let info = read_json(&stage.join("stage.json"), json!({}));
    let list = info["skills"].as_array().cloned().unwrap_or_default();
    let mut lib = Library::open(ctx)?;
    let replace = options["replace"] == true;
    let mut jobs = vec![];
    for name in picks {
        let n = list.iter().position(|s| text(s, "name") == name).ok_or_else(|| format!("{name} is not in what you looked at"))?;
        if !safe_name(name) { return Err(format!("{name} is not a name a folder can have")); }
        let mine = lib.skills.iter().find(|s| s["missing"] != true && text(s, "id").eq_ignore_ascii_case(name));
        let target = mine.map(|s| PathBuf::from(text(s, "path"))).unwrap_or_else(|| ctx.skills_dir().join(name));
        if target.exists() && !replace { return Err(format!("You already have {name}. Nothing was changed")); }
        jobs.push((n, name.clone(), target));
    }
    if jobs.is_empty() { return Err("Pick at least one skill".into()); }
    let cat = if text(options, "category").is_empty() { None } else { Some(text(lib.category(text(options, "category"))?, "id").to_string()) };
    for (n, name, target) in &jobs {
        if target.exists() { keep_old(ctx, name, target)?; clear(target)?; }
        place(&stage.join(n.to_string()), target)?;
        let mut card = Map::new();
        let repo = text(&info, "repo");
        if !repo.is_empty() {
            let (dir, branch) = (text(&list[*n], "dir"), text(&info, "branch"));
            card.insert("source".into(), json!(if dir.is_empty() { format!("https://github.com/{repo}") } else { format!("https://github.com/{repo}/tree/{}/{dir}", if branch.is_empty() { "HEAD" } else { branch }) }));
            card.insert("origin".into(), json!(format!("{repo}:{dir}")));
            card.insert("commit".into(), info["commit"].clone());
        }
        if let Some(c) = info["pack"]["cards"][name].as_object() { crate::pack::take_card(ctx, &stage, name, c, &mut card)?; }
        if !card.is_empty() { edit_card(ctx, name, card)?; }
        if let Some(c) = &cat { lib.state["cat"][name] = json!(c); }
        let remark = Some(text(options, "remark").trim()).filter(|r| !r.is_empty() && jobs.len() == 1).or_else(|| info["pack"]["remarks"][name].as_str());
        if let Some(r) = remark { if lib.note(name).is_empty() { lib.state["notes"][name] = json!(r); } }
        if let Some(gone) = lib.state["gone"].as_array_mut() { gone.retain(|g| g != name.as_str()); }
    }
    let names: Vec<&String> = jobs.iter().map(|j| &j.1).collect();
    let made = if info["pack"].is_object() && options["pack"] == true { crate::pack::add_pack(&mut lib, &info["pack"], &names) } else { Value::Null };
    lib.save(format!("{who} {} {}", if replace { "updated" } else { "installed" }, if names.len() == 1 { names[0].clone() } else { format!("{} skills", names.len()) }))?;
    drop(lib);
    let _ = fs::remove_dir_all(&stage);
    Ok(json!({"installed": names, "pack": made}))
}

/// Copies a skill with SKILL.md last, so a half-copied skill never shows up.
fn place(from: &Path, to: &Path) -> Res<()> {
    let fail = |e: std::io::Error| format!("Could not install into {}: {e}", to.display());
    fs::create_dir_all(to).map_err(fail)?;
    let mut files: Vec<String> = files_in(from).into_iter().map(|x| x.0).collect();
    files.sort_by_key(|f| f == "SKILL.md");
    for f in files {
        let t = to.join(&f);
        fs::create_dir_all(t.parent().unwrap()).map_err(fail)?;
        fs::copy(from.join(&f), t).map_err(fail)?;
    }
    Ok(())
}

/// Empties a skill's folder but keeps what the user's tools put there, such as installed packages.
fn clear(dir: &Path) -> Res<()> {
    for (f, _) in files_in(dir) { fs::remove_file(dir.join(&f)).map_err(|e| format!("{f} is in use, so the update stopped: {e}. The old version is kept under Old versions"))?; }
    Ok(())
}

fn keep_old(ctx: &Ctx, name: &str, dir: &Path) -> Res<()> {
    let old = ctx.lib.join("old").join(name);
    copy_dir(dir, &old.join(stamp()))?;
    let mut kept: Vec<PathBuf> = fs::read_dir(&old).into_iter().flatten().flatten().map(|x| x.path()).collect();
    kept.sort();
    while kept.len() > 3 { let _ = fs::remove_dir_all(kept.remove(0)); }
    Ok(())
}

pub fn old_versions(ctx: &Ctx, id: &str) -> Vec<String> {
    if !safe_name(id) { return vec![]; }
    let mut v: Vec<String> = fs::read_dir(ctx.lib.join("old").join(id)).into_iter().flatten().flatten().map(|x| x.file_name().to_string_lossy().into_owned()).collect();
    v.sort_by(|a, b| b.cmp(a));
    v
}

/// Goes back to a version kept on this PC. The current one is kept too.
pub fn go_back(ctx: &Ctx, id: &str, when: &str) -> Res<Value> {
    if !old_versions(ctx, id).iter().any(|v| v == when) { return Err("That version is not here any more".into()); }
    let mut lib = Library::open(ctx)?;
    let target = PathBuf::from(text(lib.skill(id)?, "path"));
    let hold = staging(ctx).join(format!("back-{}", stamp()));
    copy_dir(&ctx.lib.join("old").join(id).join(when), &hold)?;
    if target.exists() { keep_old(ctx, id, &target)?; clear(&target)?; }
    place(&hold, &target)?;
    let _ = fs::remove_dir_all(hold);
    edit_card(ctx, id, json!({"commit": null}).as_object().cloned().unwrap())?;
    lib.save(format!("{id} is back to an older version"))?;
    Ok(json!({"back": id}))
}

/// The repository and folder a skill came from, if that is known.
fn origin(card: &Value) -> Option<(String, String)> {
    if let Some((repo, dir)) = text(card, "origin").split_once(':') { return Some((repo.into(), dir.into())); }
    match source(&Ctx::new(PathBuf::new(), PathBuf::new()), text(card, "source")) {
        Ok(Source::GitHub { repo, path, .. }) => Some((repo, path)),
        _ => None,
    }
}

/// Which skills may have a newer version. Asks each repository once.
pub fn check_updates(ctx: &Ctx) -> Res<Value> {
    let cards: Vec<Value> = Library::open(ctx)?.skills.iter().filter(|s| s["missing"] != true).cloned().collect();
    let mut repos: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    let mut unknown = vec![];
    for c in &cards { match origin(c) { Some((repo, _)) => repos.entry(repo).or_default().push(c), None => unknown.push(text(c, "id")) } }
    let names: Vec<&String> = repos.keys().collect();
    let heads: Vec<(String, Res<String>)> = std::thread::scope(|s| {
        let mut out = vec![];
        for group in names.chunks(6) {
            let jobs: Vec<_> = group.iter().map(|r| (r.to_string(), s.spawn(move || head(ctx, r)))).collect();
            out.extend(jobs.into_iter().map(|(r, j)| (r, j.join().unwrap_or_else(|_| Err("The check stopped".into())))));
        }
        out
    });
    if !heads.is_empty() && heads.iter().all(|h| h.1.is_err()) { return Err(heads[0].1.clone().unwrap_err()); }
    let (mut maybe, mut fresh, mut failed) = (vec![], 0, vec![]);
    for (repo, h) in heads {
        for c in &repos[&repo] {
            match &h {
                Err(e) => failed.push(json!({"id": c["id"], "why": e})),
                Ok(h) if text(c, "commit") == h => fresh += 1,
                Ok(_) => maybe.push(json!({"id": c["id"], "repo": repo, "known": !text(c, "commit").is_empty()})),
            }
        }
    }
    let out = json!({"at": now(), "maybe": maybe, "fresh": fresh, "failed": failed, "unknown": unknown});
    write_json(&ctx.lib.join("updates.json"), &out)?;
    Ok(out)
}

/// Fetches the newest version of an installed skill and shows what is different.
pub fn look_at_update(ctx: &Ctx, id: &str) -> Res<Value> {
    let card = Library::open(ctx)?.skill(id)?.clone();
    let (repo, dir) = origin(&card).ok_or("No GitHub link is saved for this skill, so there is nothing to compare with")?;
    let link = if dir.is_empty() { format!("{repo}/{id}") } else { format!("https://github.com/{repo}/tree/HEAD/{dir}") };
    let mut info = match inspect(ctx, &link.replace("/tree/HEAD/", "/tree/HEAD/")) { Ok(i) => i, Err(_) if !dir.is_empty() => inspect(ctx, &format!("{repo}/{id}"))?, Err(e) => return Err(e) };
    let mine = info["skills"].as_array().and_then(|a| a.iter().find(|s| text(s, "name").eq_ignore_ascii_case(id)).cloned()).ok_or("The maker's repository does not hold this skill any more. Yours stays as it is")?;
    if mine["same"] == true {
        let _held = lock(ctx)?;
        edit_card(ctx, id, json!({"origin": format!("{repo}:{}", text(&mine, "dir")), "commit": info["commit"]}).as_object().cloned().unwrap())?;
        if let Ok(d) = token_dir(ctx, text(&info, "token")) { let _ = fs::remove_dir_all(d); }
    }
    info["skills"] = json!([mine]);
    Ok(info)
}

// ---------- rest, remove and link ----------
/// Skills in folders with their own layout belong to another program, which would put them straight back.
fn own_folder(ctx: &Ctx, card: &Value) -> Res<PathBuf> {
    let path = PathBuf::from(text(card, "path"));
    if folders(ctx).iter().any(|f| f.pattern == "*/SKILL.md" && path.parent() == Some(f.path.as_path())) { Ok(path) }
    else { Err("This skill is managed by another program, such as your Claude account. Switch it off or remove it there".into()) }
}

/// A resting skill stays on the PC but no AI tool loads it.
pub fn rest(ctx: &Ctx, id: &str, on: bool) -> Res<Value> {
    let mut lib = Library::open(ctx)?;
    let dir = own_folder(ctx, lib.skill(id)?)?;
    let (from, to) = if on { ("SKILL.md", REST) } else { (REST, "SKILL.md") };
    if dir.join(from).is_file() { fs::rename(dir.join(from), dir.join(to)).map_err(|e| format!("Could not change {id}: {e}"))?; }
    lib.save(if on { format!("{id} is resting") } else { format!("{id} is awake again") })?;
    Ok(json!({"resting": on}))
}

/// Takes a skill off the AI tools. The folder moves into the library's "removed" folder, so it can be brought back by hand.
pub fn remove(ctx: &Ctx, id: &str) -> Res<Value> {
    let mut lib = Library::open(ctx)?;
    let card = lib.skill(id)?.clone();
    let dir = own_folder(ctx, &card)?;
    let meta = fs::symlink_metadata(&dir).map_err(|_| "That skill is not in its folder any more")?;
    if is_link(&meta) { fs::remove_dir(&dir).or_else(|_| fs::remove_file(&dir)).map_err(|e| format!("Could not remove the link: {e}"))?; }
    else {
        let to = ctx.lib.join("removed").join(format!("{id}-{}", stamp()));
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        if fs::rename(&dir, &to).is_err() {
            return Err(format!("{id} could not be moved. A program may be using it, or it is on another drive. Close your AI tools and try again"));
        }
    }
    let _ = unlink(ctx, id);
    lib.save(format!("{id} removed. Your remark is kept"))?;
    Ok(json!({"removed": id}))
}

/// Names in the shared skills folder that are links made by Skill Hunter or the user.
pub fn links(ctx: &Ctx) -> Vec<String> {
    fs::read_dir(ctx.shared_dir()).into_iter().flatten().flatten().filter(|x| fs::symlink_metadata(x.path()).is_ok_and(|m| is_link(&m))).map(|x| x.file_name().to_string_lossy().into_owned()).collect()
}

fn unlink(ctx: &Ctx, id: &str) -> Res<()> {
    let at = ctx.shared_dir().join(id);
    if safe_name(id) && fs::symlink_metadata(&at).is_ok_and(|m| is_link(&m)) { fs::remove_dir(&at).or_else(|_| fs::remove_file(&at)).map_err(|e| format!("Could not remove the link for {id}: {e}"))?; }
    Ok(())
}

/// Shows skills to Codex, Antigravity and others through links in the shared folder. The files stay where they are.
pub fn share_links(ctx: &Ctx, ids: &[String], on: bool) -> Res<Value> {
    let lib = Library::open(ctx)?;
    for id in ids {
        if !on { unlink(ctx, id)?; continue }
        let s = lib.skill(id)?;
        let (from, at) = (PathBuf::from(text(s, "path")), ctx.shared_dir().join(text(s, "id")));
        if fs::symlink_metadata(&at).is_ok() || !from.is_dir() { continue }
        fs::create_dir_all(ctx.shared_dir()).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        junction::create(&from, &at).map_err(|e| format!("Could not link {id}: {e}"))?;
        #[cfg(not(windows))]
        std::os::unix::fs::symlink(&from, &at).map_err(|e| format!("Could not link {id}: {e}"))?;
    }
    Ok(json!({"links": links(ctx)}))
}

/// Adds a folder to look in, or takes one out. The skills in it are not touched.
pub fn folder(ctx: &Ctx, path: &str, on: bool) -> Res<Value> {
    let _held = lock(ctx)?;
    let file = ctx.lib.join("config.json");
    let mut config = read_json(&file, json!({}));
    let clean = ctx.expand(path.trim().trim_matches('"'));
    let same = |f: &Value| ctx.expand(f.as_str().unwrap_or(text(f, "path"))) == clean;
    let mut list = config["folders"].as_array().cloned().unwrap_or_default();
    if on {
        if !clean.is_absolute() || !clean.is_dir() { return Err("There is no folder at that place".into()); }
        if list.iter().any(same) || clean == ctx.skills_dir() || clean == ctx.shared_dir() { return Err("Skill Hunter already looks in that folder".into()); }
        if clean.join("SKILL.md").is_file() { return Err("That folder is one skill. Choose the folder it sits in, or use Add skill".into()); }
        list.push(json!({"path": clean.to_string_lossy()}));
    } else { list.retain(|f| !same(f)); }
    config["folders"] = json!(list);
    write_json(&file, &config)?;
    Ok(json!({"folders": texts(&json!({"f": list.iter().map(|f| f.as_str().unwrap_or(text(f, "path"))).collect::<Vec<_>>()}), "f")}))
}
