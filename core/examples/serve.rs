//! Runs the screens in a normal browser, without the desktop window: cargo run -p skill-hunter-core --example serve
use skill_hunter_core::{Ctx, server};

fn main() {
    let ctx = Ctx::from_env();
    let connector = std::env::current_exe().unwrap().with_file_name("../skill-hunter-connector.exe");
    let port = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(server::PORT);
    let run = server::start(server::App { ctx, connector: dunce::simplified(&connector).into(), desk: Box::new(server::Browser) }, port).unwrap();
    println!("Skill Hunter: http://localhost:{}", run.port);
    loop { std::thread::park(); }
}
