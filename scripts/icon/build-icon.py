"""The app icon (owner, 2026-12-24: today's icon "taken to the best finish", version 1, with an edge): six light keys,
3 x 2, on a tile in the app's violet. The idea is k1 of 2026-10-30 (no key lit on its own, no outline, the tile to the
edges, one drawing at every size); redrawn: gaps twice as wide so the keys stay apart at 16 px, corners whose
curvature is continuous, one light over all six keys, one violet shadow. How it came about: private/ab/session73/ikona/.
Contrast at 3:1 on a dark / light Windows taskbar: 72 / 59 % of it at 16 px, 67 / 63 % at 32 px.

Writes app/src-tauri/icons/hubdeck-win.svg (the tile to the edges: Windows' neighbours fill 97-100 % of their
square), hubdeck.svg (the macOS grid, 824 of 1024, for the .icns, the site and README) and
hubdeck-discord.svg (square, the keys inside the circle crop), then renders the PNGs into icons/build.
Then, in app/: `pnpm tauri icon src-tauri/icons/build/hubdeck-1024.png` (remove icons/android and icons/ios),
and `python -I scripts/icon/pack-icon.py`. The window draws it itself: `Logo` in app/src/components/panels/profiles.tsx.

    python -I scripts/icon/build-icon.py
"""
import math
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[2]
ICONS = ROOT / "app" / "src-tauri" / "icons"
BUILD = ICONS / "build"
RENDER = pathlib.Path(__file__).resolve().parent / "render.mjs"

TILE = ("#8d77fb", "#6c49f0", "#4f25d6")
FACE = ("#ffffff", "#efeaff")
EDGE, SHADOW = "#a896f5", "#240a8c"
KEY, GAP, LIP, UP = 232, 64, 13, 12  # the block sits a little above the middle: its edge and shadow weigh below


def rounded(x: float, y: float, w: float, h: float, r: float, m: float) -> str:
    """A rounded rectangle whose curvature grows from zero at the side: a superellipse corner (exponent m) as deep
    as an arc of radius r. A plain arc starts with a jump; Figma's smoothing peaks before its arc and looks cut."""
    p = min(0.41421 * r / (math.sqrt(2) * (1 - 2 ** (-1 / m))), w / 2, h / 2)
    n = 36
    turn = [math.pi / 2 * i / n for i in range(n + 1)]
    q = [(p * (1 - max(0.0, math.cos(t)) ** (2 / m)), p * (1 - math.sin(t) ** (2 / m))) for t in turn]
    back = q[::-1]
    pts = [(x + u, y + v) for u, v in q] + [(x + w - u, y + v) for u, v in back]
    pts += [(x + w - u, y + h - v) for u, v in q] + [(x + u, y + h - v) for u, v in back]
    return "M" + "L".join(f"{u:.2f} {v:.2f}" for u, v in pts) + "Z"


def drawing(square: bool = False, keys_scale: float = 1.0) -> str:
    """The icon on a 1024 square: the tile filling it, the six keys."""
    x0, y0 = (1024 - 3 * KEY - 2 * GAP) / 2, (1024 - 2 * KEY - GAP) / 2 - UP
    spots = [(x0 + c * (KEY + GAP), y0 + r * (KEY + GAP)) for r in range(2) for c in range(3)]

    def keys(dy: float = 0, taller: float = 0) -> str:
        return "".join(rounded(x, y + dy, KEY, KEY + taller, KEY * 0.25, 2.5) for x, y in spots)

    tile = "M0 0H1024V1024H0Z" if square else rounded(0, 0, 1024, 1024, 230, 2.35)
    k = keys_scale
    group = f'<g transform="translate({512 * (1 - k):.1f} {512 * (1 - k):.1f}) scale({k})">' if k != 1 else "<g>"
    return f'''<defs>
<linearGradient id="tile" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="1024"><stop offset="0" stop-color="{TILE[0]}"/><stop offset=".5" stop-color="{TILE[1]}"/><stop offset="1" stop-color="{TILE[2]}"/></linearGradient>
<linearGradient id="face" gradientUnits="userSpaceOnUse" x1="0" y1="{y0}" x2="0" y2="{y0 + 2 * KEY + GAP}"><stop offset="0" stop-color="{FACE[0]}"/><stop offset="1" stop-color="{FACE[1]}"/></linearGradient>
<filter id="soft" filterUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024"><feGaussianBlur stdDeviation="12"/></filter>
</defs><path d="{tile}" fill="url(#tile)"/>{group}<path d="{keys(LIP + 10)}" fill="{SHADOW}" fill-opacity=".36" filter="url(#soft)"/><path d="{keys(0, LIP)}" fill="{EDGE}"/><path d="{keys()}" fill="url(#face)"/></g>'''


def svg(inner: str, scale: float = 1.0) -> str:
    off = (1024 - 1024 * scale) / 2
    g = f'<g transform="translate({off:.1f} {off:.1f}) scale({scale:.4f})">{inner}</g>' if scale != 1.0 else inner
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">{g}</svg>\n'


def main() -> None:
    BUILD.mkdir(parents=True, exist_ok=True)
    files = {
        "hubdeck-win": svg(drawing()),
        "hubdeck": svg(drawing(), 824 / 1024),
        "hubdeck-discord": svg(drawing(square=True, keys_scale=0.88)),
    }
    for name, text in files.items():
        (ICONS / f"{name}.svg").write_text(text, encoding="utf-8", newline="\n")
    subprocess.run(
        ["node", str(RENDER), str(BUILD),
         f"{ICONS / 'hubdeck-win.svg'}:16,20,24,32,48,64,128,256",
         f"{ICONS / 'hubdeck.svg'}:1024,256",
         f"{ICONS / 'hubdeck-discord.svg'}:512"],
        check=True, cwd=ROOT,
    )


if __name__ == "__main__":
    main()
