"""When HubDeck went slower than it could, and why (test builds only write it): slow.jsonl beside the app's log.

  .venv/Scripts/python -I scripts/slow-report.py [--since 2026-12-21T18:00] [--dir <logs folder>]

By hour: how many ten-second spells were slow, on which screen, the likely causes and the longest stop; then modules that
left USB and the window's stutters. Causes: "clock" = the system woke the engine late, "pc busy" = the whole PC at 90 % or
more, "gpu busy" = the graphics card at 90 % or more, "drawing" = a picture took over half of its time slot,
"unknown" = none of these, look at the log at that time.
"""
import argparse, collections, json, os, pathlib, re, sys

sys.stdout.reconfigure(encoding="utf-8")
home = pathlib.Path.home()
places = [pathlib.Path(os.environ.get("LOCALAPPDATA", "-")) / "dev.hubdeck.app" / "logs", home / "Library/Logs/dev.hubdeck.app", home / ".local/share/dev.hubdeck.app/logs"]
a = argparse.ArgumentParser()
a.add_argument("--since", default="")
a.add_argument("--dir", type=pathlib.Path, default=next((p for p in places if p.exists()), places[0]))
o = a.parse_args()

rows = []
for name in ("slow-old.jsonl", "slow.jsonl"):
    f = o.dir / name
    for line in f.read_text("utf-8", "replace").splitlines() if f.exists() else []:
        try:
            r = json.loads(line)
        except ValueError:
            continue  # a line cut by a crash
        if r.get("at", "") >= o.since:
            rows.append(r)
# all the spells in which something moved, for the share
spells = collections.Counter()
for f in o.dir.glob("hubdeck*.log"):
    for m in re.finditer(r"^\[([\d-]+)\]\[(\d\d):(\d\d:\d\d)\].*\] deck: keys", f.read_text("utf-8", "replace"), re.M):
        if f"{m[1]}T{m[2]}:{m[3]}" >= o.since:
            spells[f"{m[1]} {m[2]}"] += 1

slow = [r for r in rows if "cause" in r]
for r in slow:
    if r["cause"] == "unknown" and (r.get("pc") or {}).get("gpu", 0) >= 90:
        r["cause"] = "gpu busy"
print(f"{len(slow)} slow spells of {sum(spells.values())} (10 s each) in {o.dir}")
hours = collections.defaultdict(list)
for r in slow:
    hours[r["at"][:13].replace("T", " ")].append(r)
for h, rs in sorted(hours.items()):
    causes = ", ".join(f"{c} {n}" for c, n in collections.Counter(r["cause"] for r in rs).most_common())
    parts = []
    for s in ("keys", "dial"):
        d = [r[s] for r in rs if s in r]
        if d:
            rate = sorted(x["rate"] for x in d)[len(d) // 2]
            parts.append(f"{s} {len(d)}x, middle {rate} of {max(x['pace'] for x in d)} a second, longest stop {max(x['stood_ms'] for x in d)} ms")
    scenes = collections.Counter("+".join(r.get("scene") or ["-"]) for r in rs).most_common(1)[0][0]
    print(f"{h}:00  {len(rs)} of {spells.get(h, '?')}  [{causes}]  {'; '.join(parts)}  scene {scenes}, window open in {sum(bool(r.get('window')) for r in rs)}")
for title, key in (("Modules on and off USB", "module"), ("The window stuttered", "stutter")):
    rs = [r for r in rows if key in r]
    if rs:
        print(f"\n{title}: {len(rs)}")
        for r in rs[-15:]:
            print(f"  {r['at']}  {r[key]}{' ' + r['usb'] + (' (in a game)' if r.get('game') else '') if key == 'module' else ''}")
