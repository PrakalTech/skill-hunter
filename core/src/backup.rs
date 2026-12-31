//! Copies every skill, card, demo and remark to a private repository on the user's own GitHub, and brings them back.
//! The history is kept in library/backup.git. Files go in one by one, so there is never a second copy of every skill on disk.
use crate::install::{Source, source};
use crate::library::Library;
use crate::online::ask;
use crate::store::{lock, parse, read_json, read_state, text, write_file, write_json, write_state};
use crate::{Ctx, Res, files_in, now, quiet, run, safe_name, stamp, which};
use base64::Engine;
use regex::bytes::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

pub const REPO: &str = "skill-hunter-backups";
const TOO_BIG: u64 = 95_000_000; // GitHub refuses files over 100 MB

static KEYS: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| [
    ("a private key", r"-----BEGIN (RSA |OPENSSH |EC |DSA |PGP )?PRIVATE KEY( BLOCK)?-----\s*\S{20,}"), ("a GitHub key", r"\b(gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{60,})"),
    ("an Anthropic key", r"\bsk-ant-[A-Za-z0-9_-]{30,}"), ("an OpenAI key", r"\bsk-(proj-)?[A-Za-z0-9_-]{40,}"), ("an Amazon key", r"\bAKIA[0-9A-Z]{16}\b"), ("a Google key", r"\bAIza[0-9A-Za-z_-]{35}\b"),
    ("a Slack key", r"\bxox[abprs]-[A-Za-z0-9-]{20,}"), ("a Discord bot token", r"\b[MNO][A-Za-z\d_-]{23,27}\.[\w-]{6}\.[\w-]{27,40}\b"), ("a Stripe key", r"\b[rs]k_live_[A-Za-z0-9]{20,}"),
].into_iter().map(|(n, r)| (n, Regex::new(r).unwrap())).collect());

/// Files that normally hold passwords, whatever is in them.
pub fn private_name(path: &str) -> bool {
    let n = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    (n == ".env" || n.starts_with(".env.")) && !["example", "sample", "template"].iter().any(|e| n.ends_with(e))
        || ["id_rsa", "id_ed25519", "credentials.json", "client_secret.json", ".netrc", ".git-credentials", "cookies.txt"].contains(&n.as_str()) || n.ends_with(".pfx") || n.ends_with(".p12")
}

pub fn holds_key(data: &[u8]) -> Option<&'static str> { if data.len() > 8_000_000 { None } else { KEYS.iter().find(|(_, r)| r.is_match(data)).map(|k| k.0) } }

fn dir(ctx: &Ctx) -> PathBuf { ctx.lib.join("backup.git") }
fn config(ctx: &Ctx) -> Value { read_json(&ctx.lib.join("backup.json"), json!({})) }
fn set(ctx: &Ctx, changes: Value) -> Res<Value> {
    let mut c = config(ctx);
    if let (Some(c), Some(n)) = (c.as_object_mut(), changes.as_object()) { for (k, v) in n { c.insert(k.clone(), v.clone()); } }
    write_json(&ctx.lib.join("backup.json"), &c)?;
    Ok(c)
}

pub fn status(ctx: &Ctx) -> Value {
    let mut c = config(ctx);
    c["git"] = json!(which("git").is_some());
    c["working"] = json!(BUSY.try_lock().is_err());
    c["connected"] = json!(!text(&c, "repo").is_empty());
    c
}

fn git_with(ctx: &Ctx, token: Option<&str>, args: &[&str], input: Option<&[u8]>, minutes: u64) -> Res<Vec<u8>> {
    let program = which("git").ok_or("Backup needs Git, a free program that is not on this PC. Install it from git-scm.com, then try again")?;
    let mut c = quiet(program);
    c.arg("--git-dir").arg(dir(ctx)).args(args).env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never").env("GIT_INDEX_FILE", ctx.lib.join("backup.git").join("skill-hunter.index"));
    if let Some(t) = token {
        // Through the environment, so the sign-in never shows up in a list of running programs or in a file.
        let basic = base64::engine::general_purpose::STANDARD.encode(format!("x-access-token:{t}"));
        c.env("GIT_CONFIG_COUNT", "2").env("GIT_CONFIG_KEY_0", "http.https://github.com/.extraheader").env("GIT_CONFIG_VALUE_0", format!("Authorization: Basic {basic}"))
            .env("GIT_CONFIG_KEY_1", "credential.helper").env("GIT_CONFIG_VALUE_1", "");
    }
    run(c, input, Duration::from_secs(minutes * 60))
}
fn git(ctx: &Ctx, args: &[&str], input: Option<&[u8]>) -> Res<Vec<u8>> { git_with(ctx, None, args, input, 10) }
fn line(b: Vec<u8>) -> String { String::from_utf8_lossy(&b).trim().to_string() }

