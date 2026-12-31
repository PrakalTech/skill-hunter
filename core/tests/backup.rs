//! A full backup and restore with real Git, against a pretend GitHub.
mod common;
use common::{Place, web};
use serde_json::{Value, json};
use skill_hunter_core::{backup, install, library::Library};
use std::fs;
use std::process::Command;
use std::sync::{Arc, Mutex};

/// One program makes one backup at a time, so these tests take turns.
static TURN: Mutex<()> = Mutex::new(());

struct Hub { api: String, remote: tempfile::TempDir, private: Arc<Mutex<bool>> }

fn hub() -> Hub {
    let remote = tempfile::tempdir().unwrap();
    let repo = remote.path().join("me/skill-hunter-backups.git");
    let private = Arc::new(Mutex::new(true));
    let (r, p) = (repo.clone(), private.clone());
    let api = web(move |method, url, body| {
        let info = || json!({"private": *p.lock().unwrap(), "size": 1}).to_string().into_bytes();
        match (method, url) {
            ("GET", "/user") => (200, json!({"login": "me"}).to_string().into_bytes()),
            ("POST", "/user/repos") => {
                assert_eq!(serde_json::from_str::<Value>(body).unwrap()["private"], true);
                fs::create_dir_all(&r).unwrap();
                assert!(Command::new("git").args(["init", "-q", "--bare", "-b", "main"]).arg(&r).status().unwrap().success());
                (201, info())
            }
            ("GET", "/repos/me/skill-hunter-backups") => if r.exists() { (200, info()) } else { (404, b"{}".to_vec()) },
            ("GET", u) if u.ends_with("contents/library.json") => {
                let ok = Command::new("git").arg("--git-dir").arg(&r).args(["cat-file", "-e", "main:library.json"]).output().unwrap().status.success();
                (if ok { 200 } else { 404 }, b"{}".to_vec())
            }
            ("GET", "/repos/me/skill-hunter-backups/git/trees/main?recursive=1") => {
                let out = Command::new("git").arg("--git-dir").arg(&r).args(["ls-tree", "-r", "-l", "-z", "main"]).output().unwrap().stdout;
                let rows: Vec<Value> = String::from_utf8(out).unwrap().split('\0').filter_map(|l| { let (m, p) = l.split_once('\t')?; let m: Vec<&str> = m.split_whitespace().collect(); Some(json!({"path": p, "type": m[1], "sha": m[2], "size": m[3].parse::<u64>().unwrap()})) }).collect();
                (200, json!({"tree": rows, "truncated": false}).to_string().into_bytes())
            }
            ("GET", u) if u.contains("/git/blobs/") => {
                let data = Command::new("git").arg("--git-dir").arg(&r).args(["cat-file", "blob", u.rsplit('/').next().unwrap()]).output().unwrap().stdout;
                (200, json!({"content": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data)}).to_string().into_bytes())
            }
            _ => (404, b"{}".to_vec()),
        }
    });
    Hub { api, remote, private }
}

fn pc(h: &Hub) -> Place {
    let mut p = Place::new();
    p.ctx.github_api = h.api.clone();
    p.ctx.github_web = h.remote.path().to_string_lossy().replace('\\', "/");
    p.ctx.github_token = Some("test".into());
    p
}

fn join(p: &Place) -> Value { let w = backup::who(&p.ctx, "").unwrap(); backup::connect(&p.ctx, w["login"].as_str().unwrap(), "").unwrap() }
fn remote(h: &Hub, args: &[&str]) -> String { String::from_utf8_lossy(&Command::new("git").arg("--git-dir").arg(h.remote.path().join("me/skill-hunter-backups.git")).args(args).output().unwrap().stdout).into_owned() }

