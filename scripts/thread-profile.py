"""Where a thread of HubDeck spends its processor time, by function: it is stopped for some microseconds a thousand times a second,
its place read and named from the build's own .pdb (Windows, no administrator, no tools). A test copy, not his running program.
    .venv/Scripts/python -X utf8 -I scripts/thread-profile.py <process id> <hubdeck.pdb's folder> [seconds=20] [thread name=engine]
Prints the share of the samples in which the thread worked: by function, and by the nearest function of ours up the stack."""
import collections, ctypes, ctypes.wintypes as wt, re, sys, time
pid, pdb = int(sys.argv[1]), sys.argv[2]; seconds = float(sys.argv[3]) if len(sys.argv) > 3 else 20; want = sys.argv[4] if len(sys.argv) > 4 else "engine"
k = ctypes.WinDLL("kernel32", use_last_error=True); d = ctypes.WinDLL("dbghelp", use_last_error=True); w = ctypes.WinDLL("winmm")
P = ctypes.c_void_p; U64 = ctypes.c_uint64
for f, r, a in ((k.OpenThread, wt.HANDLE, None), (k.OpenProcess, wt.HANDLE, None), (k.CreateToolhelp32Snapshot, wt.HANDLE, None), (k.LocalFree, P, [P]), (d.SymInitializeW, wt.BOOL, [wt.HANDLE, wt.LPCWSTR, wt.BOOL]), (d.SymFunctionTableAccess64, P, [wt.HANDLE, U64]), (d.SymGetModuleBase64, U64, [wt.HANDLE, U64])): f.restype = r; f.argtypes = a if a else f.argtypes
class TE(ctypes.Structure): _fields_ = [("n", wt.DWORD), ("u", wt.DWORD), ("tid", wt.DWORD), ("pid", wt.DWORD), ("b", wt.LONG), ("p", wt.LONG), ("f", wt.DWORD)]
snap = k.CreateToolhelp32Snapshot(4, 0); t = TE(); t.n = ctypes.sizeof(t); tid = None; ok = k.Thread32First(wt.HANDLE(snap), ctypes.byref(t))
while ok:
    if t.pid == pid:
        h = k.OpenThread(0x0800, False, t.tid); name = wt.LPWSTR()
        if h and k.GetThreadDescription(wt.HANDLE(h), ctypes.byref(name)) >= 0 and name.value == want: tid = t.tid
        if h: k.CloseHandle(wt.HANDLE(h))
    ok = k.Thread32Next(wt.HANDLE(snap), ctypes.byref(t))
if not tid: sys.exit(f"no thread {want} in {pid}")
proc = wt.HANDLE(k.OpenProcess(0x0410, False, pid)); th = wt.HANDLE(k.OpenThread(0x000A | 0x0040, False, tid)); d.SymSetOptions(0x2 | 0x4 | 0x10)
if not d.SymInitializeW(proc, pdb, True): sys.exit(f"no symbols: {ctypes.get_last_error()}")
raw = ctypes.create_string_buffer(1232 + 16); base = (ctypes.addressof(raw) + 15) & ~15
reg = lambda o: U64.from_address(base + o).value
class A64(ctypes.Structure): _fields_ = [("off", U64), ("seg", wt.WORD), ("mode", ctypes.c_int)]
class SF(ctypes.Structure): _fields_ = [("pc", A64), ("ret", A64), ("fp", A64), ("sp", A64), ("bs", A64), ("table", P), ("params", U64 * 4), ("far", wt.BOOL), ("virt", wt.BOOL), ("res", U64 * 3), ("kd", ctypes.c_byte * 112)]
class SI(ctypes.Structure): _fields_ = [("size", wt.ULONG), ("type", wt.ULONG), ("res", U64 * 2), ("index", wt.ULONG), ("sz", wt.ULONG), ("mod", U64), ("flags", wt.ULONG), ("val", U64), ("addr", U64), ("reg", wt.ULONG), ("scope", wt.ULONG), ("tag", wt.ULONG), ("len", wt.ULONG), ("max", wt.ULONG), ("name", ctypes.c_char * 600)]
seen = {}
def named(a):
    if a not in seen:
        s = SI(); s.size = 88; s.max = 599; o = U64(); seen[a] = s.name.decode(errors="replace") if d.SymFromAddr(proc, U64(a), ctypes.byref(o), ctypes.byref(s)) else hex(a)
    return seen[a]
def short(n):
    """The last names of a Rust symbol (`_RNv...`: each name after its length), a C one as it is."""
    if not re.match(r"_?R[INC]", n): return n[:70]
    out, i = [], 0
    while m := re.compile(r"(?:s_|s[0-9a-zA-Z]+_)?(\d+)_?").search(n, i):
        k = int(m[1]); w = n[m.end():m.end() + k]
        if 0 < k < 60 and len(w) == k and re.match(r"[A-Za-z_]\w*$", w): out.append(w); i = m.end() + k
        else: i = m.start() + 1 if m.end() == m.start() else m.end()
    return "::".join(out[-3:])[:80] or n[:70]
top, ours, lent, idle, n, all_ = collections.Counter(), collections.Counter(), collections.Counter(), 0, 0, collections.Counter(); w.timeBeginPeriod(1); end = time.time() + seconds
while time.time() < end:
    time.sleep(0.001); n += 1; stack = []
    if k.SuspendThread(th) == 0xFFFFFFFF: break
    try:
        ctypes.c_uint32.from_address(base + 0x30).value = 0x10000B
        if k.GetThreadContext(th, P(base)):
            f = SF(); f.pc.off, f.fp.off, f.sp.off = reg(0xF8), reg(0xA0), reg(0x98); f.pc.mode = f.fp.mode = f.sp.mode = 3
            for _ in range(24):
                stack.append(f.pc.off)
                if not d.StackWalk64(0x8664, proc, th, ctypes.byref(f), P(base), None, d.SymFunctionTableAccess64, d.SymGetModuleBase64, None) or not f.pc.off: break
    finally: k.ResumeThread(th)
    all_[tuple(stack)] += 1
for stack, c in all_.items():   # the names after, or most of the time goes on them
    names = [named(a) for a in dict.fromkeys(stack)]
    if not names or re.match(r"(Nt|Zw)(Wait|Delay|Remove|Yield)", names[0]): idle += c; continue
    top[short(names[0])] += c; mine = [short(x) for x in names if "hubdeck" in x]; ours[" < ".join(mine[:3]) or "(outside)"] += c
    if re.match(r"mem|Rtl|vk|NtUser", names[0]): lent[short(names[0])[:16] + " for " + " < ".join(mine[:3])] += c
busy = n - idle; print(f"{n} samples, at work in {busy} ({busy / n * 100:.0f} %)\n-- where it is"); [print(f"{c / busy * 100:5.1f} %  {x}") for x, c in top.most_common(26)]
print("-- by ours, the nearest first"); [print(f"{c / busy * 100:5.1f} %  {x[:230]}") for x, c in ours.most_common(26)]
print("-- copies, the heap and the driver, for whom"); [print(f"{c / busy * 100:5.1f} %  {x[:230]}") for x, c in lent.most_common(22)]
