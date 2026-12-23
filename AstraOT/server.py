"""Local HTTP/JSON laboratory. Game rules run in the Astra executable."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from http.server import BaseHTTPRequestHandler, HTTPServer

SCRIPT = Path(__file__).resolve().with_name("main.astra")
MAX_BODY = 4096

def validate(data):
    if not isinstance(data, dict):
        raise ValueError("expected_object")
    name = data.get("name")
    action = data.get("action")
    if not isinstance(name, str) or not re.fullmatch(r"[A-Za-z0-9_]{1,24}", name):
        raise ValueError("invalid_name")
    if not isinstance(action, str) or action not in ("create", "status", "move", "attack"):
        raise ValueError("unknown_action")
    result = {"name": name, "action": action}
    if action == "move":
        dx, dy = data.get("dx"), data.get("dy")
        if type(dx) is not int or type(dy) is not int or abs(dx) + abs(dy) != 1:
            raise ValueError("invalid_step")
        result.update(dx=dx, dy=dy)
    return result

class Engine:
    def __init__(self, executable, directory):
        exe = shutil.which(str(executable))
        if not exe:
            raise FileNotFoundError("Astra executable not found")
        self.exe = str(Path(exe).resolve())
        self.directory = Path(directory).resolve()
        self.directory.mkdir(parents=True, exist_ok=True)

    def command(self, data):
        data = validate(data)
        request = self.directory / "request.json"
        tmp = self.directory / "request.tmp"
        tmp.write_text(json.dumps(data), encoding="utf-8")
        os.replace(tmp, request)
        proc = subprocess.run(
            [self.exe, "run", str(SCRIPT), "--allow-db", "--allow-io"],
            cwd=self.directory, capture_output=True, text=True,
            encoding="utf-8", timeout=10, check=True,
        )
        result = json.loads(proc.stdout)
        if not isinstance(result, dict) or type(result.get("ok")) is not bool:
            raise RuntimeError("invalid_engine_response")
        return result

def make_server(engine, port=8080):
    class Handler(BaseHTTPRequestHandler):
        def respond(self, status, value):
            body = json.dumps(value).encode("utf-8")
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            if self.path == "/health":
                self.respond(200, {"ok": True, "mode": "local-demo"})
            else:
                self.respond(404, {"ok": False, "error": "not_found"})

        def do_POST(self):
            if self.path != "/command":
                self.respond(404, {"ok": False, "error": "not_found"})
                return
            try:
                size = int(self.headers.get("Content-Length", "0"))
                if self.headers.get("Transfer-Encoding") or not 0 < size <= MAX_BODY:
                    raise ValueError("invalid_length")
                data = validate(json.loads(self.rfile.read(size)))
            except (ValueError, UnicodeError):
                self.respond(400, {"ok": False, "error": "invalid_request"})
                return
            try:
                self.respond(200, engine.command(data))
            except (subprocess.SubprocessError, OSError, ValueError, RuntimeError):
                self.respond(500, {"ok": False, "error": "engine_failure"})

        def setup(self):
            super().setup()
            self.connection.settimeout(5)

    # Single worker deliberately serializes world changes and request files.
    return HTTPServer(("127.0.0.1", port), Handler)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--astra", default=os.environ.get("ASTRA_BIN", "astra"))
    parser.add_argument("--data", default=str(SCRIPT.parent / "runtime"))
    parser.add_argument("--port", type=int, default=8080)
    args = parser.parse_args()
    engine = Engine(args.astra, args.data)
    with make_server(engine, args.port) as server:
        print("AstraOT local lab: http://127.0.0.1:" + str(server.server_port), flush=True)
        server.serve_forever()

if __name__ == "__main__":
    main()
