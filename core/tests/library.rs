mod common;
use common::Place;
use serde_json::json;
use skill_hunter_core::{library::Library, scan, today};
use std::fs;

#[test]
fn header_styles() {
    let f = |t: &str| scan::frontmatter(t).remove("description");
    assert_eq!(f("---\nname: a\ndescription: >\n  One two\n  three.\n---\n").unwrap(), "One two three.");
    assert_eq!(f("---\r\ndescription: \"Quoted: yes\"\r\n---\r\n").unwrap(), "Quoted: yes");
    assert_eq!(f("\u{feff}---\ndescription: |-\n  A\n  B\n---").unwrap(), "A B");
    assert_eq!(f("---\ndescription: https://x.y/z\n---").unwrap(), "https://x.y/z");
    assert!(f("no header").is_none() && f("---\ndescription: never closed\n").is_none());
}

#[test]
fn guesses_and_short_text() {
    assert_eq!(scan::guess("particles", "Three.js particle VFX", None), "3d");
    assert_eq!(scan::guess("zzz", "", None), "tools");
    assert_eq!(scan::short("Says hello. Then more."), "Says hello");
    assert!(scan::short(&"word ".repeat(60)).chars().count() <= 131);
    assert_eq!(scan::short("三国。 二"), "三国。");
}

#[test]
fn wildcards() {
    assert!(scan::wild("*/skills/x*", "a/b/skills/xyz") && scan::wild("", "") && scan::wild("A?c", "abc") && !scan::wild("a?c", "ac") && !scan::wild("*x", "xy"));
}

#[test]
fn version_follows_changes() {
    let p = Place::new();
    let mut last = scan::version(&p.ctx);
    let mut changed = || { let v = scan::version(&p.ctx); let c = v != last; last = v; c };
    assert!(!changed());
    let d = p.add("zz-one", "Edits video clips."); assert!(changed());
    scan::scan(&p.ctx).unwrap(); assert!(!changed()); // reading must not look like a change
    p.add("zz-one", "Edits longer video clips."); assert!(changed());
    fs::create_dir_all(p.ctx.lib.join("cards")).unwrap(); fs::write(p.ctx.lib.join("cards/zz-one.json"), "{}").unwrap(); assert!(changed());
    fs::remove_dir_all(d).unwrap(); assert!(changed());
}

#[test]
fn removed_skill_keeps_its_card() {
    let p = Place::new();
    let d = p.add("zz-one", "Edits video clips.");
    let first = p.card("zz-one").unwrap();
    assert!(first["missing"].is_null());
    fs::remove_dir_all(d).unwrap();
    let gone = p.card("zz-one").unwrap();
    assert!(gone["missing"] == true && gone["what"] == first["what"]);
    p.add("zz-one", "Edits video clips.");
    assert!(p.card("zz-one").unwrap()["missing"].is_null());
}

#[test]
fn new_skill_is_dated_today() {
    let p = Place::new();
    scan::scan(&p.ctx).unwrap();
    p.add("zz-old", "Old files.");
    assert_eq!(p.card("zz-old").unwrap()["added"], today().as_str());
}

#[test]
fn own_text_wins_and_bad_values_are_ignored() {
    let p = Place::new();
    p.add("zz-one", "Edits video clips.");
    fs::create_dir_all(p.ctx.lib.join("cards")).unwrap();
    let file = p.ctx.lib.join("cards/zz-one.json");
    fs::write(&file, json!({"what": "Mine", "tags": "oops", "source": "javascript:alert(1)", "clip": {"src": 1}}).to_string()).unwrap();
    let c = p.card("zz-one").unwrap();
    assert!(c["what"] == "Mine" && c["tags"] == json!([]) && c["source"] == "" && c["clip"].is_null() && c["described"] == true);
    fs::write(&file, "{half").unwrap();
    assert_eq!(p.card("zz-one").unwrap()["what"], "Edits video clips");
}

