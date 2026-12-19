"""Compare rectangular, non-integral and strided cases against a seeded NumPy oracle."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
ASTRA = ROOT / "target/release" / ("astra.exe" if os.name == "nt" else "astra")


def main():
    rng = np.random.default_rng(28)
    cases = 0
    cells = 0
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "differential.astra"
        for m, k, n in [(1, 1, 1), (3, 5, 7), (17, 65, 9), (33, 67, 21)]:
            for dtype in ("int64", "float64", "mixed"):
                left = rng.integers(-20, 21, (m, k))
                right = rng.integers(-20, 21, (k, n))
                if dtype == "float64":
                    left = rng.normal(size=(m, k))
                if dtype != "int64":
                    right = rng.normal(size=(k, n))
                reference = left @ right
                for tx, ty in [(False, False), (True, False), (False, True), (True, True)]:
                    lines = ["import astranum as an"]
                    for name, data, transpose in [("a", left, tx), ("b", right, ty)]:
                        source = data.T if transpose else data
                        lines.append("rows = []")
                        for row in source.tolist():
                            lines.append(f"rows.append({row})")
                        lines.append(f"{name} = an.array(rows)")
                        if transpose:
                            lines.append(f"{name} = an.transpose({name})")
                    for workers in (1, 2, 4, 8):
                        lines.append(f"print(an.matmul(a, b, {workers}))")
                    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
                    result = subprocess.check_output([ASTRA, "run", path], text=True, timeout=30)
                    outputs = result.splitlines()
                    if len(outputs) != 4 or len(set(outputs)) != 1:
                        raise ValueError("thread counts disagree")
                    for output in outputs:
                        actual = np.array(json.loads(output))
                        if dtype == "int64":
                            np.testing.assert_array_equal(actual, reference)
                        else:
                            np.testing.assert_allclose(actual, reference, rtol=1e-12, atol=1e-12)
                        cases += 1
                        cells += actual.size
    print(f"NumPy {np.__version__}, seed 28, {cases} products, {cells} cells verified")


if __name__ == "__main__":
    main()
