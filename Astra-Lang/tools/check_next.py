"""Integration tests using the freshly built executable, without external services."""
from check_examples import invoke, root as repository
from pathlib import Path
import subprocess
import sys
import tempfile

with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    invoke(root, "check", str(repository / "demos" / "mis.astra"), "--types")
    invoke(root, "new", "sample")
    app = root / "sample"
    invoke(app, "test")
    lib = app / "vendor" / "answer.astra"
    lib.write_text("def value():\n    return 42\n", encoding="utf-8")
    invoke(app, "add", "vendor/answer.astra")
    invoke(app, "update")
    invoke(app, "install")
    src = app / "main.astra"
    src.write_text("import answer\nprint(answer.value())\n", encoding="utf-8")
    invoke(app, "build", "--release")
    assert invoke(app, "run", "main.astc") == "42\n"
    if sys.platform != "darwin":
        invoke(app, "build", "--exe")
        src.unlink()
        bundle = app / ("main.exe" if sys.platform == "win32" else "main.app")
        assert subprocess.check_output([bundle], cwd=root, timeout=10).strip() == b"42"
    src.write_text("""import astra.query as m0
import astra.test as m1
import astra.dataframe as m2
import astra.python as m3
import astra.excel as m4
import astra.sqlserver as m5
import astra.pdf as m6
import astra.ui as m7
import astra.web as m8
import astra.scheduler as m9
import astra.process as m10
import astra.mail as m11
import astra.bigint as m12
import astra.parallel as m13
import astra.ai as m14
import astra.config as m15
print(m12.calculate("99999999999999999999", "+", "1"))
""", encoding="utf-8")
    try:
        invoke(app, "run", src.name)
    except RuntimeError as error:
        assert "--python" in str(error), error
    else:
        raise AssertionError("bridge ran without explicit interpreter")
    result = invoke(app, "run", src.name, "--python", sys.executable)
    assert result.strip() == "100000000000000000000", result
print("project, local lock, embedded modules and Python permissions verified")

if sys.platform.startswith("linux"):
    from astra_kernel import Kernel
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "sample.astra"
        src.write_bytes((repository / "examples/kernel_next.astra").read_bytes())
        assert invoke(tmp, "run", src.name).strip() == "17 18"
        invoke(tmp, "build", src.name)
        native = Kernel(src.with_suffix(".astc"), "revenue")
        assert native(3, 4) == 17 and native(-2, 5) == -5
        try:
            native(2**62, 2)
        except OverflowError:
            pass
        else:
            raise AssertionError("unchecked overflow")
        binary = Path(tmp) / "revenue"
        native.build(binary)
        assert subprocess.check_output([binary, "3", "4"], timeout=10).strip() == b"17"
    print("ASTC numeric JIT and AOT verified")

with tempfile.TemporaryDirectory() as temp:
    invoke(temp, "check", str(repository / "crates/cli/apps/pad.astra"))
    script = Path(temp) / "tools.astra"
    script.write_text(r"""import astra.editor as pad
print(pad.sql_in("001\nO'Brien"))
print(pad.unique_lines("a\nb\na"))
print(pad.sort_lines("b\na"))
print(pad.sql_temp("007"))
""", encoding="utf-8")
    expected = "IN (N'001', N'O''Brien')\na\nb\na\nb\nCREATE TABLE #Lista (Valor nvarchar(max) NOT NULL);\nINSERT INTO #Lista (Valor) VALUES\n(N'007');\n"
    assert invoke(temp, "run", script.name, "--types") == expected
    try:
        invoke(temp, "pad")
    except RuntimeError as exc:
        assert "--python" in str(exc), exc
    else:
        raise AssertionError("missing interpreter accepted")
    print("AstraPad++ application, SQL tools and interpreter gate verified")