#[test]
fn extra_folders_hidden_skills_and_broken_settings() {
    let p = Place::new();
    let mine = p.dir.path().join("mine");
    p.add_in(&mine, "hello", "Says hello. Then more."); p.add_in(&mine, "secret", "Hidden."); p.add_in(&mine.join("a/skills"), "deep", "Deep one.");
    p.config(json!([5, {"path": mine.join("nope")}, {"path": null}, {"path": mine, "pattern": "/bad"}, {"path": mine, "hide": ["secret"]}, {"path": mine, "pattern": "*/skills/*/SKILL.md"}]));
    assert_eq!(p.card("hello").unwrap()["what"], "Says hello");
    assert!(p.card("secret").is_none() && p.card("deep").is_some());
    fs::write(p.ctx.lib.join("config.json"), "[]").unwrap();
    assert!(scan::scan(&p.ctx).unwrap()["skills"].is_array());
}

#[test]
fn the_first_folder_wins_when_a_name_repeats() {
    let p = Place::new();
    p.add("same", "From the Claude folder."); p.add_in(&p.ctx.shared_dir(), "same", "From the shared folder."); p.add_in(&p.ctx.shared_dir(), "other", "Only shared.");
    assert_eq!(p.card("same").unwrap()["what"], "From the Claude folder");
    assert_eq!(p.card("other").unwrap()["what"], "Only shared");
}

#[test]
fn understands_plain_questions() {
    let p = Place::new();
    p.add("shorts", "Cuts long videos and streams into vertical clips with captions.");
    p.add("logo-anim", "Animated logo reveals and title intros.");
    p.add("pdf-tools", "Reads and merges PDF documents.");
    p.add("splat", "Renders gaussian splats of 3D scenes.");
    let first = |q: &str| Library::open(&p.ctx).unwrap().rank(q).first().map(|x| x.1["id"].as_str().unwrap().to_string()).unwrap_or_default();
    assert_eq!(first("which of my skills can make a reel from a long stream?"), "shorts");
    assert_eq!(first("I need an intro for my channel"), "logo-anim");
    assert_eq!(first("subtitles"), "shorts"); // another word for captions
    assert_eq!(first("combine two pdfs"), "pdf-tools");
    assert_eq!(first("which skill can make a qqqq for me"), "");
    let lib = Library::open(&p.ctx).unwrap();
    assert!(lib.rank("animated logos")[0].2.contains("“logo”"), "{}", lib.rank("animated logos")[0].2);
}

#[test]
fn damaged_library_is_not_overwritten() {
    let p = Place::new();
    fs::create_dir_all(&p.ctx.lib).unwrap();
    fs::write(p.ctx.lib.join("state.json"), "{half").unwrap();
    assert!(Library::open(&p.ctx).err().unwrap().contains("damaged"));
    assert_eq!(fs::read_to_string(p.ctx.lib.join("state.json")).unwrap(), "{half");
}

#[test]
fn many_writers_lose_nothing() {
    let p = Place::new();
    std::thread::scope(|s| for n in 0..4 {
        let ctx = &p.ctx;
        s.spawn(move || for i in 0..6 { Library::open(ctx).unwrap().create_category(&format!("C{n}-{i}"), "Test").unwrap(); });
    });
    assert_eq!(p.state()["cats"].as_array().unwrap().iter().filter(|c| c["name"].as_str().unwrap().starts_with('C') && c["name"].as_str().unwrap().contains('-')).count(), 24);
}

#[test]
fn a_remark_is_asked_for_and_never_lost() {
    let p = Place::new();
    p.add("zz-one", "Edits video clips.");
    let save = |a| Library::open(&p.ctx).unwrap().save_skill("zz-one", &a, "Claude").unwrap();
    assert!(save(json!({"what": "Cuts clips"}))["ask_the_user_now"].as_str().unwrap().contains("why did you save"));
    let r = save(json!({"remark": "For match intros"}));
    assert!(r["ask_the_user_now"].is_null() && r["remark"] == "For match intros" && r["makes"] == "Cuts clips");
    assert_eq!(save(json!({"remark": "Also for streams"}))["remark"], "For match intros\nAlso for streams");
    assert_eq!(Library::open(&p.ctx).unwrap().waiting()["need_the_users_remark"], json!([]));
}
