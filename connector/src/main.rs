//! Started by Claude, Codex, Antigravity and other AI tools. Everything it does is in core/src/mcp.rs.
use skill_hunter_core::{Ctx, VERSION, aitools, mcp::Connector};
use std::io::{BufRead, IsTerminal, Write};

fn main() {
    let ctx = Ctx::from_env();
    match std::env::args().nth(1).as_deref() {
        Some("--version") => return println!("{VERSION}"),
        Some("--disconnect-all") => return aitools::disconnect_all(&ctx), // the uninstaller
        Some("--check-place") => std::process::exit(if redirected() { 3 } else { 0 }), // the installer
        Some(_) => return eprintln!("Skill Hunter's connector. AI tools start it by themselves. Open Skill Hunter and see AI tools."),
        None => {}
    }
    if std::io::stdin().is_terminal() { eprintln!("This is Skill Hunter's connector. AI tools start it by themselves. Open Skill Hunter and see AI tools."); }
    let mut connector = Connector::new(ctx);
    let (mut input, mut out, mut line) = (std::io::stdin().lock(), std::io::stdout().lock(), vec![]);
    while input.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        if !line.trim_ascii().is_empty() && let Some(reply) = connector.message(&line) {
            let mut text = reply.to_string().into_bytes();
            text.push(b'\n');
            if out.write_all(&text).and_then(|()| out.flush()).is_err() { return }
        }
        line.clear();
    }
}

/// Programs started by a packaged app, such as Claude, get a private copy of AppData. An app installed there would be hidden from the user.
fn redirected() -> bool {
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from) else { return false };
    let probe = dir.join(format!("skill-hunter-check-{}", std::process::id()));
    if std::fs::write(&probe, b"").is_err() { return false }
    let real = std::fs::canonicalize(&probe).map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    let _ = std::fs::remove_file(&probe);
    real.contains("\\packages\\") && real.contains("\\localcache\\")
}
