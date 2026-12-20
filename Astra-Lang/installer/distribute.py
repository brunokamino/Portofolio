"""Build, test and wrap the native Astra installers on the current host."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

from build import ROOT, TARGETS, VERSION


def wrap(binary, destination):
    with zipfile.ZipFile(destination, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        archive.write(binary, binary.name)
        archive.write(ROOT / "docs/INSTALACAO.md", "LEIA-ME.md")
    with zipfile.ZipFile(destination) as archive:
        if archive.testzip() or archive.read(binary.name) != binary.read_bytes():
            raise ValueError(destination)


def main():
    os.chdir(ROOT)
    target = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
    host = TARGETS[target]
    suffix = ".exe" if host.startswith("win") else ".run"
    out = ROOT / "target/packages"
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        stage = Path(tmp)
        def run(*args):
            subprocess.run(args, check=True, env=dict(os.environ, ASTRA_DIST=tmp, PYTHONUTF8="1"))

        run("cargo", "fetch", "--locked")
        run("cargo", "build", "--locked", "--release", "--workspace")
        exe = "astra.exe" if host.startswith("win") else "astra"
        run(sys.executable, "tools/check_projects.py", ROOT / "target/release" / exe)
        run(sys.executable, "tools/package_release.py", "--out", tmp)
        run(sys.executable, "installer/build.py", "--targets", target, "--input", tmp, "--out", tmp)
        run(sys.executable, "installer/test_install.py", "-v")
        for edition in ("Language", "Runtime"):
            base = f"Astra-{edition}-{VERSION}-dev-{host}"
            wrap(stage / (base + suffix), out / (base + ".zip"))
        shutil.copyfile(stage / f"Astra-Python-{VERSION}-dev.zip",
                        out / f"Astra-Python-{VERSION}-dev-{host}.zip")


if __name__ == "__main__":
    main()
