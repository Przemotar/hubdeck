"""Can the tilted base be kept from resetting Windows' idle time (#26)? Read only: opens the base in several ways and says
how the idle time does meanwhile. HubDeck and tilt_watch.py must be closed, the base leaning so that it reports.

    .venv/Scripts/python -I prototype/tools/base_quiet.py [seconds a way]
"""
import ctypes
import ctypes.wintypes as w
import sys
import time

import hid

k = ctypes.WinDLL("kernel32", use_last_error=True)
k.CreateFileW.restype = w.HANDLE
k.CreateFileW.argtypes = [w.LPCWSTR, w.DWORD, w.DWORD, w.LPVOID, w.DWORD, w.DWORD, w.HANDLE]
k.ReadFile.argtypes = [w.HANDLE, w.LPVOID, w.DWORD, ctypes.POINTER(w.DWORD), w.LPVOID]
k.CloseHandle.argtypes = [w.HANDLE]
k.GetTickCount.restype = w.DWORD
BAD = w.HANDLE(-1).value
READ, WRITE = 0x80000000, 0x40000000


class LastInput(ctypes.Structure):
    _fields_ = [("size", w.UINT), ("time", w.DWORD)]


def last() -> int:
    info = LastInput(ctypes.sizeof(LastInput), 0)
    ctypes.windll.user32.GetLastInputInfo(ctypes.byref(info))
    return info.time


def watch(seconds: float, handle=None) -> str:
    """How often the idle time started again, the longest quiet stretch, and the reports read meanwhile."""
    end, resets, longest, before, reports = time.time() + seconds, 0, 0, last(), 0
    buf, got = ctypes.create_string_buffer(64), w.DWORD()
    while time.time() < end:
        if handle:  # waits for a report: twice a second while the base leans
            if k.ReadFile(handle, buf, 64, ctypes.byref(got), None):
                reports += 1
        else:
            time.sleep(0.02)
        now = last()
        if now != before:
            resets, before = resets + 1, now
        longest = max(longest, (k.GetTickCount() - now) & 0xFFFFFFFF)
    return f"idle time started again {resets} times in {seconds:.0f} s, longest quiet {longest / 1000:.1f} s, reports read {reports}"


def main() -> None:
    seconds = float(sys.argv[1]) if len(sys.argv) > 1 else 12
    base = hid.enumerate(0x2516, 0x01F6)
    if not base:
        sys.exit("no base attached")
    path = base[0]["path"].decode()
    print("nobody has it open:   ", watch(seconds), flush=True)
    for name, access, share in (("shared, as HubDeck:   ", READ | WRITE, 3), ("for reading, alone:   ", READ, 0), ("read and write, alone:", READ | WRITE, 0), ("read, others may read:", READ | WRITE, 1)):
        handle = k.CreateFileW(path, access, share, None, 3, 0, None)
        if handle == BAD:
            print(name, "refused, Windows error", ctypes.get_last_error(), flush=True)
            continue
        try:
            print(name, watch(seconds, handle), flush=True)
        finally:
            k.CloseHandle(handle)


if __name__ == "__main__":
    main()
