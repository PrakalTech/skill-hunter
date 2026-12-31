//! What is inside a skill, what is wrong in the library, and how often each skill was used.
use crate::library::Library;
use crate::scan::{REST, frontmatter, short};
use crate::store::{read_json, text, write_json};
use crate::{Ctx, Res, files_in, which};
use regex::{Regex, bytes};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;
use std::sync::LazyLock;

const SCRIPTS: [&str; 17] = ["py", "js", "mjs", "cjs", "ts", "tsx", "jsx", "sh", "bash", "ps1", "bat", "cmd", "rb", "pl", "php", "lua", "vbs"];
const BINARIES: [&str; 8] = ["exe", "dll", "so", "dylib", "msi", "jar", "scr", "com"];
/// Name shown, command to look for, and the words that show a skill uses it.
const PROGRAMS: [(&str, &str, &str); 9] = [
    ("Python", "python", r"(?m)(^|[\s`$(;|&])(python3?|pip3?|uvx?) [\w./-]"), ("Node.js", "node", r"(?m)(^|[\s`$(;|&])(node|npx|npm|pnpm|bunx?) [\w@./-]"), ("ffmpeg", "ffmpeg", r"\b(ffmpeg|ffprobe)\b"),
    ("Blender", "blender", r"(?m)(^|[\s`$(;|&])blender (-b|--background|-P|--python)"), ("Docker", "docker", r"\bdocker (run|compose|build)\b"), ("Git", "git", r"\bgit (clone|pull|commit|push|diff)\b"),
    ("yt-dlp", "yt-dlp", r"\byt-dlp\b"), ("GitHub CLI", "gh", r"(?m)(^|[\s`$(;|&])gh (repo|api|pr|auth|issue|release) "), ("Deno", "deno", r"\bdeno (run|task)\b"),
];
const WATCH: [(&str, &str); 6] = [
    ("Downloads something and runs it straight away", r"(?i)(curl|wget|iwr|invoke-webrequest|irm|invoke-restmethod)[^\n|]*\|\s*(sudo\s+)?((ba|z)?sh\b|python|iex|invoke-expression)|iex\s*\(.{0,60}(downloadstring|irm|iwr)"),
    ("Runs hidden, encoded text", r"(?i)(exec|eval)\s*\(.{0,60}(b64decode|atob|fromhex|unescape)|-enc(odedcommand)?\s+[A-Za-z0-9+/=]{40}"),
    ("Mentions places where passwords or keys are kept", r"(?i)\.ssh[/\\]|id_rsa|\.aws[/\\]credentials|\.claude\.json|\.codex[/\\]auth|login data|\.git-credentials|wallet\.dat"),
    ("Can delete whole folders in your home", r#"(?i)rm\s+-[rf]{2,}\s+["']?(~|\$home|/(\s|$))|remove-item[^\n]*-recurse[^\n]*(\$home|userprofile)|rmtree\([^\n]{0,30}home"#),
    ("Sets itself to start with the PC", r"(?i)schtasks\s+/create|currentversion\\+run|register-scheduledtask|crontab\s+-"),
    ("Asks for administrator rights", r"(?i)-verb\s+runas|\bsudo\s+(rm|sh|bash|chmod|install)"),
];
static PROGRAM_RE: LazyLock<Vec<Regex>> = LazyLock::new(|| PROGRAMS.iter().map(|p| Regex::new(p.2).unwrap()).collect());
static WATCH_RE: LazyLock<Vec<Regex>> = LazyLock::new(|| WATCH.iter().map(|p| Regex::new(p.1).unwrap()).collect());
/// Words in a skill's instructions that mean another AI tool does that step differently.
const DIFFERS: [(&str, &str); 4] = [
    ("Asks with Claude's own question box. Other tools ask in the chat instead.", r"AskUserQuestion"),
    ("One step can use a helper agent. A tool without helpers does that step itself.", r"(?i)\bsub-?agents?\b|\b(Task|Agent) tool\b"),
    ("Needs another connector added to the tool you use.", r"\bmcp__\w+"),
    ("Runs scripts from the Claude folder, so keep the skill there.", r"\.claude[/\\]skills[/\\][\w-]+[/\\]\S+\.(py|js|mjs|sh|ps1)"),
];
static DIFFERS_RE: LazyLock<Vec<Regex>> = LazyLock::new(|| DIFFERS.iter().map(|p| Regex::new(p.1).unwrap()).collect());
static HOST_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://([a-zA-Z0-9][a-zA-Z0-9.-]*\.[a-zA-Z]{2,})").unwrap());
const FREE: &str = r"(?i)\b(mit|apache|bsd|isc|unlicense|cc0|cc[- ]by|mozilla public|mpl|gpl|lgpl|agpl|zlib|wtfpl)\b";
static FREE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(FREE).unwrap());

