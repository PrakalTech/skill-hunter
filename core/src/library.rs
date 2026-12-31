//! The user's library as the AI tools see it: search, categories, packs and cards. Nothing here deletes a skill or a remark.
use crate::scan::{folders, is_link, scan};
use crate::store::{Lock, lock, read_json, read_state, text, texts, write_json, write_state};
use crate::{Ctx, Res, now};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

const SMALL: &str = "a an and any best can could do does for from get give good have help how i if in into is it its like look looking make makes making me my need new of on one or our please should skill skills some something that the them there these this to tool use used using want we what when where which with would you your";
/// Words people use for the same thing. A match through one of these counts for less than the word itself.
const ALIKE: [&str; 22] = [
    "reel short vertical tiktok story 9:16", "intro title opener logo reveal", "caption subtitle", "animation animate motion kinetic",
    "upscale enhance restore sharpen quality", "voice voiceover narration speech dub", "website site page landing web frontend", "clip cut highlight trim",
    "chart graph data infographic number", "3d three.js threejs blender model mesh", "slide presentation deck", "effect vfx particle",
    "explain explainer tutorial teach lesson", "poster banner thumbnail flyer", "copy recreate rebuild clone reverse", "music song sound audio",
    "stream overlay esports tournament obs gaming", "storyboard script scene film cinematic movie", "resume cv", "document doc report pdf", "analyse analyze watch breakdown study", "merge combine join mix",
];

fn stem(w: &str) -> String {
    for end in ["ations", "ation", "ings", "ing", "ies", "ers", "ed", "es", "er", "s"] {
        if let Some(cut) = w.strip_suffix(end) && cut.chars().count() >= if end == "s" { 3 } else { 4 } { return cut.trim_end_matches('e').to_string(); }
    }
    w.trim_end_matches('e').to_string()
}

pub fn words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in s.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '.' || c == ':' || c == '_' || c as u32 >= 0x300)) {
        let w = w.trim_matches(['.', ':', '_']);
        if w.chars().count() > 1 && !out.iter().any(|x| x == w) { out.push(w.to_string()); }
    }
    out
}

pub struct Library {
    pub ctx: Ctx,
    pub gallery: Value,
    pub state: Map<String, Value>,
    pub skills: Vec<Value>,
    _lock: Lock,
}

impl Library {
    /// Loads everything and keeps the library locked while this value lives, so nothing else can save in between.
    pub fn open(ctx: &Ctx) -> Res<Self> {
        let held = lock(ctx)?;
        let (mut gallery, mut state) = (scan(ctx)?, read_state(ctx)?);
        for (key, empty) in [("notes", json!({})), ("cat", json!({})), ("fav", json!([])), ("gone", json!([]))] {
            let ok = state.get(key).is_some_and(|v| std::mem::discriminant(v) == std::mem::discriminant(&empty));
            if !ok { state.insert(key.into(), empty); }
        }
        for (key, from) in [("cats", "categories"), ("packs", "packs")] {
            if !state.get(key).is_some_and(Value::is_array) { state.insert(key.into(), gallery[from].clone()); }
        }
        let gone: HashSet<String> = texts(&json!({"g": state["gone"]}), "g").into_iter().collect();
        let skills = gallery["skills"].take().as_array().cloned().unwrap_or_default().into_iter()
            .filter(|s| !(s["missing"] == true && gone.contains(text(s, "id")))).collect();
        Ok(Library { ctx: ctx.clone(), gallery, state, skills, _lock: held })
    }

    /// `say` is shown in the open gallery for a moment.
    pub fn save(&mut self, say: String) -> Res<()> {
        self.state.insert("last".into(), json!({"text": say, "at": now() as f64 + rand_part()}));
        write_state(&self.ctx, &mut self.state).map(|_| ())
    }

    pub fn list(&self, key: &str) -> &Vec<Value> { self.state[key].as_array().expect("open() makes sure of this") }
    fn list_mut(&mut self, key: &str) -> &mut Vec<Value> { self.state[key].as_array_mut().expect("open() makes sure of this") }
    pub fn note(&self, id: &str) -> &str { text(&self.state["notes"], id) }

    pub fn skill(&self, name: &str) -> Res<&Value> {
        let want = name.trim().to_lowercase();
        if let Some(s) = self.skills.iter().find(|s| text(s, "id").to_lowercase() == want) { return Ok(s); }
        let mut near: Vec<(f64, &str)> = self.skills.iter().map(|s| (alike(&want, &text(s, "id").to_lowercase()), text(s, "id"))).filter(|x| x.0 >= 0.5).collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        let near = near.iter().take(3).map(|x| x.1).collect::<Vec<_>>().join(", ");
        let places = folders(&self.ctx).iter().map(|f| f.path.display().to_string()).collect::<Vec<_>>().join("; ");
        Err(format!("No installed skill is called '{name}'.{} A skill must be a folder with a SKILL.md in one of these places: {places}", if near.is_empty() { String::new() } else { format!(" Close names: {near}.") }))
    }