fn prepare(ctx: &Ctx) -> Res<()> {
    if dir(ctx).join("HEAD").is_file() { return Ok(()); }
    let program = which("git").ok_or("Backup needs Git, a free program that is not on this PC. Install it from git-scm.com, then try again")?;
    let mut c = quiet(program);
    c.args(["init", "-q", "--bare", "-b", "main"]).arg(dir(ctx));
    run(c, None, Duration::from_secs(30))?;
    for (k, v) in [("core.autocrlf", "false"), ("core.longpaths", "true"), ("gc.auto", "0"), ("http.postBuffer", "157286400")] { git(ctx, &["config", k, v], None)?; }
    Ok(())
}

/// The GitHub sign-in this PC already has. With `ask_user`, Git's own sign-in window opens when there is none.
fn token(ctx: &Ctx, ask_user: bool) -> Res<String> {
    if let Some(t) = &ctx.github_token { return Ok(t.clone()); }
    if let Some(program) = which("git") {
        let mut c = quiet(program);
        c.args(["credential", "fill"]).env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", if ask_user { "auto" } else { "never" }).env("GIT_ASKPASS", "").env("SSH_ASKPASS", "");
        if let Ok(out) = run(c, Some(b"protocol=https\nhost=github.com\n\n"), Duration::from_secs(if ask_user { 300 } else { 25 })) {
            if let Some(p) = String::from_utf8_lossy(&out).lines().find_map(|l| l.strip_prefix("password=").map(String::from)) { return Ok(p); }
        }
    }
    if let Some(gh) = which("gh") {
        let mut c = quiet(gh);
        c.args(["auth", "token", "--hostname", "github.com"]);
        if let Ok(out) = run(c, None, Duration::from_secs(15)) { let t = line(out); if !t.is_empty() { return Ok(t); } }
    }
    Err(if which("git").is_none() { "Backup needs Git, a free program that is not on this PC. Install it from git-scm.com, then try again".into() } else { "No GitHub sign-in was found. Press Connect GitHub to sign in".into() })
}

fn api(ctx: &Ctx, token: &str, method: &str, path: &str, body: Option<Value>) -> Res<(u16, Value)> {
    let (s, b) = ask(method, &format!("{}{path}", ctx.github_api), Some(token), body.as_ref())?;
    if s == 401 { return Err("Your GitHub sign-in has ended. Press Connect GitHub to sign in again".into()); }
    Ok((s, serde_json::from_slice(&b).unwrap_or(Value::Null)))
}

/// Step one of connecting: whose account is it, and is there a backup already?
pub fn who(ctx: &Ctx, repo: &str) -> Res<Value> {
    let repo = if repo.is_empty() { REPO } else { repo };
    if !repo.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) { return Err("A repository name can only have letters, numbers, dots and dashes".into()); }
    let t = token(ctx, true)?;
    let (_, me) = api(ctx, &t, "GET", "/user", None)?;
    let login = text(&me, "login");
    if login.is_empty() { return Err("GitHub did not say whose account this is. Try again".into()); }
    let (s, r) = api(ctx, &t, "GET", &format!("/repos/{login}/{repo}"), None)?;
    let mut backup = false;
    if s == 200 { let (f, _) = api(ctx, &t, "GET", &format!("/repos/{login}/{repo}/contents/library.json"), None)?; backup = f == 200; }
    Ok(json!({"login": login, "repo": repo, "exists": s == 200, "private": r["private"], "empty": r["size"] == 0, "backup": backup}))
}