fn ext(f: &str) -> String { f.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|x| x.1.to_lowercase()).unwrap_or_default() }

/// Reads a skill's folder and reports it. Nothing in it runs.
pub fn look(dir: &Path) -> Value {
    let files = files_in(dir);
    let main = std::fs::read(dir.join("SKILL.md")).or_else(|_| std::fs::read(dir.join(REST))).unwrap_or_default();
    let main = String::from_utf8_lossy(&main).into_owned();
    let mut head = frontmatter(&main);
    let about = head.remove("description").unwrap_or_default();
    let (mut size, mut scripts, mut binaries) = (0, vec![], vec![]);
    let mut by_type: BTreeSet<usize> = BTreeSet::new();
    let (mut hosts, mut programs, mut care): (BTreeSet<String>, BTreeSet<usize>, Vec<Value>) = Default::default();
    let mut scan = |file: &str, body: &str, script: bool| {
        for (n, re) in PROGRAM_RE.iter().enumerate() { if re.is_match(body) { programs.insert(n); } }
        for (n, re) in WATCH_RE.iter().enumerate() {
            if let Some(m) = re.find(body) && care.len() < 20 { care.push(json!({"what": WATCH[n].0, "file": file, "line": body[..m.start()].matches('\n').count() + 1})); }
        }
        if script { for c in HOST_RE.captures_iter(body) { let h = c[1].to_lowercase(); if !["www.w3.org", "example.com", "schemas.microsoft.com"].contains(&h.as_str()) && !h.starts_with("127.") { hosts.insert(h); } } }
    };
    scan("SKILL.md", &main, false);
    for (f, m) in &files {
        size += m.len();
        let e = ext(f);
        if BINARIES.contains(&e.as_str()) { binaries.push(f); }
        if !SCRIPTS.contains(&e.as_str()) { continue }
        scripts.push(f);
        if m.len() < 1_500_000 && let Ok(b) = std::fs::read(dir.join(f)) { scan(f, &String::from_utf8_lossy(&b), true); }
        match e.as_str() { "py" => { by_type.insert(0); } "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" if f.starts_with("scripts/") || f.starts_with("bin/") => { by_type.insert(1); } _ => {} }
    }
    programs.extend(by_type);
    for b in binaries.iter().take(5) { care.push(json!({"what": "Contains a ready-made program that cannot be read", "file": b, "line": 0})); }
    let licence = files.iter().find(|(f, _)| { let l = f.to_lowercase(); !l.contains('/') && (l.starts_with("license") || l.starts_with("licence") || l.starts_with("copying")) })
        .and_then(|(f, _)| std::fs::read(dir.join(f)).ok()).map(|b| String::from_utf8_lossy(&b).chars().take(600).collect::<String>()).or_else(|| head.remove("license")).unwrap_or_default();
    let name = FREE_RE.find(&licence).map(|m| m.as_str().to_uppercase()).unwrap_or_default();
    let damaged = if main.is_empty() { "SKILL.md is empty or cannot be read" } else if !main.trim_start_matches('\u{feff}').starts_with("---") { "SKILL.md has no header, so AI tools may not load it" } else if about.is_empty() { "SKILL.md has no description, so AI tools do not know when to use it" } else { "" };
    json!({"what": short(&about), "about": about, "files": files.len(), "size": size, "scripts": scripts, "hosts": hosts, "care": care,
        "programs": programs.iter().map(|n| json!({"name": PROGRAMS[*n].0, "here": has(PROGRAMS[*n].1)})).collect::<Vec<_>>(),
        "licence": if !name.is_empty() { name } else if licence.is_empty() { String::new() } else { "Own terms".into() }, "free": FREE_RE.is_match(&licence), "damaged": damaged,
        "differs": DIFFERS_RE.iter().zip(DIFFERS).filter(|(re, _)| re.is_match(&main)).map(|(_, d)| d.0).collect::<Vec<_>>()})
}