    pub fn category(&self, name: &str) -> Res<&Value> {
        let want = name.trim().to_lowercase();
        self.list("cats").iter().find(|c| text(c, "name").to_lowercase() == want || text(c, "id").to_lowercase() == want).ok_or_else(|| {
            let all = self.list("cats").iter().map(|c| text(c, "name")).collect::<Vec<_>>().join(", ");
            format!("There is no category called '{name}'. Categories: {all}. Use one of these, or call create_category first")
        })
    }

    fn pack_of(&self, id: &str) -> Option<&Value> { self.list("packs").iter().find(|p| texts(p, "skills").iter().any(|x| x == id)) }

    fn leave_packs(&mut self, id: &str) {
        for p in self.list_mut("packs") { if let Some(a) = p["skills"].as_array_mut() { a.retain(|x| x != id); } }
    }

    /// The one place a skill is kept: a pack or a category.
    pub fn home(&self, s: &Value) -> String {
        let id = text(s, "id");
        if let Some(p) = self.pack_of(id) { return format!("{} (pack)", text(p, "name")); }
        let cat = self.state["cat"][id].as_str().unwrap_or(text(s, "cat"));
        self.list("cats").iter().find(|c| text(c, "id") == cat).map(|c| text(c, "name").to_string()).unwrap_or_else(|| "No category".into())
    }

    pub fn brief(&self, s: &Value) -> Value {
        let id = text(s, "id");
        let mut out = json!({"skill": id, "makes": s["what"], "kept_in": self.home(s), "remark": self.note(id), "use_it_when": s["when"], "prompt": s["prompt"],
            "tags": s["tags"], "source": s["source"], "folder": s["path"], "has_demo": !s["clip"].is_null()});
        if s["missing"] == true { out["warning"] = json!("Not in its folder any more. It has to be installed again, or restored from the backup, before use."); }
        if s["resting"] == true { out["warning"] = json!("Resting: the user switched it off. Ask before using it."); }
        out.as_object_mut().unwrap().retain(|_, v| v != "" && v != &json!([]));
        out
    }