/// Step two, after the user confirmed the account: makes the private repository when it is not there yet.
pub fn connect(ctx: &Ctx, login: &str, repo: &str) -> Res<Value> {
    let found = who(ctx, repo)?;
    if text(&found, "login") != login { return Err(format!("GitHub is now signed in as {}. Check the account and try again", text(&found, "login"))); }
    let t = token(ctx, false)?;
    let full = format!("{login}/{}", text(&found, "repo"));
    if found["exists"] == true {
        if found["private"] != true { return Err(format!("{full} is public. Choose another name, or make it private on GitHub first")); }
        if found["backup"] != true && found["empty"] != true { return Err(format!("{full} is used for something else. Choose another name")); }
    } else {
        let (s, r) = api(ctx, &t, "POST", "/user/repos", Some(json!({"name": found["repo"], "private": true, "description": "My AI skills, backed up by Skill Hunter", "has_issues": false, "has_wiki": false, "has_projects": false})))?;
        if s != 201 { return Err(format!("GitHub did not make the repository: {}", if text(&r, "message").is_empty() { "no reason given" } else { text(&r, "message") })); }
        if r["private"] != true { return Err("GitHub made the repository public, so nothing was uploaded".into()); }
    }
    prepare(ctx)?;
    let c = config(ctx);
    let fresh = text(&c, "repo") != full;
    if fresh { let _ = git(ctx, &["update-ref", "-d", "refs/heads/main"], None); }
    // A backup from another PC is waiting: the user decides first whether to restore it.
    set(ctx, json!({"on": true, "user": login, "repo": full, "error": "", "waiting": fresh && found["backup"] == true, "last": if fresh { Value::Null } else { c["last"].clone() }}))
}

pub fn switch(ctx: &Ctx, on: bool) -> Res<Value> { set(ctx, json!({"on": on, "error": ""})) }
pub fn go_on(ctx: &Ctx) -> Res<Value> { set(ctx, json!({"waiting": false})) }
/// Only forgets the connection on this PC. The repository on GitHub stays.
pub fn forget(ctx: &Ctx) -> Res<Value> { set(ctx, json!({"on": false, "repo": "", "user": "", "waiting": false, "error": "", "last": null})) }

fn address(ctx: &Ctx) -> String { format!("{}/{}.git", ctx.github_web, text(&config(ctx), "repo")) }

/// Fetches what is on GitHub now. Gives nothing when the repository is still empty.
fn fetch(ctx: &Ctx, token: &str) -> Res<Option<String>> {
    prepare(ctx)?;
    let url = address(ctx);
    let there = line(git_with(ctx, Some(token), &["ls-remote", &url, "refs/heads/main"], None, 2).map_err(|e| offline(&e))?);
    let Some(sha) = there.split_whitespace().next().filter(|s| s.len() >= 40).map(String::from) else { return Ok(None) };
    if git(ctx, &["cat-file", "-e", &format!("{sha}^{{commit}}")], None).is_err() || line(git(ctx, &["rev-parse", "--is-shallow-repository"], None).unwrap_or_default()) == "true" {
        git_with(ctx, Some(token), &["fetch", "-q", "--no-tags", &url, "refs/heads/main"], None, 60).map_err(|e| offline(&e))?;
    }
    git(ctx, &["update-ref", "refs/heads/main", &sha], None)?;
    Ok(Some(sha))
}

fn offline(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("could not resolve") || l.contains("failed to connect") || l.contains("timed out") { "No internet right now. The backup waits and tries again by itself".into() }
    else if l.contains("authentication") || l.contains("403") || l.contains("401") { "GitHub refused the sign-in. Press Connect GitHub to sign in again".into() }
    else if l.contains("not found") { "The backup repository is not on GitHub any more. Connect GitHub again to make a new one".into() }
    else { format!("GitHub did not accept the upload: {e}") }
}

fn is_private(ctx: &Ctx, token: &str) -> Res<()> {
    let repo = text(&config(ctx), "repo").to_string();
    let (s, r) = api(ctx, token, "GET", &format!("/repos/{repo}"), None)?;
    if s == 404 { return Err("The backup repository is not on GitHub any more. Connect GitHub again to make a new one".into()); }
    if s != 200 { return Err(format!("GitHub answered with an error ({s}). The backup tries again later")); }
    if r["private"] != true { return Err(format!("{repo} is public now, so nothing is uploaded. Make it private again on GitHub")); }
    Ok(())
}

