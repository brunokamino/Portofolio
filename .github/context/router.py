"""Local, read-only search. Run from the Git root. Generated data lives outside Git."""
import argparse
from collections import Counter, defaultdict
import csv
import io
import json
from pathlib import Path
import re
import subprocess
import time
import unicodedata

CFG = json.loads(Path(__file__).with_name("settings.json").read_text(encoding="utf8"))
CODE = set(".py .js .jsx .mjs .ts .tsx .html .htm .css .cs .cshtml .cpp .cc .cxx .h .hpp .c .rs .lua .gd .gdshader .astra .sql .java .php .rb .go .sh".split())
SKIP = {".github", ".git", ".godot", ".venv", "vendor", "target", "dist", "build", "node_modules",
        "graphify-out", "secrets", "uninstalled", "credentials", "library", "obj"}
STOP = set("a as o os um uma da do das dos na no nos nas de e em com para por que qual quais the and of in to".split())


def git(*args):
    return subprocess.check_output(["git", *args]).decode("utf8").rstrip("\n")


def words(text):
    folded = unicodedata.normalize("NFKD", text.casefold())
    folded = "".join(c for c in folded if not unicodedata.combining(c))
    return set(re.findall(r"[a-z0-9_]+", folded)) - STOP


def route(task):
    terms = words(task)
    for mode, names in [("history","historico history decisoes decisao roadmap"),
                        ("refactor","refatorar refatoracao refactor"),
                        ("impact","impacto impact dependencias dependencies"),
                        ("art","arte sprite sprites shader animacao art")]:
        if terms.intersection(names.split()):
            return mode
    return "symbol" if re.fullmatch(r"[\w.]+", task.strip()) else "bug"


def clip(text, cap, encoder=None):
    if encoder:
        return encoder.decode_bytes(encoder.encode_ordinary(text)[:cap]).decode(errors="ignore")
    return text.encode()[:cap].decode(errors="ignore")


def tracked():
    files = {}
    for item in git("ls-files", "--stage", "-z").split("\0"):
        if not item:
            continue
        meta, path = item.split("\t", 1)
        mode, blob, stage = meta.split()
        p = Path(path)
        if (not mode.startswith("100") or stage != "0" or p.is_symlink() or not p.is_file()
                or set(x.casefold() for x in p.parts) & SKIP
                or any(x.lower().startswith((".env","secret","credential")) for x in p.parts)
                or not p.resolve().is_relative_to(Path.cwd().resolve()) or p.stat().st_size > 2_000_000):
            continue
        if p.suffix.lower() in CODE | {".md", ".rst"} or path == CFG["queue"]:
            files[path] = blob
    return files


def read(path):
    return Path(path).read_text(encoding="utf-8-sig", errors="replace")


def queue(files):
    path = CFG["queue"]
    if path not in files:
        if Path(path).exists() or Path(path).is_symlink():
            raise ValueError("Queue must be a tracked, regular file")
        return "", 0
    raw = read(path)
    reader = csv.DictReader(io.StringIO(raw), strict=True)
    if not reader.fieldnames or "Etapa" not in reader.fieldnames:
        raise ValueError("Missing Etapa")
    keys = set()
    for row in reader:
        key = row.get("Etapa", "").strip().casefold() if row.get("Etapa") else ""
        if not key or key in keys or None in row or None in row.values():
            raise ValueError("Incomplete or duplicate queue entry")
        keys.add(key)
    if len(keys) > CFG["queue_limit"] or len(raw.encode()) > CFG["context_bytes"]:
        raise ValueError("Queue over budget, no partial rows allowed")
    return (raw if keys else ""), len(keys)


def load(directory, name):
    return json.loads((directory / name).read_text(encoding="utf8"))


def docs_index(files, previous=None):
    docs, reused = {}, 0
    for name, blob in files.items():
        if Path(name).suffix.lower() not in {".md", ".rst"}:
            continue
        old = (previous or {}).get(name)
        if old and old["blob"] == blob:
            docs[name] = old
            reused += 1
            continue
        text = read(name)
        links = set(re.findall(r"\]\(([^)#\s]+)", text))
        refs = set()
        for link in links:
            if ":" in link or link.startswith("/"):
                continue
            dest = (Path(name).parent / link).resolve()
            if dest.is_relative_to(Path.cwd()):
                refs.add(dest.relative_to(Path.cwd()).as_posix())
        docs[name] = {"blob": blob, "terms": sorted(words(text)),
                      "links": sorted(refs)}
    return docs, reused


def index(directory, previous=None):
    start = time.monotonic()
    sha, files = git("rev-parse", "HEAD"), tracked()
    _, count = queue(files)
    old = {}
    if previous and previous.is_file():
        saved = json.loads(previous.read_text(encoding="utf8"))
        if saved.get("version") == CFG["version"]:
            old = saved["docs"]
    docs, reused = docs_index(files, old)
    data = dict(version=CFG["version"], commit=sha, docs=docs)
    (directory / "rag.json").write_text(json.dumps(data, ensure_ascii=False), encoding="utf8")
    metrics = dict(commit=sha, documents=len(docs), reused=reused, queue=count,
                   elapsed_ms=round(1000*(time.monotonic()-start), 2))
    (directory / "index-metrics.json").write_text(json.dumps(metrics), encoding="utf8")
    print(json.dumps(metrics))