    /// Best match first, each with a short reason. Understands plain questions, word endings and words that mean the same.
    pub fn rank(&self, query: &str) -> Vec<(f64, &Value, String)> {
        let small: HashSet<&str> = SMALL.split(' ').collect();
        let asked: Vec<String> = words(query).into_iter().filter(|w| !small.contains(w.as_str())).collect();
        if asked.is_empty() { return vec![]; }
        const FIELDS: [(&str, f64); 7] = [("name", 4.0), ("tags", 3.0), ("your remark", 3.0), ("what it makes", 2.5), ("when to use it", 2.0), ("category", 1.5), ("description", 1.0)];
        let docs: Vec<Vec<Vec<(String, String)>>> = self.skills.iter().map(|s| {
            [text(s, "id").replace(['-', '_'], " "), texts(s, "tags").join(" "), self.note(text(s, "id")).to_string(), text(s, "what").to_string(), texts(s, "when").join(" "), self.home(s), text(s, "about").to_string()]
                .iter().map(|f| words(f).into_iter().map(|w| (stem(&w), w)).collect()).collect()
        }).collect();
        struct Want { word: String, stem: String, alike: Vec<String>, rare: f64 }
        let wants: Vec<Want> = asked.iter().map(|w| {
            let st = stem(w);
            let alike = ALIKE.iter().filter(|g| g.split(' ').any(|x| stem(x) == st)).flat_map(|g| g.split(' ')).map(stem).filter(|x| *x != st).collect();
            let seen = docs.iter().filter(|d| d.iter().flatten().any(|x| x.0 == st)).count() as f64;
            Want { word: w.clone(), stem: st, alike, rare: ((docs.len() as f64 + 1.0) / (seen + 1.0)).ln() + 0.35 }
        }).collect();
        let mut out = vec![];
        for (s, doc) in self.skills.iter().zip(&docs) {
            let (mut total, mut hits, mut why): (f64, usize, Vec<(f64, String, &str)>) = (0.0, 0, vec![]);
            for w in &wants {
                let mut best = (0.0, String::new(), "");
                for (field, (label, weight)) in doc.iter().zip(FIELDS) {
                    for (st, word) in field {
                        let fit = if *word == w.word { 1.0 } else if *st == w.stem { 0.9 }
                            else if w.stem.chars().count() > 3 && st.starts_with(&w.stem) { 0.7 } else if w.alike.contains(st) { 0.4 } else { continue };
                        if fit * weight > best.0 { best = (fit * weight, word.clone(), label); }
                    }
                }
                if best.0 > 0.0 { hits += 1; total += best.0 * w.rare; why.push((best.0 * w.rare, best.1, best.2)); }
            }
            if hits == 0 { continue }
            total *= hits as f64 / wants.len() as f64;
            why.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut reasons: Vec<String> = vec![];
            for (_, word, label) in why.iter().take(3) {
                match reasons.iter_mut().find(|r| r.ends_with(&format!(" in {label}"))) {
                    Some(r) => { if !r.contains(&format!("“{word}”")) { *r = r.replace(" in ", &format!(", “{word}” in ")); } }
                    None => reasons.push(format!("“{word}” in {}", if *label == "your remark" { "your remark".to_string() } else { label.to_string() })),
                }
            }
            out.push((total, s, reasons.join(", ")));
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| text(a.1, "id").cmp(text(b.1, "id"))));
        let top = out.first().map(|x| x.0).unwrap_or(0.0);
        out.retain(|x| x.0 >= top * 0.18);
        out
    }

    // ---------- what the connector offers ----------
    pub fn find_skills(&self, query: &str, category: &str, limit: usize) -> Res<Value> {
        let want = category.trim().to_lowercase();
        if !want.is_empty() && !self.list("packs").iter().any(|p| text(p, "name").to_lowercase() == want) { self.category(category)?; }
        let inside = |s: &Value| { let h = self.home(s).to_lowercase(); want.is_empty() || h == want || h == format!("{want} (pack)") };
        let small: HashSet<&str> = SMALL.split(' ').collect();
        let asked = words(query).iter().any(|w| !small.contains(w.as_str()));
        let list: Vec<Value> = if asked {
            self.rank(query).into_iter().filter(|x| inside(x.1)).map(|(_, s, why)| { let mut b = self.brief(s); b["why"] = json!(why); b }).collect()
        } else { self.skills.iter().filter(|s| inside(s)).map(|s| self.brief(s)).collect() };
        Ok(json!({"found": list.len(), "skills": list.into_iter().take(limit).collect::<Vec<_>>()}))
    }

    pub fn list_categories(&self) -> Value {
        let mut count: HashMap<String, usize> = HashMap::new();
        for s in &self.skills { *count.entry(self.home(s)).or_default() += 1; }
        let n = |name: &str| count.get(name).copied().unwrap_or(0);
        json!({"categories": self.list("cats").iter().map(|c| json!({"name": c["name"], "skills": n(text(c, "name"))})).collect::<Vec<_>>(),
            "packs": self.list("packs").iter().map(|p| json!({"name": p["name"], "note": text(p, "note"), "skills": p["skills"]})).collect::<Vec<_>>(),
            "without_category": n("No category")})
    }

    pub fn create_category(&mut self, name: &str, who: &str) -> Res<Value> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() { return Err("The category needs a name".into()); }
        if let Some(old) = self.list("cats").iter().find(|c| text(c, "name").to_lowercase() == name.to_lowercase()) {
            return Ok(json!({"category": old["name"], "result": "It already exists, so nothing changed."}));
        }
        let id = new_id(&name, self.list("cats"));
        self.list_mut("cats").push(json!({"id": id, "name": name}));
        self.save(format!("{who} made the category {name}"))?;
        Ok(json!({"category": name, "result": "Created."}))
    }

    /// Everything is checked before anything changes. Fields that are left out stay as they are.
    pub fn save_skill(&mut self, skill: &str, a: &Value, who: &str) -> Res<Value> {
        let mut s = self.skill(skill)?.clone();
        let id = text(&s, "id").to_string();
        let cat = if text(a, "category").trim().is_empty() { None } else { Some(text(self.category(text(a, "category"))?, "id").to_string()) };
        let source = text(a, "source").trim();
        if !source.is_empty() && !is_link(source) { return Err("source must be a web link that starts with https://".into()); }
        let mut card = Map::new();
        for k in ["what", "prompt", "source", "kind"] { if !text(a, k).trim().is_empty() { card.insert(k.into(), json!(text(a, k).trim())); } }
        for k in ["when", "tags"] { if !texts(a, k).is_empty() { card.insert(k.into(), json!(texts(a, k))); } }
        if !card.is_empty() { edit_card(&self.ctx, &id, card.clone())?; }
        if let Some(c) = &cat {
            self.leave_packs(&id);
            self.state["cat"][&id] = json!(c);
        }
        let (note, old) = (text(a, "remark").trim().to_string(), self.note(&id).to_string());
        if !note.is_empty() && !old.contains(&note) {
            self.state["notes"][&id] = json!(if a["replace_remark"] == true || old.is_empty() { note } else { format!("{old}\n{note}") });
        }
        let say = if cat.is_some() { format!("{who} filed {id} in {}", self.home(&s)) } else { format!("{who} updated {id}") };
        self.save(say)?;
        s.as_object_mut().unwrap().extend(card);
        let mut out = self.brief(&s);
        out["result"] = json!("Saved.");
        if self.note(&id).is_empty() {
            out["ask_the_user_now"] = json!(format!("There is no remark for {id} yet. Ask the user: why did you save this one, and where will you use it? Then call save_skill again with their exact words as remark. If they skip, leave it empty. Never write it for them."));
        }
        Ok(out)
    }

    pub fn create_pack(&mut self, name: &str, skills: &[String], note: &str, who: &str) -> Res<Value> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() { return Err("The pack needs a name".into()); }
        let mut ids: Vec<String> = vec![];
        for s in skills { let id = text(self.skill(s)?, "id").to_string(); if !ids.contains(&id) { ids.push(id); } }
        if ids.is_empty() { return Err("Name at least one skill for the pack".into()); }
        let at = self.list("packs").iter().position(|p| text(p, "name").to_lowercase() == name.to_lowercase());
        let made = at.is_none();
        let at = at.unwrap_or_else(|| {
            let id = new_id(&name, self.list("packs"));
            self.list_mut("packs").push(json!({"id": id, "name": name, "note": "", "skills": []}));
            self.list("packs").len() - 1
        });
        let mut keep = texts(&self.list("packs")[at], "skills");
        keep.extend(ids.iter().filter(|i| !keep.contains(i)).cloned().collect::<Vec<_>>());
        for i in &ids { self.leave_packs(i); }
        let pack = &mut self.list_mut("packs")[at];
        pack["skills"] = json!(keep);
        if !note.trim().is_empty() { pack["note"] = json!(note.trim()); }
        let title = text(pack, "name").to_string();
        self.save(format!("{who} {} {title}", if made { "made the pack" } else { "added to the pack" }))?;
        Ok(json!({"result": if made { "Created." } else { "Added to the pack that was already there." }, "pack": title, "skills": keep,
            "good_to_know": "A skill is kept in one place, so these left their category or old pack."}))
    }

    /// Skills that still need something, so an AI tool can offer to finish them.
    pub fn waiting(&self) -> Value {
        let here = || self.skills.iter().filter(|s| s["missing"] != true && s["resting"] != true);
        let ids = |f: &dyn Fn(&Value) -> bool| here().filter(|s| f(s)).map(|s| text(s, "id")).collect::<Vec<_>>();
        json!({"need_a_description": ids(&|s| s["described"] != true), "need_the_users_remark": ids(&|s| self.note(text(s, "id")).is_empty()), "need_a_demo": ids(&|s| s["clip"].is_null()),
            "how": "Description: read_skill, then save_skill with what, when, prompt, tags and category. Remark: ask the user and save their exact words. Demo: only after the user agrees, make a short sample with the skill, then attach_demo."})
    }
}

