//! Everything Skill Hunter does, shared by the app window and the connector that AI tools start.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub mod aitools;
pub mod backup;
pub mod insight;
pub mod install;
pub mod library;
pub mod mcp;
pub mod media;
pub mod online;
pub mod pack;
pub mod scan;
pub mod server;
pub mod store;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The error text is written for the person using the app: it says what went wrong and what to do.
pub type Res<T> = Result<T, String>;

/// Where things live. Tests use their own copy, so they never touch a real library.
#[derive(Clone, Debug)]
pub struct Ctx {
    pub home: PathBuf,
    pub lib: PathBuf,
    pub github_api: String,
    pub github_web: String,
    pub github_zip: String,
    pub finder: String,
    /// Only for tests. Otherwise the sign-in comes from Git's own password store and is never saved here.
    pub github_token: Option<String>,
}

impl Ctx {
    pub fn new(home: PathBuf, lib: PathBuf) -> Self {
        Ctx {
            home,
            lib,
            github_api: "https://api.github.com".into(),
            github_web: "https://github.com".into(),
            github_zip: "https://codeload.github.com".into(),
            finder: "https://skills.sh".into(),
            github_token: None,
        }
    }

    /// The library sits in the user's own folder and never in AppData: programs started by a packaged app
    /// such as Claude get a private copy of AppData, so the gallery would not see what they save there.
    pub fn from_env() -> Self {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = var("SKILL_HUNTER_HOME").or_else(|| var("USERPROFILE")).or_else(|| var("HOME")).unwrap_or_else(|| PathBuf::from("."));
        let lib = var("SKILL_HUNTER_LIBRARY").unwrap_or_else(|| home.join("Skill Hunter"));
        Ctx::new(home, lib)
    }

    pub fn skills_dir(&self) -> PathBuf { self.home.join(".claude").join("skills") }
    pub fn shared_dir(&self) -> PathBuf { self.home.join(".agents").join("skills") }

    /// `~/x` becomes a folder inside the home folder.
    pub fn expand(&self, path: &str) -> PathBuf {
        match path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
            Some(rest) => self.home.join(rest),
            None if path == "~" => self.home.clone(),
            None => PathBuf::from(path),
        }
    }
}

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
pub fn today() -> String { chrono::Local::now().format("%Y-%m-%d").to_string() }
pub fn date_of(t: SystemTime) -> String { chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d").to_string() }
pub fn stamp() -> String { chrono::Local::now().format("%Y%m%d-%H%M%S").to_string() }

/// Finds a program the way the command line does.
pub fn which(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    let ends: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT".into()).split(';').map(|e| e.to_lowercase()).collect()
    } else { vec![String::new()] };
    std::env::split_paths(&paths).filter(|dir| dir.is_absolute()).find_map(|dir| ends.iter().map(|e| dir.join(format!("{name}{e}"))).find(|p| p.is_file()))
}

/// A child process without a flashing console window.
pub fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Runs a program with optional input and a time limit. Gives back its output, or its error text.
pub fn run(mut c: Command, input: Option<&[u8]>, limit: Duration) -> Res<Vec<u8>> {
    use std::io::{Read, Write};
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("Could not start {}: {e}", c.get_program().to_string_lossy()))?;
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let read_out = std::thread::spawn(move || { let mut b = vec![]; let _ = out.read_to_end(&mut b); b });
    let read_err = std::thread::spawn(move || { let mut b = vec![]; let _ = err.read_to_end(&mut b); b });
    let feed = input.map(|data| {
        let (mut pipe, data) = (child.stdin.take().unwrap(), data.to_vec());
        std::thread::spawn(move || { let _ = pipe.write_all(&data); })
    });
    let end = Instant::now() + limit;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if Instant::now() > end => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("That took too long and was stopped".into());
            }
            None => std::thread::sleep(Duration::from_millis(15)),
        }
    };
    if let Some(f) = feed { let _ = f.join(); }
    let (out, err) = (read_out.join().unwrap_or_default(), read_err.join().unwrap_or_default());
    if status.success() { return Ok(out); }
    let text = String::from_utf8_lossy(&err);
    Err(text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("No reason given").trim().chars().take(300).collect())
}

/// Every file below a folder, as paths inside it with forward slashes. Links are not followed and tool leftovers are skipped.
pub fn files_in(root: &Path) -> Vec<(String, std::fs::Metadata)> {
    const SKIP: [&str; 6] = [".git", "node_modules", "__pycache__", ".venv", "venv", ".pytest_cache"];
    let mut out = vec![];
    let mut todo = vec![(root.to_path_buf(), String::new(), 0)];
    while let Some((dir, inside, depth)) = todo.pop() {
        let Ok(items) = std::fs::read_dir(&dir) else { continue };
        for item in items.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            let rel = if inside.is_empty() { name.clone() } else { format!("{inside}/{name}") };
            let Ok(meta) = std::fs::symlink_metadata(item.path()) else { continue };
            if is_link(&meta) { continue }
            if meta.is_dir() {
                if depth < 24 && !SKIP.contains(&name.as_str()) { todo.push((item.path(), rel, depth + 1)); }
            } else if meta.is_file() { out.push((rel, meta)); }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// True for symbolic links and for Windows junctions.
pub fn is_link(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    { meta.file_type().is_symlink() }
}

/// Copies a folder without its links and tool leftovers.
pub fn copy_dir(from: &Path, to: &Path) -> Res<()> {
    std::fs::create_dir_all(to).map_err(|e| format!("Could not make {}: {e}", to.display()))?;
    for (rel, _) in files_in(from) {
        let target = to.join(&rel);
        if let Some(dir) = target.parent() { std::fs::create_dir_all(dir).map_err(|e| e.to_string())?; }
        std::fs::copy(from.join(&rel), &target).map_err(|e| format!("Could not copy {rel}: {e}"))?;
    }
    Ok(())
}

/// Shows a file in the file manager.
pub fn reveal(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
    }
    #[cfg(target_os = "macos")]
    { let _ = Command::new("open").arg("-R").arg(path).spawn(); }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    { let _ = Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn(); }
}

/// A folder or file name that is safe on every system.
pub fn safe_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    let base = low.split('.').next().unwrap_or("");
    let reserved = ["con", "prn", "aux", "nul"].contains(&base) || (base.len() == 4 && (base.starts_with("com") || base.starts_with("lpt")) && base.as_bytes()[3].is_ascii_digit());
    !name.is_empty() && name.len() <= 100 && !reserved && !name.starts_with('.') && !name.ends_with(['.', ' ']) && name.trim() == name
        && !name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_names_are_refused() {
        for bad in ["", "..", ".git", "a/b", "a\\b", "c:x", "nul", "COM1", "a.", " a", "x?"] { assert!(!safe_name(bad), "{bad}"); }
        for good in ["neon-titles", "3d", "விளையாட்டு", "a b.c", "com-tools"] { assert!(safe_name(good), "{good}"); }
    }

    #[test]
    fn a_stuck_program_is_stopped() {
        let mut c = quiet(if cfg!(windows) { "ping" } else { "sleep" });
        if cfg!(windows) { c.args(["-n", "20", "127.0.0.1"]); } else { c.arg("20"); }
        assert!(run(c, None, Duration::from_millis(200)).unwrap_err().contains("too long"));
    }
}
