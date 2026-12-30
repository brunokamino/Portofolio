"""Offline checks including the actual checkout. No model or network access."""
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import gemini
import router as r


class Fixture:
    method, commit, count, queue = "rag", "a"*40, 0, ""
    docs = {"README.md": {}}

    def evidence(self, task, mode, notes_only):
        assert notes_only
        return [("README.md", 1, "Texto da nota. " * 70)]


class Tests(unittest.TestCase):
    def test_current(self):
        live = r.Router(folder)
        self.assertIn(live.method, {"graphify+rag","rag"})
        self.assertEqual(live.docs,r.docs_index(live.files)[0])
        docs, reused = r.docs_index(live.files,live.docs)
        self.assertEqual(reused,len(docs))
        text=live.search("history", "history")
        self.assertLessEqual(len(text.encode()),r.CFG["budgets"]["history"])
        if "README.md" in live.docs and r.read("README.md").strip():
            self.assertTrue(text)

    def test_wrong_revision(self):
        old = r.git
        with patch.object(r,"git") as call:
            call.side_effect = lambda *a: "stale" if a[0]=="rev-parse" else old(*a)
            self.assertEqual(r.Router(folder).method,"lexical")

    def test_limits(self):
        for mode,cap in r.CFG["budgets"].items():
            self.assertLessEqual(len(r.clip("á"*5000,cap).encode()),cap)
            raw,anchors = gemini.package(Fixture(),"consulta",mode)
            self.assertLessEqual(len((gemini.INSTRUCTION+raw).encode()),r.CFG["context_bytes"])
            self.assertLessEqual(sum(len(x["text"]) for x in anchors.values()),r.CFG["note_chars"][mode])
        self.assertEqual(r.route("impacto das mudanças"),"impact")
        self.assertEqual(r.route("get_name"),"symbol")

    def test_queue(self):
        f=Fixture()
        f.queue="Etapa,Trabalho\n"+"".join(f'{i},"{"ação, " * 40}item {i}"\n' for i in range(10))
        f.count=10
        _,sources=gemini.package(f,"consulta","history")
        self.assertEqual(sources["queue"]["text"],f.queue)
        f.queue *= 5
        with self.assertRaises(ValueError):
            gemini.package(f,"consulta","history")

    def test_no_leaks(self):
        with self.assertRaises(ValueError):
            gemini.package(Fixture(),"password=example_not_a_real_key","bug")
        with self.assertRaises(ValueError):
            gemini.validate(dict(summary="ok",findings=[dict(anchor="unknown",fact="ok")],
                                 next_steps=[],gaps=[]),{})

    def test_usage(self):
        def reply(payload):
            answer=dict(summary="ok",findings=[dict(anchor="n1.1",fact="ok")],next_steps=[],gaps=[])
            return dict(usageMetadata=dict(promptTokenCount=21,candidatesTokenCount=5,totalTokenCount=26),
                        candidates=[dict(finishReason="STOP",content={"parts":[{"text":json.dumps(answer)}]})])
        with tempfile.TemporaryDirectory() as temp, patch.dict(os.environ,{"GEMINI_API_KEY":"offline-test"}):
            out=Path(temp)
            gemini.run(Fixture(),"consulta","bug",out,False,lambda p:self.fail())
            self.assertIsNone(r.load(out,"gemini-usage.json")["input_tokens"])
            gemini.run(Fixture(),"consulta","bug",out,True,reply)
            info=r.load(out,"gemini-usage.json")
            self.assertNotIn("consulta",str(info))
            self.assertEqual(info["total_tokens"],26)
            self.assertEqual(r.load(out,"handoff.json")["result"]["findings"][0]["evidence"]["path"],"README.md")
            with self.assertRaises(ValueError):
                gemini.run(Fixture(),"consulta","bug",out,True,lambda p:dict(
                    usageMetadata={"promptTokenCount":33},candidates=[{"finishReason":"MAX_TOKENS"}]))
            self.assertEqual(r.load(out,"gemini-usage.json")["input_tokens"],33)


if __name__=="__main__":
    folder=Path(sys.argv.pop(1))
    unittest.main()
