"""Skill Hunter's Claude connector: a local MCP server over stdin and stdout. Python standard library only.

Claude starts it by itself. It speaks the 2026-07-28 protocol and the older ones that open with `initialize`.
It can add and change cards, categories, packs and demos. It cannot delete a skill, a card or a remark.
"""
import difflib
import functools
import json
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from urllib.parse import quote

from scanner import folders, scan
from store import LIB, VERSION, locked, read_json, read_state, write_json, write_state

MODERN, LEGACY = ["2026-07-28"], ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"]
ME = {"name": "skill-hunter", "title": "Skill Hunter", "version": VERSION}
GUIDE = """Skill Hunter is the user's own gallery of installed Claude skills: what each one makes, why they saved it, and where it is filed.

When the user asks to install a skill and store it in Skill Hunter: install it into a folder Skill Hunter watches (normally ~/.claude/skills/<skill>), then call save_skill with the user's reason as the note. Use the category they name. If they name none, call list_categories and pick the best fit; call create_category only when nothing fits or they ask for a new one. When a short example clip or picture of the result exists or is quick to make, add it with attach_demo.
When the user asks which skill can do something, call find_skills first."""


class Problem(Exception):
    """Something Claude or the user can fix. The text is sent back as the tool's answer."""


class Library:
    """The gallery and the user's own choices, loaded together inside the lock."""
    def __init__(self):
        self.gallery, self.state = scan(LIB), read_state(LIB)
        for key, empty in (("notes", {}), ("cat", {}), ("fav", []), ("gone", [])): self.state.setdefault(key, empty)
        self.cats = self.state.setdefault("cats", self.gallery["categories"])
        self.packs = self.state.setdefault("packs", self.gallery["packs"])
        self.skills = {s["id"]: s for s in self.gallery["skills"] if not (s.get("missing") and s["id"] in self.state["gone"])}

    def save(self, text):
        self.state["last"] = {"text": text, "at": time.time()}      # the open gallery shows this line
        write_state(LIB, self.state)

    def skill(self, name):
        low = {k.lower(): k for k in self.skills}
        if name.strip().lower() in low: return self.skills[low[name.strip().lower()]]
        near = difflib.get_close_matches(name.lower(), low, 3, .5)
        raise Problem(f"No installed skill is called {name!r}." + (f" Close names: {', '.join(near)}." if near else "")
                      + " A skill must be a folder with a SKILL.md in one of these places: " + "; ".join(str(f["path"]) for f in folders(LIB)))

    def category(self, name):
        want = name.strip().lower()
        for c in self.cats:
            if want in (c["name"].lower(), c["id"].lower()): return c
        raise Problem(f"There is no category called {name!r}. Categories: {', '.join(c['name'] for c in self.cats)}. Use one of these, or call create_category first.")

    def pack_of(self, sid): return next((p for p in self.packs if sid in p["skills"]), None)

    def leave_packs(self, sid):
        for p in self.packs: p["skills"] = [x for x in p["skills"] if x != sid]

    def home(self, s):
        pack = self.pack_of(s["id"])
        if pack: return f"{pack['name']} (pack)"
        cid = self.state["cat"].get(s["id"], s["cat"])
        return next((c["name"] for c in self.cats if c["id"] == cid), "No category")

    def brief(self, s):
        out = {"skill": s["id"], "makes": s["what"], "kept_in": self.home(s), "note": self.state["notes"].get(s["id"], ""),
               "use_it_when": s["when"], "prompt": s["prompt"], "tags": s["tags"], "source": s["source"], "folder": s["path"], "has_demo": bool(s["clip"])}
        if s.get("missing"): out["warning"] = "Not in its folder any more. It has to be installed again before use."
        return {k: v for k, v in out.items() if v not in ("", [])}


def edit_card(sid, changes):
    file = LIB / "cards" / f"{sid}.json"
    card = read_json(file, {})
    if file.exists() and not card and file.read_text(encoding="utf-8").strip() not in ("", "{}"): raise Problem(f"{file} is damaged. Fix or remove it first.")
    write_json(file, {**card, **changes})


def new_id(name, used):
    base = re.sub(r"[\W_]+", "-", name.lower()).strip("-") or "item"
    n, sid = 2, base
    while sid in used or sid == "none": sid, n = f"{base}-{n}", n + 1
    return sid


