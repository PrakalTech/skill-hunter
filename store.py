"""Safe reading and writing of the library, shared by the gallery (server.py) and the Claude connector (connector.py)."""
import json
import os
import threading
import time
from contextlib import contextmanager
from pathlib import Path

try: import msvcrt
except ImportError: msvcrt = None
if not msvcrt: import fcntl

ROOT = Path(__file__).resolve().parent
LIB = Path(os.environ.get("SKILL_HUNTER_LIBRARY") or ROOT / "library")
VERSION = "0.2.0"
_threads = threading.RLock()


def read_json(path, default):
    try: data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError): return default
    return data if isinstance(data, type(default)) else default


def write_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, ensure_ascii=False, indent=1), encoding="utf-8")
    for left in range(40, -1, -1):
        try: return os.replace(tmp, path)
        except PermissionError:              # Windows refuses while another program is reading the file
            if not left: raise
            time.sleep(.025)


@contextmanager
def locked(library):
    """One writer at a time, across the gallery and every running connector. The system frees the lock if a program stops."""
    library.mkdir(parents=True, exist_ok=True)
    with _threads, open(library / ".lock", "a+b") as f:
        end = time.monotonic() + 10
        while True:
            try:
                f.seek(0)
                msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1) if msvcrt else fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except OSError:
                if time.monotonic() > end: raise TimeoutError("Another program is using the Skill Hunter library")
                time.sleep(.02)
        try: yield
        finally:
            f.seek(0)
            if msvcrt: msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)


def read_state(library):
    """Remarks, favourites, categories and packs. Stops when the file is damaged, so nothing gets saved over it."""
    file = library / "state.json"
    if not file.exists(): return {}
    data = json.loads(file.read_text(encoding="utf-8"))
    if not isinstance(data, dict): raise ValueError("state.json is damaged")
    return data


def write_state(library, state):
    """Call inside locked(). The number goes up at every save, so an open page can tell that something changed."""
    state["rev"] = int(state.get("rev") or 0) + 1
    write_json(library / "state.json", state)
    return state["rev"]
