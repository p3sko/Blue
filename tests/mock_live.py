"""A fake League game for trying Blue without playing: serves tests/allgamedata.json on
http://127.0.0.1:8999/allgamedata with the game clock running from START seconds.
Run Blue with the environment variable BLUE_LIVE=http://127.0.0.1:8999/allgamedata."""
import json, sys, time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

START = float(sys.argv[1]) if len(sys.argv) > 1 else 636.0
DATA = json.loads((Path(__file__).parent / "allgamedata.json").read_text(encoding="utf-8"))
T0 = time.time()

class Live(BaseHTTPRequestHandler):
    def do_GET(self):
        DATA["gameData"]["gameTime"] = START + time.time() - T0
        body = json.dumps(DATA).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a): pass

HTTPServer(("127.0.0.1", 8999), Live).serve_forever()