type Tree = BTreeMap<String, (String, String)>; // path -> (mode, blob)

fn tree(ctx: &Ctx, commit: &str) -> Res<Tree> {
    let out = git(ctx, &["ls-tree", "-r", "-z", commit], None)?;
    Ok(out.split(|b| *b == 0).filter_map(|l| {
        let l = String::from_utf8_lossy(l);
        let (meta, path) = l.split_once('\t')?;
        let mut m = meta.split(' ');
        let mode = m.next()?.to_string();
        Some((path.to_string(), (mode, m.nth(1)?.to_string())))
    }).collect())
}

fn blobs(ctx: &Ctx, ids: &[String]) -> Res<Vec<Vec<u8>>> {
    let out = git(ctx, &["cat-file", "--batch"], Some(format!("{}\n", ids.join("\n")).as_bytes()))?;
    let (mut at, mut res) = (0, vec![]);
    for _ in ids {
        let end = at + out[at..].iter().position(|b| *b == b'\n').ok_or("The backup could not be read")?;
        let head = String::from_utf8_lossy(&out[at..end]).into_owned();
        let size: usize = head.rsplit(' ').next().and_then(|n| n.parse().ok()).ok_or("A file is missing from the backup")?;
        res.push(out.get(end + 1..end + 1 + size).ok_or("The backup could not be read")?.to_vec());
        at = end + 2 + size;
    }
    Ok(res)
}

static BUSY: Mutex<()> = Mutex::new(());

/// Uploads what changed. Safe to call often: when nothing changed, nothing is sent.
pub fn back_up(ctx: &Ctx) -> Res<Value> {
    let _one = BUSY.try_lock().map_err(|_| "A backup is already running")?;
    let c = config(ctx);
    if text(&c, "repo").is_empty() { return Err("Connect GitHub first".into()); }
    if c["waiting"] == true { return Err("There is already a backup on GitHub. Restore it first, or choose to add this PC to it".into()); }
    match upload(ctx) {
        Ok(v) => { set(ctx, json!({"error": "", "last": v}))?; Ok(v) }
        Err(e) => { let _ = set(ctx, json!({"error": e})); Err(e) }
    }
}

struct Upload { path: String, file: PathBuf, key: String }

fn upload(ctx: &Ctx) -> Res<Value> {
    let t = token(ctx, false)?;
    is_private(ctx, &t)?;
    for attempt in 0..3 {
        let head = fetch(ctx, &t)?;
        let mut files = match &head { Some(h) => tree(ctx, h)?, None => Tree::new() };
        let before = files.clone();
        let (skipped, skills) = gather(ctx, &mut files, head.as_deref())?;
        let info = |commit: &str, sent: usize| json!({"at": now(), "commit": commit, "skills": skills, "skipped": skipped, "sent": sent});
        if files == before && let Some(h) = &head { return Ok(info(h, 0)); }
        let _ = std::fs::remove_file(dir(ctx).join("skill-hunter.index"));
        let mut list = vec![];
        for (p, (mode, sha)) in &files { list.extend_from_slice(format!("{mode} {sha}\t{p}").as_bytes()); list.push(0); }
        git(ctx, &["update-index", "-z", "--index-info"], Some(&list))?;
        let tree_id = line(git(ctx, &["write-tree"], None)?);
        let changed: BTreeSet<&str> = files.iter().filter(|(p, v)| before.get(*p) != Some(v)).filter_map(|(p, _)| p.strip_prefix("skills/")?.split('/').next()).collect();
        let say = match changed.len() { 0 => "Update cards and remarks".to_string(), 1 => format!("Back up {}", changed.first().unwrap()), n => format!("Back up {n} skills") };
        let user = text(&config(ctx), "user").to_string();
        let (name, mail) = (format!("user.name={user}"), format!("user.email={user}@users.noreply.github.com"));
        let mut args = vec!["-c", &name, "-c", &mail, "commit-tree", &tree_id, "-m", &say];
        if let Some(h) = &head { args.extend(["-p", h]); }
        let commit = line(git(ctx, &args, None)?);
        match git_with(ctx, Some(&t), &["push", "-q", &address(ctx), &format!("{commit}:refs/heads/main")], None, 120) {
            Ok(_) => { git(ctx, &["update-ref", "refs/heads/main", &commit], None)?; return Ok(info(&commit, files.iter().filter(|(p, v)| before.get(*p) != Some(v)).count())); }
            Err(e) if attempt < 2 && (e.contains("fetch first") || e.contains("non-fast-forward") || e.contains("rejected")) => continue, // another PC was faster
            Err(e) => return Err(offline(&e)),
        }
    }
    Err("Another PC keeps uploading at the same time. The backup tries again later".into())
}