class Router:
    def __init__(self, directory=None):
        self.commit = git("rev-parse", "HEAD")
        self.files = tracked()
        self.queue, self.count = queue(self.files)
        self.method = "lexical"
        self.names = defaultdict(set)
        self.neighbors = defaultdict(set)
        self.lines = {}
        self.docs = None
        if directory:
            try:
                self.restore(directory)
            except (OSError, ValueError, KeyError, TypeError, AttributeError):
                self.names.clear()
                self.neighbors.clear()
                self.lines.clear()
                self.docs = None
        if self.docs is None:
            self.docs, _ = docs_index(self.files)

    def restore(self, folder):
        coverage, saved = load(folder, "coverage.json"), load(folder, "rag.json")
        if (coverage["commit"] != self.commit or saved["commit"] != self.commit
                or saved["version"] != CFG["version"] or git("status","--porcelain","--untracked-files=no")):
            return
        docs = saved["docs"]
        if {p: d["blob"] for p,d in docs.items()} != {
                p: b for p,b in self.files.items() if Path(p).suffix.lower() in {".md",".rst"}}:
            return
        for file, enabled in [("graph.json", coverage.get("inputs")), ("symbols.json", coverage.get("lexical"))]:
            if not enabled:
                continue
            data, ids = load(folder, file), {}
            for node in data["nodes"]:
                source = node.get("source_file", node["id"].split("#")[0])
                p = coverage["inputs"].get(source, source)
                ids[node["id"]] = p
                if p not in self.files:
                    continue
                label = node.get("label","").lower().removesuffix("()")
                if not label.isidentifier():
                    continue
                for part in {label, *label.split("_")}:
                    self.names[part].add(p)
                line = str(node.get("source_location") or node["id"].split(":")[-1])
                if re.fullmatch("L?[0-9]+",line):
                    self.lines[p,label] = int(line.lstrip("L"))
            for edge in data["links"]:
                a,b = ids[edge["source"]],ids[edge["target"]]
                if a != b and a in self.files and b in self.files:
                    self.neighbors[a].add(b)
                    self.neighbors[b].add(a)
        self.docs = docs
        self.method = "graphify+rag" if coverage.get("inputs") or coverage.get("lexical") else "rag"

    def rank(self, task, mode):
        terms = words(task)
        terms |= {a for t in terms for a in CFG["aliases"].get(t, [])}
        scores, notes = Counter(), Counter()
        for p in self.files:
            if p in self.docs or p == CFG["queue"]:
                continue
            score = 12 * len(terms & words(Path(p).stem.replace("_"," ")))
            if task.lower().strip() == Path(p).name.lower():
                score += 32
            if score:
                scores[p] += score
        for term in sorted(terms):
            for p in self.names.get(term, ()):
                scores[p] += 30 if (p,term) in self.lines else 6
        if not scores and mode != "history" and terms:
            for p in self.files:
                if Path(p).suffix.lower() in CODE:
                    text = read(p).lower()
                    hits = sum(min(4,text.count(w)) for w in terms)
                    if hits:
                        scores[p] += hits
        order = lambda d: sorted(d, key=lambda p: (-d[p],p))
        if mode in ("impact","refactor","art"):
            for p in order(scores)[:2]:
                for neighbor in self.neighbors[p]:
                    scores[neighbor] += 5
        paths = order(scores)
        if mode == "history":
            paths = []
        elif mode in ("impact","refactor","art"):
            paths = paths[:6 if mode == "refactor" else 4]
        else:
            second = len(paths)>1 and scores[paths[1]] >= CFG["second_ratio"]*scores[paths[0]]
            paths = paths[:2 if second else 1]
        for p,meta in self.docs.items():
            score = len(terms.intersection(meta["terms"])) + 3*len(terms & words(Path(p).stem))
            score += 5*len(set(paths).intersection(meta["links"]))
            if score or p.lower() in ("readme.md","rag/current.md"):
                notes[p] = score + (0.25 if p.lower()=="rag/current.md" else 0)
        return paths,order(notes)[:CFG["max_notes"]],terms

    def evidence(self, task, mode, notes_only=False):
        paths, notes, terms = self.rank(task, mode)
        selected = notes if notes_only or not paths else paths
        seen, results = set(), []
        for p in selected:
            text = read(p)
            lines = text.splitlines()
            if not lines:
                continue
            anchor = self.lines.get((p,task.lower().strip()),0)
            if not 0 < anchor <= len(lines) or task.strip().lower() not in lines[anchor-1].lower():
                def score(i):
                    line = lines[i].lower()
                    return sum(w in line for w in terms) + 6*int(task.lower().strip() in line)
                anchor = 1 + max(range(len(lines)),key=score)
            first = max(0,anchor-2)
            if len(lines[anchor-1]) > 550:
                line=lines[anchor-1]
                start=max(0,min([line.lower().find(w) for w in terms if w in line.lower()] or [0])-35)
                first=anchor-1
                snippet=line[start:start+900].strip()
            else:
                if len(lines[first]) > 180 and first != anchor-1:
                    first=anchor-1
                snippet = "\n".join(lines[first:first+7]).strip()
            if snippet and snippet not in seen:
                results.append((p,first+1,snippet))
                seen.add(snippet)
        return results

    def search(self, task, mode, encoder=None):
        evidence = self.evidence(task, mode)
        text = "\n\n".join(f"{p}:{n}\n{s[:900]}" for p,n,s in evidence)
        return clip(text, CFG["budgets"][mode], encoder)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["index","search"])
    parser.add_argument("folder",type=Path)
    parser.add_argument("tasks",nargs="*")
    parser.add_argument("--mode",choices=["auto", *CFG["budgets"]],default="auto")
    parser.add_argument("--previous",type=Path)
    parser.add_argument("--o200k",action="store_true")
    args = parser.parse_args()
    if args.action == "index":
        index(args.folder, args.previous)
    else:
        enc = None
        if args.o200k:
            import tiktoken
            enc = tiktoken.get_encoding("o200k_base")
        router = Router(args.folder)
        for task in args.tasks:
            print(router.search(task,route(task) if args.mode=="auto" else args.mode,enc))
