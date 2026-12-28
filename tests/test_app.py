"""Run with: python -m unittest discover tests"""
import http.client, json, os, sys, tempfile, threading, unittest
from http.server import ThreadingHTTPServer
from pathlib import Path

TMP = tempfile.TemporaryDirectory()
os.environ.update(SKILL_HUNTER_LIBRARY=str(Path(TMP.name) / "library"), SKILL_HUNTER_PORT="4798")
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import scanner, server


class Scanner(unittest.TestCase):
    def test_header_styles(self):
        self.assertEqual(scanner.frontmatter("---\nname: a\ndescription: >\n  One two\n  three.\n---\n")["description"], "One two three.")
        self.assertEqual(scanner.frontmatter('---\r\ndescription: "Quoted: yes"\r\n---\r\n')["description"], "Quoted: yes")
        self.assertEqual(scanner.frontmatter("no header"), {})

    def test_guess(self):
        self.assertEqual(scanner.guess("particles", "Three.js particle VFX"), "3d")
        self.assertEqual(scanner.guess("zzz", ""), "tools")

    def test_extra_folder(self):
        lib, extra = Path(TMP.name) / "lib2", Path(TMP.name) / "mine"
        (extra / "hello").mkdir(parents=True); lib.mkdir()
        (extra / "hello" / "SKILL.md").write_text("---\nname: hello\ndescription: Says hello. Then more.\n---\n", encoding="utf-8")
        (lib / "config.json").write_text(json.dumps({"folders": [str(extra)]}), encoding="utf-8")
        card = next(s for s in scanner.scan(lib)["skills"] if s["from"] == "f1")
        self.assertEqual((card["id"], card["what"]), ("hello", "Says hello"))


class Server(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.srv = ThreadingHTTPServer(("127.0.0.1", 4798), server.Handler)
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.srv.shutdown(); cls.srv.server_close()

    def ask(self, method, path, body=None, **headers):
        c = http.client.HTTPConnection("127.0.0.1", 4798, timeout=5)
        c.request(method, path, body, headers)
        r = c.getresponse(); data = r.read(); c.close()
        return r.status, data

    def test_page_and_library(self):
        self.assertEqual(self.ask("GET", "/")[0], 200)
        self.assertIn("skills", json.loads(self.ask("GET", "/api/library")[1]))

    def test_saves_state_and_theme(self):
        self.assertEqual(self.ask("PUT", "/api/state", json.dumps({"theme": "moss"}))[0], 200)
        self.assertIn(b'data-theme="moss"', self.ask("GET", "/")[1])
        self.assertEqual(self.ask("PUT", "/api/state", "[]")[0], 400)

    def test_blocks_other_sites_and_paths(self):
        self.assertEqual(self.ask("PUT", "/api/state", "{}", Origin="https://example.com")[0], 403)
        self.assertEqual(self.ask("GET", "/api/library", Host="example.com")[0], 403)
        self.assertEqual(self.ask("GET", "/..%2fserver.py")[0], 404)
        self.assertEqual(self.ask("GET", "/media/..%2fstate.json")[0], 404)


if __name__ == "__main__":
    unittest.main()
