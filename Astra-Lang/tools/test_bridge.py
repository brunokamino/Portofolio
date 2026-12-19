"""Optional libraries are exercised when installed. No external API calls."""
import hashlib
import importlib.util
from pathlib import Path
import runpy
import tempfile
import unittest

root = Path(__file__).resolve().parents[1]
dispatch = runpy.run_path(str(root / "crates/vm/src/bridge.py"))["dispatch"]
local = [True, False, False, False]


class Bridge(unittest.TestCase):
    def test_permissions(self):
        for method in ["excel.read", "excel.write", "sqlserver", "pdf", "serve",
                       "window", "async.hashes", "unknown"]:
            with self.assertRaises(PermissionError):
                dispatch([method, []], [False] * 4)

    def test_ordered_io(self):
        with tempfile.TemporaryDirectory() as work:
            files = [Path(work) / str(i) for i in range(7)]
            for p in files:
                p.write_bytes(p.name.encode() * 100000)
            result = dispatch(["async.hashes", [[str(p) for p in files]]], local)
            self.assertEqual(result, [hashlib.sha256(p.read_bytes()).hexdigest() for p in files])

    @unittest.skipUnless(importlib.util.find_spec("openpyxl"), "optional openpyxl")
    def test_excel(self):
        with tempfile.TemporaryDirectory() as work:
            file = str(Path(work) / "output.xlsx")
            rows = [{"id": "001", "name": "=literal"}, {"id": "002", "name": "João"}]
            self.assertEqual(dispatch(["excel.write", [file, rows]], local), 2)
            self.assertEqual(dispatch(["excel.read", [file, "Dados", 2, 2]], local), rows)
            self.assertEqual(dispatch(["excel.read", [file, None, 3, 1]], local), rows[1:])

    @unittest.skipUnless(importlib.util.find_spec("reportlab"), "optional reportlab")
    def test_pdf(self):
        with tempfile.TemporaryDirectory() as work:
            path = Path(work) / "report.pdf"
            dispatch(["pdf", [str(path), ["Teste"]]], local)
            self.assertTrue(path.read_bytes().startswith(b"%PDF"))

    @unittest.skipUnless(importlib.util.find_spec("numpy"), "optional numpy")
    def test_numpy(self):
        self.assertEqual(dispatch(["numpy.dot", [[1, 2], [3, 4]]], local), 11)

    @unittest.skipUnless(importlib.util.find_spec("pandas"), "optional pandas")
    def test_pandas(self):
        data = [{"g": "ADM", "n": 3}, {"g": "ADM", "n": 5}]
        self.assertEqual(dispatch(["pandas.group_sum", [data, "g", "n"]], local), [{"g":"ADM","n":8}])


if __name__ == "__main__":
    unittest.main()
