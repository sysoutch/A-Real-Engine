"""Films the clips of the website's front page anew and writes them, with a
picture for each, into website/clips.
    python website/tools/clips.py [name ...]
Needs ffmpeg and Pillow. The camera's ways are in
crates/real_engine/examples/shaders.rs, under CLIPS."""
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

root = Path(__file__).resolve().parent.parent.parent
# Name: (size, strength of compression, where in the clip its picture is from)
CLIPS = {
    "grass": ((960, 540), 27, 0.62),
    "trails": ((960, 540), 25, 0.9),
    "under_water": ((960, 540), 25, 0.44),
    "mirror": ((960, 540), 26, 0.5),
    "looks": ((960, 540), 27, 0.16),
    "skies": ((1920, 720), 29, 0.5),
}
wanted = sys.argv[1:] or list(CLIPS)
subprocess.run(["cargo", "build", "--release", "-q", "-p", "real_engine", "--example", "shaders"], cwd=root, check=True)
program = root / "target/release/examples/shaders"
into = root / "website/clips"


def film(name):
    (width, height), strength, moment = CLIPS[name]
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([program, "--clip", folder, name], cwd=root, check=True, stdout=subprocess.DEVNULL)
        frames = sorted((Path(folder) / name).glob("*.png"))
        subprocess.run([
            "ffmpeg", "-y", "-v", "error", "-framerate", "30", "-i", f"{folder}/{name}/%04d.png",
            "-vf", f"scale={width}:{height}:flags=lanczos", "-c:v", "libx264", "-profile:v", "high",
            "-pix_fmt", "yuv420p", "-crf", str(strength), "-preset", "slow", "-movflags", "+faststart",
            str(into / f"{name}.mp4"),
        ], check=True)
        picture = Image.open(frames[int(moment * (len(frames) - 1))]).convert("RGB")
        picture.resize((width, height), Image.LANCZOS).save(into / f"{name}.webp", quality=84, method=6)
    size = (into / f"{name}.mp4").stat().st_size
    return f"{name}: {len(frames) / 30:.0f} s, {size / 1e6:.1f} MB"


# Two at a time: more would only wait for the graphics card.
with ThreadPoolExecutor(2) as pool:
    for line in pool.map(film, wanted):
        print(line)
