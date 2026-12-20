"""Package a Cargo release binary. Fixed order, names, permissions and timestamps."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def notices(metadata, zig):
    files = {}
    for package in metadata["packages"]:
        if not package["source"]:
            continue
        directory = Path(package["manifest_path"]).parent
        name = package["name"] + "-" + package["version"]
        choices = sorted(path for path in directory.iterdir()
                         if path.is_file() and path.name.lower().startswith("license"))
        if not choices:
            raise ValueError(f"Missing notices for {name}")
        for notice in choices:
            files[f"licenses/{name}/{notice.name}"] = notice.read_bytes()
    docs = Path(command("rustc", "--print", "sysroot")) / "share/doc/rust"
    for path in [docs / "COPYRIGHT-library.html", *sorted((docs / "licenses").glob("*.txt"))]:
        files["licenses/rust/" + path.name] = path.read_bytes()
    if zig:
        for path in ["LICENSE", "lib/libunwind/LICENSE.TXT", "lib/libcxx/LICENSE.TXT", "lib/libcxxabi/LICENSE.TXT", "lib/libc/mingw/COPYING"]:
            files["licenses/zig/" + path] = (zig / path).read_bytes()
    return files


def package(target, output, zig):
    metadata = json.loads(command("cargo", "metadata", "--locked", "--offline", "--format-version", "1"))
    host = command("rustc", "-vV").split("host: ")[1].splitlines()[0]
    folder = Path(metadata["target_directory"])
    if target:
        folder /= target
    platform = target or host
    binary = "astra.exe" if "windows" in platform else "astra"
    files = notices(metadata, zig)
    files[binary] = (folder / "release" / binary).read_bytes()
    for pattern in ["README.md", "CHANGELOG.md", "docs/*.md", "docs/ganhos-jit.svg", "docs/desempenho-jit.json", "docs/benchmark-linux.svg", "docs/benchmark-012.json", "examples/*.astra", "examples/dialogos/*.astra", "editors/vscode/*"]:
        for path in ROOT.glob(pattern):
            files[path.relative_to(ROOT).as_posix()] = path.read_bytes()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    files["BUILD.txt"] = (
        f"Astra {version} development\nTarget {platform}\n{command('rustc', '-V')}\n"
        f"Cargo.lock SHA-256 {sha((ROOT / 'Cargo.lock').read_bytes())}\n"
        "Experimental build. See docs/RELEASE.md before use.\n"
    ).encode()
    files["SHA256SUMS"] = "".join(f"{sha(data)}  {name}\n" for name, data in sorted(files.items())).encode()
    output.mkdir(parents=True, exist_ok=True)
    archive = output / f"Astra-{version}-dev-{platform}.zip"
    with zipfile.ZipFile(archive, "w") as z:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = (0o100755 if name == binary else 0o100644) << 16
            z.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    with zipfile.ZipFile(archive) as z:
        for name, data in files.items():
            if z.read(name) != data:
                raise ValueError(name)
    print(sha(archive.read_bytes()), archive)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--target", help="Cargo target triple if built with --target")
    p.add_argument("--zig-root", type=Path, help="Zig distribution used for cross-linking")
    p.add_argument("--out", type=Path, default=ROOT / "target/dist")
    a = p.parse_args()
    package(a.target, a.out, a.zig_root)
