"""Unit tests for the measurement/gate logic with deliberately mocked timings."""
import contextlib
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import benchmark


class BenchmarkGateTests(unittest.TestCase):
    def test_text_line_endings(self):
        raw = b"14399055\r\nline  \nend\r"
        with patch("benchmark.subprocess.run") as run:
            run.return_value.stdout = raw
            run.return_value.stderr = b"raw\r\n"
            out, err, _ = benchmark.invoke(["example"])
        self.assertEqual(out, b"14399055\nline  \nend\r")
        self.assertEqual(err, b"raw\r\n")

    def run_gate(self, candidate_seconds, mismatch=False):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()  # Match benchmark.main when the temporary path is an alias.
            (root / "benchmarks").mkdir()
            (root / "benchmarks" / "fixture.astra").write_text("print(42)\n")
            report = root / "report.json"
            baseline = root / "old-astra"
            candidate = root / "target" / "release" / ("astra.exe" if os.name == "nt" else "astra")
            args = ["benchmark.py", "--skip-build", "--runs", "5", "--baseline-exe", str(baseline), "--json", str(report)]
            def invoke(command):
                if "-c" in command:
                    return b"Python test version\n", b"", 0.001
                if command[0] == "rustc":
                    return b"rustc test version\n", b"", 0.001
                if Path(command[0]) == baseline:
                    return (b"wrong\n" if mismatch else b"42\n"), b"", 1.0
                if Path(command[0]) == candidate:
                    return b"42\n", b"", candidate_seconds
                return b"42\n", b"", 2.0
            with patch.object(benchmark, "root", root), patch.object(benchmark, "invoke", side_effect=invoke), patch.object(sys, "argv", args), patch.dict("os.environ", {"CARGO_TARGET_DIR": str(root / "target")}), contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                status = benchmark.main()
            return status, json.loads(report.read_text())
    def test_improvement(self):
        status, report = self.run_gate(0.9)
        self.assertEqual(status, 0)
        self.assertTrue(report["gate_passed"])
        self.assertEqual(len(report["cases"][0]["seconds"]["baseline"]["samples"]), 5)
    def test_regression(self):
        status, report = self.run_gate(1.10)
        self.assertEqual(status, 1)
        self.assertEqual(report["regressions"], ["fixture"])
    def test_output_mismatch(self):
        with self.assertRaisesRegex(ValueError, "baseline stdout mismatch"):
            self.run_gate(1.0, mismatch=True)


if __name__ == "__main__":
    unittest.main()
