"""The renders of `render.py` as pictures for the window's drawing: python -I scripts/device/layers.py <renders dir> <out dir>

`<module>-<turn>`: the module with its glass, to lay over the live screens. Where glass lies over a screen it is see-through:
what is seen = reflection + share of the screen that comes through, so its opacity is 1 - share and its colour reflection /
opacity. `<module>-light`: the light of one LED and its spill, white, the strength in the opacity: tinted in the window.
Runs inside Blender, which reads EXR (`blender -b -P layers.py -- <renders> <out>`); `pack.py` then writes the WebP files.
"""
import pathlib
import sys

import numpy as np

argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
SRC, OUT = pathlib.Path(argv[0]), pathlib.Path(argv[1])


def read(p):
    import bpy

    im = bpy.data.images.load(str(p))
    im.colorspace_settings.name = "Non-Color"
    w, h = im.size
    a = np.empty(w * h * 4, np.float32)
    im.pixels.foreach_get(a)
    return a.reshape(h, w, 4)[::-1]


def tone(x, k=2.1):
    """Linear light to the screen's values, highlights rolled off softly."""
    x = np.clip(x * k, 0, None)
    x = x * (1 + x / 9) / (1 + x)
    x = x * 1.25
    return np.clip(np.where(x <= 0.0031308, x * 12.92, 1.055 * np.power(np.clip(x, 1e-6, None), 1 / 2.4) - 0.055), 0, 1)


def save(a, p):
    np.save(p.with_suffix(".npy"), np.round(np.clip(a, 0, 1) * 255).astype(np.uint8))


OUT.mkdir(parents=True, exist_ok=True)
for light in sorted(SRC.glob("*-light.exr")):
    # the LED's own surface is the brightest there is: full strength there, its spill on the body below it
    l = read(light)[..., :3].max(2, keepdims=True)
    l = np.clip(l / float(np.percentile(l, 99.5)), 0, 1) ** (1 / 1.8)
    # out to nothing at the picture's edge, so no frame shows where the spill is cut
    h, w = l.shape[:2]
    y, x = np.mgrid[0:h, 0:w]
    edge = np.minimum(np.minimum(x, w - 1 - x) / (w * 0.22), 1) if h > w else np.clip((0.5 - np.hypot(x / w - 0.5, y / h - 0.5)) / 0.14, 0, 1)
    l = l * (edge * edge * (3 - 2 * edge))[..., None]
    save(np.concatenate([np.ones_like(l).repeat(3, 2), l], 2), OUT / light.stem)
for black in sorted(SRC.glob("*-[0-9]*.exr")):
    name, turn = black.stem.rsplit("-", 1)
    b = read(black)
    body, cover = tone(b[..., :3]), b[..., 3:]
    white = SRC / f"{name}-white.exr"
    if white.exists():
        share = np.clip((read(white)[..., :3] - read(SRC / f"{name}-0.exr")[..., :3]).mean(2, keepdims=True), 0, 1)
        # light that spills from a white screen onto the body around it is not a window: only what is mostly screen counts
        share = np.where(share > 0.25, share, 0)
        seen = 1 - np.clip(share / max(1e-3, float(np.percentile(share[share > 0], 90))), 0, 1) * 0.985
    else:
        seen = np.ones_like(cover)
    # the even haze the glass has all over a screen would only grey the picture under it: the reflections stay, it goes
    through = seen < 0.5
    if through.any():
        haze = np.median(body[through[..., 0]], axis=0)
        body = np.where(through, np.clip(body - haze * 0.85, 0, 1), body)
    alpha = np.maximum(seen * cover, body.max(2, keepdims=True) * cover)
    save(np.concatenate([body * cover / np.maximum(alpha, 1e-3), alpha], 2), OUT / black.stem)
    print(black.stem, "ok")
