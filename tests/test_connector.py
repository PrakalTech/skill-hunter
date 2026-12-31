"""Talks to the real connector program, the way Claude does."""
import base64, json, os, shutil, subprocess, sys, tempfile, threading, unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
K = "io.modelcontextprotocol/"
META = {K + "protocolVersion": "2026-07-28", K + "clientCapabilities": {}}


class Client:
    def __init__(self, lib):
        self.p = subprocess.Popen([sys.executable, str(ROOT / "connector.py")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env={**os.environ, "SKILL_HUNTER_LIBRARY": str(lib)})
        self.n = 0

    def raw(self, line):
        self.p.stdin.write(line.encode("utf-8") + b"\n"); self.p.stdin.flush()
        return json.loads(self.p.stdout.readline())

    def ask(self, method, meta=META, **params):
        self.n += 1
        if meta: params["_meta"] = meta
        reply = self.raw(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}))
        assert reply["id"] == self.n
        return reply

    def tool(self, tool_, **args):
        r = self.ask("tools/call", name=tool_, arguments=args)["result"]
        text = r["content"][0]["text"]
        return text if r["isError"] else json.loads(text)

    def close(self):
        self.p.stdin.close(); code = self.p.wait(10); self.p.stdout.close()
        return code


class Connector(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.lib = self.root / "library"; self.lib.mkdir()
        (self.lib / "config.json").write_text(json.dumps({"folders": [str(self.root / "skills")]}), encoding="utf-8")
        for name in ("zz-titles", "zz-cutter"):
            (self.root / "skills" / name).mkdir(parents=True)
            (self.root / "skills" / name / "SKILL.md").write_text(f"---\nname: {name}\ndescription: Kinetic title animation.\n---\n", encoding="utf-8")
        self.c = Client(self.lib)

    def tearDown(self):
        self.assertEqual(self.c.close(), 0)              # it stops by itself when Claude closes the line
        self.tmp.cleanup()

    def state(self): return json.loads((self.lib / "state.json").read_text(encoding="utf-8"))

    def test_new_protocol(self):
        r = self.c.ask("server/discover")["result"]
        self.assertEqual((r["resultType"], r["supportedVersions"]), ("complete", ["2026-07-28"]))
        r = self.c.ask("tools/list")["result"]
        self.assertEqual(len(r["tools"]), 6); self.assertIn("ttlMs", r)
        self.assertFalse([t["name"] for t in r["tools"] if t["annotations"]["destructiveHint"] or "delete" in t["name"]])
        e = self.c.ask("tools/list", meta={**META, K + "protocolVersion": "1900-01-01"})["error"]
        self.assertEqual((e["code"], e["data"]["supported"]), (-32022, ["2026-07-28"]))
        self.assertEqual(self.c.ask("tools/list", meta={K + "protocolVersion": "2026-07-28"})["error"]["code"], -32602)
        self.assertEqual(self.c.ask("nope")["error"]["code"], -32601)
        self.assertEqual(self.c.ask("tools/call", name="nope")["error"]["code"], -32602)
        self.assertEqual(self.c.raw("{bad")["error"]["code"], -32700)

    def test_older_protocol(self):
        self.assertIn("error", self.c.ask("tools/list", meta=None))
        r = self.c.ask("initialize", meta=None, protocolVersion="2025-06-18", capabilities={}, clientInfo={"name": "t", "version": "1"})["result"]
        self.assertEqual(r["protocolVersion"], "2025-06-18"); self.assertNotIn("resultType", r)
        self.c.p.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
        self.assertEqual(len(self.c.ask("tools/list", meta=None)["result"]["tools"]), 6)
        self.assertEqual(self.c.ask("initialize", meta=None, protocolVersion="2099-01-01")["result"]["protocolVersion"], "2025-11-25")

    def test_files_a_skill(self):
        self.assertIn("There is no category", self.c.tool("save_skill", skill="zz-titles", category="Tamil reels", note="x"))
        self.assertFalse((self.lib / "state.json").exists())                          # a refused call changes nothing
        self.assertEqual(self.c.tool("create_category", name="Tamil reels")["result"], "Created.")
        self.assertIn("already", self.c.tool("create_category", name="tamil REELS")["result"])
        r = self.c.tool("save_skill", skill="ZZ-Titles", category="tamil reels", note="விளையாட்டு intros", what="Glowing titles", tags=["reels"], source="https://github.com/a/b")
        self.assertEqual((r["kept_in"], r["note"], r["makes"]), ("Tamil reels", "விளையாட்டு intros", "Glowing titles"))
        r = self.c.tool("save_skill", skill="zz-titles", note="Also for streams")
        self.assertEqual((r["kept_in"], r["note"], r["makes"]), ("Tamil reels", "விளையாட்டு intros\nAlso for streams", "Glowing titles"))
        self.assertEqual(self.c.tool("save_skill", skill="zz-titles", note="Only this", replace_note=True)["note"], "Only this")
        self.assertEqual(self.c.tool("find_skills", query="glowing reels")["skills"][0]["skill"], "zz-titles")
        self.assertEqual(self.c.tool("find_skills", query="which skill can make a qqqq for me")["found"], 0)
        self.assertGreater(self.state()["rev"], 3)

    def test_one_place_per_skill(self):
        self.assertEqual(self.c.tool("create_pack", name="Kit", skills=["zz-titles", "zz-cutter"])["skills"], ["zz-titles", "zz-cutter"])
        self.c.tool("create_pack", name="Other", skills=["zz-cutter"])
        self.c.tool("save_skill", skill="zz-titles", category="Design")
        self.assertEqual([p["skills"] for p in self.state()["packs"]], [[], ["zz-cutter"]])

    def test_wrong_calls_are_explained(self):
        self.assertIn("Close names: zz-titles", self.c.tool("save_skill", skill="zz-title"))
        self.assertIn("missing", self.c.tool("save_skill"))
        self.assertIn("Unknown field", self.c.tool("list_categories", x=1))
        self.assertIn("type", self.c.tool("find_skills", limit="5"))
        self.assertIn("https://", self.c.tool("save_skill", skill="zz-titles", source="javascript:alert(1)"))
        self.assertIn("No installed skill", self.c.tool("attach_demo", skill="../../x", file="x"))

    def test_demo_picture(self):
        pic = self.root / "my demo.png"; pic.write_bytes(PNG)
        self.c.tool("attach_demo", skill="zz-titles", file=str(pic))
        clip = json.loads((self.lib / "cards" / "zz-titles.json").read_text(encoding="utf-8"))["clip"]
        self.assertEqual((clip["src"], clip["ratio"]), ("", 1.0)); self.assertTrue((self.lib / "media" / "demo-zz-titles.png").exists())
        secret = self.root / "keys.png"; secret.write_text("not a picture")
        self.assertIn("not a clip or picture", self.c.tool("attach_demo", skill="zz-titles", file=str(secret)))

    @unittest.skipUnless(shutil.which("ffmpeg"), "needs ffmpeg")
    def test_demo_clip(self):
        for length in ("1", "20"):
            film = self.root / f"film{length}.mp4"
            subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "lavfi", "-i", f"testsrc=s=641x361:d={length}:r=10", "-c:v", "libx264", "-pix_fmt", "yuv444p", str(film)], check=True)
            self.assertIn("result", self.c.tool("attach_demo", skill="zz-titles", file=str(film)))
            clip = json.loads((self.lib / "cards" / "zz-titles.json").read_text(encoding="utf-8"))["clip"]
            self.assertTrue(clip["src"].startswith("/media/demo-zz-titles.mp4?")); self.assertAlmostEqual(clip["ratio"], 361 / 641, 1)
        self.assertEqual(sorted(p.name for p in (self.lib / "media").iterdir()), ["demo-zz-titles.jpg", "demo-zz-titles.mp4"])

    def test_damaged_library_is_not_overwritten(self):
        (self.lib / "state.json").write_text("{half", encoding="utf-8")
        self.assertIn("could not", self.c.tool("create_category", name="X"))
        self.assertEqual((self.lib / "state.json").read_text(encoding="utf-8"), "{half")

    def test_two_claudes_at_once_lose_nothing(self):
        others = [Client(self.lib) for _ in range(3)]
        def work(c, n): [c.tool("create_category", name=f"C{n}-{i}") for i in range(5)]
        jobs = [threading.Thread(target=work, args=(c, n)) for n, c in enumerate(others)]
        for j in jobs: j.start()
        for j in jobs: j.join()
        for c in others: c.close()
        self.assertEqual(sum(c["name"][:1] == "C" and "-" in c["name"] for c in self.state()["cats"]), 15)


if __name__ == "__main__":
    unittest.main()
