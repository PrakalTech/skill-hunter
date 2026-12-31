"""Skill Hunter local server. Python standard library only; listens on this PC only."""
import json, mimetypes, os, re, sys, threading, webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import unquote, urlsplit

from scanner import scan, version
from store import LIB, ROOT, VERSION, locked, read_json, read_state, write_state

WEB = ROOT / "web"
PORT = int(os.environ.get("SKILL_HUNTER_PORT", "4747"))
HOSTS = {f"127.0.0.1:{PORT}", f"localhost:{PORT}"}
THEMES = {"graphite", "black", "slate", "moss", "cocoa", "light"}
TYPES = {".js": "text/javascript", ".css": "text/css", ".html": "text/html; charset=utf-8", ".json": "application/json", ".woff2": "font/woff2", ".ttf": "font/ttf", ".mp4": "video/mp4"}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a): pass

    def reply(self, code, body=b"", ctype="application/json", extra=None):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-cache")
        for k, v in (extra or {}).items(): self.send_header(k, v)
        if code >= 400:                      # a refused request may leave unread data, so do not reuse this connection
            self.close_connection = True
            self.send_header("Connection", "close")
        self.end_headers()
        if self.command != "HEAD": self.wfile.write(body)

    def local_only(self):
        """Blocks other websites from reading or writing the library through the browser."""
        origin = self.headers.get("Origin")
        return self.headers.get("Host") in HOSTS and (not origin or urlsplit(origin).netloc in HOSTS)

    def do_GET(self):
        if not self.local_only(): return self.reply(403)
        path = unquote(urlsplit(self.path).path)
        if path == "/api/library":
            with locked(LIB): gallery = scan(LIB)
            gallery["app"] = VERSION
            gallery["connector"] = {"python": sys.executable, "file": str(ROOT / "connector.py"), "seen": read_json(LIB / "connector.json", {}).get("seen")}
            return self.reply(200, json.dumps(gallery, ensure_ascii=False).encode("utf-8"))
        if path == "/api/version":           # the open page asks every few seconds
            return self.reply(200, json.dumps({"version": version(LIB), "rev": read_json(LIB / "state.json", {}).get("rev", 0)}).encode("utf-8"))
        if path == "/api/state":
            try:
                with locked(LIB): state = read_state(LIB)
            except ValueError: return self.reply(500)
            return self.reply(200, json.dumps(state, ensure_ascii=False).encode("utf-8"))
        if path.startswith("/media/"): return self.send_file(LIB / "media" / path[7:], LIB / "media")
        if path in ("/", "/index.html"): return self.send_page()
        return self.send_file(WEB / path.lstrip("/"), WEB)

    do_HEAD = do_GET

    def send_page(self):
        """Sends the page already in the saved theme, so it never flashes another one."""
        page = (WEB / "index.html").read_text(encoding="utf-8")
        theme = read_json(LIB / "state.json", {}).get("theme")
        if theme in THEMES: page = page.replace('data-theme="graphite"', f'data-theme="{theme}"', 1)
        self.reply(200, page.encode("utf-8"), TYPES[".html"])

    def do_PUT(self):
        length = self.headers.get("Content-Length") or "0"
        if not length.isdigit(): return self.reply(400)
        if int(length) > 5_000_000: return self.reply(413)
        body = self.rfile.read(int(length))  # read it even when refusing, or Windows can reset the connection before the reply arrives
        if not self.local_only(): return self.reply(403)
        if self.path != "/api/state": return self.reply(404)
        try: data = json.loads(body)
        except ValueError: return self.reply(400)
        if not isinstance(data, dict): return self.reply(400)
        try:
            with locked(LIB):
                now = read_state(LIB)
                if data.get("rev", 0) != now.get("rev", 0):       # Claude or another tab saved first: send that back to be combined
                    return self.reply(409, json.dumps(now, ensure_ascii=False).encode("utf-8"))
                rev = write_state(LIB, data)
        except ValueError: return self.reply(500)
        self.reply(200, json.dumps({"rev": rev}).encode("utf-8"))

    def send_file(self, file, base):
        file = file.resolve()
        if not file.is_relative_to(base.resolve()) or not file.is_file(): return self.reply(404)
        data = file.read_bytes()
        ctype = TYPES.get(file.suffix.lower()) or mimetypes.guess_type(file.name)[0] or "application/octet-stream"
        m = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range") or "")
        if m and int(m[1]) < len(data):
            a, b = int(m[1]), min(int(m[2] or len(data) - 1), len(data) - 1)
            return self.reply(206, data[a:b + 1], ctype, {"Content-Range": f"bytes {a}-{b}/{len(data)}", "Accept-Ranges": "bytes"})
        self.reply(200, data, ctype, {"Accept-Ranges": "bytes"})


if __name__ == "__main__":
    url = f"http://127.0.0.1:{PORT}/"
    try: srv = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    except OSError:
        print("Skill Hunter is already running:", url)
        if "--open" in sys.argv: webbrowser.open(url)
        sys.exit()
    print("Skill Hunter:", url)
    if "--open" in sys.argv: threading.Timer(.5, webbrowser.open, [url]).start()
    try: srv.serve_forever()
    except KeyboardInterrupt: pass
