#![allow(dead_code)]
use serde_json::{Value, json};
use skill_hunter_core::Ctx;
use std::path::PathBuf;

/// A home folder and a library of its own, removed at the end of the test.
pub struct Place { pub dir: tempfile::TempDir, pub ctx: Ctx }

impl Place {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut ctx = Ctx::new(dir.path().join("home"), dir.path().join("home").join("Skill Hunter"));
        std::fs::create_dir_all(ctx.skills_dir()).unwrap();
        // Nothing in a test may reach the internet.
        for a in [&mut ctx.github_api, &mut ctx.github_web, &mut ctx.github_zip, &mut ctx.finder] { *a = "http://127.0.0.1:9".into(); }
        Place { dir, ctx }
    }
    pub fn add(&self, name: &str, about: &str) -> PathBuf { self.add_in(&self.ctx.skills_dir(), name, about) }
    pub fn add_in(&self, folder: &std::path::Path, name: &str, about: &str) -> PathBuf {
        let d = folder.join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("SKILL.md"), format!("---\nname: {name}\ndescription: {about}\n---\nDo it.\n")).unwrap();
        d
    }
    pub fn state(&self) -> Value { serde_json::from_slice(&std::fs::read(self.ctx.lib.join("state.json")).unwrap()).unwrap() }
    pub fn card(&self, id: &str) -> Option<Value> {
        skill_hunter_core::scan::scan(&self.ctx).unwrap()["skills"].as_array().unwrap().iter().find(|s| s["id"] == id).cloned()
    }
    pub fn config(&self, folders: Value) { std::fs::create_dir_all(&self.ctx.lib).unwrap(); std::fs::write(self.ctx.lib.join("config.json"), json!({"folders": folders}).to_string()).unwrap(); }
}

pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, d) in files { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(d).unwrap(); }
    z.finish().unwrap().into_inner()
}

/// A small web server for one test. `reply` gets the method, address and body.
pub fn web(reply: impl Fn(&str, &str, &str) -> (u16, Vec<u8>) + Send + 'static) -> String {
    let s = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = s.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || for mut r in s.incoming_requests() {
        let mut body = String::new();
        let _ = std::io::Read::read_to_string(r.as_reader(), &mut body);
        let (code, data) = reply(r.method().as_str(), r.url(), &body);
        let _ = r.respond(tiny_http::Response::from_data(data).with_status_code(code));
    });
    format!("http://127.0.0.1:{port}")
}