fn has(program: &str) -> bool {
    if program == "python" { return which("python").or_else(|| which("python3")).or_else(|| which("py")).or_else(|| which("uv")).is_some(); }
    if program == "blender" && which("blender").is_none() { return std::fs::read_dir(r"C:\Program Files\Blender Foundation").is_ok(); }
    which(program).is_some()
}

/// Every problem in the library, grouped, with the skills it is about.
pub fn health(ctx: &Ctx) -> Res<Value> {
    let lib = Library::open(ctx)?;
    let skills = lib.skills.clone();
    let quiet: HashSet<String> = lib.state["notes"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
    drop(lib);
    let here: Vec<&Value> = skills.iter().filter(|s| s["missing"] != true).collect();
    let looks: Vec<Value> = std::thread::scope(|s| {
        let n = here.len().div_ceil(4).max(1);
        let jobs: Vec<_> = here.chunks(n).map(|c| s.spawn(move || c.iter().map(|x| look(Path::new(text(x, "path")))).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    let ids = |f: &dyn Fn(&Value) -> bool| here.iter().filter(|s| f(s)).map(|s| s["id"].clone()).collect::<Vec<_>>();
    let (mut absent, mut damaged, mut sizes, mut differs): (BTreeMap<String, Vec<&str>>, Vec<Value>, Vec<Value>, Vec<Value>) = Default::default();
    for (s, l) in here.iter().zip(&looks) {
        for p in l["programs"].as_array().into_iter().flatten().filter(|p| p["here"] == false) { absent.entry(text(p, "name").into()).or_default().push(text(s, "id")); }
        if !text(l, "damaged").is_empty() { damaged.push(json!({"id": s["id"], "why": l["damaged"]})); }
        if l["differs"].as_array().is_some_and(|d| !d.is_empty()) { differs.push(json!({"id": s["id"], "how": l["differs"]})); }
        sizes.push(json!({"id": s["id"], "size": l["size"], "scripts": l["scripts"].as_array().map(Vec::len), "care": l["care"].as_array().map(Vec::len)}));
    }
    sizes.sort_by_key(|x| std::cmp::Reverse(x["size"].as_u64()));
    Ok(json!({"skills": here.len(), "missing": skills.iter().filter(|s| s["missing"] == true).map(|s| s["id"].clone()).collect::<Vec<_>>(), "damaged": damaged, "absent": absent,
        "no_source": ids(&|s| text(s, "source").is_empty()), "no_demo": ids(&|s| s["clip"].is_null()), "no_description": ids(&|s| s["described"] != true), "no_remark": ids(&|s| !quiet.contains(text(s, "id"))), "sizes": sizes, "differs": differs}))
}

static USED_RE: LazyLock<bytes::Regex> = LazyLock::new(|| bytes::Regex::new(r#""id":"(toolu_\w+)","name":"Skill","input":\{"skill":"([^"\\]{1,120})""#).unwrap());
static WHEN_RE: LazyLock<bytes::Regex> = LazyLock::new(|| bytes::Regex::new(r#""timestamp":"(\d{4}-\d\d-\d\dT[\d:]+)"#).unwrap());

/// Counts how often each skill was opened, from the chats Claude Code keeps on this PC. Only names and dates are read out and kept.
pub fn usage(ctx: &Ctx) -> Res<Value> {
    let root = ctx.home.join(".claude").join("projects");
    let file = ctx.lib.join("usage.json");
    let old = read_json(&file, json!({}));
    let chats: Vec<(String, u64, u64)> = files_in(&root).into_iter().filter(|(f, m)| f.ends_with(".jsonl") && m.len() < 900_000_000)
        .map(|(f, m)| (f, m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0))).collect();
    let read = |c: &(String, u64, u64)| -> Value {
        if let Some(o) = old["files"][&c.0].as_object() && o["size"] == c.1 && o["time"] == c.2 { return Value::Object(o.clone()); }
        let mut uses = vec![];
        if let Ok(b) = std::fs::read(root.join(&c.0)) {
            for m in USED_RE.captures_iter(&b) {
                let at = m.get(0).unwrap();
                let from = b[..at.start()].iter().rposition(|x| *x == b'\n').map(|i| i + 1).unwrap_or(0);
                let to = b[at.end()..].iter().position(|x| *x == b'\n').map(|i| at.end() + i).unwrap_or(b.len());
                let when = WHEN_RE.captures_iter(&b[from..to]).last().map(|w| String::from_utf8_lossy(&w[1]).into_owned()).unwrap_or_default();
                uses.push(json!([String::from_utf8_lossy(&m[1]), String::from_utf8_lossy(&m[2]), when]));
            }
        }
        json!({"size": c.1, "time": c.2, "uses": uses})
    };
    // Two readers at a time: quick enough, and the PC stays usable.
    let done: Vec<Value> = std::thread::scope(|s| {
        let (a, b): (Vec<_>, Vec<_>) = chats.iter().enumerate().partition(|(i, _)| i % 2 == 0);
        let half = |v: Vec<(usize, &(String, u64, u64))>| v.into_iter().map(|(i, c)| (i, read(c))).collect::<Vec<_>>();
        let j = s.spawn(move || half(a));
        let mut all = half(b);
        all.extend(j.join().unwrap_or_default());
        all.sort_by_key(|x| x.0);
        all.into_iter().map(|x| x.1).collect()
    });
    let files: serde_json::Map<String, Value> = chats.iter().map(|c| c.0.clone()).zip(done).collect();
    // A chat that was continued elsewhere is stored twice, so the same use is counted once.
    let (mut seen, mut count): (HashSet<String>, BTreeMap<String, (u64, String)>) = Default::default();
    for u in files.values().flat_map(|f| f["uses"].as_array().into_iter().flatten()) {
        let (id, name, when) = (u[0].as_str().unwrap_or(""), u[1].as_str().unwrap_or(""), u[2].as_str().unwrap_or(""));
        if !seen.insert(id.into()) { continue }
        let c = count.entry(name.rsplit(':').next().unwrap_or(name).to_string()).or_default();
        c.0 += 1;
        if when > c.1.as_str() { c.1 = when.into(); }
    }
    // Skills that an AI tool read through the connector.
    if let Value::Object(reads) = read_json(&ctx.lib.join("reads.json"), json!({})) {
        for (id, r) in reads {
            let c = count.entry(id).or_default();
            c.0 += r["n"].as_u64().unwrap_or(0);
            if text(&r, "last") > c.1.get(..10).unwrap_or("") { c.1 = text(&r, "last").into(); }
        }
    }
    let chats = files.len();
    write_json(&file, &json!({"files": files}))?;
    let first = files_first(&count);
    Ok(json!({"chats": chats, "since": first, "used": count.into_iter().map(|(k, (n, w))| (k, json!({"n": n, "last": w.get(..10).unwrap_or("")}))).collect::<serde_json::Map<_, _>>()}))
}

fn files_first(count: &BTreeMap<String, (u64, String)>) -> String { count.values().map(|x| x.1.clone()).filter(|x| !x.is_empty()).min().and_then(|x| x.get(..10).map(String::from)).unwrap_or_default() }
