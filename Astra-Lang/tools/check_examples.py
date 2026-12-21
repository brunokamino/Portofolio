"""Verify release examples and documented output offline, in a temporary directory."""
from pathlib import Path
import os
import re
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
target = root / os.environ.get("CARGO_TARGET_DIR", "target")
exe = target / "release" / ("astra.exe" if os.name == "nt" else "astra")


def invoke(folder, *args):
    result = subprocess.run([exe, *args], cwd=folder, capture_output=True, timeout=20)
    if result.returncode:
        raise RuntimeError(f"{args}: {result.stderr.decode('utf-8')}")
    return result.stdout.decode("utf-8").replace("\r\n", "\n")


def verify_examples(folder):
    samples = sorted((root / "examples").glob("*.astra"))
    for path in samples:
        shutil.copyfile(path, folder / path.name)
    for path in samples:
        flags = ["--types"] if path.stem in {"contas19", "tipos18", "fluxo20", "bibliotecas25", "fluxo27", "pagamentos32", "contas32", "data_db_batches", "data_order_bulk"} else []
        invoke(folder, "check", path.name, *flags)
        invoke(folder, "build", path.name, *flags)
        if path.name == "button.astra":
            continue
        permissions = ["--allow-db"] if path.stem in {"pagamentos32", "contas32", "pedido_jit", "data_db_batches", "data_order_bulk"} else []
        result = invoke(folder, "run", path.name, *flags, *permissions)
        if path.stem == "pedido_jit" and result != "3870\n":
            raise ValueError(f"unexpected SQLite result: {result!r}")
        if path.stem == "reducao_jit" and result != "150000055000000\n":
            raise ValueError(f"unexpected reduction: {result!r}")
        if path.stem == "metodos" and result != "55\n":
            raise ValueError(f"unexpected method result: {result!r}")
        if path.stem == "pagamentos32" and result != "ADM 20000 2\nBPG 8000 1\n2\nADM 5000\n":
            raise ValueError(f"unexpected MVC result: {result!r}")
        if path.stem == "contas32" and not result.startswith("ADM\n"):
            raise ValueError(f"unexpected ORM result: {result!r}")
        if path.stem == "data_db_batches" and result != (
            "Inseridos: 4\nADM 20000 3 2\nBPG 8000 1 1\nSQL confere: True\n"
            "Paginas: 2 2 1 4\nJuncoes: 4 Digital True\nLote rejeitado\n"
            "Transacao preservada: True 4\n"
        ):
            raise ValueError(f"unexpected AstraData/AstraDB result: {result!r}")
        if path.stem == "data_order_bulk" and result != (
            "Inseridos: 4\nUpsert: 2\nAtualizados: 1\nExcluidos: 1\n"
            "[5, 1, 3, 2]\nSQL confere: True\nCampo preservado: original\nTransacao: True\n"
        ):
            raise ValueError(f"unexpected bulk CRUD/order_by result: {result!r}")
        for args in [[path.with_suffix(".astc").name], [path.name, *flags, "--no-specialize"]]:
            if invoke(folder, "run", *args, *permissions) != result:
                raise ValueError(f"output differs for {path.name}, {args}")
    print(f"{len(samples)} examples checked and built, {len(samples)-1} compared across 3 modes")


def verify_manual(folder):
    guide = (root / "docs/GUIA_PT_BR.md").read_text(encoding="utf-8")
    blocks = re.findall(r"^`{3}astra\n(.*?)^`{3}\n(.*?)^`{3}text\n(.*?)^`{3}", guide, re.M | re.S)
    if not blocks or len(blocks) != guide.count("```astra\n"):
        raise ValueError("every Astra guide snippet needs an expected text block")
    runs = 0
    for i, (src, instructions, expected) in enumerate(blocks, 1):
        path = folder / f"guide{i}.astra"
        path.write_text(src, encoding="utf-8")
        invoke(folder, "check", path.name)
        if "import tkinter" in src:
            continue
        flags = []
        if "--allow-io" in instructions:
            flags.append("--allow-io")
        if "--carteira" in instructions:
            flags.extend(["--", "--carteira", "BPG", "--detalhes"])
        actual = invoke(folder, "run", path.name, *flags)
        if actual != expected:
            raise ValueError(f"block {i}: expected {expected!r}, got {actual!r}")
        runs += 1
    print(f"{len(blocks)} guide snippets checked, {runs} outputs verified")


def verify_native_docs(folder):
    from http.server import BaseHTTPRequestHandler, HTTPServer
    from threading import Thread

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self):
            body = self.rfile.read(int(self.headers["Content-Length"]))
            if self.path != "/vendas" or body != b'{"id":1}':
                self.send_error(400)
                return
            self.send_response(201)
            self.end_headers()
            self.wfile.write(b"ok")

    guide = (root / "docs/NATIVAS.md").read_text(encoding="utf-8")
    blocks = re.findall(r"^`{3}astra\n(.*?)^`{3}", guide, re.M | re.S)

    def example(marker):
        matches = [code for code in blocks if marker in code]
        if len(matches) != 1:
            raise ValueError(f"expected one native example for {marker}, got {len(matches)}")
        return matches[0]

    def verify(source, flag, expected):
        (folder / "native.astra").write_text(source, encoding="utf-8")
        actual = invoke(folder, "run", "native.astra", "--types", flag)
        if actual != expected:
            raise ValueError(f"{flag} expected {expected!r}, got {actual!r}")

    csv = example("csv.open(")
    binary = example("io.open_binary(")
    db = example("db.connect(")
    http = example("http.post_json(")
    payload = bytes(range(256)) * 257 + b"end"
    (folder / "origem.bin").write_bytes(payload)
    verify(binary, "--allow-io", "")
    if (folder / "destino.bin").read_bytes() != payload:
        raise ValueError("binary copy differs from source")
    verify(example("pathlib.listdir("), "--allow-io", "[]\n")
    if not (folder / "relatorios" / "dezembro").is_dir():
        raise ValueError("missing directory from pathlib example")
    verify(csv, "--allow-io", "2 2 True\n")
    verify(db, "--allow-db", '[["19.90"]]\n')
    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            verify(http.replace(":8080/", f":{server.server_port}/"), "--allow-net", "201 ok\n")
        finally:
            server.shutdown()
            thread.join()
    if len(blocks) != 5:
        raise ValueError("unexpected native guide example without verification")
    print(f"{len(blocks)} native guide examples verified locally")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        verify_examples(Path(work))
    with tempfile.TemporaryDirectory() as work:
        verify_manual(Path(work))
    with tempfile.TemporaryDirectory() as work:
        verify_native_docs(Path(work))
