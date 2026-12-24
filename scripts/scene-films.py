"""The films of scripts/ui/scene-films.mjs as mp4: only what lies behind a key's window, the dial round beside it, 24 pictures a second
at the times the deck got them.   python -X utf8 scripts/scene-films.py <folder of scene-films.mjs> <out folder>"""
import bisect
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageDraw

src, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
FPS, ZOOM = 24, 1.5
GAP, PAD, DIAL = 8, 14, 250


def mask(size, shape):
    big = Image.new("L", (size[0] * 4, size[1] * 4), 0)
    getattr(ImageDraw.Draw(big), shape)((0, 0, size[0] * 4 - 1, size[1] * 4 - 1), **({"radius": 36} if shape == "rounded_rectangle" else {}), fill=255)
    return big.resize(size, Image.LANCZOS)


KEY, ROUND = mask((79, 75), "rounded_rectangle"), mask((DIAL, DIAL), "ellipse")
KEYS_W, KEYS_H = 5 * 79 + 4 * GAP, 3 * 75 + 2 * GAP
SIZE = (KEYS_W + DIAL + 3 * PAD, max(KEYS_H, DIAL) + 2 * PAD)


def frame(keys, dial):
    s = Image.new("RGB", SIZE, (17, 17, 20))
    top = (SIZE[1] - KEYS_H) // 2
    for i in range(15):
        x, y = (i % 5) * 100, (i // 5) * 99
        s.paste(keys.crop((x, y, x + 79, y + 75)), (PAD + (i % 5) * (79 + GAP), top + (i // 5) * (75 + GAP)), KEY)
    s.paste(dial.resize((DIAL, DIAL), Image.LANCZOS), (KEYS_W + 2 * PAD, (SIZE[1] - DIAL) // 2), ROUND)
    return s


def film(folder):
    times = json.loads((folder / "times.json").read_text(encoding="utf-8"))
    size = [round(v * ZOOM / 2) * 2 for v in SIZE]
    run = subprocess.Popen(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{SIZE[0]}x{SIZE[1]}", "-r", str(FPS), "-i", "-", "-vf", f"scale={size[0]}:{size[1]}:flags=lanczos",
         "-c:v", "libx264", "-threads", "2", "-preset", "slow", "-crf", "23", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(out / f"{folder.name}.mp4")], stdin=subprocess.PIPE)
    have = {}

    def at(which, ms):
        # before the first change the picture was the first one
        n = max(0, bisect.bisect_right(times[which], ms) - 1)
        if have.get(which, (None,))[0] != n:
            have[which] = (n, Image.open(folder / f"{which}-{n:04}.jpg").convert("RGB"))
        return have[which][1]

    for n in range(times["length"] * FPS // 1000):
        picture = frame(at("keys", n * 1000 / FPS), at("dial", n * 1000 / FPS))
        if n == FPS * 2:
            picture.save(out / f"{folder.name}.jpg", quality=88)
        run.stdin.write(picture.tobytes())
    run.stdin.close()
    assert run.wait() == 0, folder.name
    return f"{folder.name} {(out / f'{folder.name}.mp4').stat().st_size // 1024} KB"


# what has its film already is left; take the mp4 away to have it made again
folders = sorted(f for f in src.iterdir() if (f / "times.json").exists() and not (out / f"{f.name}.mp4").exists())
with ThreadPoolExecutor(3) as pool:
    print("\n".join(pool.map(film, folders)))
