"""Does an install go through beside a working Claude Code? Its hooks start hubdeck.exe for a moment at every step. A stand-in: Tauri's
check (utils.nsh of the last build) with and without our app/src-tauri/windows/hooks.nsh, a dummy program, no HubDeck touched.
    .venv/Scripts/python -X utf8 scripts/installer-race/race.py [tries]        # needs one test build done before (its utils.nsh)
"""
import glob, os, shutil, subprocess, sys, tempfile, threading, time

root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
N = int(sys.argv[1]) if len(sys.argv) > 1 else 8
nsis = os.path.join(os.environ["LOCALAPPDATA"], "tauri", "NSIS")
one = lambda name: glob.glob(os.path.join(nsis, "**", name), recursive=True)[0]
work = tempfile.mkdtemp(prefix="installer-race-")
app, exe = os.path.join(work, "app"), os.path.join(work, "app", "hubdeck.exe")
system = os.path.join(os.environ["SystemRoot"], "System32")
shutil.copy(os.path.join(root, "target", "test-build", "release", "nsis", "x64", "utils.nsh"), work)
shutil.copy(os.path.join(root, "scripts", "installer-race", "race.nsi"), work)
shutil.copy(os.path.join(system, "whoami.exe"), os.path.join(work, "new.exe"))
size = os.path.getsize(os.path.join(work, "new.exe"))


def tries(kind, more):
    hooks = os.path.join(root, "app", "src-tauri", "windows", "hooks.nsh")
    subprocess.run([one("makensis.exe"), "/V1", f"/DKIND={kind}", f"/DPLUGINS={os.path.dirname(one('nsis_tauri_utils.dll'))}", f"/DHOOKS={hooks}", *more, "race.nsi"], cwd=work, check=True)
    good, out = 0, []
    for _ in range(N):
        shutil.rmtree(app, ignore_errors=True)
        os.makedirs(app)
        shutil.copy(os.path.join(system, "PING.EXE"), exe)
        stop = threading.Event()

        def hook():
            while not stop.is_set():
                try:
                    subprocess.Popen([exe, "-n", "1", "127.0.0.1"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).wait()
                except OSError:
                    pass
                time.sleep(0.02)

        loops = [threading.Thread(target=hook) for _ in range(3)]
        [t.start() for t in loops]
        time.sleep(0.5)
        code = subprocess.run([os.path.join(work, kind + ".exe"), "/S"]).returncode
        stop.set()
        [t.join() for t in loops]
        new, left = os.path.exists(exe) and os.path.getsize(exe) == size, os.path.exists(os.path.join(app, "hubdeck.old.exe"))
        good += code == 0 and new and not left
        out.append(f"{code}{'' if new else ' (old file!)'}{' (leftover)' if left else ''}")
        time.sleep(0.2)
    print(f"{kind}: {good} of {N} went through; codes: {', '.join(out)}")
    return good


tries("tauri", [])
ok = tries("ours", ["/DFIXED"]) == N
shutil.rmtree(work, ignore_errors=True)
subprocess.run(["reg", "delete", "HKCU\\Software\\HubDeckInstallerRace", "/f"], capture_output=True)
sys.exit(0 if ok else 1)