/// Puts everything that belongs in the backup into `files`. Skills that are gone from this PC stay in it.
fn gather(ctx: &Ctx, files: &mut Tree, head: Option<&str>) -> Res<(Vec<Value>, usize)> {
    let lib = Library::open(ctx)?;
    let (skills, state, cats) = (lib.skills.clone(), lib.state.clone(), lib.list_categories());
    let homes: BTreeMap<String, String> = skills.iter().map(|s| (text(s, "id").to_string(), lib.home(s))).collect();
    drop(lib);
    let cache_file = ctx.lib.join("backup-cache.json");
    let cache = read_json(&cache_file, json!({}));
    let mut keep = Map::new();
    let (mut skipped, mut todo): (Vec<Value>, Vec<Upload>) = Default::default();
    let mut add = |files: &mut Tree, path: String, file: PathBuf, meta: &std::fs::Metadata| {
        if path.chars().any(char::is_control) || private_name(&path) { skipped.push(json!({"file": path, "why": "It normally holds passwords"})); return }
        if meta.len() > TOO_BIG { skipped.push(json!({"file": path, "why": format!("{} MB, and GitHub's limit is 100 MB", meta.len() / 1_000_000)})); return }
        let when = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
        let key = format!("{when}-{}", meta.len());
        match cache[&path].as_array() {
            Some(c) if c[0] == key.as_str() => match c[1].as_str() {
                Some(sha) => { files.insert(path.clone(), ("100644".into(), sha.into())); keep.insert(path, cache_row(&key, Some(sha))); }
                None => { skipped.push(json!({"file": path, "why": c[2]})); keep.insert(path, Value::Array(c.clone())); }
            },
            _ => todo.push(Upload { path, file, key }),
        }
    };
    let mut count = 0;
    for s in skills.iter().filter(|s| s["missing"] != true) {
        let id = text(s, "id");
        if !safe_name(id) { continue }
        count += 1;
        let front = format!("skills/{id}/");
        files.retain(|p, _| !p.starts_with(&front));
        for (f, m) in files_in(Path::new(text(s, "path"))) { add(files, format!("{front}{f}"), Path::new(text(s, "path")).join(&f), &m); }
    }
    for (folder, name) in [("cards", "cards"), ("media", "demos")] {
        for (f, m) in files_in(&ctx.lib.join(folder)) { if !f.ends_with(".tmp") && !f.contains(".part.") { add(files, format!("{name}/{f}"), ctx.lib.join(folder).join(&f), &m); } }
    }
    // Look for keys, then hand the clean files to git. The object store of an old cache may be gone, so check that too.
    let mut clean = vec![];
    for u in todo {
        let Ok(data) = std::fs::read(&u.file) else { skipped.push(json!({"file": u.path, "why": "Another program is using it"})); continue };
        if let Some(what) = holds_key(&data) {
            let why = format!("It looks like it holds {what}");
            skipped.push(json!({"file": u.path, "why": why}));
            keep.insert(u.path, json!([u.key, null, why]));
        } else { clean.push(u); }
    }
    if !clean.is_empty() {
        let paths: String = clean.iter().map(|u| format!("{}\n", u.file.display())).collect();
        let ids = git(ctx, &["hash-object", "-w", "--no-filters", "--stdin-paths"], Some(paths.as_bytes()))?;
        let ids: Vec<String> = String::from_utf8_lossy(&ids).lines().map(String::from).collect();
        if ids.len() != clean.len() { return Err("Some files changed during the backup. It tries again in a moment".into()); }
        for (u, sha) in clean.into_iter().zip(ids) { keep.insert(u.path.clone(), cache_row(&u.key, Some(&sha))); files.insert(u.path, ("100644".into(), sha)); }
    }
    write_json(&cache_file, &Value::Object(keep))?;
    // Remarks and cards of skills that only the backup still knows are kept.
    let mut all = head.and_then(|h| git(ctx, &["show", &format!("{h}:library.json")], None).ok()).and_then(|b| parse(&b).ok()).unwrap_or(json!({}));
    let known = read_json(&ctx.lib.join("known.json"), json!({}));
    all["made_with"] = json!("Skill Hunter");
    merge(&mut all, "known", &known);
    for k in ["notes", "cat"] { merge(&mut all, k, state.get(k).unwrap_or(&Value::Null)); }
    for k in ["fav", "cats", "packs", "later", "recipes", "theme"] { if let Some(v) = state.get(k) { all[k] = v.clone(); } }
    all["gallery"] = read_json(&ctx.lib.join("gallery.json"), json!({}));
    let here: HashSet<&str> = skills.iter().filter(|s| s["missing"] != true).map(|s| text(s, "id")).collect();
    let mut readme = String::from("# My AI skills\n\nBacked up by [Skill Hunter](https://github.com/PrakalTech/skill-hunter). To bring them back, install Skill Hunter, connect this GitHub account and press Restore.\n\n| Skill | What it makes | Kept in |\n| --- | --- | --- |\n");
    let names: BTreeSet<String> = files.keys().filter_map(|p| p.strip_prefix("skills/")?.split('/').next().map(String::from)).collect();
    for n in &names {
        let s = skills.iter().find(|s| text(s, "id") == n);
        let what = s.map(|s| text(s, "what")).unwrap_or(text(&all["known"][n], "what")).replace('|', "\\|").replace(['\n', '<'], " ");
        let place = if here.contains(n.as_str()) { homes.get(n).cloned().unwrap_or_default() } else { "Removed from the PC, kept here".into() };
        readme.push_str(&format!("| [{n}](skills/{}) | {what} | {} |\n", crate::online::encode(n), place.replace('|', "\\|")));
    }
    let _ = cats;
    for (path, data) in [("library.json", crate::store::pretty(&all)), ("README.md", readme.into_bytes())] {
        let sha = line(git(ctx, &["hash-object", "-w", "--no-filters", "--stdin"], Some(&data))?);
        files.insert(path.into(), ("100644".into(), sha));
    }
    Ok((skipped, count))
}

