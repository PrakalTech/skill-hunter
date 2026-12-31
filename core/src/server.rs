//! The small server behind the screens. It answers this PC only.
use crate::store::{lock, parse, read_json, read_state, rev, text, texts, write_state};
use crate::{Ctx, Res, VERSION, aitools, backup, insight, install, library::Library, media, online, pack, scan};
use include_dir::{Dir, include_dir};
use serde_json::{Value, json};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, StatusCode};

static UI: Dir = include_dir!("$CARGO_MANIFEST_DIR/../ui");

/// The screens are inside the program. While developing they come from the folder, so a reload shows a change.
fn ui(name: &str) -> Option<Vec<u8>> {
    let inside = UI.get_file(name)?.contents().to_vec();
    if cfg!(debug_assertions) { std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui").join(name)).ok().or(Some(inside)) } else { Some(inside) }
}
const THEMES: [&str; 6] = ["graphite", "black", "slate", "moss", "cocoa", "light"];
pub const PORT: u16 = 4747;

/// What only the real window can do. In a browser tab these are not there.
pub trait Desk: Send + Sync {
    fn in_app(&self) -> bool { false }
    fn pick_folder(&self) -> Option<String> { None }
    fn autostart(&self, _set: Option<bool>) -> Option<bool> { None }
    fn window(&self, _page: &str) -> bool { false }
    fn update(&self, _install: bool) -> Res<Value> { Err("Updates work in the installed app".into()) }
}
pub struct Browser;
impl Desk for Browser {}

pub struct App { pub ctx: Ctx, pub connector: PathBuf, pub desk: Box<dyn Desk> }

pub struct Running { pub port: u16, server: Arc<tiny_http::Server> }
impl Drop for Running { fn drop(&mut self) { for _ in 0..8 { self.server.unblock(); } } }

/// Starts on the usual port, or the next free one.
pub fn start(app: App, first: u16) -> Res<Running> {
    let server = (0..30).find_map(|n| tiny_http::Server::http(("127.0.0.1", if first == 0 { 0 } else { first + n })).ok()).ok_or("No free port was found for Skill Hunter")?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(first);
    let (server, app) = (Arc::new(server), Arc::new(app));
    for _ in 0..8 {
        let (server, app) = (server.clone(), app.clone());
        std::thread::spawn(move || while let Ok(r) = server.recv() {
            let app = app.clone();
            // A mistake while answering one request must not stop the app.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| answer(&app, port, r)));
        });
    }
    Ok(Running { port, server })
}

fn header(r: &Request, name: &str) -> Option<String> { r.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|h| h.value.as_str().to_string()) }
fn head(k: &str, v: &str) -> Header { Header::from_bytes(k, v).unwrap_or_else(|()| Header::from_bytes("X-None", "0").unwrap()) }

fn send(r: Request, code: u16, body: Vec<u8>, kind: &str) {
    let mut out = Response::from_data(body).with_status_code(StatusCode(code)).with_header(head("Content-Type", kind)).with_header(head("Cache-Control", "no-cache")).with_header(head("X-Content-Type-Options", "nosniff"));
    if kind.starts_with("text/html") {
        out = out.with_header(head("Content-Security-Policy", "default-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"));
    }
    let _ = r.respond(out);
}
fn send_json(r: Request, code: u16, v: &Value) { send(r, code, v.to_string().into_bytes(), "application/json"); }

/// Blocks other websites from reading or changing the library through the browser.
fn is_local(r: &Request, port: u16) -> bool {
    let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    header(r, "Host").is_some_and(|h| hosts.contains(&h)) && header(r, "Origin").is_none_or(|o| hosts.iter().any(|h| o == format!("http://{h}")))
        && header(r, "Sec-Fetch-Site").is_none_or(|s| ["same-origin", "none"].contains(&s.as_str()))
}

