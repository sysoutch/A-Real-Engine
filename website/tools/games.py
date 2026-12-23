"""Copies the browser builds from dist/web into website/play, without the
Windows user name in them, and writes their sizes into play.js.
    python website/tools/games.py
Build them first: web\\build.ps1 platformer, coin_rush -Package real_demos
and web\\build.ps1 shaders (the landscape)."""
import os
import re
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent
user = os.environ.get("USERNAME", "").encode()
script = root / "website/play/play.js"
text = script.read_text(encoding="utf-8")
for built, name in [("coin_rush", "coin_rush"), ("platformer", "platformer"), ("shaders", "landscape")]:
    for file in ["game_bg.wasm", "game.js"]:
        data = (root / "dist/web" / built / file).read_bytes()
        # The same length, so that nothing in the program moves.
        if user:
            data = data.replace(user, b"x" * len(user))
            assert user.lower() not in data.lower(), f"{file} of {name} still holds the user name"
        (root / "website/play" / name / file).write_bytes(data)
        if file.endswith(".wasm"):
            text, found = re.subn(rf"(\n  {name}: \{{.*?\bsize: )\d+", rf"\g<1>{len(data)}", text)
            assert found == 1, f"play.js has no size for {name}"
            print(f"{name}: {len(data) / 1e6:.1f} MB")
script.write_text(text, encoding="utf-8", newline="\n")
