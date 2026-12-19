"""API Python 3.9+ e lançador da VM Astra, sem dependências externas."""
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile


def executable():
    here = Path(__file__).resolve().parent
    exe = "astra.exe" if os.name == "nt" else "astra"
    if os.getenv("ASTRA_BIN"):
        path = Path(os.environ["ASTRA_BIN"])
        if not path.is_absolute() or not path.is_file():
            raise FileNotFoundError("ASTRA_BIN deve apontar para o executável por caminho absoluto")
        return path
    arch = platform.machine().lower()
    if arch == "amd64":
        arch = "x86_64"
    system = sys.platform + "-" + arch
    base = (Path(os.environ["LOCALAPPDATA"]) / "Programs" if os.name == "nt"
            else Path.home() / ".local" / "opt")
    for folder in [here, here / "bin" / system, base / "Astra-Runtime-0.12.0-dev",
                   base / "Astra-Language-0.12.0-dev"]:
        path = folder / exe
        if path.is_file():
            return path
    raise FileNotFoundError("VM indisponível para " + system + ". Configure ASTRA_BIN.")


def run_file(path, *args, timeout=30, max_steps=None, allow_io=False):
    """Retorna CompletedProcess. Falhas geram CalledProcessError com stderr."""
    cmd = [str(executable()), "run", str(Path(path).resolve(strict=True))]
    if max_steps is not None:
        if type(max_steps) is not int or max_steps < 0:
            raise ValueError("max_steps precisa ser inteiro não negativo")
        cmd.extend(["--max-steps", str(max_steps)])
    if allow_io:
        cmd.append("--allow-io")
    cmd.extend(["--", *args])
    return subprocess.run(cmd, capture_output=True, encoding="utf-8", check=True, timeout=timeout)


def run_code(source, *args, **options):
    """Executa código em UTF-8. Para módulos locais, prefira run_file."""
    with tempfile.TemporaryDirectory(prefix="astra-") as folder:
        path = Path(folder) / "snippet.astra"
        path.write_text(source, encoding="utf-8")
        return run_file(path, *args, **options)


if __name__ == "__main__":
    args = sys.argv[1:] or ["repl"]
    if args[0].endswith((".astra", ".astc")):
        args.insert(0, "run")
    sys.exit(subprocess.call([str(executable()), *args]))