fn cache_row(key: &str, sha: Option<&str>) -> Value { json!([key, sha]) }
fn merge(all: &mut Value, key: &str, new: &Value) {
    if !all[key].is_object() { all[key] = json!({}); }
    if let (Some(a), Some(n)) = (all[key].as_object_mut(), new.as_object()) { for (k, v) in n { a.insert(k.clone(), v.clone()); } }
}

// ---------- bringing things back ----------
fn library_of(ctx: &Ctx, commit: &str) -> Value { git(ctx, &["show", &format!("{commit}:library.json")], None).ok().and_then(|b| parse(&b).ok()).unwrap_or(json!({})) }

/// The list of files with their sizes, and the library file, asked from GitHub without downloading the skills.
fn listing(ctx: &Ctx, t: &str) -> Res<(BTreeMap<String, u64>, Value)> {
    let repo = text(&config(ctx), "repo").to_string();
    let (s, r) = api(ctx, t, "GET", &format!("/repos/{repo}/git/trees/main?recursive=1"), None)?;
    if s == 404 || s == 409 { return Err("The backup is still empty".into()); }
    if s != 200 { return Err(format!("GitHub answered with an error ({s}). Try again in a moment")); }
    if r["truncated"] == true { // too many files for one answer: read a full copy instead
        let head = fetch(ctx, t)?.ok_or("The backup is still empty")?;
        return Ok((tree(ctx, &head)?.into_keys().map(|p| (p, 0)).collect(), library_of(ctx, &head)));
    }
    let rows: Vec<&Value> = r["tree"].as_array().into_iter().flatten().filter(|x| x["type"] == "blob").collect();
    let saved = match rows.iter().find(|x| x["path"] == "library.json") {
        Some(x) => {
            let (_, b) = api(ctx, t, "GET", &format!("/repos/{repo}/git/blobs/{}", text(x, "sha")), None)?;
            let data: String = text(&b, "content").split_whitespace().collect();
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data).ok().and_then(|d| parse(&d).ok()).ok_or("The backup could not be read")?
        }
        None => json!({}),
    };
    Ok((rows.iter().map(|x| (text(x, "path").to_string(), x["size"].as_u64().unwrap_or(0))).collect(), saved))
}

