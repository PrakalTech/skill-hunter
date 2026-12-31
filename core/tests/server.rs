mod common;
use common::Place;
use serde_json::{Value, json};
use skill_hunter_core::server::{App, Browser, Running, start};
use std::io::{Read, Write};
use std::net::TcpStream;

struct Live { p: Place, run: Running }
fn live() -> Live {
    let p = Place::new();
    let run = start(App { ctx: p.ctx.clone(), connector: p.dir.path().join("c.exe"), desk: Box::new(Browser) }, 0).unwrap();
    Live { p, run }
}

impl Live {
    fn ask(&self, method: &str, path: &str, body: &str, extra: &[(&str, &str)]) -> (u16, String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", self.run.port)).unwrap();
        let mut head = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
        if !extra.iter().any(|x| x.0 == "Host") { head += &format!("Host: 127.0.0.1:{}\r\n", self.run.port); }
        for (k, v) in extra { head += &format!("{k}: {v}\r\n"); }
        s.write_all((head + "\r\n" + body).as_bytes()).unwrap();
        let mut out = vec![]; s.read_to_end(&mut out).unwrap();
        let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&out[..at]).into_owned();
        (head[9..12].parse().unwrap(), head, out[at + 4..].to_vec())
    }
    fn get(&self, path: &str) -> (u16, Value) { let r = self.ask("GET", path, "", &[]); (r.0, serde_json::from_slice(&r.2).unwrap_or(Value::Null)) }
    fn act(&self, name: &str, a: Value) -> (u16, Value) { let r = self.ask("POST", &format!("/api/do/{name}"), &a.to_string(), &[("X-Skill-Hunter", "1")]); (r.0, serde_json::from_slice(&r.2).unwrap_or(Value::Null)) }
}

#[test]
fn page_library_and_theme() {
    let l = live();
    l.p.add("zz-one", "Edits clips.");
    let g = l.get("/api/library").1;
    assert!(g["skills"][0]["id"] == "zz-one" && g["tools"].as_array().unwrap().len() == 7 && g["backup"]["connected"] == false);
    assert_eq!(l.get("/api/version").1["version"], g["version"]);
    for f in ["/app.js", "/app.css", "/covers.js", "/logos/claude.svg", "/fonts/InstrumentSans-Bold.ttf"] { assert_eq!(l.ask("GET", f, "", &[]).0, 200, "{f}"); }
    let (code, body) = { let r = l.ask("PUT", "/api/state", &json!({"theme": "moss", "rev": 0}).to_string(), &[]); (r.0, String::from_utf8_lossy(&r.2).into_owned()) };
    assert_eq!((code, body.as_str()), (200, "{\"rev\":1}"));
    let old = l.ask("PUT", "/api/state", &json!({"theme": "light", "rev": 0}).to_string(), &[]); // a page with an old copy
    assert_eq!((old.0, serde_json::from_slice::<Value>(&old.2).unwrap()["theme"].clone()), (409, json!("moss")));
    let page = l.ask("GET", "/", "", &[]);
    assert!(String::from_utf8_lossy(&page.2).contains("data-theme=\"moss\"") && page.1.contains("Content-Security-Policy"));
    assert_eq!(l.ask("PUT", "/api/state", "[]", &[]).0, 400);
}

#[test]
fn other_websites_and_other_files_are_refused() {
    let l = live();
    assert_eq!(l.ask("PUT", "/api/state", "{}", &[("Origin", "https://example.com")]).0, 403);
    assert_eq!(l.ask("GET", "/api/library", "", &[("Host", "example.com")]).0, 403);
    assert_eq!(l.ask("GET", "/api/library", "", &[("Sec-Fetch-Site", "cross-site")]).0, 403);
    assert_eq!(l.ask("POST", "/api/do/health", "{}", &[]).0, 403); // without the page's own header
    for f in ["/..%2fCargo.toml", "/media/..%2fstate.json", "/media/%2e%2e%5cstate.json", "/media/C:%5cWindows%5cwin.ini", "/plan.html"] { assert_eq!(l.ask("GET", f, "", &[]).0, 404, "{f}"); }
    std::fs::create_dir_all(l.p.ctx.lib.join("media")).unwrap();
    std::fs::write(l.p.ctx.lib.join("media/x.svg"), "<svg/>").unwrap(); std::fs::write(l.p.ctx.lib.join("media/x.html"), "x").unwrap();
    assert_eq!((l.ask("GET", "/media/x.svg", "", &[]).0, l.ask("GET", "/media/x.html", "", &[]).0), (404, 404));
}

