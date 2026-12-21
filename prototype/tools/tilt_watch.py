"""What the base sends while it is tilted, and whether Windows still counts the computer as idle (#26). Read only,
the base alone; HubDeck may stay open beside it.

    .venv/Scripts/python -I prototype/tools/tilt_watch.py [seconds] > logs/tilt.log

One line a second: the time, Windows' idle seconds, how many reports the base sent in that second and which.
Nothing may touch the mouse, the keyboard or the deck's controls meanwhile, or the idle time starts again by itself.
"""
import ctypes
import sys
import time
from collections import Counter

import hid


class LastInput(ctypes.Structure):
    _fields_ = [("size", ctypes.c_uint), ("time", ctypes.c_uint)]


def idle() -> float:
    info = LastInput(ctypes.sizeof(LastInput), 0)
    ctypes.windll.user32.GetLastInputInfo(ctypes.byref(info))
    return ((ctypes.windll.kernel32.GetTickCount() - info.time) & 0xFFFFFFFF) / 1000


def main() -> None:
    seconds = float(sys.argv[1]) if len(sys.argv) > 1 else 180
    found = hid.enumerate(0x2516, 0x01F6)
    if not found:
        sys.exit("no base attached")
    devices = []
    for info in found:
        dev = hid.device()
        dev.open_path(info["path"])
        dev.set_nonblocking(True)
        devices.append(dev)
    end = time.time() + seconds
    try:
        while time.time() < end:
            second, seen = time.time() + 1, Counter()
            while time.time() < second:
                for dev in devices:
                    while data := dev.read(64):
                        length = data[2] | data[3] << 8 if len(data) > 3 else 0
                        seen[f"{data[1]:02x}:" + " ".join(f"{b:02x}" for b in data[4:4 + length])] += 1
                time.sleep(0.01)
            what = ", ".join(f"{k} x{n}" for k, n in seen.items()) or "-"
            print(f"{time.strftime('%H:%M:%S')}  idle {idle():6.1f} s  reports {sum(seen.values()):3d}  {what}", flush=True)
    finally:
        for dev in devices:
            dev.close()


if __name__ == "__main__":
    main()
