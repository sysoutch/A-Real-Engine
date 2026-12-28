"""Makes games/race from the project that the editor builds for it.

    cargo run -p real_editor -- --shot <folder> "race project"
    python games/tools/race/build.py <folder>

The editor makes everything with its own tools: the starter game Kart, opponents, laps and
menus, and then the whole scene as fake 3D. Change crates/real_editor/src/pictures/race.rs
or the scripts here, never the files this writes. `node games/tools/music.mjs race` makes
the music."""
import re
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).parent
GAME = HERE.parents[1] / "race"
made = Path(sys.argv[1]) / "project"
assert (made / "project.ron").exists(), f"no project in {made}"

# Everything but the music, and what only an assistant or the editor reads.
KEPT = {"sounds"}
LEFT_OUT = {"AGENTS.md", "CLAUDE.md", ".claude", ".mcp.json", ".gitignore", ".editor", "csharp", "types"}
GAME.mkdir(exist_ok=True)
for old in GAME.iterdir():
    if old.name not in KEPT:
        shutil.rmtree(old) if old.is_dir() else old.unlink()
for new in made.iterdir():
    if new.name in LEFT_OUT or new.name in KEPT:
        continue
    if new.is_dir():
        shutil.copytree(new, GAME / new.name)
    else:
        shutil.copy(new, GAME / new.name)

files = sorted(file.relative_to(GAME).as_posix() for file in GAME.rglob("*") if file.is_file())
listed = "".join(f'    "{file}",\n' for file in files)
code = HERE.parents[2] / "crates/real_demos/src/race.rs"
if code.exists():
    text = re.sub(r"(= project!\[).*?(\];)", lambda found: found[1] + "\n" + listed + "];", code.read_text(encoding="utf-8"), count=1, flags=re.S)
    code.write_text(text, encoding="utf-8", newline="\n")
print(f"wrote {GAME.name} with {len(files)} files, {sum((GAME / file).stat().st_size for file in files) / 1e6:.1f} MB")