fn answer(app: &App, port: u16, mut r: Request) {
    let url = r.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let path = online::decode(path);
    let ask = |k: &str| query.split('&').find_map(|p| p.strip_prefix(&format!("{k}="))).map(|v| online::decode(&v.replace('+', " "))).unwrap_or_default();
    if !is_local(&r, port) { return send(r, 403, vec![], "text/plain"); }
    let ctx = &app.ctx;
    match r.method() {
        Method::Get | Method::Head => match path.as_str() {
            "/api/library" => match gallery(app) { Ok(g) => send_json(r, 200, &g), Err(e) => send_json(r, 500, &json!({"error": e})) },
            "/api/version" => send_json(r, 200, &json!({"version": scan::version(ctx), "rev": read_json(&ctx.lib.join("state.json"), json!({}))["rev"].as_u64().unwrap_or(0)})),
            "/api/state" => match lock(ctx).and_then(|_l| read_state(ctx)) { Ok(s) => send_json(r, 200, &Value::Object(s)), Err(e) => send_json(r, 500, &json!({"error": e})) },
            "/api/ask" => {
                let found = Library::open(ctx).map(|l| l.rank(&ask("q")).into_iter().take(24).map(|(n, s, why)| json!({"id": s["id"], "score": n, "why": why})).collect::<Vec<_>>());
                match found { Ok(f) => send_json(r, 200, &json!(f)), Err(e) => send_json(r, 500, &json!({"error": e})) }
            }
            "/" | "/index.html" => {
                let page = String::from_utf8_lossy(&ui("index.html").unwrap_or_default()).into_owned();
                let state = read_json(&ctx.lib.join("state.json"), json!({}));
                let theme = text(&state, "theme");
                // Sent already in the saved theme, so the page never flashes another one.
                let page = if THEMES.contains(&theme) { page.replacen("data-theme=\"graphite\"", &format!("data-theme=\"{theme}\""), 1) } else { page };
                send(r, 200, page.into_bytes(), "text/html; charset=utf-8")
            }
            p if p.starts_with("/media/") => send_media(app, r, &path[7..]),
            p => match ui(p.trim_start_matches('/')) { Some(f) => send(r, 200, f, kind(p)), None => send(r, 404, vec![], "text/plain") },
        },
        Method::Put if path == "/api/state" => {
            let mut body = vec![];
            let _ = r.as_reader().take(8_000_001).read_to_end(&mut body);
            if body.len() > 8_000_000 { return send(r, 413, vec![], "text/plain"); }
            let Ok(Value::Object(mut new)) = parse(&body) else { return send(r, 400, vec![], "text/plain") };
            let done = lock(ctx).and_then(|_l| {
                let old = read_state(ctx)?;
                // An AI tool or another window saved first: send that back to be combined
                if rev(&new) != rev(&old) { return Ok(Err(old)); }
                write_state(ctx, &mut new).map(Ok)
            });
            match done { Ok(Ok(n)) => send_json(r, 200, &json!({"rev": n})), Ok(Err(old)) => send_json(r, 409, &Value::Object(old)), Err(e) => send_json(r, 500, &json!({"error": e})) }
        }
        Method::Post => {
            // A page from another website cannot send this header without being stopped by the browser first.
            if header(&r, "X-Skill-Hunter").is_none() { return send(r, 403, vec![], "text/plain"); }
            if path == "/api/upload" {
                let done = upload(app, &mut r, &ask("name"));
                return match done { Ok(p) => send_json(r, 200, &json!({"path": p})), Err(e) => send_json(r, 400, &json!({"error": e})) };
            }
            let Some(name) = path.strip_prefix("/api/do/").map(String::from) else { return send(r, 404, vec![], "text/plain") };
            let mut body = vec![];
            let _ = r.as_reader().take(60_000_000).read_to_end(&mut body);
            let args = if body.is_empty() { json!({}) } else { match parse(&body) { Ok(v) => v, Err(_) => return send(r, 400, vec![], "text/plain") } };
            match act(app, &name, &args) { Ok(v) => send_json(r, 200, &v), Err(e) => send_json(r, 400, &json!({"error": e})) }
        }
        _ => send(r, 405, vec![], "text/plain"),
    }
}

fn gallery(app: &App) -> Res<Value> {
    let ctx = &app.ctx;
    let mut g = { let _held = lock(ctx)?; scan::scan(ctx)? };
    let seen = read_json(&ctx.lib.join("connector.json"), json!({}));
    g["app"] = json!(VERSION);
    g["in_app"] = json!(app.desk.in_app());
    g["connector"] = json!({"file": app.connector.to_string_lossy(), "seen": seen["seen"], "by": seen["by"]});
    g["tools"] = json!(aitools::list(ctx, &app.connector));
    g["backup"] = backup::status(ctx);
    g["links"] = json!(install::links(ctx));
    g["updates"] = read_json(&ctx.lib.join("updates.json"), json!({}));
    g["place"] = json!(ctx.lib.to_string_lossy());
    Ok(g)
}

