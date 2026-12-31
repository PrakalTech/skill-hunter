//! Talks to the real connector program, the way an AI tool does.
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

const K: &str = "io.modelcontextprotocol/";
fn meta() -> Value { json!({format!("{K}protocolVersion"): "2026-07-28", format!("{K}clientCapabilities"): {}, format!("{K}clientInfo"): {"name": "codex-mcp-client", "version": "1"}}) }

struct Client { p: Child, out: BufReader<ChildStdout>, n: u64 }
impl Client {
    fn new(home: &std::path::Path) -> Self {
        let mut p = Command::new(env!("CARGO_BIN_EXE_skill-hunter-connector")).env("SKILL_HUNTER_HOME", home).env_remove("SKILL_HUNTER_LIBRARY").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let out = BufReader::new(p.stdout.take().unwrap());
        Client { p, out, n: 0 }
    }
    fn raw(&mut self, line: &str) -> Value {
        let i = self.p.stdin.as_mut().unwrap(); i.write_all(line.as_bytes()).unwrap(); i.write_all(b"\n").unwrap(); i.flush().unwrap();
        let mut s = String::new(); self.out.read_line(&mut s).unwrap(); serde_json::from_str(&s).unwrap()
    }
    fn ask(&mut self, method: &str, mut params: Value, m: Option<Value>) -> Value {
        self.n += 1;
        if let Some(m) = m { params["_meta"] = m; }
        let r = self.raw(&json!({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}).to_string());
        assert_eq!(r["id"], self.n);
        r
    }
    fn tool(&mut self, name: &str, args: Value) -> Result<Value, String> {
        let r = self.ask("tools/call", json!({"name": name, "arguments": args}), Some(meta()))["result"].clone();
        let t = r["content"][0]["text"].as_str().unwrap().to_string();
        if r["isError"] == true { Err(t) } else { Ok(serde_json::from_str(&t).unwrap()) }
    }
}
impl Drop for Client { fn drop(&mut self) { drop(self.p.stdin.take()); let code = self.p.wait().unwrap(); if !std::thread::panicking() { assert!(code.success()); } } } // it stops by itself when the tool closes the line

fn home() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    for n in ["zz-titles", "zz-cutter"] {
        let s = d.path().join(".claude/skills").join(n);
        std::fs::create_dir_all(s.join("references")).unwrap();
        std::fs::write(s.join("SKILL.md"), format!("---\nname: {n}\ndescription: Kinetic title animation.\n---\nStep one for {n}.\n")).unwrap();
        std::fs::write(s.join("references/styles.md"), "Neon").unwrap();
    }
    let p = d.path().to_path_buf();
    (d, p)
}
fn state(h: &std::path::Path) -> Value { serde_json::from_slice(&std::fs::read(h.join("Skill Hunter/state.json")).unwrap()).unwrap() }

#[test]
fn new_protocol() {
    let (_d, h) = home(); let mut c = Client::new(&h);
    let r = c.ask("server/discover", json!({}), Some(meta()))["result"].clone();
    assert!(r["resultType"] == "complete" && r["supportedVersions"] == json!(["2026-07-28"]) && r["instructions"].as_str().unwrap().contains("Never write or guess a remark"));
    let r = c.ask("tools/list", json!({}), Some(meta()))["result"].clone();
    let tools = r["tools"].as_array().unwrap();
    assert!(tools.len() == 12 && r["ttlMs"].is_number());
    assert!(tools.iter().all(|t| t["annotations"]["destructiveHint"] == false && !t["name"].as_str().unwrap().contains("delete")));
    let mut old = meta(); old[format!("{K}protocolVersion")] = json!("1900-01-01");
    let e = c.ask("tools/list", json!({}), Some(old))["error"].clone();
    assert!(e["code"] == -32022 && e["data"]["supported"] == json!(["2026-07-28"]));
    assert_eq!(c.ask("tools/list", json!({}), Some(json!({format!("{K}protocolVersion"): "2026-07-28"})))["error"]["code"], -32602);
    assert_eq!(c.ask("nope", json!({}), Some(meta()))["error"]["code"], -32601);
    assert_eq!(c.ask("tools/call", json!({"name": "nope"}), Some(meta()))["error"]["code"], -32602);
    assert_eq!(c.raw("{bad")["error"]["code"], -32700);
}

