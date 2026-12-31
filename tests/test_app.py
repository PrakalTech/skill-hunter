"""Run with: python -m unittest discover tests"""
import http.client, json, os, shutil, sys, tempfile, threading, time, unittest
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


class Live(unittest.TestCase):
    """New, edited and removed skills, in a library of their own."""
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.lib, self.dir = root / "library", root / "skills"
        self.lib.mkdir(); self.dir.mkdir()
        self.config({"path": str(self.dir)})

    def tearDown(self): self.tmp.cleanup()

    def config(self, *folders): (self.lib / "config.json").write_text(json.dumps({"folders": folders}), encoding="utf-8")

    def add(self, name, text="Edits video clips."):
        (self.dir / name).mkdir(parents=True, exist_ok=True)
        (self.dir / name / "SKILL.md").write_text(f"---\nname: x\ndescription: {text}\n---\n", encoding="utf-8")

    def card(self, name): return next((s for s in scanner.scan(self.lib)["skills"] if s["id"] == name), None)

    def test_version_follows_changes(self):
        codes = [scanner.version(self.lib)]
        def changed():
            codes.append(scanner.version(self.lib))
            return codes[-1] != codes[-2]
        self.assertFalse(changed())
        self.add("zz-one"); self.assertTrue(changed())
        scanner.scan(self.lib); self.assertFalse(changed())      # reading must not look like a change
        self.add("zz-one", "Edits longer video clips."); self.assertTrue(changed())
        (self.lib / "cards").mkdir(); (self.lib / "cards" / "zz-one.json").write_text("{}"); self.assertTrue(changed())
        shutil.rmtree(self.dir / "zz-one"); self.assertTrue(changed())

    def test_removed_skill_keeps_its_card(self):
        self.add("zz-one"); first = self.card("zz-one")
        self.assertNotIn("missing", first)
        shutil.rmtree(self.dir / "zz-one"); gone = self.card("zz-one")
        self.assertTrue(gone["missing"]); self.assertEqual(gone["what"], first["what"])
        self.add("zz-one"); self.assertNotIn("missing", self.card("zz-one"))

    def test_new_skill_is_dated_today_even_if_its_files_are_old(self):
        scanner.scan(self.lib); self.add("zz-old"); os.utime(self.dir / "zz-old" / "SKILL.md", (1e9, 1e9))
        self.assertEqual(self.card("zz-old")["added"], time.strftime("%Y-%m-%d"))

    def test_own_text_wins_and_bad_values_are_ignored(self):
        self.add("zz-one"); (self.lib / "cards").mkdir()
        (self.lib / "cards" / "zz-one.json").write_text(json.dumps({"what": "Mine", "tags": "oops", "source": "javascript:alert(1)", "clip": {"src": 1}}), encoding="utf-8")
        card = self.card("zz-one")
        self.assertEqual((card["what"], card["tags"], card["source"], card["clip"]), ("Mine", [], "", None))
        (self.lib / "cards" / "zz-one.json").write_text("{half", encoding="utf-8")
        self.assertEqual(self.card("zz-one")["what"], "Edits video clips")

    def test_hidden_skills_stay_out(self):
        self.add("zz-one"); self.add("zz-two"); self.assertIsNotNone(self.card("zz-two"))
        self.config({"path": str(self.dir), "hide": ["zz-two"]})
        self.assertIsNone(self.card("zz-two")); self.assertIsNotNone(self.card("zz-one"))

    def test_broken_config_or_folder_does_not_stop_the_gallery(self):
        self.config(5, {"path": str(self.dir / "nope")}, {"path": str(self.dir), "pattern": "/bad"}, {"path": None})
        self.assertIsInstance(scanner.scan(self.lib)["skills"], list)
        (self.lib / "config.json").write_text("[]"); self.assertIsInstance(scanner.scan(self.lib)["skills"], list)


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
        gallery = json.loads(self.ask("GET", "/api/library")[1])
        self.assertIn("skills", gallery)
        self.assertEqual(json.loads(self.ask("GET", "/api/version")[1])["version"], gallery["version"])

    def test_saves_state_and_theme(self):
        rev = json.loads(self.ask("GET", "/api/state")[1]).get("rev", 0)
        code, body = self.ask("PUT", "/api/state", json.dumps({"theme": "moss", "rev": rev}))
        self.assertEqual((code, json.loads(body)["rev"]), (200, rev + 1))
        code, body = self.ask("PUT", "/api/state", json.dumps({"theme": "light", "rev": rev}))        # a page with an old copy
        self.assertEqual((code, json.loads(body)["theme"]), (409, "moss"))
        self.assertIn(b'data-theme="moss"', self.ask("GET", "/")[1])
        self.assertEqual(self.ask("PUT", "/api/state", "[]")[0], 400)

    def test_blocks_other_sites_and_paths(self):
        self.assertEqual(self.ask("PUT", "/api/state", "{}", Origin="https://example.com")[0], 403)
        self.assertEqual(self.ask("GET", "/api/library", Host="example.com")[0], 403)
        self.assertEqual(self.ask("GET", "/..%2fserver.py")[0], 404)
        self.assertEqual(self.ask("GET", "/media/..%2fstate.json")[0], 404)


if __name__ == "__main__":
    unittest.main()