/// Everything a button can do. AI tools use the connector instead, which has no way to delete.
fn act(app: &App, name: &str, a: &Value) -> Res<Value> {
    let (ctx, t) = (&app.ctx, |k: &str| text(a, k));
    let saved = |p: PathBuf| { crate::reveal(&p); json!({"saved": p.to_string_lossy(), "name": p.file_name().unwrap_or_default().to_string_lossy()}) };
    match name {
        "look" => install::inspect(ctx, t("source")),
        "install" => install::install(ctx, t("token"), &texts(a, "picks"), a, "You"),
        "detail" => {
            let path = text(Library::open(ctx)?.skill(t("id"))?, "path").to_string();
            let mut v = insight::look(&PathBuf::from(path));
            v["old"] = json!(install::old_versions(ctx, t("id")));
            v["saved"] = json!(backup::versions(ctx, t("id")));
            Ok(v)
        }
        "text" => {
            let l = Library::open(ctx)?;
            let dir = PathBuf::from(text(l.skill(t("id"))?, "path"));
            let body = std::fs::read(dir.join("SKILL.md")).or_else(|_| std::fs::read(dir.join(scan::REST))).map_err(|_| "Its SKILL.md could not be read")?;
            Ok(json!({"text": String::from_utf8_lossy(&body)}))
        }
        "find" => online::find(ctx, t("q")),
        "updates" => install::check_updates(ctx),
        "update" => install::look_at_update(ctx, t("id")),
        "go-back" => install::go_back(ctx, t("id"), t("when")),
        "old-version" => backup::old_version(ctx, t("id"), t("commit")),
        "rest" => install::rest(ctx, t("id"), a["on"] == true),
        "remove" => install::remove(ctx, t("id")),
        "link" => install::share_links(ctx, &texts(a, "ids"), a["on"] == true),
        "folder" => install::folder(ctx, t("path"), a["on"] == true),
        "pick-folder" => Ok(json!({"path": app.desk.pick_folder()})),
        "open-folder" => {
            let path = if t("id").is_empty() { ctx.lib.join("state.json") } else { PathBuf::from(text(Library::open(ctx)?.skill(t("id"))?, "path")).join("SKILL.md") };
            crate::reveal(&path);
            Ok(json!({}))
        }
        "demo" => media::attach(ctx, t("id"), &PathBuf::from(t("path")), "You"),
        "no-demo" => { let _held = lock(ctx)?; let id = t("id"); if !crate::safe_name(id) { return Err("That is not a skill".into()); } crate::library::edit_card(ctx, id, json!({"clip": null}).as_object().cloned().unwrap()).map(|()| json!({})) }
        "card" => edit(ctx, a),
        "connect" => aitools::connect(ctx, t("id"), &app.connector),
        "disconnect" => aitools::disconnect(ctx, t("id")),
        "extension" => aitools::extension(ctx, &app.connector).map(saved),
        "pack-plan" => pack::plan(ctx, t("id")),
        "pack-save" => pack::export(ctx, t("id"), a["clips"] == true, a["remarks"] == true, &texts(a, "mine")).map(saved),
        "save-file" => {
            use base64::Engine;
            let data = base64::engine::general_purpose::STANDARD.decode(t("data")).map_err(|_| "That file could not be saved")?;
            if ![".png", ".html"].iter().any(|e| t("name").ends_with(e)) { return Err("That kind of file cannot be saved".into()); }
            pack::save_download(ctx, t("name"), &data).map(saved)
        }
        "health" => insight::health(ctx),
        "usage" => insight::usage(ctx),
        "github-who" => backup::who(ctx, t("repo")),
        "github-connect" => backup::connect(ctx, t("login"), t("repo")),
        "github-forget" => backup::forget(ctx),
        "backup-now" => backup::back_up(ctx),
        "backup-switch" => backup::switch(ctx, a["on"] == true),
        "backup-go-on" => backup::go_on(ctx),
        "backup-contents" => backup::contents(ctx),
        "restore" => backup::restore(ctx, &texts(a, "picks"), a["cards"] == true),
        "autostart" => Ok(json!({"on": app.desk.autostart(a["on"].as_bool())})),
        "window" => Ok(json!({"opened": app.desk.window(t("page"))})),
        "app-update" => app.desk.update(a["install"] == true),
        "open-link" => { if !scan::is_link(t("url")) { return Err("That is not a web link".into()); } open_link(t("url")); Ok(json!({})) }
        _ => Err("That button does not exist".into()),
    }
}

