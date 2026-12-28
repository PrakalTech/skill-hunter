"""Finds installed skills and turns each SKILL.md into a gallery card. Only reads; never changes a skill."""
import json
import re
import time
from pathlib import Path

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


def guess(name, text):
    found = set(re.findall(r"[a-z0-9.]+", f"{name} {text}".lower().replace("-", " ")))
    score = {cat: len(found & set(words.split())) for cat, words in WORDS.items()}
    best = max(score, key=score.get)
    return best if score[best] else "tools"


def folders(library):
    """~/.claude/skills, plus any extra folders listed in library/config.json: {"folders": ["D:/my-skills"]}"""
    extra = []
    try: extra = json.loads((library / "config.json").read_text(encoding="utf-8")).get("folders", [])
    except (OSError, ValueError, AttributeError): pass
    return [Path.home() / ".claude" / "skills"] + [Path(f).expanduser() for f in extra if isinstance(f, str)]


def scan(library):
    skills, sources, seen = [], [], set()
    for n, base in enumerate(folders(library)):
        count = 0
        for file in sorted(base.glob("*/SKILL.md")) if base.is_dir() else []:
            sid = file.parent.name
            if sid in seen: continue
            try: text, stamp = file.read_text(encoding="utf-8", errors="replace"), file.stat().st_mtime
            except OSError: continue
            seen.add(sid)
            count += 1
            about = frontmatter(text).get("description", "")
            skills.append({"id": sid, "cat": guess(sid, about), "tags": [], "what": short(about) or "No description yet", "about": about, "when": [],
                           "prompt": f"Use the {sid} skill for this", "source": "", "from": f"f{n}", "path": str(file.parent),
                           "added": time.strftime("%Y-%m-%d", time.localtime(stamp)), "clip": None})
        sources.append({"id": f"f{n}", "name": "Claude folder" if n == 0 else base.name, "path": str(base), "count": count})
    return {"categories": [{"id": a, "name": b} for a, b in CATEGORIES], "skills": skills, "themes": [], "packs": [], "sources": sources}
