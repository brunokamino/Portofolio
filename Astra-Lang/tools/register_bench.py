"""Isolated full-process comparisons. Run from Astra-Lang on Linux."""
import statistics
import sys
import tempfile
from pathlib import Path

from native_bench import source, execute

before, after, native, jit = map(Path, sys.argv[1:])
with tempfile.TemporaryDirectory() as tmp:
    case = Path(tmp) / "case.astra"
    expression = Path(tmp) / "expression.astra"
    for n in [1000000, 10000000]:
        program = source("multi", n)
        case.write_text(program)
        expression.write_text(program.split("\ntotal =")[0])
        expected = execute([sys.executable, case])[0]
        commands = [[after, "run", case], [native, "multi", str(n)], [jit, expression, str(n)]]
        times = [[], [], []]
        for trial in range(-1, 9):
            for pos in range(3):
                idx = (trial + pos) % 3
                output, ms = execute(commands[idx])
                if output != expected:
                    raise ValueError((n, idx, output, expected))
                if trial >= 0:
                    times[idx].append(ms)
        print("JIT", n, *[round(statistics.median(s), 4) for s in times], times)

    for count in (1, 2, 3, 4, 5):
        classes = "".join(f"class C{i}:\n    def __init__(self):\n        self.a = 1\n        self.b = 2\n        self.x = {i}\n    def inc(self, y):\n        self.x = self.x + y\n        return self.x\n" for i in range(count))
        items = ", ".join(f"C{i}()" for i in range(count))
        case.write_text(classes + f"items = [{items}]\ns = 0\nfor i in range(1000000):\n    c = items[i % {count}]\n    s = s + c.inc(i % 5)\nprint(s)\n")
        expected = execute([sys.executable, case])[0]
        times = [[], []]
        for trial in range(-1, 10):
            for pos in range(2):
                idx = (trial + pos) % 2
                output, ms = execute([[before, after][idx], "run", case])
                if output != expected:
                    raise ValueError((count, idx, output, expected))
                if trial >= 0:
                    times[idx].append(ms)
        print("CLASSES", count, *[round(statistics.median(s), 4) for s in times], times)