/// Everything in the backup, and what this PC has already.
pub fn contents(ctx: &Ctx) -> Res<Value> {
    let (files, saved) = listing(ctx, &token(ctx, false)?)?;
    let names: BTreeSet<&str> = files.keys().filter_map(|p| p.strip_prefix("skills/")?.split('/').next()).collect();
    let lib = Library::open(ctx)?;
    let rows: Vec<Value> = names.iter().map(|n| json!({"id": n, "what": saved["known"][*n]["what"], "remark": saved["notes"][*n], "have": lib.skills.iter().any(|s| text(s, "id") == *n && s["missing"] != true)})).collect();
    // The first restore on a PC downloads the whole backup; after that only what is new.
    let here = git(ctx, &["rev-parse", "-q", "--verify", "refs/heads/main"], None).is_ok();
    Ok(json!({"skills": rows, "size": if here { 0 } else { files.values().sum::<u64>() }, "remarks": saved["notes"].as_object().map(Map::len).unwrap_or(0), "categories": saved["cats"].as_array().map(Vec::len).unwrap_or(0)}))
}

fn write_skill(ctx: &Ctx, files: &Tree, id: &str, to: &Path) -> Res<()> {
    let front = format!("skills/{id}/");
    let mut mine: Vec<(&str, String)> = files.iter().filter_map(|(p, (_, sha))| Some((p.strip_prefix(&front)?, sha.clone()))).filter(|(f, _)| !f.split('/').any(|x| x == ".." || x == ".git" || x.contains(':'))).collect();
    if mine.is_empty() { return Err(format!("{id} is not in the backup")); }
    mine.sort_by_key(|(f, _)| *f == "SKILL.md");
    for part in mine.chunks(200) {
        let ids: Vec<String> = part.iter().map(|x| x.1.clone()).collect();
        for ((f, _), data) in part.iter().zip(blobs(ctx, &ids)?) { write_file(&to.join(f), &data)?; }
    }
    Ok(())
}