# ---------- tools ----------
def in_library(fn):
    """Runs a tool with the library loaded and locked, so nothing else can save in between."""
    @functools.wraps(fn)
    def run(**args):
        with locked(LIB): return fn(Library(), **args)
    return run


@in_library
def find_skills(lib, query="", category="", limit=10):
    items = list(lib.skills.values())
    if category:
        want = category.strip().lower()
        items = [s for s in items if lib.home(s).lower() in (want, f"{want} (pack)")]
        if not items: lib.category(category) if want not in (p["name"].lower() for p in lib.packs) else None
    words = [w for w in re.findall(r"\w+", query.lower()) if len(w) > 1 and w not in SMALL]
    if words:
        def score(s):
            name, rest = s["id"].lower(), " ".join([s["what"], s["about"], lib.home(s), lib.state["notes"].get(s["id"], ""), *s["tags"], *s["when"]]).lower()
            return sum(3 * (w in name) + (w in rest) for w in words)
        items = sorted((s for s in items if score(s)), key=score, reverse=True)
    return {"found": len(items), "skills": [lib.brief(s) for s in items[:limit]]}


@in_library
def list_categories(lib):
    count = {}
    for s in lib.skills.values(): count[lib.home(s)] = count.get(lib.home(s), 0) + 1
    out = {"categories": [{"name": c["name"], "skills": count.get(c["name"], 0)} for c in lib.cats],
           "packs": [{"name": p["name"], "note": p.get("note", ""), "skills": p["skills"]} for p in lib.packs]}
    if count.get("No category"): out["without_category"] = count["No category"]
    return out


@in_library
def create_category(lib, name):
    name = " ".join(name.split())
    if not name: raise Problem("The category needs a name.")
    old = next((c for c in lib.cats if c["name"].lower() == name.lower()), None)
    if old: return {"category": old["name"], "result": "It already exists, so nothing changed."}
    lib.cats.append({"id": new_id(name, {c["id"] for c in lib.cats}), "name": name})
    lib.save(f"Claude made the category {name}")
    return {"category": name, "result": "Created."}


@in_library
def save_skill(lib, skill, note="", category="", what="", when=None, prompt="", tags=None, source="", replace_note=False):
    s = lib.skill(skill)
    sid, cat = s["id"], lib.category(category) if category else None        # check everything before changing anything
    source = source.strip()
    if source and not re.match(r"https?://\S+$", source): raise Problem("source must be a web link that starts with https://")
    card = {k: v for k, v in (("what", what.strip()), ("prompt", prompt.strip()), ("source", source), ("when", when), ("tags", tags)) if v}
    if card: edit_card(sid, card)
    if cat:
        lib.leave_packs(sid)
        lib.state["cat"][sid] = cat["id"]
    note, old = note.strip(), lib.state["notes"].get(sid, "")
    if note and note not in old: lib.state["notes"][sid] = note if replace_note or not old else f"{old}\n{note}"
    lib.save(f"Claude filed {sid} in {lib.home(s)}" if cat else f"Claude updated {sid}")
    s.update(card)
    return {"result": "Saved.", **lib.brief(s)}


@in_library
def create_pack(lib, name, skills, note=""):
    name = " ".join(name.split())
    if not name: raise Problem("The pack needs a name.")
    ids = list(dict.fromkeys(lib.skill(x)["id"] for x in skills))
    if not ids: raise Problem("Name at least one skill for the pack.")
    pack = next((p for p in lib.packs if p["name"].lower() == name.lower()), None)
    made = not pack
    if made: lib.packs.append(pack := {"id": new_id(name, {p["id"] for p in lib.packs}), "name": name, "note": "", "skills": []})
    keep = pack["skills"] + [i for i in ids if i not in pack["skills"]]
    for i in ids: lib.leave_packs(i)
    pack["skills"] = keep
    if note.strip(): pack["note"] = note.strip()
    lib.save(f"Claude {'made the pack' if made else 'added to the pack'} {pack['name']}")
    return {"result": "Created." if made else "Added to the pack that was already there.", "pack": pack["name"], "skills": keep,
            "good_to_know": "A skill is kept in one place, so these left their category or old pack."}


