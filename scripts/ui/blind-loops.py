"""Moving loops of trial scenes for a blind test page (owner, 2026-11-27: the round's scenes judged in a
browser without knowing who made which): each `x-<name>.wgsl` drawn by the engine (`fx_film`, sample icons
like the owner's), as the deck shows it 1:1 (`deck-view.py`, the grille and the plate), landscape and
upright, 8 s with presses at 2 s and 5 s, as H.264 MP4 that loops in a page.

    python -I scripts/ui/blind-loops.py [--profile <profile.json>] [--with snow] [--bare] <out dir> <label>=<x-name.wgsl> [...]

`--bare`: also the scene alone, no icons and no grille, as `<label>-bare-land.mp4` and `<label>-bare-port.mp4`.
`--profile`: a profile whose main page stands on the keys (the owner's real page), else the engine's sample.

Writes `<out>/<label>-land.mp4`, `<out>/<label>-port.mp4` and `<out>/<label>-land.jpg` (a poster).
Needs the release test binary (as `look-check.py`) and ffmpeg.
"""

import os
import pathlib
import subprocess
import sys
import tempfile

from PIL import Image

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
look = __import__("look-check")  # noqa: E402  (fx_film and the binary)
deck_view = __import__("deck-view").deck_view  # noqa: E402

SECONDS = 8.0
PRESSES = "7@2.0,11@5.0"
PROFILE = None
BARE = False
WITH = ""  # built-in layers drawn with every scene (--with snow)


def loop(shader: pathlib.Path, turn: int, out: pathlib.Path, poster: pathlib.Path | None, bare: bool = False) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        sheet = pathlib.Path(tmp) / "sheet"
        # look-check.py's film() presses once; the loops press twice
        env = dict(os.environ, HUBDECK_SHADER_DIR=str(shader.parent), HUBDECK_FX=shader.stem + ("," + WITH if WITH else ""), HUBDECK_SHEET=str(sheet),
                   HUBDECK_SECONDS=str(SECONDS), HUBDECK_PRESSES=PRESSES, HUBDECK_TURN=str(turn))
        if bare:
            env["HUBDECK_BARE"] = "1"
        elif PROFILE:
            env["HUBDECK_PROFILE"] = PROFILE
        run = subprocess.run([str(look.binary()), "fx_film", "--ignored", "--nocapture", "--exact", "engine::canvas::tests::fx_film"],
                             env=env, capture_output=True, text=True, timeout=900)
        frames = sorted(sheet.glob("*.png"))
        if run.returncode != 0 or not frames:
            sys.exit(f"fx_film failed for {shader.name} turn {turn}:\n{(run.stdout + run.stderr)[-2000:]}")
        views = pathlib.Path(tmp) / "views"
        views.mkdir()
        for i, f in enumerate(frames):
            if bare:
                still = Image.open(f).convert("RGB")
                still = still.rotate(90, expand=True) if turn == 90 else still
                still.resize((still.width * 2, still.height * 2), Image.LANCZOS).save(views / f"{i:04d}.png")
            else:
                deck_view(Image.open(f), 2, turn).save(views / f"{i:04d}.png")
        if poster:
            deck_view(Image.open(frames[min(len(frames) - 1, int(3.5 * 24))]), 2, turn).convert("RGB").save(poster, quality=90)
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", "24", "-i", str(views / "%04d.png"),
                        "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-preset", "slow", "-movflags", "+faststart",
                        "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", str(out)], check=True)


def main() -> None:
    global PROFILE, WITH, BARE
    args = sys.argv[1:]
    if args[:1] == ["--profile"]:
        PROFILE, args = args[1], args[2:]
    if args[:1] == ["--with"]:
        WITH, args = args[1], args[2:]
    if args[:1] == ["--bare"]:
        BARE, args = True, args[1:]
    if len(args) < 2:
        sys.exit(__doc__)
    out = pathlib.Path(args[0])
    out.mkdir(parents=True, exist_ok=True)
    for pair in args[1:]:
        label, _, file = pair.partition("=")
        shader = pathlib.Path(file).resolve()
        loop(shader, 0, out / f"{label}-land.mp4", out / f"{label}-land.jpg")
        loop(shader, 90, out / f"{label}-port.mp4", None)
        if BARE:
            loop(shader, 0, out / f"{label}-bare-land.mp4", None, bare=True)
            loop(shader, 90, out / f"{label}-bare-port.mp4", None, bare=True)
        print(f"{label}: {shader.name} -> {out}")


if __name__ == "__main__":
    main()
