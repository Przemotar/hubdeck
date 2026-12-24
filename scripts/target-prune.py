"""Old builds of our own crates out of target/ (46 GB were written in two days, the owner asked what took his disk, 2026-12-22). Every change of the program or of its features leaves another whole copy of it, 0.5 to 3 GB each; the libraries
are few and stay. Per profile, per kind of build (library, program, tests) the newest KEEP stay, and whatever is younger than a day.
Called by scripts/test-build.ps1 after a build that went well; nothing that runs is there but test copies, and a file in use stays.
   python -X utf8 -I scripts/target-prune.py [--dry]"""
import os
import shutil
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "target"
# a small one is quicker to keep than to build again
KEEP, DAY, SMALL, OURS = 2, 86400, 20 << 20, ("hubdeck", "mh-")
dry = "--dry" in sys.argv


def weigh(folder):
    """Bytes, the newest file's time, and what kind of build it is."""
    size = newest = 0
    names, todo = set(), [folder]
    while todo:
        try:
            for f in os.scandir(todo.pop()):
                if f.is_dir(follow_symlinks=False):
                    todo.append(f.path)
                else:
                    s = f.stat()
                    size, newest = size + s.st_size, max(newest, s.st_mtime)
                    names.add(os.path.splitext(f.name)[1])
        except OSError:
            continue
    return size, newest, "".join(sorted(names & {".rlib", ".exe", ".rmeta", ".dll"}))


def old(folders, kind_of):
    groups = {}
    with ThreadPoolExecutor(8) as pool:
        weighed = list(zip(folders, pool.map(weigh, folders)))
    for f, (size, newest, kind) in weighed:
        groups.setdefault((kind_of(f), kind), []).append((newest, size, f))
    for group in groups.values():
        for newest, size, f in sorted(group, key=lambda g: -g[0])[KEEP:]:
            if time.time() - newest > DAY and size > SMALL:
                yield size, f


freed = 0
for profile in (ROOT / "debug", ROOT / "release", ROOT / "test-build" / "debug", ROOT / "test-build" / "release"):
    builds = [h for c in (profile / "build").glob("*") if c.name.startswith(OURS) for h in c.iterdir() if h.is_dir()]
    states = [d for d in (profile / "incremental").glob("*") if d.is_dir()]
    for size, folder in [*old(builds, lambda f: f.parent.name), *old(states, lambda f: f.name.rsplit("-", 1)[0])]:
        freed += size
        if dry:
            print(f"{size / 2**30:6.2f} GB  {folder.relative_to(ROOT)}")
        else:
            shutil.rmtree(folder, ignore_errors=True)
print(f"target: {freed / 2**30:.1f} GB of old builds {'would go' if dry else 'gone'}")
