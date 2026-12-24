"""How much of a core each thread of the running HubDeck takes on a Mac (user + system), by the threads' names; the
counterpart of thread-cpu.py. libproc gives both for one's own processes, no permission and no profiler.

    .venv/bin/python -I scripts/mac-threads.py [seconds=20] [process id]
"""
import collections
import ctypes
import re
import subprocess
import sys
import time


class Info(ctypes.Structure):  # struct proc_threadinfo (sys/proc_info.h)
    _fields_ = [("user", ctypes.c_uint64), ("system", ctypes.c_uint64), ("rest", ctypes.c_int32 * 8), ("name", ctypes.c_char * 64)]



lib = ctypes.CDLL("/usr/lib/libSystem.dylib")
lib.proc_pidinfo.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int]


# struct rusage_info_v6 (sys/resource.h): 16 bytes of uuid, then 64-bit numbers in this order
FIELDS = """user system idle_wakeups interrupts pageins wired resident footprint start exit child_user child_system child_idle child_interrupts child_pageins
child_elapsed read written qos_default qos_maintenance qos_background qos_utility qos_legacy qos_initiated qos_interactive billed_system serviced_system
logical_writes peak_footprint instructions cycles billed_energy serviced_energy interval_peak runnable flags p_user p_system p_instructions p_cycles energy_nj p_energy_nj""".split()


def usage(pid):
    buffer = (ctypes.c_uint64 * 80)()
    lib.proc_pid_rusage(pid, 6, ctypes.byref(buffer))
    return dict(zip(FIELDS, buffer[2:]))


def threads(pid):
    ids = (ctypes.c_uint64 * 512)()
    n = lib.proc_pidinfo(pid, 6, 0, ids, ctypes.sizeof(ids)) // 8  # PROC_PIDLISTTHREADS
    out = {}
    for t in ids[:n]:
        i = Info()
        if lib.proc_pidinfo(pid, 5, t, ctypes.byref(i), ctypes.sizeof(i)) > 0:  # PROC_PIDTHREADINFO
            out[t] = (i.name.decode(errors="replace"), i.user, i.system)
    return out


seconds = float(sys.argv[1]) if len(sys.argv) > 1 else 20
if len(sys.argv) > 2:
    pid = int(sys.argv[2])
else:
    listing = subprocess.run(["ps", "-Ao", "pid,command"], capture_output=True, text=True).stdout.splitlines()
    pid = next(int(l.split()[0]) for l in listing if re.search(r"/Applications/HubDeck.app/Contents/MacOS/hubdeck( --hidden)?$", l))
a, first, at = threads(pid), usage(pid), time.time()
time.sleep(seconds)
b, last, took = threads(pid), usage(pid), time.time() - at
share = lambda v: v / 1e9 / took * 100  # nanoseconds
rows = collections.defaultdict(lambda: [0.0, 0.0, 0])
for t, (name, user, system) in b.items():
    _, u, s = a.get(t, (name, 0, 0))
    row = rows[name or "(no name: queues of the system)"]
    row[0], row[1], row[2] = row[0] + share(user - u), row[1] + share(system - s), row[2] + 1
print(f"HubDeck {pid}: {sum(r[0] + r[1] for r in rows.values()):.1f} % of a core over {took:.0f} s")
# a share of a core says little by itself here: the same work takes twice of it on a slow core. These do not change with that
of = {k: (last[k] - first[k]) / took for k in FIELDS}
print(f"  {of['energy_nj'] / 1e6:.0f} mW, {of['cycles'] / 1e6:.0f} M cycles and {of['instructions'] / 1e6:.0f} M instructions a second, {of['idle_wakeups'] + of['interrupts']:.0f} wakes a second, {100 * of['p_cycles'] / max(1, of['cycles']):.0f} % of the cycles on fast cores")
for name, (user, system, n) in sorted(rows.items(), key=lambda r: -r[1][0] - r[1][1]):
    if user + system >= 0.05:
        print(f"{user + system:6.1f} %  ({user:.1f} own, {system:.1f} system)  {name}{f' x{n}' if n > 1 else ''}")
