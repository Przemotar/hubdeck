"""Numbered sheets from scripts/ui/review-deck.mjs, the keys as the deck shows them (only what lies behind a key's window).
   python -I scripts/review-sheets.py <folder with list-*.json> <out folder>"""
import json, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

src, out = Path(sys.argv[1]), Path(sys.argv[2])
FONT = lambda s: ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", s)
BG, INK = (24, 24, 28), (235, 235, 240)

def rounded(size, r):
    m = Image.new("L", (size[0] * 4, size[1] * 4), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, size[0] * 4 - 1, size[1] * 4 - 1), r * 4, fill=255)
    return m.resize(size)

def key(im, i):
    x, y = (i % 5) * 100, (i // 5) * 99
    return im.crop((x, y, x + 79, y + 75))

def panel(im):
    p = Image.new("RGB", (5 * 86 + 8, 3 * 82 + 8), (8, 8, 10))
    m = rounded((79, 75), 9)
    for i in range(15):
        p.paste(key(im, i), (8 + (i % 5) * 86, 8 + (i // 5) * 82), m)
    return p

def disc(im, s=240):
    im = im.resize((s, s)); m = Image.new("L", (s * 3, s * 3), 0); ImageDraw.Draw(m).ellipse((0, 0, s * 3 - 1, s * 3 - 1), fill=255)
    o = Image.new("RGB", (s, s), BG); o.paste(im, (0, 0), m.resize((s, s))); return o

def sheet(name, cells, cols, w, h, start=1):
    rows = -(-len(cells) // cols)
    s = Image.new("RGB", (cols * (w + 14) + 14, rows * (h + 34) + 14), BG); d = ImageDraw.Draw(s)
    for n, (im, text) in enumerate(cells):
        x, y = 14 + (n % cols) * (w + 14), 14 + (n // cols) * (h + 34)
        s.paste(im, (x, y)); d.text((x, y + h + 3), f"{name[0].upper()}{n + start} {text}"[: int(w / 6.3)], INK, FONT(14))
    s.save(out / f"{name}.png"); print(name, s.size, len(cells))

if src.name == "--panels":  # the pictures of the test `dump_style_panels`, twice as large
    src = Path(sys.argv[2]); out = Path(sys.argv[3]); out.mkdir(parents=True, exist_ok=True)
    for f in sorted(src.glob("*-0.jpg")):
        name = f.stem[:-2]; some = [panel(Image.open(p).convert("RGB")) for p in sorted(src.glob(f"{name}-?.jpg"))]
        some = [p.resize((p.width * 3 // 2, p.height * 3 // 2), Image.LANCZOS) for p in some]
        s = Image.new("RGB", (sum(p.width + 10 for p in some), some[0].height), BG); x = 0
        for p in some:
            s.paste(p, (x, 0)); x += p.width + 10
        s.save(out / f"{name}.png")
    sys.exit()
out.mkdir(parents=True, exist_ok=True)
items = {f.stem[5:]: json.loads(f.read_text("utf-8")) for f in src.glob("list-*.json")}
if "keys" in items:
    cells = [(key(Image.open(src / p["file"]).convert("RGB"), i).resize((158, 150), Image.LANCZOS), t) for p in items["keys"] for i, t in enumerate(p["text"])]
    for k in range(0, len(cells), 48):
        sheet(f"klawisze-{k // 48 + 1}", cells[k:k + 48], 8, 158, 150, k + 1)
if "dial" in items:
    sheet("tarcze", [(disc(Image.open(src / p["file"]).convert("RGB")), p["text"]) for p in items["dial"]], 6, 240, 240)
if "styles" in items:
    sheet("style", [(panel(Image.open(src / p["file"]).convert("RGB")), p["text"]) for p in items["styles"]], 2, 438, 254)
for what, name in (("presets", "presety"), ("savers", "wygaszacze")):
    if what not in items:
        continue
    it = items[what]; cells = []
    for a, b in zip(it[::2], it[1::2]):
        c = Image.new("RGB", (438 + 254, 254), BG); c.paste(panel(Image.open(src / a["file"]).convert("RGB")), (0, 0)); c.paste(disc(Image.open(src / b["file"]).convert("RGB")), (445, 7)); cells.append((c, a["text"]))
    for k in range(0, len(cells), 8):
        sheet(f"{name}-{k // 8 + 1}", cells[k:k + 8], 2, 692, 254, k + 1)