/// The user's own changes to a card. A field they emptied is removed; what the app found itself then shows again.
fn edit(ctx: &Ctx, a: &Value) -> Res<Value> {
    let lib = Library::open(ctx)?;
    let id = text(lib.skill(text(a, "id"))?, "id").to_string();
    if !text(a, "source").is_empty() && !scan::is_link(text(a, "source")) { return Err("The link must start with https://".into()); }
    let mut card = serde_json::Map::new();
    for k in ["what", "prompt", "source", "kind"] { if a[k].is_string() { card.insert(k.into(), if text(a, k).is_empty() { Value::Null } else { a[k].clone() }); } }
    for k in ["when", "tags"] { if a[k].is_array() { let v = texts(a, k); card.insert(k.into(), if v.is_empty() { Value::Null } else { json!(v) }); } }
    crate::library::edit_card(ctx, &id, card).map(|()| json!({"saved": id}))
}

pub fn open_link(url: &str) {
    #[cfg(windows)]
    let _ = crate::quiet("rundll32.exe").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

/// Keeps a file the user dropped on the page until it is looked at or attached.
fn upload(app: &App, r: &mut Request, name: &str) -> Res<String> {
    const LIMIT: u64 = 800_000_000;
    install::tidy(&app.ctx);
    let end = name.rsplit_once('.').map(|x| x.1.to_lowercase()).filter(|e| e.len() < 12 && e.chars().all(|c| c.is_ascii_alphanumeric())).ok_or("That file has no known type")?;
    let base: String = name.rsplit_once('.').map(|x| x.0).unwrap_or("file").chars().filter(|c| c.is_alphanumeric() || "-_ ".contains(*c)).take(60).collect();
    let dir = app.ctx.lib.join(".staging").join(format!("up-{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{}.{end}", if base.trim().is_empty() { "file" } else { base.trim() }));
    let mut out = std::fs::File::create(&file).map_err(|e| e.to_string())?;
    let n = std::io::copy(&mut r.as_reader().take(LIMIT + 1), &mut out).map_err(|_| "The file did not arrive completely. Try again")?;
    if n > LIMIT { let _ = std::fs::remove_dir_all(dir); return Err("That file is over 800 MB".into()); }
    Ok(file.to_string_lossy().into_owned())
}

fn kind(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "js" => "text/javascript; charset=utf-8", "css" => "text/css; charset=utf-8", "html" => "text/html; charset=utf-8", "json" => "application/json", "svg" => "image/svg+xml", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif", "webp" => "image/webp", "mp4" => "video/mp4", "webm" => "video/webm", "woff2" => "font/woff2", "ttf" => "font/ttf", "txt" => "text/plain; charset=utf-8", _ => "application/octet-stream",
    }
}

fn send_media(app: &App, r: Request, name: &str) {
    let file = app.ctx.lib.join("media").join(name);
    let kind = kind(name);
    let ok = crate::safe_name(name) && (kind.starts_with("video/") || kind.starts_with("image/")) && kind != "image/svg+xml";
    let Some((mut f, len)) = ok.then(|| std::fs::File::open(&file).ok()).flatten().and_then(|f| f.metadata().ok().map(|m| (f, m.len()))) else { return send(r, 404, vec![], "text/plain") };
    let range = header(&r, "Range").and_then(|h| h.strip_prefix("bytes=").and_then(|x| x.split_once('-').map(|(a, b)| (a.to_string(), b.to_string())))).and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().unwrap_or(len.saturating_sub(1)).min(len.saturating_sub(1)))));
    let (a, b, code) = match range { Some((a, b)) if a < len && a <= b => (a, b, 206), _ => (0, len.saturating_sub(1), 200) };
    let size = if len == 0 { 0 } else { b - a + 1 };
    let _ = f.seek(SeekFrom::Start(a));
    let mut heads = vec![head("Content-Type", kind), head("Accept-Ranges", "bytes"), head("Cache-Control", "no-cache"), head("X-Content-Type-Options", "nosniff")];
    if code == 206 { heads.push(head("Content-Range", &format!("bytes {a}-{b}/{len}"))); }
    let _ = r.respond(Response::new(StatusCode(code), heads, f.take(size), Some(size as usize), None).with_chunked_threshold(usize::MAX));
}