#[test]
fn everything_comes_back_on_a_new_pc() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let h = hub();
    let a = pc(&h);
    let d = a.add("eyes", "Watches videos.");
    fs::create_dir_all(d.join("scripts")).unwrap();
    fs::write(d.join("scripts/run.py"), "print('hi')\r\n").unwrap(); // Windows line ends must survive
    fs::write(d.join(".env"), "SECRET=1").unwrap();
    fs::write(d.join("keys.txt"), format!("sk-ant-{}", "x".repeat(40))).unwrap();
    a.add("titles", "Makes titles.");
    Library::open(&a.ctx).unwrap().create_category("Tamil reels", "x").unwrap();
    Library::open(&a.ctx).unwrap().save_skill("eyes", &json!({"remark": "விளையாட்டு clips", "category": "Tamil reels", "what": "Sees videos"}), "x").unwrap();
    fs::create_dir_all(a.ctx.lib.join("media")).unwrap(); fs::write(a.ctx.lib.join("media/demo-eyes.jpg"), b"\xff\xd8\xff").unwrap();

    assert_eq!(join(&a)["waiting"], false);
    let r = backup::back_up(&a.ctx).unwrap();
    let left: Vec<&str> = r["skipped"].as_array().unwrap().iter().map(|s| s["file"].as_str().unwrap()).collect();
    assert_eq!(left, ["skills/eyes/.env", "skills/eyes/keys.txt"]);
    let files = remote(&h, &["ls-tree", "-r", "--name-only", "main"]);
    assert!(files.contains("skills/eyes/scripts/run.py") && files.contains("demos/demo-eyes.jpg") && files.contains("README.md") && !files.contains(".env") && !files.contains("keys.txt"), "{files}");
    assert!(!remote(&h, &["log", "-p", "main"]).contains("sk-ant-"));

    // Nothing changed, so nothing is sent
    assert_eq!(backup::back_up(&a.ctx).unwrap()["sent"], 0);
    assert_eq!(remote(&h, &["rev-list", "--count", "main"]).trim(), "1");
    // One change, one new version, with its name in the history
    fs::write(d.join("SKILL.md"), "---\nname: eyes\ndescription: Watches longer videos.\n---\n").unwrap();
    backup::back_up(&a.ctx).unwrap();
    assert!(remote(&h, &["log", "--format=%s", "main"]).starts_with("Back up eyes"));
    let v = backup::versions(&a.ctx, "eyes");
    assert_eq!(v.len(), 2);
    let old = backup::old_version(&a.ctx, "eyes", v[1]["commit"].as_str().unwrap()).unwrap();
    assert_eq!(old["skills"][0]["what"], "Watches videos");
    // A skill removed from the PC stays in the backup
    install::remove(&a.ctx, "titles").unwrap();
    backup::back_up(&a.ctx).unwrap();
    assert!(remote(&h, &["ls-tree", "-r", "--name-only", "main"]).contains("skills/titles/SKILL.md"));
    assert!(remote(&h, &["show", "main:README.md"]).contains("Removed from the PC, kept here"));

    // The new PC: nothing is uploaded over the old backup until the user decides
    let b = pc(&h);
    assert_eq!(join(&b)["waiting"], true);
    assert!(backup::back_up(&b.ctx).unwrap_err().contains("already a backup"));
    let c = backup::contents(&b.ctx).unwrap();
    assert_eq!((c["skills"].as_array().unwrap().len(), &c["remarks"]), (2, &json!(1)));
    let r = backup::restore(&b.ctx, &["eyes".into(), "titles".into()], true).unwrap();
    assert_eq!(r["back"], json!(["eyes", "titles"]));
    assert_eq!(fs::read(b.ctx.skills_dir().join("eyes/scripts/run.py")).unwrap(), b"print('hi')\r\n");
    let card = b.card("eyes").unwrap();
    assert!(card["what"] == "Sees videos" && b.state()["notes"]["eyes"] == "விளையாட்டு clips" && b.ctx.lib.join("media/demo-eyes.jpg").exists());
    assert_eq!(Library::open(&b.ctx).unwrap().find_skills("", "Tamil reels", 5).unwrap()["found"], 1);
    // Both PCs can use the same backup in turn
    b.add("third", "Third one.");
    backup::back_up(&b.ctx).unwrap();
    a.add("fourth", "Fourth one.");
    backup::back_up(&a.ctx).unwrap();
    let files = remote(&h, &["ls-tree", "-r", "--name-only", "main"]);
    assert!(files.contains("skills/third/") && files.contains("skills/fourth/"));
    // Restoring again never writes over a skill that is there
    assert_eq!(backup::restore(&b.ctx, &["eyes".into()], false).unwrap()["kept"], json!(["eyes"]));
}

#[test]
fn a_public_repository_gets_nothing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let h = hub();
    let a = pc(&h);
    a.add("eyes", "Watches videos.");
    join(&a);
    *h.private.lock().unwrap() = false;
    assert!(backup::back_up(&a.ctx).unwrap_err().contains("public"));
    assert_eq!(remote(&h, &["rev-list", "--all", "--count"]).trim(), "0");
    assert!(backup::status(&a.ctx)["error"].as_str().unwrap().contains("public"));
    assert!(backup::connect(&pc(&h).ctx, "me", "").unwrap_err().contains("public"));
    assert!(backup::connect(&a.ctx, "someone-else", "").is_err());
}

#[test]
fn keys_are_recognised_and_normal_text_is_not() {
    for k in [format!("t = \"ghp_{}\"", "aB3d".repeat(9)), "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA".into(), "AKIAABCDEFGHIJKLMNOP".into()] { assert!(backup::holds_key(k.as_bytes()).is_some(), "{k}"); }
    for k in ["Set sk-ant-... in your settings", "ghp_xxx", "a normal sentence with task-management-and-other-long-words-inside-of-it", "-----BEGIN PRIVATE KEY-----"] { assert!(backup::holds_key(k.as_bytes()).is_none(), "{k}"); }
    assert!(backup::private_name("a/.env") && backup::private_name(".env.local") && !backup::private_name(".env.example") && !backup::private_name("environment.md"));
}