/// Puts the picked skills back. Skills that are on this PC already are left alone. With `cards`, remarks, categories, packs and demos come back too.
pub fn restore(ctx: &Ctx, picks: &[String], cards: bool) -> Res<Value> {
    let _one = BUSY.lock().map_err(|_| "Close Skill Hunter and start it again")?;
    let head = fetch(ctx, &token(ctx, false)?)?.ok_or("The backup is still empty")?;
    let (files, saved) = (tree(ctx, &head)?, library_of(ctx, &head));
    let (mut back, mut kept) = (vec![], vec![]);
    if cards {
        let _held = lock(ctx)?;
        let wanted: Vec<(PathBuf, String)> = files.iter().filter_map(|(p, (_, sha))| {
            let (folder, f) = p.split_once('/')?;
            let to = match folder { "cards" => "cards", "demos" => "media", _ => return None };
            Some((ctx.lib.join(to).join(Some(f).filter(|f| safe_name(f))?), sha.clone()))
        }).filter(|(f, _)| !f.exists()).collect();
        for part in wanted.chunks(50) {
            let ids: Vec<String> = part.iter().map(|x| x.1.clone()).collect();
            for ((f, _), data) in part.iter().zip(blobs(ctx, &ids)?) { write_file(f, &data)?; }
        }
        let mut known = saved["known"].clone();
        if !known.is_object() { known = json!({}); }
        let (known_file, gallery) = (ctx.lib.join("known.json"), ctx.lib.join("gallery.json"));
        if let (Some(k), Value::Object(mine)) = (known.as_object_mut(), read_json(&known_file, json!({}))) { k.extend(mine); }
        write_json(&known_file, &known)?;
        if !gallery.exists() && saved["gallery"].as_object().is_some_and(|g| !g.is_empty()) { write_json(&gallery, &saved["gallery"])?; }
        let mut state = read_state(ctx)?;
        for k in ["notes", "cat"] {
            let mut v = json!({k: saved[k]});
            merge(&mut v, k, state.get(k).unwrap_or(&Value::Null));
            state.insert(k.into(), v[k].clone());
        }
        for k in ["cats", "packs", "later", "recipes"] {
            let mut list = saved[k].as_array().cloned().unwrap_or_default();
            for mine in state.get(k).and_then(Value::as_array).into_iter().flatten() { if !list.iter().any(|x| x["id"] == mine["id"]) { list.push(mine.clone()); } }
            if !list.is_empty() { state.insert(k.into(), json!(list)); }
        }
        let mut fav = saved["fav"].as_array().cloned().unwrap_or_default();
        for f in state.get("fav").and_then(Value::as_array).into_iter().flatten() { if !fav.contains(f) { fav.push(f.clone()); } }
        state.insert("fav".into(), json!(fav));
        write_state(ctx, &mut state)?;
    }
    for id in picks {
        if !safe_name(id) { continue }
        let to = ctx.skills_dir().join(id);
        let have = Library::open(ctx)?.skills.iter().any(|s| text(s, "id") == id && s["missing"] != true);
        if have || to.join("SKILL.md").exists() { kept.push(id); continue }
        write_skill(ctx, &files, id, &to)?;
        back.push(id);
    }
    set(ctx, json!({"waiting": false}))?;
    Library::open(ctx)?.save(format!("{} brought back from GitHub", if back.len() == 1 { back[0].clone() } else { format!("{} skills", back.len()) }))?;
    Ok(json!({"back": back, "kept": kept}))
}

/// Older versions of one skill in the backup, newest first.
pub fn versions(ctx: &Ctx, id: &str) -> Vec<Value> {
    if !safe_name(id) || !dir(ctx).join("HEAD").is_file() { return vec![]; }
    let out = git(ctx, &["log", "-n", "20", "--format=%H %ct", "refs/heads/main", "--", &format!("skills/{id}")], None).unwrap_or_default();
    String::from_utf8_lossy(&out).lines().filter_map(|l| l.split_once(' ')).map(|(h, t)| json!({"commit": h, "at": t.parse::<u64>().unwrap_or(0)})).collect()
}

/// Fetches one old version into the waiting area, so it goes through the same careful replace as an update.
pub fn old_version(ctx: &Ctx, id: &str, commit: &str) -> Res<Value> {
    if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) || !safe_name(id) { return Err("That version is not in the backup".into()); }
    let hold = ctx.lib.join(".staging").join(format!("version-{}", stamp())).join(id);
    write_skill(ctx, &tree(ctx, commit)?, id, &hold)?;
    let v = crate::install::inspect(ctx, &hold.to_string_lossy());
    let _ = std::fs::remove_dir_all(hold.parent().unwrap());
    v
}

/// Runs for as long as the app does: when something changed and then stayed still for a while, it is uploaded.
pub fn watch(ctx: Ctx) {
    let (mut sent, mut seen, mut calm, mut pause) = (String::new(), String::new(), 0, 0u64);
    loop {
        std::thread::sleep(Duration::from_secs(10));
        let c = config(&ctx);
        if c["on"] != true || c["waiting"] == true || text(&c, "repo").is_empty() || now() < pause { continue }
        let mark = format!("{}{}", crate::scan::version_without_backup(&ctx), read_json(&ctx.lib.join("state.json"), json!({}))["rev"]);
        if mark == sent { continue }
        if mark != seen { seen = mark; calm = 0; continue }
        calm += 1;
        if calm < 3 { continue }
        match back_up(&ctx) { Ok(_) => sent = seen.clone(), Err(_) => pause = now() + 600 }
    }
}

pub fn is_link(ctx: &Ctx, s: &str) -> bool { matches!(source(ctx, s), Ok(Source::GitHub { .. })) }
