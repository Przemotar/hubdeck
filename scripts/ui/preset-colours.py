"""The light colours of a preset, measured from its moving thumbnail (docs/KNOWLEDGE.md, session 49):
a hue histogram of 36 bins, smoothed by its neighbours, of the saturated and bright pixels of every
frame of app/public/looks/<id>.webp, weighted by saturation x brightness; a second colour only with a
quarter of the first one's weight and 40 degrees away; written as hsv(h, 0.85, 1). Prints the lines of
PRESET_LIGHTS (engine.ts).

    python -I scripts/ui/preset-colours.py <id> [<id> ...]
"""
import colorsys
import pathlib
import sys

import numpy as np
from PIL import Image, ImageSequence

LOOKS = pathlib.Path(__file__).resolve().parents[2] / "app/public/looks"


def colours(path):
    weight, angle = np.zeros(36), np.zeros((36, 2))
    for frame in ImageSequence.Iterator(Image.open(path)):
        h, s, v = np.asarray(frame.convert("RGB").convert("HSV"), dtype=float).reshape(-1, 3).T / 255
        keep = (s > 0.35) & (v > 0.35)
        h, w = h[keep], (s * v)[keep]
        b = np.minimum((h * 36).astype(int), 35)
        np.add.at(weight, b, w)
        for axis, f in enumerate((np.cos, np.sin)):
            np.add.at(angle[:, axis], b, f(h * 2 * np.pi) * w)
    smooth = weight + 0.5 * (np.roll(weight, 1) + np.roll(weight, -1))
    if not smooth.any():
        return []
    out = []
    for b in np.argsort(-smooth):
        around = [b - 1, b, (b + 1) % 36]
        x, y = angle[around].sum(axis=0)
        hue = np.degrees(np.arctan2(y, x)) % 360
        if not out:
            out.append((hue, smooth[b]))
        elif smooth[b] >= out[0][1] / 4 and abs((hue - out[0][0] + 180) % 360 - 180) >= 40:
            out.append((hue, smooth[b]))
            break
    return ["#" + "".join(f"{round(c * 255):02x}" for c in colorsys.hsv_to_rgb(hue / 360, 0.85, 1)) for hue, _ in out]


for name in sys.argv[1:]:
    print(f'  "{name}": [{", ".join(f"{c!r}".replace(chr(39), chr(34)) for c in colours(LOOKS / f"{name}.webp"))}],')