#[test]
fn clips_can_be_played_in_parts() {
    let l = live();
    std::fs::create_dir_all(l.p.ctx.lib.join("media")).unwrap();
    std::fs::write(l.p.ctx.lib.join("media/a.mp4"), b"0123456789").unwrap();
    let r = l.ask("GET", "/media/a.mp4?5", "", &[("Range", "bytes=2-4")]);
    assert_eq!((r.0, r.2.as_slice()), (206, b"234".as_slice()));
    assert!(r.1.contains("bytes 2-4/10"));
    assert_eq!(l.ask("GET", "/media/a.mp4", "", &[]).2, b"0123456789");
    assert_eq!(l.ask("GET", "/media/a.mp4", "", &[("Range", "bytes=50-")]).0, 200);
}

#[test]
fn buttons_answer_and_explain() {
    let l = live();
    l.p.add("zz-one", "Edits clips.");
    assert_eq!(l.act("nope", json!({})).0, 400);
    assert!(l.act("detail", json!({"id": "zz-on"})).1["error"].as_str().unwrap().contains("Close names: zz-one"));
    assert_eq!(l.act("detail", json!({"id": "zz-one"})).1["files"], 1);
    assert_eq!(l.act("rest", json!({"id": "zz-one", "on": true})).0, 200);
    assert!(l.act("connect", json!({"id": "claude"})).1["error"].as_str().unwrap().contains("missing"));
    assert_eq!(l.act("open-link", json!({"url": "file:///c:/x"})).0, 400);
    assert_eq!(l.get("/api/ask?q=cut+clips").1[0]["id"], "zz-one");
    let up = l.ask("POST", "/api/upload?name=my%20pack.zip", "not a zip", &[("X-Skill-Hunter", "1")]);
    let path = serde_json::from_slice::<Value>(&up.2).unwrap()["path"].clone();
    assert!(l.act("look", json!({"source": path})).1["error"].as_str().unwrap().contains("not a pack file"));
}

#[test]
fn a_card_can_be_edited_and_emptied_again() {
    let l = live();
    let d = l.p.add("zz-one", "Edits clips.");
    assert_eq!(l.act("card", json!({"id": "zz-one", "what": "Cuts reels", "tags": ["reels"], "kind": "Cutting", "prompt": "Cut [clip]"})).0, 200);
    let c = l.p.card("zz-one").unwrap();
    assert!(c["what"] == "Cuts reels" && c["kind"] == "Cutting" && c["prompt"] == "Cut [clip]" && c["tags"] == json!(["reels"]));
    assert_eq!(l.act("card", json!({"id": "zz-one", "tags": [], "kind": ""})).0, 200);
    let c = l.p.card("zz-one").unwrap();
    assert!(c["what"] == "Cuts reels" && c["tags"].as_array().unwrap().is_empty() && c["kind"].as_str().unwrap_or("").is_empty(), "{c}");
    assert_eq!(l.act("card", json!({"id": "zz-one", "source": "javascript:x"})).0, 400);
    assert_eq!(l.act("card", json!({"id": "nope", "what": "x"})).0, 400);

    // The skill's own words tell where it behaves differently outside Claude.
    std::fs::write(d.join("SKILL.md"), "---\nname: zz-one\ndescription: x\nallowed-tools: Bash\n---\nUse AskUserQuestion, then run a subagent with the Task tool.\n").unwrap();
    let h = l.act("health", json!({})).1;
    assert_eq!(h["differs"][0]["id"], "zz-one", "{h}");
}
