"""Build both native installers from release ZIPs produced by package_release.py."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import subprocess as sp
import tempfile
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
TARGETS = {"x86_64-pc-windows-msvc": "win32-x86_64",
           "x86_64-pc-windows-gnu": "win32-x86_64",
           "x86_64-unknown-linux-gnu": "linux-x86_64",
           "aarch64-apple-darwin": "darwin-arm64"}


def read_release(folder, target):
    with zipfile.ZipFile(folder / f"Astra-{VERSION}-dev-{target}.zip") as z:
        data = {}
        for line in z.read("SHA256SUMS").decode().splitlines():
            digest, name = line.split("  ", 1)
            path = PurePosixPath(name)
            if path.is_absolute() or ".." in path.parts or "\\" in name or ":" in name:
                raise ValueError(name)
            content = z.read(name)
            if hashlib.sha256(content).hexdigest() != digest:
                raise ValueError("Checksum: " + name)
            data[name] = content
    return data


def shared():
    return {**{n: (HERE / n).read_bytes() for n in ["astra_runtime.py", "demo.py", "total.py"]},
            "examples/total.astra": (ROOT / "examples/total.astra").read_bytes(),
            "LEIA-ME.md": (ROOT / "docs/INSTALACAO.md").read_bytes()}


def build(args):
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    portable = shared()
    for target in args.targets:
        release = read_release(args.input, target)
        windows = target.startswith("x86_64-pc-windows")
        exe = "astra.exe" if windows else "astra"
        runtime = {k: v for k, v in release.items()
                   if k.startswith("licenses/") or k in (exe, "BUILD.txt")}
        for name, data in runtime.items():
            portable["bin/" + TARGETS[target] + "/" + name] = data
        for edition in ["Runtime", "Language"]:
            files = {**(release if edition == "Language" else runtime), **shared()}
            if windows:
                files["Astra.cmd"] = b'@echo off\r\nsetlocal DisableDelayedExpansion\r\ncd /d "%~dp0"\r\n"%~dp0astra.exe" repl\r\n'
            else:
                files["Astra.command"] = b'#!/bin/sh\ncd "$(dirname "$0")" || exit 1\nexec ./astra repl\n'
            title = f"Astra-{edition}-{VERSION}-dev"
            binary = out / (title + "-" + TARGETS[target] + (".exe" if windows else ".run"))
            with tempfile.TemporaryDirectory() as tmp:
                src = Path(tmp) / "files.rs"
                lines = [f'const VERSION:&str="{VERSION}";', f'const TARGET:&str="{target}";',
                         f'const LANGUAGE:bool={str(edition == "Language").lower()};',
                         f'const NAME:&str="{title}";', 'static FILES:&[(&str,&[u8])]=&[']
                for i, (name, content) in enumerate(sorted(files.items())):
                    (Path(tmp) / str(i)).write_bytes(content)
                    lines.append(f'({json.dumps(name, ensure_ascii=False)},include_bytes!("{i}")),')
                src.write_text("\n".join(lines + ["];"]), encoding="utf-8")
                cmd = ["rustc", "--edition=2021", "-O", "--target", target, "setup.rs", "-o", binary]
                linker = os.getenv("CARGO_TARGET_" + target.upper().replace("-", "_") + "_LINKER")
                if linker:
                    cmd += ["-C", "linker=" + linker]
                if windows:
                    resource = Path(tmp) / "setup.res"
                    if target.endswith("msvc"):
                        sdk = Path(os.environ["ProgramFiles(x86)"]) / "Windows Kits/10/bin"
                        rc = max(sdk.glob("10.*/x64/rc.exe"),
                                 key=lambda p: tuple(map(int, p.parents[1].name.split("."))))
                        sp.run([rc, "/nologo", "/fo", resource, "setup.rc"], cwd=HERE, check=True)
                    else:
                        sp.run([args.zig, "rc", "setup.rc", resource], cwd=HERE, check=True)
                    cmd += ["-C", "link-arg=" + str(resource)]
                sp.run(cmd, cwd=HERE, env=dict(os.environ, ASTRA_FILES=str(src)), check=True)
                print(binary, flush=True)
    with zipfile.ZipFile(out / f"Astra-Python-{VERSION}-dev.zip", "w", compression=8) as z:
        for name, data in sorted(portable.items()):
            entry = zipfile.ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = (0o100755 if name.endswith("/astra") else 0o100644) << 16
            z.writestr(entry, data, compress_type=zipfile.ZIP_DEFLATED)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--input", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--targets", nargs="+", choices=TARGETS, default=[t for t in TARGETS if not t.endswith("msvc")])
    p.add_argument("--zig", default="zig")
    build(p.parse_args())