SMALL = set("a an and any can do for from i in into is it make makes making me my of on or skill skills some that the this to use want which with".split())
KINDS = [(b"\x89PNG\r\n\x1a\n", 0, ".png"), (b"\xff\xd8\xff", 0, ".jpg"), (b"GIF8", 0, ".gif"), (b"WEBP", 8, ".webp"), (b"ftyp", 4, ".mp4"), (b"\x1a\x45\xdf\xa3", 0, ".webm")]


def picture_size(data, kind):
    if kind == ".png": return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")
    if kind == ".gif": return int.from_bytes(data[6:8], "little"), int.from_bytes(data[8:10], "little")
    i = 2
    while i + 9 < len(data):
        if data[i] != 0xFF: break
        mark = data[i + 1]
        if mark == 0xFF:
            i += 1
            continue
        if 0xC0 <= mark <= 0xCF and mark not in (0xC4, 0xC8, 0xCC): return int.from_bytes(data[i + 7:i + 9], "big"), int.from_bytes(data[i + 5:i + 7], "big")
        i += 2 + int.from_bytes(data[i + 2:i + 4], "big")
    return 0, 0


def ffmpeg(*args):
    program = shutil.which("ffmpeg")
    if not program: raise Problem("ffmpeg is needed for clips and webp pictures, and it is not installed. Attach a png or jpg picture instead.")
    try: done = subprocess.run([program, "-y", "-v", "error", "-protocol_whitelist", "file", *map(str, args)], stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace", timeout=150)
    except subprocess.TimeoutExpired: raise Problem("Preparing the clip took too long. Try a shorter one.")
    if done.returncode: raise Problem("ffmpeg could not read that file: " + (done.stderr.strip().splitlines() or ["no reason given"])[-1][:200])


def prepare_demo(sid, file):
    """Copies a picture, or makes a small silent clip of at most 12 seconds with a still. The original file is not changed."""
    path = Path(file).expanduser()
    if not path.is_absolute() or not path.is_file(): raise Problem("file must be the full path of a clip or picture on this PC.")
    with open(path, "rb") as f: head = f.read(16)
    kind = next((k for sign, at, k in KINDS if head[at:at + len(sign)] == sign), None)
    if not kind: raise Problem("That is not a clip or picture Skill Hunter can use. Use mp4, mov, webm, gif, png, jpg or webp.")
    media = LIB / "media"
    media.mkdir(parents=True, exist_ok=True)
    clip, still, stamp = media / f"demo-{sid}.mp4", media / f"demo-{sid}.jpg", int(time.time())
    if kind in (".mp4", ".webm") or kind == ".gif" and shutil.which("ffmpeg"):
        part = media / f"demo-{sid}.part.mp4"
        try:
            ffmpeg("-i", path.resolve(), "-t", 12, "-an", "-sn", "-map", "0:v:0", "-vf", "scale='min(720,iw)':-2,pad=ceil(iw/2)*2:ceil(ih/2)*2", "-r", 30, "-c:v", "libx264", "-crf", 26, "-pix_fmt", "yuv420p", "-movflags", "+faststart", part)
            try: ffmpeg("-ss", 1.5, "-i", part, "-frames:v", 1, "-update", 1, still)
            except Problem: pass
            if not still.exists() or still.stat().st_mtime < part.stat().st_mtime: ffmpeg("-i", part, "-frames:v", 1, "-update", 1, still)      # shorter than 1.5 seconds
            part.replace(clip)
        finally: part.unlink(missing_ok=True)
        src, poster, kind = clip, still, ".jpg"
    else:
        if path.stat().st_size > 10_000_000: raise Problem("That picture is over 10 MB. Use a smaller one.")
        if kind == ".webp":
            ffmpeg("-i", path.resolve(), "-frames:v", 1, "-update", 1, still)
            poster, kind = still, ".jpg"
        else:
            poster = media / f"demo-{sid}{kind}"
            if poster.resolve() != path.resolve(): shutil.copyfile(path, poster)
        src = None
    w, h = picture_size(poster.read_bytes(), kind)
    if not w or not h: raise Problem("The size of that picture could not be read. Try a png.")
    link = lambda p: f"/media/{quote(p.name)}?{stamp}" if p else ""
    return {"src": link(src), "poster": link(poster), "ratio": round(min(max(h / w, .4), 2.2), 4)}


def attach_demo(skill, file):
    with locked(LIB): sid = Library().skill(skill)["id"]
    clip = prepare_demo(sid, file)                      # can take a while, so the gallery stays free meanwhile
    with locked(LIB):
        edit_card(sid, {"clip": clip})
        Library().save(f"Claude added a demo to {sid}")
    return {"result": "Demo added. The original file was not changed.", "skill": sid}


def text(about, limit=300): return {"type": "string", "description": about, "maxLength": limit}
def texts(about, limit=160): return {"type": "array", "items": {"type": "string", "maxLength": limit}, "maxItems": 60, "description": about}
def tool(fn, title, about, needed=(), reads=False, **props):
    return fn, {"name": fn.__name__, "title": title, "description": about,
                "inputSchema": {"type": "object", "properties": props, "required": list(needed), "additionalProperties": False},
                "annotations": {"title": title, "readOnlyHint": reads, "destructiveHint": False, "openWorldHint": False}}


TOOLS = {spec["name"]: (fn, spec) for fn, spec in (
    tool(find_skills, "Find skills", "Search the user's installed skills by what they make, their name, tags or the user's own notes. Leave query empty to list them.", reads=True,
         query=text("What the user wants to make, in a few words"), category=text("Only this category or pack", 60),
         limit={"type": "integer", "minimum": 1, "maximum": 100, "description": "Most results to return, 10 if left out"}),
    tool(list_categories, "List categories", "List the categories and skill packs, with how many skills each holds.", reads=True),
    tool(create_category, "Create a category", "Add a category. Do this when the user asks for one, or when no existing category fits.", ["name"], name=text("Short name, such as Discord bots", 40)),
    tool(save_skill, "Save a skill", "File an installed skill in Skill Hunter: its category and the user's note about why they want it. Also use it to change a card later. Fields left out stay as they are. "
         "Giving a category takes the skill out of any pack it is in.", ["skill"],
         skill=text("The skill's folder name", 120), note=text("Why the user saved it and what they will use it for, in their own words. Added below a note that is already there.", 2000),
         category=text("Name of an existing category", 60), what=text("One plain line on what the skill makes", 140), when=texts("Two or three situations to use it in, such as: You need an intro in a hurry"),
         prompt=text("An example sentence that uses the skill", 400), tags=texts("One to three short lowercase tags", 30), source=text("Web link the skill came from", 400),
         replace_note={"type": "boolean", "description": "Replace the old note. Only when the user asks for that."}),
    tool(attach_demo, "Attach a demo", "Show an example result on the skill's card: a clip or a picture that already exists on this PC. Clips are copied, cut to 12 seconds and made silent.", ["skill", "file"],
         skill=text("The skill's folder name", 120), file=text("Full path of the clip or picture (mp4, mov, webm, gif, png, jpg, webp)", 600)),
    tool(create_pack, "Create a pack", "Group skills for one kind of job, or add skills to a pack that exists. A skill is kept in one place, so it leaves its category or old pack.", ["name", "skills"],
         name=text("Pack name", 50), skills=texts("Folder names of the skills", 120), note=text("What the pack is for", 140)),
)}


def check(args, schema):
    """Checks the arguments against the tool's own description, so a wrong call gets a clear answer and changes nothing."""
    props, kinds = schema["properties"], {"string": str, "array": list, "integer": int, "boolean": bool}
    if not isinstance(args, dict): raise Problem("The arguments must be an object.")
    for key in schema["required"]:
        if key not in args: raise Problem(f"{key} is missing.")
    for key, value in args.items():
        if key not in props: raise Problem(f"Unknown field: {key}. Fields: {', '.join(props) or 'none'}.")
        p = props[key]
        if not isinstance(value, kinds[p["type"]]) or p["type"] == "integer" and isinstance(value, bool): raise Problem(f"{key} must be of type {p['type']}.")
        if len(value) > p["maxLength"] if p["type"] == "string" else False: raise Problem(f"{key} is too long. The limit is {p['maxLength']} characters.")
        if p["type"] == "integer" and not p["minimum"] <= value <= p["maximum"]: raise Problem(f"{key} must be from {p['minimum']} to {p['maximum']}.")
        if p["type"] == "array" and (len(value) > p["maxItems"] or any(not isinstance(x, str) or len(x) > p["items"]["maxLength"] for x in value)):
            raise Problem(f"{key} must be a list of short texts, at most {p['items']['maxLength']} characters each.")


def call(name, args):
    fn, spec = TOOLS[name]
    try:
        check(args, spec["inputSchema"])
        answer, bad = json.dumps(fn(**args), ensure_ascii=False, indent=1), False
    except Problem as e: answer, bad = str(e), True
    except Exception as e:
        print(f"{name}: {e!r}", file=sys.stderr, flush=True)
        answer, bad = f"Skill Hunter could not do that: {e}", True
    return {"content": [{"type": "text", "text": answer}], "isError": bad}


# ---------- protocol ----------
class Refused(Exception):
    def __init__(self, code, message, data=None): self.body = {"code": code, "message": message, **({"data": data} if data else {})}


KEY = "io.modelcontextprotocol/"


class Connector:
    def __init__(self): self.greeted = False

    def seen(self):
        """Lets the gallery show that Claude is connected."""
        try: write_json(LIB / "connector.json", {"seen": int(time.time())})
        except OSError: pass

    def answer(self, method, params):
        meta = params.get("_meta") if isinstance(params.get("_meta"), dict) else {}
        modern = KEY + "protocolVersion" in meta or method == "server/discover"
        if modern:
            asked = meta.get(KEY + "protocolVersion")
            if not isinstance(asked, str) or not isinstance(meta.get(KEY + "clientCapabilities"), dict): raise Refused(-32602, "The request needs a protocol version and client capabilities in _meta")
            if asked not in MODERN: raise Refused(-32022, "Unsupported protocol version", {"supported": MODERN, "requested": asked})
            result = self.run(method, params)
            if method in ("server/discover", "tools/list"): result = {**result, "ttlMs": 300000, "cacheScope": "private"}
            return {"resultType": "complete", **result, "_meta": {KEY + "serverInfo": ME}}
        if method == "initialize":
            self.greeted = True
            self.seen()
            asked = params.get("protocolVersion")
            return {"protocolVersion": asked if asked in LEGACY else LEGACY[0], "capabilities": {"tools": {}}, "serverInfo": ME, "instructions": GUIDE}
        if method == "ping": return {}
        if not self.greeted: raise Refused(-32602, "Send initialize first, or put the protocol version in _meta")
        return self.run(method, params)

    def run(self, method, params):
        if method == "server/discover":
            self.seen()
            return {"supportedVersions": MODERN, "capabilities": {"tools": {}}, "instructions": GUIDE}
        if method == "tools/list": return {"tools": [spec for _, spec in TOOLS.values()]}
        if method == "tools/call":
            if params.get("name") not in TOOLS: raise Refused(-32602, f"Unknown tool: {params.get('name')}")
            return call(params["name"], params.get("arguments") or {})
        raise Refused(-32601, f"Unknown method: {method}")

    def message(self, line):
        """One line in, one reply out, or None when no reply is due."""
        try: msg = json.loads(line)
        except ValueError: return {"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "That is not valid JSON"}}
        if not isinstance(msg, dict) or not isinstance(msg.get("method"), str): return {"jsonrpc": "2.0", "id": None, "error": {"code": -32600, "message": "That is not a request"}}
        if "id" not in msg: return None                 # a notification
        params = msg.get("params") if isinstance(msg.get("params"), dict) else {}
        try: return {"jsonrpc": "2.0", "id": msg["id"], "result": self.answer(msg["method"], params)}
        except Refused as e: return {"jsonrpc": "2.0", "id": msg["id"], "error": e.body}


if __name__ == "__main__":
    if sys.stdin.isatty(): print("This is Skill Hunter's connector. Claude starts it by itself; see the Claude connector page in the app.", file=sys.stderr)
    connector = Connector()
    for line in sys.stdin.buffer:
        reply = connector.message(line) if line.strip() else None
        if reply:
            sys.stdout.buffer.write(json.dumps(reply, ensure_ascii=False).encode("utf-8", "replace") + b"\n")
            sys.stdout.buffer.flush()
