"""Finds installed skills and turns each SKILL.md into a gallery card. Only reads; never changes a skill."""
import hashlib
import re
import time
from fnmatch import fnmatch
from pathlib import Path

from store import read_json, write_json

CATEGORIES = [("motion", "Motion graphics"), ("video", "Video editing"), ("3d", "3D and VFX"), ("web", "Web and apps"),
              ("design", "Design"), ("docs", "Documents and data"), ("tools", "Tools")]
# The first list with the most hits in a skill's name and description wins; "tools" is the fallback.
WORDS = {
    "motion": "motion animation animate animated explainer kinetic remotion lottie manim title",
    "video": "video footage clip clips captions subtitles upscale transcript editing documentary shorts audio voiceover",
    "3d": "3d three.js threejs blender webgl particles particle shader splats mesh glb",
    "web": "react vue svelte css html frontend website scroll browser javascript typescript api backend server",
    "design": "design ui figma logo brand poster typography layout redesign palette",
    "docs": "pdf docx xlsx pptx spreadsheet document slides presentation report resume data sql chart",
}


def frontmatter(text):
    """Reads the simple `key: value` header of a SKILL.md, including folded (>) and literal (|) blocks."""
    m = re.match(r"\ufeff?---\s*\r?\n(.*?)\r?\n---", text, re.S)
    out, key = {}, None
    for line in (m[1].splitlines() if m else []):
        top = re.match(r"([A-Za-z][\w-]*):\s*(.*)$", line)
        if top:
            key, value = top[1], top[2].strip()
            out[key] = "" if re.fullmatch(r"[>|][+-]?\d*", value) else value
        elif key and line.startswith((" ", "\t")):
            out[key] = f"{out[key]} {line.strip()}".strip()
    return {k: re.sub(r"^(['\"])(.*)\1$", r"\2", v) for k, v in out.items()}


def short(text, limit=130):
    first = re.split(r"(?<=[.!?。])\s+", text.strip(), maxsplit=1)[0].rstrip(".")
    return first if len(first) <= limit else first[:limit].rsplit(" ", 1)[0].rstrip(",;:-") + "…"


def guess(name, text, allowed=None):
    found = set(re.findall(r"[a-z0-9.]+", f"{name} {text}".lower().replace("-", " ")))
    score = {cat: len(found & set(words.split())) for cat, words in WORDS.items() if allowed is None or cat in allowed}
    best = max(score, key=score.get, default="tools")
    return best if score.get(best) else "tools"


def folders(library):
    """~/.claude/skills, plus the folders in library/config.json. A folder is a path, or an object:
    {"path": "...", "name": "...", "pattern": "*/SKILL.md", "hide": ["pattern of skills to leave out"]}"""
    out = [{"path": Path.home() / ".claude" / "skills", "name": "Claude folder", "pattern": "*/SKILL.md", "hide": []}]
    extra = read_json(library / "config.json", {}).get("folders")
    for f in extra if isinstance(extra, list) else []:
        f = {"path": f} if isinstance(f, str) else f
        if not isinstance(f, dict) or not isinstance(f.get("path"), str): continue
        path = Path(f["path"]).expanduser()
        out.append({"path": path, "name": str(f.get("name") or path.name), "pattern": str(f.get("pattern") or "*/SKILL.md"),
                    "hide": [str(h) for h in f.get("hide") or []]})
    return out


def find(library):
    """Every SKILL.md on disk as (folder number, skill name, file, hidden). The first folder wins when a name repeats."""
    seen = set()
    for n, folder in enumerate(folders(library)):
        try: files = sorted(folder["path"].glob(folder["pattern"]))
        except (OSError, ValueError, NotImplementedError): continue
        for file in files:
            if file.parent.name in seen: continue
            inside = file.parent.relative_to(folder["path"]).as_posix()
            hidden = any(fnmatch(inside, h) for h in folder["hide"])
            if not hidden: seen.add(file.parent.name)
            yield n, file.parent.name, file, hidden


def version(library):
    """A short code that changes when a skill or a card is added, edited or removed. Cheap enough to ask every few seconds."""
    mark = hashlib.sha1()
    own = [library / "config.json", library / "gallery.json", library / "connector.json", *sorted((library / "cards").glob("*.json"))]
    for file in own + [f for _, _, f, hidden in find(library) if not hidden]:
        try: st = file.stat()
        except OSError: continue
        mark.update(f"{file}|{st.st_mtime_ns}|{st.st_size}\n".encode("utf-8", "replace"))
    return mark.hexdigest()[:16]


def own_text(library, sid):
    """The hand-written part of a card, library/cards/<skill>.json. Anything of the wrong type is ignored."""
    card = read_json(library / "cards" / f"{sid}.json", {})
    out = {k: card[k] for k in ("cat", "what", "prompt", "source", "cover") if isinstance(card.get(k), str)}
    out.update({k: [str(x) for x in card[k]] for k in ("tags", "when") if isinstance(card.get(k), list)})
    if not re.match(r"https?://", out.get("source", "")): out.pop("source", None)
    clip = card.get("clip")
    if isinstance(clip, dict) and isinstance(clip.get("ratio"), (int, float)) and all(isinstance(clip.get(k), str) for k in ("src", "poster")):
        out["clip"] = clip
    return out


def scan(library):
    """Builds the whole gallery; call inside store.locked(). library/known.json remembers each skill seen, so a removed one keeps its card and its remarks."""
    code = version(library)                 # taken first: a change during the scan then shows up at the next check
    gallery = read_json(library / "gallery.json", {})
    categories = gallery.get("categories") or [{"id": a, "name": b} for a, b in CATEGORIES]
    allowed = {c["id"] for c in categories}
    first_run = not (library / "known.json").exists()
    before = read_json(library / "known.json", {})
    known, skills, hidden_ids, count = dict(before), [], set(), {}
    for n, sid, file, hidden in find(library):
        if hidden:
            hidden_ids.add(sid)
            continue
        try: text, stamp = file.read_text(encoding="utf-8", errors="replace"), file.stat().st_mtime
        except OSError: continue
        count[n] = count.get(n, 0) + 1
        about = frontmatter(text).get("description", "")
        old = before.get(sid, {})
        known[sid] = {"what": short(about) or "No description yet", "about": about, "from": f"f{n}", "path": str(file.parent),
                      "cat": old.get("cat") or guess(sid, about, allowed),
                      "added": old.get("added") or time.strftime("%Y-%m-%d", time.localtime(stamp if first_run else None))}
        skills.append({"id": sid, **known[sid]})
    here = {s["id"] for s in skills}
    skills += [{"id": sid, **k, "missing": True} for sid, k in known.items() if sid not in here and sid not in hidden_ids]
    if known != before or first_run: write_json(library / "known.json", known)
    blank = {"tags": [], "when": [], "source": "", "clip": None}
    skills = [{**blank, "prompt": f"Use the {s['id']} skill for this", **s, **own_text(library, s["id"])} for s in skills]
    return {"version": code, "categories": categories, "skills": skills, "themes": gallery.get("themes") or [], "packs": gallery.get("packs") or [],
            "sources": [{"id": f"f{n}", "name": f["name"], "path": str(f["path"]), "count": count.get(n, 0), "found": f["path"].is_dir()}
                        for n, f in enumerate(folders(library))]}