/// Two saves in one second must still look different to an open page.
fn rand_part() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| (d.subsec_millis() as f64) / 1000.0).unwrap_or(0.0) }

/// Changes only the given fields of a card. A damaged card is left alone.
pub fn edit_card(ctx: &Ctx, id: &str, changes: Map<String, Value>) -> Res<()> {
    let file = ctx.lib.join("cards").join(format!("{id}.json"));
    let mut card = read_json(&file, json!({}));
    if card == json!({}) && std::fs::read_to_string(&file).is_ok_and(|t| !matches!(t.trim(), "" | "{}")) { return Err(format!("{} is damaged. Fix or remove it first", file.display())); }
    for (k, v) in changes { if v.is_null() { card.as_object_mut().unwrap().remove(&k); } else { card[k] = v; } }
    write_json(&file, &card)
}

pub fn slug(name: &str) -> String {
    let s: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c as u32 >= 0x300 { c } else { ' ' }).collect();
    Some(s.split_whitespace().collect::<Vec<_>>().join("-")).filter(|s| !s.is_empty()).unwrap_or_else(|| "item".into())
}

pub fn new_id(name: &str, used: &[Value]) -> String {
    let base = slug(name);
    let taken = |id: &str| id == "none" || used.iter().any(|x| text(x, "id") == id);
    let (mut id, mut n) = (base.clone(), 2);
    while taken(&id) { id = format!("{base}-{n}"); n += 1; }
    id
}

/// How alike two names are, from 0 to 1.
fn alike(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut last = std::mem::replace(&mut row[0], i);
        for j in 1..=b.len() {
            let keep = last + usize::from(a[i - 1] != b[j - 1]);
            let best = keep.min(row[j] + 1).min(row[j - 1] + 1);
            last = std::mem::replace(&mut row[j], best);
        }
    }
    1.0 - row[b.len()] as f64 / a.len().max(b.len()).max(1) as f64
}
