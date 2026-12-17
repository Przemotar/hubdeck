"""Does a scene take the eye from the icons? (owner, 2026-12-17: "czy to nie zabiera za bardzo focusu z ikon")

The same page of keys (a profile file) over several scenes, drawn by the engine with and without the
icons; in the middle of each key window (50x50 px) it reads the scene alone: how light (mean, 95th
percentile), how busy (mean edge), how much it moves at rest in half a second; and how far the icons
and labels stand from the scene beside them (contrast ratio, the median key).

    python -I scripts/ui/icon-focus.py <profile.json> <out dir> <x-a.wgsl | kind> [...]

Needs the release test binary (see look-check.py). A lower "busy" and "moves" and a higher "contrast" are better.
"""
import os
import pathlib
import statistics
import subprocess
import sys

from PIL import Image, ImageChops, ImageFilter, ImageStat

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
lc = __import__("look-check")
deck_view = __import__("deck-view").deck_view


def film(what: str, sheet: pathlib.Path, profile: str, bare: bool) -> list[Image.Image]:
    p = pathlib.Path(what)
    env = dict(os.environ, HUBDECK_FX=p.stem, HUBDECK_SHEET=str(sheet), HUBDECK_SECONDS="3", HUBDECK_TURN="0", HUBDECK_PROFILE=profile)
    if p.suffix:
        env["HUBDECK_SHADER_DIR"] = str(p.resolve().parent)
    if bare:
        env["HUBDECK_BARE"] = "1"
    run = subprocess.run([str(lc.binary()), "fx_film", "--ignored", "--nocapture", "--exact", "engine::canvas::tests::fx_film"], env=env, capture_output=True, text=True, timeout=600)
    files = sorted(sheet.glob("*.png"))
    if run.returncode or not files:
        sys.exit(f"{what}: {(run.stdout + run.stderr)[-2000:]}")
    size = next((w for w in run.stdout.split("JPEG ")[1:]), "?").split(" KB")[0]
    return [Image.open(f).convert("RGB") for f in files], size


def lum(c) -> float:
    lin = [(v / 255 / 12.92) if v / 255 <= 0.03928 else ((v / 255 + 0.055) / 1.055) ** 2.4 for v in c]
    return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]


def main() -> None:
    profile, out, scenes = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3:]
    out.mkdir(parents=True, exist_ok=True)
    print(f"{'scene':<14}{'light':>7}{'p95':>7}{'busy':>7}{'moves':>7}{'contrast':>10}{'worst':>7}{'KB':>7}")
    for what in scenes:
        name = pathlib.Path(what).stem
        (bare, _), (full, kb) = film(what, out / f"{name}-bare", profile, True), film(what, out / f"{name}-full", profile, False)
        light, p95, busy, moves, contrast = [], [], [], [], []
        a, b, f = bare[48], bare[60], full[48]
        edges = a.convert("L").filter(ImageFilter.FIND_EDGES)
        for x0, y0, x1, y1 in lc.windows(0):
            cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
            box = (cx - 25, cy - 25, cx + 25, cy + 25)
            g = sorted(a.convert("L").crop(box).getdata())
            light.append(statistics.mean(g) / 255)
            p95.append(g[int(len(g) * 0.95)] / 255)
            busy.append(ImageStat.Stat(edges.crop(box)).mean[0])
            moves.append(ImageStat.Stat(ImageChops.difference(a, b).convert("L").crop(box)).mean[0])
            # the content: clearly lighter than the bare scene there; what is beside it: the rest
            win = (x0 + 2, y0 + 2, x1 - 2, min(y1 - 2, 270))
            up = [(lum(p), lum(q)) for p, q in zip(f.crop(win).getdata(), a.crop(win).getdata())]
            ink = [p for p, q in up if p > q + 0.15]
            rest = [p for p, q in up if p <= q + 0.02]
            if len(ink) > 40 and len(rest) > 200:
                contrast.append((statistics.median(ink) + 0.05) / (statistics.mean(rest) + 0.05))
        deck_view(f, 2, 0).save(out / f"{name}.png")
        print(f"{name:<14}{statistics.mean(light):>7.2f}{statistics.mean(p95):>7.2f}{statistics.mean(busy):>7.1f}{statistics.mean(moves):>7.2f}{statistics.median(contrast) if contrast else 0:>10.1f}{min(contrast) if contrast else 0:>7.1f}{kb:>7}")


if __name__ == "__main__":
    main()
