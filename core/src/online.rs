//! The few requests Skill Hunter makes, and only when asked: skills.sh to search, GitHub to look and download.
use crate::store::text;
use crate::{Ctx, Res};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

const OFFLINE: &str = "Could not reach the internet. Check the connection and try again";

fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| ureq::Agent::config_builder().http_status_as_error(false).timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(300))).user_agent(format!("SkillHunter/{}", crate::VERSION)).build().into())
}

pub fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

pub fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => { out.push(c); i += 3; }
            (c, _) => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Asks for a small answer. `token` is only ever sent to the address given, never to a page it points to.
pub fn ask(method: &str, url: &str, token: Option<&str>, body: Option<&Value>) -> Res<(u16, Vec<u8>)> {
    let fail = |e: ureq::Error| { eprintln!("request failed: {e}"); OFFLINE.to_string() };
    let mut head = ureq::http::Request::builder().method(method).uri(url).header("Accept", "application/vnd.github+json, application/json;q=0.9, */*;q=0.5");
    if let Some(t) = token { head = head.header("Authorization", format!("Bearer {t}")); }
    let limited = |r: ureq::http::Response<ureq::Body>| -> Res<(u16, Vec<u8>)> {
        let status = r.status().as_u16();
        let data = r.into_body().into_with_config().limit(20_000_000).read_to_vec().map_err(|e| { eprintln!("reading failed: {e}"); OFFLINE.to_string() })?;
        Ok((status, data))
    };
    match body {
        Some(b) => limited(agent().run(head.header("Content-Type", "application/json").body(b.to_string()).map_err(|e| e.to_string())?).map_err(fail)?),
        None => limited(agent().run(head.body(()).map_err(|e| e.to_string())?).map_err(fail)?),
    }
}

pub fn ask_json(url: &str) -> Res<Value> {
    let (status, data) = ask("GET", url, None, None)?;
    match status {
        200 => serde_json::from_slice(&data).map_err(|_| "The answer could not be read. Try again later".into()),
        403 | 429 => Err("Too many requests for now. Wait a few minutes and try again".into()),
        404 => Err("Nothing was found at that address".into()),
        s => Err(format!("The website answered with an error ({s}). Try again later")),
    }
}

/// Saves a download to a file and stops when it gets too big.
pub fn download(url: &str, to: &Path, limit: u64) -> Res<()> {
    let r = agent().get(url).call().map_err(|e| { eprintln!("download failed: {e}"); OFFLINE.to_string() })?;
    match r.status().as_u16() {
        200 => {}
        404 => return Err("That repository was not found. It may be private, renamed or deleted".into()),
        s => return Err(format!("The download was refused ({s}). Try again later")),
    }
    let mut from = r.into_body().into_reader();
    let mut file = std::fs::File::create(to).map_err(|e| e.to_string())?;
    let (mut buf, mut total) = (vec![0u8; 1 << 16], 0u64);
    loop {
        let n = from.read(&mut buf).map_err(|_| "The download stopped halfway. Try again")?;
        if n == 0 { return file.flush().map_err(|e| e.to_string()); }
        total += n as u64;
        if total > limit { return Err(format!("That download is larger than {} MB, so it was stopped", limit / 1_000_000)); }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
}

/// The newest version of a public repository. Uses the address git itself asks, which needs no key and has no hourly limit.
pub fn head(ctx: &Ctx, repo: &str) -> Res<String> {
    let (status, data) = ask("GET", &format!("{}/{repo}/info/refs?service=git-upload-pack", ctx.github_web), None, None)?;
    if status != 200 { return Err(format!("{repo} was not found on GitHub. It may be private, renamed or deleted")); }
    let all = String::from_utf8_lossy(&data);
    let at = all.find(" HEAD").filter(|i| *i >= 40).ok_or("GitHub's answer could not be read")?;
    let sha = &all[at - 40..at];
    if sha.bytes().all(|b| b.is_ascii_hexdigit()) { Ok(sha.to_string()) } else { Err("GitHub's answer could not be read".into()) }
}

/// Searches skills.sh, and GitHub when that gives nothing. Best fit first, then the most used.
pub fn find(ctx: &Ctx, query: &str) -> Res<Value> {
    let query = query.trim();
    if query.chars().count() < 2 { return Err("Type at least two letters".into()); }
    let words = crate::library::words(query);
    let first = ask_json(&format!("{}/api/search?q={}&limit=30", ctx.finder, encode(query)));
    let mut out: Vec<(usize, u64, Value)> = vec![];
    if let Ok(v) = &first {
        for s in v["skills"].as_array().into_iter().flatten() {
            let (name, repo) = (text(s, "skillId"), text(s, "source"));
            if name.is_empty() || repo.split('/').count() != 2 { continue }
            let low = name.to_lowercase();
            let fit = words.iter().filter(|w| low.contains(w.trim_end_matches('s'))).count();
            let uses = s["installs"].as_u64().unwrap_or(0);
            out.push((fit, uses, json!({"name": name, "repo": repo, "installs": uses, "from": "skills.sh", "link": format!("{repo}/{name}")})));
        }
    }
    let mut from = "skills.sh";
    if out.is_empty() {
        from = "GitHub";
        let v = ask_json(&format!("{}/search/repositories?q={}&per_page=20", ctx.github_api, encode(&format!("{query} skill in:name,description,topics"))))?;
        for r in v["items"].as_array().into_iter().flatten() {
            out.push((0, r["stargazers_count"].as_u64().unwrap_or(0), json!({"name": r["name"], "repo": r["full_name"], "stars": r["stargazers_count"], "what": r["description"], "from": "GitHub", "link": r["full_name"]})));
        }
    }
    out.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    Ok(json!({"from": from, "found": out.into_iter().map(|x| x.2).collect::<Vec<_>>()}))
}
