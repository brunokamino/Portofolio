"""Regression tests for the embedded Tk backend, with an optional real display."""
import codecs
import importlib.util
import os
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

path = Path(__file__).resolve().parents[1] / "crates/vm/src/automation/editor.py"
spec = importlib.util.spec_from_file_location("editor", path)
pad = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pad)


class PadTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.file = Path(temp.name) / "edição.sql"

    def test_encoding_and_newlines(self):
        for encoding, bom in [("utf-8", b""), ("utf-8", codecs.BOM_UTF8),
                              ("utf-16-le", codecs.BOM_UTF16_LE), ("utf-16-be", codecs.BOM_UTF16_BE),
                              ("cp1252", b"")]:
            raw = bom + "ação\r\nfim".encode(encoding)
            self.file.write_bytes(raw)
            value, enc, nl, original = pad.load_text(self.file, "cp1252" if encoding == "cp1252" else None)
            self.assertEqual(value, "ação\nfim")
            pad.persist(self.file, value, enc, nl, original)
            self.assertEqual(self.file.read_bytes(), raw)

    def test_conflict_or_encoding_error_preserves_original(self):
        self.file.write_text("before", encoding="utf8")
        digest = pad.load_text(self.file)[3]
        self.file.write_bytes(b"external")
        with self.assertRaises(ValueError):
            pad.persist(self.file, "overwrite", "utf8", "\n", digest)
        with self.assertRaises(UnicodeError):
            pad.persist(self.file, "字", "cp1252", "\n", digest)
        self.assertEqual(self.file.read_bytes(), b"external")

    def test_binary_and_mixed_rejected(self):
        for data in [b"a\0b", b"a\r\nb\n"]:
            self.file.write_bytes(data)
            with self.assertRaises(ValueError):
                pad.load_text(self.file)

    def test_filter_and_preview(self):
        rx = pad.pattern(r"id=(\d+)", True, False)
        self.assertEqual(rx.sub(r"[\1]", "ID=32"), "[32]")
        self.assertEqual(pad.table_csv('id;name\n001;"A;B"')[1], ["001", "A;B"])
        self.assertIn("+b", pad.compare("a\n", "b\n"))

    def test_query_read_only(self):
        c = sqlite3.connect(self.file)
        c.execute("create table t (n)")
        c.close()
        self.assertEqual(pad.read_query(self.file,"select count(*) as n from t"), [["n"], (0,)])
        with self.assertRaises(ValueError):
            pad.read_query(self.file, "drop table t")
        with self.assertRaises(sqlite3.Error):
            pad.read_query(self.file, "WITH a AS (SELECT 1) INSERT INTO t VALUES(5)")

    @unittest.skipUnless(os.environ.get("DISPLAY"), "requires a test display")
    def test_real_window(self):
        root = pad.tk.Tk()
        self.addCleanup(root.destroy)
        errors = []
        app = pad.App(root, {"title": "AstraPad++", "commands": ["Exemplo"]}, "astra", True)
        root.report_callback_exception = lambda t, e, tb: errors.append(str(e))
        root.update()
        d = app.new("select id from contratos\nselect 2", "test.sql")
        root.update()
        d.draw()
        self.assertTrue(d.t.tag_ranges("word"))
        app.search()
        app.term.set("select")
        app.repl.set("SELECT")
        app.replace(True)
        root.update()
        self.assertEqual(d.text().count("SELECT"), 2)
        d.t.edit_undo()
        self.assertTrue(d.text().startswith("select"))
        app.switch()
        app.grid([["Id"],["001"]])
        app.browse(self.file.parent)
        root.update()
        with patch.object(pad.msg, "askyesnocancel", return_value=None):
            app.close()
        self.assertEqual(len(app.docs), 2)
        with patch.object(pad.files, "asksaveasfilename", return_value=str(self.file)):
            self.assertTrue(app.save())
        app.close()
        root.update()
        self.assertEqual(len(app.docs), 1)
        self.assertEqual(app.open(self.file).text(), "select id from contratos\nselect 2")
        root.update()
        self.assertEqual(errors, [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
