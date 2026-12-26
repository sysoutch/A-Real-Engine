"""Puts the programs of the games into the repository A-Real-Engine-Games, so that
this one does not have to hold them. With each deploy the website's server gets
them from there (fetch_games.sh), and a visitor does if the server has none.
    python website/tools/publish_games.py            upload what is new
    python website/tools/publish_games.py --check    only see whether all are there
Run games.py first, and deploy the website after it: play.js names the version
of each game. The version that the website loads until then stays too. The repository only ever has one commit, or it would grow
by all games with each upload."""
import hashlib
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent
play = root / "website/play"
copy = root / "dist/games"
REPOSITORY = "https://github.com/sysoutch/A-Real-Engine-Games.git"
SITE = "https://sysoutch.github.io/A-Real-Engine-Games"
LIVE = "https://arealengine.com/play/games.txt"
README = """# Games of A Real Engine

The browser programs of the games on [arealengine.com](https://arealengine.com). The website
gets them from here.

They are built from the open source code of
[A Real Engine](https://github.com/sysoutch/A-Real-Engine), where everything else is: the games
themselves, the engine, and the place for questions and issues. Each file is named after its
content. A script replaces the files here, so changes to this repository get lost.
"""
PAGE = """<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<meta name="robots" content="noindex">
<title>Games of A Real Engine</title>
<meta http-equiv="refresh" content="0; url=https://arealengine.com/">
<p>The games are on <a href="https://arealengine.com/">arealengine.com</a>.</p>
"""

text = (play / "play.js").read_text(encoding="utf-8")
games = dict(re.findall(r'\n  (\w+): \{ name: .*?\bwasm: "(\w+)"', text))
# Games that are away, see play.js, are not in it: they get removed there.
assert games, "play.js names no versions"


def git(*arguments):
    return subprocess.run(["git", "-C", copy, *arguments], check=True, capture_output=True, text=True).stdout.strip()


def is_online(game):
    request = urllib.request.Request(f"{SITE}/{game}/{games[game]}.wasm", method="HEAD")
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            return response.status == 200
    except (urllib.error.URLError, TimeoutError):
        return False


def on_website():
    """The versions that visitors get now, or None if the website does not say."""
    try:
        with urllib.request.urlopen(LIVE, timeout=20) as response:
            lines = response.read().decode().split("\n")
        return dict(line.split() for line in lines if len(line.split()) == 2) or None
    except (urllib.error.URLError, TimeoutError):
        return None


def missing():
    with ThreadPoolExecutor(8) as pool:
        return [game for game, there in zip(games, pool.map(is_online, games)) if not there]


def publish():
    if not (copy / ".git").exists():
        subprocess.run(["git", "clone", "--quiet", REPOSITORY, copy], check=True)
    git("fetch", "--quiet", "origin")
    if git("branch", "--remotes"):
        git("reset", "--quiet", "--hard", "origin/main")
    # The same name and address as in this repository.
    for key in ("user.name", "user.email"):
        value = subprocess.run(["git", "-C", root, "config", key], check=True, capture_output=True, text=True).stdout.strip()
        git("config", key, value)
    live = on_website()
    for game, version in games.items():
        built = play / game / "game_bg.wasm"
        there = copy / game / f"{version}.wasm"
        if not there.exists():
            assert built.exists(), f"{built} is missing: build the game and run games.py"
            assert hashlib.sha256(built.read_bytes()).hexdigest()[:16] == version, f"{game} is another version than play.js says: run games.py"
            # What visitors load now stays, and all others go. Without an answer, all stay.
            listed = (copy / game / "versions.txt")
            before = listed.read_text().split() if listed.exists() else []
            there.parent.mkdir(exist_ok=True)
            shutil.copyfile(built, there)
            keep = [version, *(old for old in before if live is None or old == live.get(game))]
            listed.write_text("\n".join(keep) + "\n", newline="\n")
            for old in there.parent.glob("*.wasm"):
                if old.stem not in keep:
                    old.unlink()
            print(f"{game}: {there.stat().st_size / 1e6:.1f} MB, {version}")
    # Games that the website no longer has.
    for old in copy.glob("*/versions.txt"):
        if old.parent.name not in games:
            shutil.rmtree(old.parent)
            print(f"{old.parent.name}: removed")
    (copy / "README.md").write_text(README, encoding="utf-8", newline="\n")
    (copy / "index.html").write_text(PAGE, encoding="utf-8", newline="\n")
    (copy / ".nojekyll").write_text("")
    (copy / ".gitattributes").write_text("*.wasm binary\n", newline="\n")
    shutil.copyfile(root / "LICENSE", copy / "LICENSE")
    git("add", "--all")
    if not git("status", "--porcelain"):
        print("nothing new")
        return
    # One commit without a parent, which takes the place of the last one.
    commit = git("commit-tree", git("write-tree"), "-m", "The games on arealengine.com")
    git("reset", "--quiet", "--soft", commit)
    git("push", "--quiet", "--force-with-lease", "origin", "HEAD:refs/heads/main")
    print("uploaded")


if "--check" not in sys.argv:
    publish()
    # GitHub needs a minute or two to show it.
    for _ in range(40):
        if not missing():
            break
        time.sleep(6)
left = missing()
print(f"not online: {', '.join(left)}" if left else f"all {len(games)} games are online")
sys.exit(bool(left))
