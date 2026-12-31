//! Connecting AI tools must change one entry and nothing else.
mod common;
use common::Place;
use serde_json::{Value, json};
use skill_hunter_core::aitools;
use std::fs;
use std::path::PathBuf;

fn exe(p: &Place, name: &str) -> PathBuf { let f = p.dir.path().join(name); fs::write(&f, b"x").unwrap(); f }
fn status(p: &Place, c: &std::path::Path, id: &str) -> String { aitools::status_of(&p.ctx, c, id) }

#[test]
fn json_settings_keep_everything_else() {
    let p = Place::new();
    let c = exe(&p, "connector.exe");
    let file = p.ctx.home.join(".claude.json");
    let before = "{\n  \"zeta\": 1,\n  \"id\": 12345678901234567890123,\n  \"price\": 1.10,\n  \"mcpServers\": {\"other\": {\"command\": \"x\"}},\n  \"alpha\": \"விளையாட்டு\"\n}";
    fs::write(&file, before).unwrap();
    assert_eq!(status(&p, &c, "claude"), "ready");
    aitools::connect(&p.ctx, "claude", &c).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["mcpServers"]["skill-hunter"]["command"], c.to_string_lossy().as_ref());
    assert_eq!(v["mcpServers"]["other"]["command"], "x");
    assert!(text.contains("12345678901234567890123") && text.contains("1.10") && text.contains("விளையாட்டு") && text.find("zeta") < text.find("alpha"), "{text}");
    assert_eq!(status(&p, &c, "claude"), "connected");
    aitools::disconnect(&p.ctx, "claude").unwrap();
    assert_eq!(serde_json::from_str::<Value>(&fs::read_to_string(&file).unwrap()).unwrap(), serde_json::from_str::<Value>(before).unwrap());
    let copies: Vec<_> = fs::read_dir(p.ctx.lib.join("settings-copies")).unwrap().collect();
    assert!(!copies.is_empty());
}

#[test]
fn toml_settings_keep_comments() {
    let p = Place::new();
    let c = exe(&p, "connector.exe");
    fs::create_dir_all(p.ctx.home.join(".codex")).unwrap();
    let file = p.ctx.home.join(".codex/config.toml");
    let before = "# my notes\nmodel = \"x\"   # keep\n\n[mcp_servers.node]\ncommand = 'n'\n\n[windows]\nsandbox = \"y\"\n";
    fs::write(&file, before).unwrap();
    aitools::connect(&p.ctx, "codex", &c).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("# my notes") && text.contains("# keep") && text.contains("[mcp_servers.node]") && text.contains("[mcp_servers.skill-hunter]"), "{text}");
    assert_eq!(status(&p, &c, "codex"), "connected");
    aitools::connect(&p.ctx, "codex", &c).unwrap(); // twice changes nothing
    aitools::disconnect(&p.ctx, "codex").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn every_tool_connects_from_nothing_and_leaves_again() {
    let p = Place::new();
    let c = exe(&p, "connector.exe");
    fs::create_dir_all(p.ctx.home.join(".gemini/config")).unwrap();
    fs::write(p.ctx.home.join(".gemini/config/mcp_config.json"), "").unwrap(); // Antigravity makes an empty file
    let ids: Vec<String> = aitools::list(&p.ctx, &c).iter().map(|t| t["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(ids.len(), 7);
    for id in &ids { aitools::connect(&p.ctx, id, &c).unwrap(); assert_eq!(status(&p, &c, id), "connected", "{id}"); }
    let open: Value = serde_json::from_slice(&fs::read(p.ctx.home.join(".config/opencode/opencode.json")).unwrap()).unwrap();
    assert_eq!(open["mcp"]["servers"]["skill-hunter"]["type"], "local");
    aitools::disconnect_all(&p.ctx);
    for id in &ids { assert_ne!(status(&p, &c, id), "connected", "{id}"); }
}

#[test]
fn damaged_settings_are_left_alone() {
    let p = Place::new();
    let c = exe(&p, "connector.exe");
    fs::create_dir_all(p.ctx.home.join(".codex")).unwrap();
    for (id, file) in [("claude", ".claude.json"), ("codex", ".codex/config.toml")] {
        for bad in ["{ // a comment\n", "[1]", "= x"] {
            fs::write(p.ctx.home.join(file), bad).unwrap();
            if id == "codex" && bad == "[1]" { continue }
            assert!(aitools::connect(&p.ctx, id, &c).unwrap_err().contains("nothing was changed"), "{id} {bad}");
            assert_eq!(fs::read_to_string(p.ctx.home.join(file)).unwrap(), bad);
        }
    }
}

#[test]
fn a_moved_program_is_repaired_and_a_working_one_is_not_touched() {
    let p = Place::new();
    let (old, new) = (exe(&p, "old.exe"), exe(&p, "new.exe"));
    aitools::connect(&p.ctx, "claude", &old).unwrap();
    assert_eq!(status(&p, &new, "claude"), "moved");
    assert!(aitools::repair(&p.ctx, &new).is_empty()); // the old one still works
    fs::remove_file(&old).unwrap();
    assert_eq!(aitools::repair(&p.ctx, &new), ["claude"]);
    assert_eq!(status(&p, &new, "claude"), "connected");
}

#[test]
fn extension_file_holds_the_connector() {
    let p = Place::new();
    let c = exe(&p, "skill-hunter-connector.exe");
    fs::create_dir_all(p.ctx.home.join("Downloads")).unwrap();
    let f = aitools::extension(&p.ctx, &c).unwrap();
    let mut z = zip::ZipArchive::new(fs::File::open(f).unwrap()).unwrap();
    let m: Value = serde_json::from_reader(z.by_name("manifest.json").unwrap()).unwrap();
    assert_eq!(m["server"]["type"], json!("binary"));
    assert!(z.by_name("server/skill-hunter-connector.exe").is_ok());
}
