"""The layers of `layers.py` as the window's files: python -I scripts/device/pack.py <layers dir> app/public/device"""
import pathlib
import sys

import numpy as np
from PIL import Image

SRC, OUT = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
total = 0
for p in sorted(SRC.glob("*.npy")):
    a = np.load(p)
    f = OUT / f"{p.stem}.webp"
    if p.stem.endswith("-light"):
        # a mask: how strong the light is, as brightness
        Image.fromarray(a[..., 3], "L").save(f, quality=88, method=6)
    else:
        Image.fromarray(a, "RGBA").save(f, quality=90, alpha_quality=95, method=6)
    total += f.stat().st_size
print(len(list(OUT.glob("*.webp"))), "files,", round(total / 1024), "KB")
