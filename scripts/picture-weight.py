"""Where the bytes of a scene's picture go: the weight of every 8 x 8 block of the JPEG the keys module is sent (quality 98,
full colour, the standard Huffman tables), worked out from the block's own numbers.

    .venv/Scripts/python -X utf8 -I scripts/picture-weight.py <out.png> <picture.jpg> [...]

A map beside each picture (black: nothing, white: 60 bytes a block and more), the KB, and what share the finest detail
(the upper half of the frequencies) takes. A scene that is too slow on the deck is mended where the map is white.
"""

import io
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ZIG = sorted(((y, x) for y in range(8) for x in range(8)), key=lambda p: (p[0] + p[1], p[0] if (p[0] + p[1]) % 2 else p[1]))
C = np.array([[np.sqrt((1 if k == 0 else 2) / 8) * np.cos((2 * n + 1) * k * np.pi / 16) for n in range(8)] for k in range(8)])
# the standard table's code lengths for sizes 0..10 with no zeros before, near enough
BASE = [0, 2, 2, 3, 4, 5, 7, 8, 10, 16, 16]


def blocks(jpeg: Image.Image):
    """The quantised numbers of every block, one array a colour plane, and the tables."""
    q = [np.array(t, float) for t in (jpeg.quantization.get(0), jpeg.quantization.get(1, jpeg.quantization.get(0)))]
    ycc = np.asarray(jpeg.convert("YCbCr"), float) - 128
    h, w = (ycc.shape[0] // 8) * 8, (ycc.shape[1] // 8) * 8
    out = []
    for c in range(3):
        b = ycc[:h, :w, c].reshape(h // 8, 8, w // 8, 8).transpose(0, 2, 1, 3)
        d = C @ b @ C.T
        table = np.zeros((8, 8))
        for i, (y, x) in enumerate(ZIG):
            table[y, x] = q[min(c, 1)].reshape(8, 8)[y, x]
        out.append(np.rint(d / table))
    return out


def bits(planes):
    """Bits a block: each number's size and the length of its code by the zeros before it."""
    total = np.zeros(planes[0].shape[:2])
    fine = np.zeros_like(total)
    for p in planes:
        run = np.zeros_like(total)
        for i, (y, x) in enumerate(ZIG):
            v = np.abs(p[:, :, y, x])
            size = np.where(v > 0, np.floor(np.log2(np.maximum(v, 1))) + 1, 0)
            if i == 0:
                total += size + 3
                continue
            on = v > 0
            code = np.take(BASE, np.minimum(size, 10).astype(int)) + np.minimum(run * 1.6, 12)
            add = np.where(on, code + size, 0)
            total += add
            fine += add * (y + x > 7)
            run = np.where(on, 0, run + 1)
        total += 4
    return total, fine


if __name__ == "__main__":
    rows = []
    for f in sys.argv[2:]:
        raw = Path(f).read_bytes()
        im = Image.open(io.BytesIO(raw))
        total, fine = bits(blocks(im))
        scale = len(raw) * 8 / total.sum()
        by = total * scale / 8
        windows = [by[r * 99 // 8 : (r * 99 + 75) // 8, c * 100 // 8 : (c * 100 + 79) // 8].sum() / 1024 for r in range(3) for c in range(5)]
        print(f"{Path(f).stem:32} {len(raw) / 1024:5.0f} KB, the finest detail {100 * fine.sum() / total.sum():.0f} %, by window: " + " ".join(f"{w:.1f}" for w in windows))
        heat = Image.fromarray(np.clip(by / 60 * 255, 0, 255).astype(np.uint8)).resize((by.shape[1] * 8, by.shape[0] * 8), 0).convert("RGB")
        row = Image.new("RGB", (970, 272))
        row.paste(im.convert("RGB"), (0, 0))
        row.paste(heat, (490, 0))
        rows.append(row)
    sheet = Image.new("RGB", (970, 280 * len(rows)))
    for i, r in enumerate(rows):
        sheet.paste(r, (0, 280 * i))
    sheet.save(sys.argv[1])
