"""What a scene costs the graphics card: milliseconds a picture for every scene of the keys and the dial, the card at work and
warm, nothing read back in between. The scenes come from the program's own files; compare two folders of them for before and after.
    .venv/Scripts/python -X utf8 -I scripts/scene-gpu.py [--shaders <folder>] [--only a,b] [--json out.json] [--rounds 3]"""
import argparse, json, re, statistics, struct, time
from pathlib import Path
import numpy as np, wgpu
ROOT = Path(__file__).resolve().parents[1]; ENGINE = ROOT / "app/src-tauri/src/engine"; W, H = 480, 272
SCENES = "tokyorain hearth reef lavalamp summernight koi fuji frostpane firststar auroraspruce matrix circuit nebula spectrum synthwave gingerbread midnightriver teardown clockwork hollowhill lanternhollow mushrooms leaves".split()
a = argparse.ArgumentParser(); a.add_argument("--shaders", type=Path, default=ENGINE / "shaders"); a.add_argument("--only"); a.add_argument("--json", type=Path); a.add_argument("--rounds", type=int, default=3); a = a.parse_args()
prelude = re.search(r'const PRELUDE: &str = r#"(.*?)"#;', (ENGINE / "gpu.rs").read_text(encoding="utf-8"), re.S).group(1)
names = a.only.split(",") if a.only else [n for s in SCENES for n in (s, s + "dial") if (a.shaders / f"{n}.wgsl").exists()]
ad = wgpu.gpu.request_adapter_sync(power_preference="high-performance"); dev = ad.request_device_sync(); print(ad.info["device"], ad.info["backend_type"])
U = wgpu.BufferUsage; sto = lambda n: dev.create_buffer(size=n, usage=U.STORAGE | U.COPY_DST | U.COPY_SRC)
uni = dev.create_buffer(size=320, usage=U.UNIFORM | U.COPY_DST); bufs = [uni, sto(W * H * 4), sto(W * H * 4), sto(W * H), sto(240), sto(256), sto(W * H * 4), sto(W * H * 4)]
dev.queue.write_buffer(bufs[4], 0, np.array([[c * 100, r * 99, 79, 75] for r in range(3) for c in range(5)], np.float32).tobytes())
dev.queue.write_buffer(bufs[1], 0, np.full(W * H, 0xFF201A1B, np.uint32).tobytes())
kinds = ["uniform", "read-only-storage", "storage"] + ["read-only-storage"] * 4 + ["storage"]
lay = dev.create_bind_group_layout(entries=[dict(binding=i, visibility=wgpu.ShaderStage.COMPUTE, buffer=dict(type=k)) for i, k in enumerate(kinds)])
grp = dev.create_bind_group(layout=lay, entries=[dict(binding=i, resource=dict(buffer=b, offset=0, size=b.size)) for i, b in enumerate(bufs)]); pl = dev.create_pipeline_layout(bind_group_layouts=[lay])
def uniform(t, filled):
    aux = np.zeros((16, 4), np.float32); aux[14] = [0, 0, filled, 0]
    return (struct.pack("2I2f4f4f2f2I", W, H, t, 1 / 24, 1, .7, .42, 1, 1, 1, 1, 0, 0, 1, 0, int(t * 24))).ljust(64, b"\0") + aux.tobytes()
def run(pipe, n, filled):
    """A row of `n` pictures given to the card at once, at three moments of the scene: the card is what is waited for, not this program."""
    total = 0
    for t in (20, 47.3, 81.9):
        dev.queue.write_buffer(uni, 0, uniform(t, filled)); e = dev.create_command_encoder()
        for _ in range(n): p = e.begin_compute_pass(); p.set_pipeline(pipe); p.set_bind_group(0, grp); p.dispatch_workgroups(W // 16, H // 16); p.end()
        c = e.finish(); dev.queue.read_buffer(bufs[2], 0, 4); t0 = time.perf_counter(); dev.queue.submit([c]); dev.queue.read_buffer(bufs[2], 0, 4); total += time.perf_counter() - t0
    return total * 1000 / n / 3
pipes = {}
for n in names:
    try: pipes[n] = dev.create_compute_pipeline(layout=pl, compute=dict(module=dev.create_shader_module(code=prelude + "\n" + (a.shaders / f"{n}.wgsl").read_text(encoding="utf-8")), entry_point="under"))
    except Exception as e: print(n, "does not compile:", str(e)[:200])
empty = dev.create_compute_pipeline(layout=pl, compute=dict(module=dev.create_shader_module(code=prelude + "@compute @workgroup_size(16,16) fn under(@builtin(global_invocation_id) id: vec3<u32>) { put(id.xy, vec3<f32>(0.1)); }"), entry_point="under"))
some = next(iter(pipes.values())); run(some, 200, 32767); base = statistics.median(run(empty, 200, 0) for _ in range(5)); got = {n: ([], []) for n in pipes}
for _ in range(a.rounds):   # in turn, so a busy moment does not fall on one scene
    for n, p in pipes.items():
        for k, f in enumerate((32767, 0)): got[n][k].append(max(0, run(p, 24, f) - base))
rows = {n: [round(min(x), 3) for x in v] for n, v in got.items()}; print(f"an empty picture {base:.3f} ms; with icons / bare, ms a picture")
for n, (i, b) in sorted(rows.items(), key=lambda r: -r[1][0]): print(f"{n:20}{i:7.2f}{b:7.2f}")
if a.json: a.json.write_text(json.dumps(rows, indent=1))