#[test]
fn older_protocol() {
    let (_d, h) = home(); let mut c = Client::new(&h);
    assert!(c.ask("tools/list", json!({}), None)["error"].is_object());
    let r = c.ask("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "claude-code", "version": "1"}}), None)["result"].clone();
    assert!(r["protocolVersion"] == "2025-06-18" && r["resultType"].is_null());
    c.p.stdin.as_mut().unwrap().write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n").unwrap();
    assert_eq!(c.ask("tools/list", json!({}), None)["result"]["tools"].as_array().unwrap().len(), 12);
    assert_eq!(c.ask("initialize", json!({"protocolVersion": "2099-01-01"}), None)["result"]["protocolVersion"], "2025-11-25");
    let seen: Value = serde_json::from_slice(&std::fs::read(h.join("Skill Hunter/connector.json")).unwrap()).unwrap();
    assert!(seen["by"]["Claude"].is_number());
}

#[test]
fn files_a_skill() {
    let (_d, h) = home(); let mut c = Client::new(&h);
    assert!(c.tool("save_skill", json!({"skill": "zz-titles", "category": "Tamil reels", "remark": "x"})).unwrap_err().contains("There is no category"));
    assert!(!h.join("Skill Hunter/state.json").exists()); // a refused call changes nothing
    assert_eq!(c.tool("create_category", json!({"name": "Tamil reels"})).unwrap()["result"], "Created.");
    assert!(c.tool("create_category", json!({"name": "tamil REELS"})).unwrap()["result"].as_str().unwrap().contains("already"));
    let r = c.tool("save_skill", json!({"skill": "ZZ-Titles", "category": "tamil reels", "remark": "விளையாட்டு intros", "what": "Glowing titles", "tags": ["reels"], "source": "https://github.com/a/b"})).unwrap();
    assert!(r["kept_in"] == "Tamil reels" && r["remark"] == "விளையாட்டு intros" && r["makes"] == "Glowing titles");
    assert_eq!(c.tool("save_skill", json!({"skill": "zz-titles", "remark": "Only this", "replace_remark": true})).unwrap()["remark"], "Only this");
    assert_eq!(c.tool("find_skills", json!({"query": "glowing reels"})).unwrap()["skills"][0]["skill"], "zz-titles");
    assert_eq!(c.tool("find_skills", json!({"query": "which skill can make a qqqq for me"})).unwrap()["found"], 0);
    assert!(state(&h)["last"]["text"].as_str().unwrap().starts_with("Codex "));
}

#[test]
fn one_place_per_skill() {
    let (_d, h) = home(); let mut c = Client::new(&h);
    assert_eq!(c.tool("create_pack", json!({"name": "Kit", "skills": ["zz-titles", "zz-cutter"]})).unwrap()["skills"], json!(["zz-titles", "zz-cutter"]));
    c.tool("create_pack", json!({"name": "Other", "skills": ["zz-cutter"]})).unwrap();
    c.tool("save_skill", json!({"skill": "zz-titles", "category": "Design"})).unwrap();
    assert_eq!(state(&h)["packs"].as_array().unwrap().iter().map(|p| p["skills"].clone()).collect::<Vec<_>>(), [json!([]), json!(["zz-cutter"])]);
}

#[test]
fn reads_a_skill_and_only_that_skill() {
    let (_d, h) = home(); let mut c = Client::new(&h);
    let r = c.tool("read_skill", json!({"skill": "zz-titles"})).unwrap();
    assert!(r["instructions"].as_str().unwrap().contains("Step one") && r["other_files"] == json!(["references/styles.md"]));
    assert_eq!(c.tool("read_skill", json!({"skill": "zz-titles", "file": "references\\styles.md"})).unwrap()["instructions"], "Neon");
    for f in ["../zz-cutter/SKILL.md", "C:\\Windows\\win.ini", "/etc/passwd"] { assert!(c.tool("read_skill", json!({"skill": "zz-titles", "file": f})).unwrap_err().contains("no file called"), "{f}"); }
}

#[test]
fn wrong_calls_are_explained() {
    let (_d, h) = home(); let mut c = Client::new(&h);
    assert!(c.tool("save_skill", json!({"skill": "zz-title"})).unwrap_err().contains("Close names: zz-titles"));
    assert!(c.tool("save_skill", json!({})).unwrap_err().contains("missing"));
    assert!(c.tool("list_categories", json!({"x": 1})).unwrap_err().contains("Unknown field"));
    assert!(c.tool("find_skills", json!({"limit": "5"})).unwrap_err().contains("type"));
    assert!(c.tool("find_skills", json!({"limit": 0})).unwrap_err().contains("from 1 to 100"));
    assert!(c.tool("save_skill", json!({"skill": "zz-titles", "source": "javascript:alert(1)"})).unwrap_err().contains("https://"));
    assert!(c.tool("attach_demo", json!({"skill": "../../x", "file": "x"})).unwrap_err().contains("No installed skill"));
}

#[test]
fn installs_only_after_a_yes() {
    let (d, h) = home(); let mut c = Client::new(&h);
    let new = d.path().join("new/neon"); std::fs::create_dir_all(&new).unwrap();
    std::fs::write(new.join("SKILL.md"), "---\nname: neon\ndescription: Neon look.\n---\n").unwrap();
    let v = c.tool("look_inside", json!({"source": new})).unwrap();
    let ask = |yes: bool| json!({"token": v["token"], "skills": ["neon"], "user_said_yes": yes});
    assert!(c.tool("install_skill", ask(false)).unwrap_err().contains("Ask the user first"));
    assert!(!h.join(".claude/skills/neon").exists());
    assert_eq!(c.tool("install_skill", ask(true)).unwrap()["installed"], json!(["neon"]));
    assert!(c.tool("waiting_skills", json!({})).unwrap()["need_the_users_remark"].as_array().unwrap().contains(&json!("neon")));
    assert_eq!(c.tool("backup_status", json!({})).unwrap()["connected"], false);
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01\x08\x06\0\0\0";
#[test]
fn demo_picture() {
    let (d, h) = home(); let mut c = Client::new(&h);
    let pic = d.path().join("my demo.png"); std::fs::write(&pic, PNG).unwrap();
    c.tool("attach_demo", json!({"skill": "zz-titles", "file": pic})).unwrap();
    let card: Value = serde_json::from_slice(&std::fs::read(h.join("Skill Hunter/cards/zz-titles.json")).unwrap()).unwrap();
    assert!(card["clip"]["src"] == "" && card["clip"]["ratio"] == json!(0.5) && h.join("Skill Hunter/media/demo-zz-titles.png").exists());
    let secret = d.path().join("keys.png"); std::fs::write(&secret, "not a picture").unwrap();
    assert!(c.tool("attach_demo", json!({"skill": "zz-titles", "file": secret})).unwrap_err().contains("not a clip or picture"));
}

#[test]
fn demo_clip() {
    if Command::new("ffmpeg").arg("-version").output().is_err() { return println!("skipped: ffmpeg is not installed"); }
    let (d, h) = home(); let mut c = Client::new(&h);
    for n in ["1", "14"] {
        let film = d.path().join(format!("film{n}.mp4"));
        assert!(Command::new("ffmpeg").args(["-y", "-v", "error", "-f", "lavfi", "-i", &format!("testsrc=s=641x361:d={n}:r=10"), "-c:v", "libx264", "-pix_fmt", "yuv444p"]).arg(&film).status().unwrap().success());
        c.tool("attach_demo", json!({"skill": "zz-titles", "file": film})).unwrap();
        let card: Value = serde_json::from_slice(&std::fs::read(h.join("Skill Hunter/cards/zz-titles.json")).unwrap()).unwrap();
        assert!(card["clip"]["src"].as_str().unwrap().starts_with("/media/demo-zz-titles.mp4?") && (card["clip"]["ratio"].as_f64().unwrap() - 361.0 / 641.0).abs() < 0.05);
    }
    let mut left: Vec<String> = std::fs::read_dir(h.join("Skill Hunter/media")).unwrap().map(|x| x.unwrap().file_name().to_string_lossy().into_owned()).collect(); left.sort();
    assert_eq!(left, ["demo-zz-titles.jpg", "demo-zz-titles.mp4"]);
}

#[test]
fn two_tools_at_once_lose_nothing() {
    let (_d, h) = home();
    std::thread::scope(|s| for n in 0..3 { let h = &h; s.spawn(move || { let mut c = Client::new(h); for i in 0..5 { c.tool("create_category", json!({"name": format!("C{n}-{i}")})).unwrap(); } }); });
    assert_eq!(state(&h)["cats"].as_array().unwrap().iter().filter(|c| c["name"].as_str().unwrap().contains('-')).count(), 15);
}
