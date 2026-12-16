"""What fills a running HubDeck's memory (Windows): counts, never contents.

Every private, writable page of the process is read and each aligned 8-byte word that points into a loaded
module's image is counted by module and offset. A C++ or COM object starts with such a pointer (its vtable),
so a leaked kind of object shows as one address counted tens of thousands of times. Also the private regions
by size. Two runs some hours apart (`--save a.json`, then `--diff a.json`) show what grows.

    .venv/Scripts/python -I scripts/leak-types.py <pid> [--save out.json] [--diff old.json] [--top 25]
"""
import argparse
import collections
import ctypes
import json
import time
from ctypes import wintypes as w

import numpy as np

k = ctypes.WinDLL("kernel32", use_last_error=True)
p = ctypes.WinDLL("psapi", use_last_error=True)


class MBI(ctypes.Structure):
    _fields_ = [("BaseAddress", ctypes.c_uint64), ("AllocationBase", ctypes.c_uint64), ("AllocationProtect", w.DWORD), ("PartitionId", w.WORD),
                ("RegionSize", ctypes.c_uint64), ("State", w.DWORD), ("Protect", w.DWORD), ("Type", w.DWORD)]


class MODINFO(ctypes.Structure):
    _fields_ = [("base", ctypes.c_uint64), ("size", w.DWORD), ("entry", ctypes.c_uint64)]


k.OpenProcess.restype = w.HANDLE
k.VirtualQueryEx.argtypes = [w.HANDLE, ctypes.c_uint64, ctypes.POINTER(MBI), ctypes.c_size_t]
k.VirtualQueryEx.restype = ctypes.c_size_t
k.ReadProcessMemory.argtypes = [w.HANDLE, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
p.EnumProcessModulesEx.argtypes = [w.HANDLE, ctypes.POINTER(ctypes.c_uint64), w.DWORD, ctypes.POINTER(w.DWORD), w.DWORD]
p.GetModuleInformation.argtypes = [w.HANDLE, ctypes.c_uint64, ctypes.POINTER(MODINFO), w.DWORD]
p.GetModuleBaseNameW.argtypes = [w.HANDLE, ctypes.c_uint64, w.LPWSTR, w.DWORD]


def modules(h):
    arr = (ctypes.c_uint64 * 1024)()
    need = w.DWORD()
    p.EnumProcessModulesEx(h, arr, ctypes.sizeof(arr), ctypes.byref(need), 3)
    out = []
    for m in arr[: need.value // 8]:
        mi = MODINFO()
        name = ctypes.create_unicode_buffer(260)
        p.GetModuleInformation(h, m, ctypes.byref(mi), ctypes.sizeof(mi))
        p.GetModuleBaseNameW(h, m, name, 260)
        out.append((mi.base, mi.size, name.value))
    return sorted(out)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("pid", type=int)
    a.add_argument("--save")
    a.add_argument("--diff")
    a.add_argument("--top", type=int, default=25)
    a = a.parse_args()
    h = k.OpenProcess(0x0410, False, a.pid)  # query + read
    if not h:
        raise SystemExit(f"cannot open the process ({ctypes.get_last_error()})")
    mods = modules(h)
    starts = np.array([m[0] for m in mods], dtype=np.uint64)
    ends = np.array([m[0] + m[1] for m in mods], dtype=np.uint64)
    counts = collections.Counter()
    regions = collections.Counter()
    total = 0
    addr, mbi = 0, MBI()
    while k.VirtualQueryEx(h, addr, ctypes.byref(mbi), ctypes.sizeof(mbi)):
        size = mbi.RegionSize
        if mbi.State == 0x1000 and mbi.Type == 0x20000 and mbi.Protect & 0xFF in (0x04, 0x40) and not mbi.Protect & 0x100:
            total += size
            regions[f"{size // 1024} KB" if size < 1 << 20 else f"{size >> 20} MB"] += size
            at = mbi.BaseAddress
            end = at + size
            while at < end:
                n = min(end - at, 16 << 20)
                buf = ctypes.create_string_buffer(n)
                got = ctypes.c_size_t()
                if k.ReadProcessMemory(h, at, buf, n, ctypes.byref(got)) and got.value >= 8:
                    words = np.frombuffer(buf, dtype=np.uint64, count=got.value // 8)
                    i = np.searchsorted(starts, words, side="right")
                    ok = i > 0
                    ok[ok] = words[ok] < ends[i[ok] - 1]
                    for v, c in zip(*np.unique(words[ok], return_counts=True)):
                        counts[int(v)] += int(c)
                at += n
        addr = mbi.BaseAddress + size
    named = collections.Counter()
    for v, c in counts.items():
        base, _, name = mods[int(np.searchsorted(starts, np.uint64(v), side="right")) - 1]
        named[f"{name}+{v - base:#x}"] += c
    print(f"{time.strftime('%F %T')} private writable {total >> 20} MB, {len(mods)} modules")
    by_module = collections.Counter()
    for key, c in named.items():
        by_module[key.rsplit("+", 1)[0]] += c
    old = json.load(open(a.diff, encoding="utf-8")) if a.diff else None
    if old:
        print(f"since {old['at']}: {(total - old['total']) / 1048576:+.1f} MB")
        grown = collections.Counter({key: c - old["named"].get(key, 0) for key, c in named.items()})
        for key, c in grown.most_common(a.top):
            print(f"  {c:+9d}  {key}  (now {named[key]})")
        sizes = {key: (v - old["regions"].get(key, 0)) >> 10 for key, v in regions.items()}
        print("regions grown (KB):", sorted(((v, key) for key, v in sizes.items() if v), reverse=True)[:10])
    else:
        print("by module:", by_module.most_common(12))
        for key, c in named.most_common(a.top):
            print(f"  {c:9d}  {key}")
        print("regions:", [(key, v >> 20) for key, v in regions.most_common(14)], "(size of one, MB in all)")
    if a.save:
        json.dump({"at": time.strftime("%F %T"), "total": total, "named": {key: c for key, c in named.items() if c >= 50}, "regions": regions}, open(a.save, "w", encoding="utf-8"))


if __name__ == "__main__":
    main()
