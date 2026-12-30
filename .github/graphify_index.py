"""Run with Python 3.12 and graphifyy==0.9.138 from the repository root."""
import json
import shutil
import subprocess
import sys
import tempfile
from html.parser import HTMLParser
from pathlib import Path


class Scripts(HTMLParser):
    def __init__(self):
        super().__init__()
        self.inline = False
        self.blocks = []

    def handle_starttag(self, tag, attrs):
        if tag == "script":
            attrs = dict(attrs)
            self.inline = "src" not in attrs and attrs.get("type", "") in (
                "", "module", "text/javascript", "application/javascript")

    def handle_endtag(self, tag):
        if tag == "script":
            self.inline = False

    def handle_data(self, data):
        if self.inline and data.strip():
            self.blocks.append(data)


def git(*args):
    return subprocess.check_output(["git", *args]).decode()


def supplement(paths, out):
    """Separate lexical evidence from Graphify's AST results."""
    import re
    nodes, links = {}, []
    for name in paths:
        path = Path(name)
        nodes[name] = {"id": name, "kind": "file"}
        for line_no, line in enumerate(path.read_text(encoding="utf8", errors="replace").splitlines(), 1):
            match = re.match(r"^\s*(?:static\s+)?(class_name|class|func|signal|def)\s+(\w+)", line)
            target = None
            if match:
                target = f"{name}#{match[2]}:{line_no}"
                nodes[target] = {"id": target, "label": match[2], "kind": match[1]}
                relation = "declares"
            elif path.suffix == ".gd":
                ref = re.search(r'(?:preload|load)\(\s*["\x27]res://([^"\x27]+)', line.split("#", 1)[0])
                if ref:
                    target = "godot/" + ref[1]
                    relation = "references"
            else:
                ref = re.match(r"^\s*(?:from|import)\s+([\w.]+)", line)
                if ref:
                    target = "module:" + ref[1]
                    relation = "imports"
            if target:
                nodes.setdefault(target, {"id": target, "kind": "reference"})
                links.append({"source": name, "target": target, "relation": relation, "line": line_no})
    data = {"method": "lexical", "nodes": list(nodes.values()), "links": links}
    (out / "symbols.json").write_text(json.dumps(data, indent=2), encoding="utf8")


def build(root, out):
    extensions = ".py .js .mjs .jsx .ts .tsx .rs .c .cpp .h .hpp .cs .java .lua .go .rb .php .sh".split()
    inputs, excluded, lexical = {}, [], []
    for entry in git("ls-files", "--stage", "-z").split("\0"):
        if not entry:
            continue
        meta, name = entry.split("\t", 1)
        path = Path(name)
        if not meta.startswith("100") or path.is_symlink() or not path.is_file():
            continue
        if set(path.parts) & {".github", "vendor", "node_modules", "target", "dist", "build", "graphify-out"}:
            continue
        ext = path.suffix.lower()
        if ext in {".gd", ".astra"} and path.stat().st_size <= 2_000_000:
            lexical.append(name)
            continue
        if ext not in extensions + [".html", ".htm"]:
            if ext in {".gd", ".astra", ".gdshader"}:
                excluded.append(name)
            continue
        if path.stat().st_size > 2_000_000 or name.endswith(".min.js"):
            excluded.append(name)
            continue
        dest = root / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        if ext in {".html", ".htm"}:
            parser = Scripts()
            parser.feed(path.read_text(encoding="utf8", errors="replace"))
            if not parser.blocks:
                continue
            dest = dest.with_name(dest.name + ".inline.js")
            if Path(dest.relative_to(root)).exists():
                raise ValueError("Inline JS filename collision")
            dest.write_text("\n;\n".join(parser.blocks), encoding="utf8")
        else:
            shutil.copyfile(path, dest)
        inputs[dest.relative_to(root).as_posix()] = name

    report = {"commit": git("rev-parse", "HEAD").strip(), "inputs": inputs,
              "excluded": excluded, "status": "no_supported_sources"}
    if lexical:
        supplement(lexical, out)
        report.update(lexical=lexical, status="lexical_only")
    if inputs:
        subprocess.run(["graphify", "update", "."], cwd=root, check=True)
        generated = root / "graphify-out"
        graph = json.loads((generated / "graph.json").read_text())
        nodes = {n["id"] for n in graph["nodes"]}
        links = graph["links"]
        if not nodes or any(e[k] not in nodes for e in links for k in ("source", "target")):
            raise ValueError("Empty graph or dangling edge")
        report.update(status="ok", nodes=len(nodes), links=len(links),
                      version=graph["graph"]["graphify_version"])
        for name in ("graph.json", "GRAPH_REPORT.md", "graph.html"):
            if (generated / name).is_file():
                shutil.copyfile(generated / name, out / name)
    (out / "coverage.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    print(report["status"], len(inputs), "inputs,", report.get("nodes", 0), "nodes")


if __name__ == "__main__":
    output = Path(sys.argv[1]).resolve()
    output.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory() as tmp:
        build(Path(tmp), output)
