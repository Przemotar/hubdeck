# Does a program lose the screen when it starts as the last one leaves? Xvfb as it comes, then with -noreset (what package-check.sh
# uses). In a container of Ubuntu with xvfb: 177 of 627 against 0 of 2000 (27 December 2026).
apt-get update -qq >/dev/null; apt-get install -y -qq --no-install-recommends xvfb python3-xlib >/dev/null 2>&1
cat > /r.py <<'P'
import subprocess, sys, time, os, threading, collections
from Xlib import display
args = sys.argv[1:]; os.environ["DISPLAY"] = ":9"
x = subprocess.Popen(["Xvfb", ":9", "-screen", "0", "800x600x24", *args], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(2)
lost, n, why, end = 0, 2000, collections.Counter(), time.time() + 100
def one(at, go, res):
    go.wait(); time.sleep(at)
    try:
        d = display.Display()
        for _ in range(20): d.screen().root.get_geometry()
        d.close(); res.append(None)
    except BaseException as e: res.append(type(e).__name__)
for i in range(n):
    if time.time() > end: n = i; break
    try: old = display.Display(); old.screen().root.get_geometry()
    except BaseException as e: time.sleep(.05); continue
    go, res = threading.Event(), []; t = threading.Thread(target=one, args=((i % 40) * .0001, go, res)); t.start(); time.sleep(.004); go.set(); time.sleep((i // 40 % 10) * .0003); old.close(); t.join()
    if res[0]: lost += 1; why[res[0]] += 1
print("Xvfb", " ".join(args) or "as it was", f": {lost} of {n} programs that came as the last one left lost the screen", dict(why)); x.kill()
P
python3 /r.py; python3 /r.py -noreset
