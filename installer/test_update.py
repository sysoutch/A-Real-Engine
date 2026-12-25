"""Tries an update from within the editor on this computer.

    python installer/test_update.py <folder> [mood] [port]

`installer/test-update.ps1` made <folder>. The old version is installed into
<folder>/engine, if it is not there yet, and opened with settings of its own.
The new one is served from here. Nothing leaves this computer.

Moods: good, forged (a byte is wrong), breaks (hangs up every 8 MB), slow
(3 MB a second), missing (404), full (as if the disk had no room).
Needs a build for tests: finished programs know no test server.
"""

import hashlib
import json
import os
import re
import subprocess
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

KEY = "{0B6D1B52-7C0E-4E0B-9F0B-5E2A3C7D9A11}"
NEW = "99.0.0"
CHUNK = 1 << 20
BREAK_AFTER = 8 << 20

folder = Path(sys.argv[1]).resolve()
mood = sys.argv[2] if len(sys.argv) > 2 else "good"
port = int(sys.argv[3]) if len(sys.argv) > 3 else 8765
setup = folder / NEW / f"a-real-engine-{NEW}-setup.exe"
engine = folder / "engine"
data = setup.read_bytes()
latest = {
    "version": NEW,
    "bytes": len(data),
    "sha256": hashlib.sha256(data).hexdigest(),
    "news": ["This version only pretends to be new", "It comes from a server on this computer"],
}


class Files(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/latest.json":
            return self.give(json.dumps(latest).encode(), 0)
        if self.path != f"/{setup.name}" or mood == "missing":
            return self.send_error(404)
        wanted = re.match(r"bytes=(\d+)-", self.headers.get("Range", ""))
        self.give(data, int(wanted[1]) if wanted else 0)

    def give(self, body, start):
        self.send_response(206 if start else 200)
        self.send_header("Content-Length", str(len(body) - start))
        if start:
            self.send_header("Content-Range", f"bytes {start}-{len(body) - 1}/{len(body)}")
        self.end_headers()
        sent = 0
        for at in range(start, len(body), CHUNK):
            piece = body[at : at + CHUNK]
            if mood == "forged" and at == start and len(body) > CHUNK:
                piece = bytes([piece[0] ^ 1]) + piece[1:]
            self.wfile.write(piece)
            sent += len(piece)
            if mood == "slow":
                time.sleep(1 / 3)
            if mood == "breaks" and sent >= BREAK_AFTER:
                break
        self.close_connection = True


environment = {
    **os.environ,
    "REAL_TEST_UPDATES": f"http://127.0.0.1:{port}",
    "REAL_TEST_APP": KEY,
}
if mood == "full":
    environment["REAL_TEST_FREE"] = "1000000"
# Settings, notes and downloads of its own, away from a real installation.
for name in ("APPDATA", "LOCALAPPDATA", "TEMP"):
    place = folder / "home" / name.lower()
    place.mkdir(parents=True, exist_ok=True)
    environment[name] = str(place)
environment["TMP"] = environment["TEMP"]

if not (engine / "real_editor.exe").exists():
    old = next(file for file in folder.glob("*/*-setup.exe") if file != setup)
    subprocess.run([old, "/VERYSILENT", "/SUPPRESSMSGBOXES", "/CURRENTUSER", f"/DIR={engine}"], check=True)
    print(f"installed {old.name} into {engine}")
server = ThreadingHTTPServer(("127.0.0.1", port), Files)
project = engine / "examples" / "Coin rush"
opened = subprocess.Popen([engine / "real_editor.exe", project], env=environment)
print(f"serving version {NEW} ({mood}), editor {opened.pid}. Ctrl+C ends it.", flush=True)
server.serve_forever()
