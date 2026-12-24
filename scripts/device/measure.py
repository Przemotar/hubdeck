"""A photo of the deck straightened over the base's grid, to measure on: python -I scripts/device/measure.py <photo> <out.png> x,y x,y x,y x,y

The four points are the base's corners in the photo (the modules' outer corners at the height of their tops): upper left, upper
right, lower right, lower left. The result has 250 pixels a cell with the grid drawn over it; where the grid lies on the seams
between the modules the numbers can be trusted, except that what stands high (knobs, the dial) looks a few percent too large.
"""
import sys

import numpy as np
from PIL import Image, ImageDraw

photo, out = sys.argv[1:3]
S, W, H = 250, 6, 4
rows, rhs = [], []
for (x, y), (u, v) in zip([tuple(map(float, p.split(","))) for p in sys.argv[3:7]], [(0, 0), (W, 0), (W, H), (0, H)]):
    u, v = u * S, v * S
    rows += [[u, v, 1, 0, 0, 0, -u * x, -v * x], [0, 0, 0, u, v, 1, -u * y, -v * y]]
    rhs += [x, y]
h = np.linalg.solve(np.array(rows), np.array(rhs))
im = Image.open(photo).convert("RGB").transform((W * S, H * S), Image.PERSPECTIVE, tuple(h), Image.BICUBIC)
im = im.point(lambda v: min(255, int((v / 255) ** 0.55 * 255)))  # black on black: the shadows opened up
d = ImageDraw.Draw(im)
for i in range(1, W):
    d.line((i * S, 0, i * S, H * S), fill=(200, 170, 0))
for i in range(1, H):
    d.line((0, i * S, W * S, i * S), fill=(200, 170, 0))
im.save(out)
