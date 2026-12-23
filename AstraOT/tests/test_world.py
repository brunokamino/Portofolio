import importlib.util
import json
import os
from pathlib import Path
import tempfile
import threading
import unittest
from urllib.request import Request, urlopen
from urllib.error import HTTPError

spec = importlib.util.spec_from_file_location("astraot_server", Path(__file__).resolve().parents[1] / "server.py")
server = importlib.util.module_from_spec(spec)
spec.loader.exec_module(server)

class WorldTests(unittest.TestCase):
    def test_invalid_requests(self):
        for data in ([], {"name": "../x", "action": "status"},
                     {"name": "a", "action": "move", "dx": True, "dy": 0},
                     {"name": "a", "action": "move", "dx": 1, "dy": 1}):
            with self.assertRaises(ValueError):
                server.validate(data)

    def test_world_and_http(self):
        exe = os.environ.get("ASTRA_BIN", "astra")
        with tempfile.TemporaryDirectory() as directory:
            engine = server.Engine(exe, directory)
            with server.make_server(engine, 0) as http:
                t = threading.Thread(target=http.serve_forever, daemon=True)
                t.start()
                base = "http://127.0.0.1:" + str(http.server_port)
                def command(action, name="Knight", **kw):
                    data = json.dumps(dict(action=action, name=name, **kw)).encode()
                    with urlopen(Request(base + "/command", data=data, headers={"Content-Type": "application/json"}), timeout=15) as response:
                        return json.load(response)
                try:
                    with urlopen(base + "/health", timeout=5) as response:
                        self.assertTrue(json.load(response)["ok"])
                    with self.assertRaises(HTTPError) as error:
                        command("move", dx=1, dy=1)
                    self.assertEqual(error.exception.code, 400)
                    error.exception.close()
                    self.assertEqual(command("status")["error"], "unknown_player")
                    self.assertTrue(command("create")["ok"])
                    self.assertEqual(command("create")["error"], "player_exists")
                    self.assertTrue(command("create", "Mage")["ok"])
                    self.assertEqual(command("attack")["error"], "out_of_range")
                    self.assertEqual(command("move", dx=1, dy=0)["player"]["x"], 2)
                    self.assertEqual(command("move", dx=0, dy=1)["error"], "blocked_tile")
                    self.assertEqual(command("move", dx=1, dy=0)["error"], "occupied_tile")
                    self.assertEqual(command("attack")["monster"]["hp"], 20)
                    self.assertEqual(command("attack")["monster"]["hp"], 10)
                    won = command("attack")
                    self.assertEqual(won["monster"]["hp"], 0)
                    self.assertEqual(won["player"]["xp"], 25)
                    self.assertEqual(won["player"]["level"], 2)
                    self.assertEqual(won["player"]["gold"], 5)
                    self.assertEqual(command("status", "Mage")["monster"]["hp"], 0)
                    self.assertEqual(command("attack")["error"], "monster_dead")
                    self.assertEqual(command("status")["player"]["gold"], 5)
                finally:
                    http.shutdown()
                    t.join(timeout=5)
            reopened = server.Engine(exe, directory)
            self.assertEqual(reopened.command({"action": "status", "name": "Knight"})["player"]["level"], 2)

if __name__ == "__main__":
    unittest.main()
