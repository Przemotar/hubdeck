"""How many fresh wall-clock timestamps (nanoseconds since 1970) a process keeps, and in which blocks.

The owner's HubDeck of 2026-12-04 held 416 MB of them after 11 days: two for every picture (found with
`leak-types.py`). Run it twice on a running HubDeck: the count must not follow the number of pictures.

    .venv/Scripts/python -I scripts/leak-stamps.py <pid> [--since-hours 24]
"""
import argparse
import ctypes
import importlib.util
import pathlib
import time

import numpy as np

spec = importlib.util.spec_from_file_location("leak_types", pathlib.Path(__file__).with_name("leak-types.py"))
lt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lt)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("pid", type=int)
    a.add_argument("--since-hours", type=float, default=24)
    a = a.parse_args()
    k = lt.k
    h = k.OpenProcess(0x0410, False, a.pid)
    if not h:
        raise SystemExit("cannot open the process")
    now = time.time_ns()
    low, high = now - int(a.since_hours * 3600e9), now + int(60e9)
    total, blocks, private, addr, mbi = 0, [], 0, 0, lt.MBI()
    while k.VirtualQueryEx(h, addr, ctypes.byref(mbi), ctypes.sizeof(mbi)):
        if mbi.State == 0x1000 and mbi.Type == 0x20000 and mbi.Protect == 4:
            private += mbi.RegionSize
            at, end, found = mbi.BaseAddress, mbi.BaseAddress + mbi.RegionSize, 0
            while at < end:
                n = min(end - at, 16 << 20)
                buf, got = ctypes.create_string_buffer(n), ctypes.c_size_t()
                if k.ReadProcessMemory(h, at, buf, n, ctypes.byref(got)) and got.value >= 8:
                    w = np.frombuffer(buf, dtype=np.uint64, count=got.value // 8)
                    found += int(((w > low) & (w < high)).sum())
                at += n
            total += found
            if found >= 100:
                blocks.append((found, mbi.RegionSize >> 10))
        addr = mbi.BaseAddress + mbi.RegionSize
    print(f"{time.strftime('%T')} private {private >> 20} MB, timestamps {total} ({total * 8 / 1048576:.2f} MB); in blocks (count, KB): {sorted(blocks, reverse=True)[:5]}")


if __name__ == "__main__":
    main()
