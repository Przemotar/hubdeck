"""A scene made lighter must draw the same picture: the old file against the new one, at many moments, lying and upright, at rest
and with presses. Prints how far the pixels are off, and the milliseconds a picture of both (the card's own work, a kept state worked out before).
    .venv/Scripts/python -X utf8 -I scripts/scene-same.py <old folder> <new folder> <scene> [--save folder]"""
import re, struct, sys, time
from pathlib import Path
import numpy as np, wgpu
from PIL import Image
ROOT = Path(__file__).resolve().parents[1]; ENGINE = ROOT / "app/src-tauri/src/engine"; W, H = 480, 272; CELLS = 1440 * 817
old, new, name = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]; save = Path(sys.argv[sys.argv.index("--save") + 1]) if "--save" in sys.argv else None
prelude = re.search(r'const PRELUDE: &str = r#"(.*?)"#;', (ENGINE / "gpu.rs").read_text(encoding="utf-8"), re.S).group(1)
ad = wgpu.gpu.request_adapter_sync(power_preference="high-performance"); dev = ad.request_device_sync(); U = wgpu.BufferUsage
sto = lambda n: dev.create_buffer(size=n, usage=U.STORAGE | U.COPY_DST | U.COPY_SRC); uni = dev.create_buffer(size=320, usage=U.UNIFORM | U.COPY_DST)
src, dst, mask, keys, press = sto(W * H * 4), sto(W * H * 4), sto(W * H), sto(240), sto(256); state = [sto(CELLS * 4), sto(CELLS * 4)]
dev.queue.write_buffer(keys, 0, np.array([[c * 100, r * 99, 79, 75] for r in range(3) for c in range(5)], np.float32).tobytes()); dev.queue.write_buffer(src, 0, np.full(W * H, 0xFF201A1B, np.uint32).tobytes())
m = np.zeros((H, W), np.uint8)
for r in range(3):
    for c in range(5): m[r * 99 + 18:r * 99 + 52, c * 100 + 24:c * 100 + 56] = 255
kinds = ["uniform", "read-only-storage", "storage"] + ["read-only-storage"] * 4 + ["storage"]
lay = dev.create_bind_group_layout(entries=[dict(binding=i, visibility=wgpu.ShaderStage.COMPUTE, buffer=dict(type=k)) for i, k in enumerate(kinds)]); pl = dev.create_pipeline_layout(bind_group_layouts=[lay])
grp = [dev.create_bind_group(layout=lay, entries=[dict(binding=i, resource=dict(buffer=b, offset=0, size=b.size)) for i, b in enumerate([uni, src, dst, mask, keys, press, state[k], state[1 - k]])]) for k in (0, 1)]
def pipes(folder):
    code = (folder / f"{name}.wgsl").read_text(encoding="utf-8"); mod = dev.create_shader_module(code=prelude + "\n" + code); t = time.perf_counter()
    p = {e: dev.create_compute_pipeline(layout=pl, compute=dict(module=mod, entry_point=e)) for e in ("step", "under") if f"fn {e}(" in code}; print(folder.name, "compiled in %.1f s" % (time.perf_counter() - t)); return p
def setup(t, down, presses, filled):
    aux = np.zeros((16, 4), np.float32); aux[14] = [0, 0, 32767 if filled else 0, 0]
    for i, p in enumerate(presses): aux[i] = [*p, 1]
    dev.queue.write_buffer(mask, 0, (m if filled else m * 0).tobytes()); dev.queue.write_buffer(uni, 0, struct.pack("2I2f4f4f2f2I", W, H, t, 1 / 24, 1, .7, .42, 1, 1, 1, 1, 0, *down, 0, int(t * 24)).ljust(64, b"\0") + aux.tobytes())
def passes(p, e, n=1, k=0):
    c = dev.create_command_encoder()
    for _ in range(n): q = c.begin_compute_pass(); q.set_pipeline(p[e]); q.set_bind_group(0, grp[k]); q.dispatch_workgroups(*((W // 16, H // 16) if e == "under" else (90, 52))); q.end()
    return c.finish()
def picture(p):
    k = 0
    if "step" in p:   # worked out anew: `under` reads what the step wrote
        dev.queue.submit([passes(p, "step", 1, 0)]); k = 1
    dev.queue.submit([passes(p, "under", 1, k)]); return np.frombuffer(dev.queue.read_buffer(dst), np.uint8).reshape(H, W, 4)[:, :, :3].astype(int)
def ms(p, e):
    out = []
    for _ in range(5):
        n = 40 if e == "under" else 2; c = [passes(p, e, n, 1 if e == "under" and "step" in p else 0)]; dev.queue.read_buffer(dst, 0, 4); t = time.perf_counter(); dev.queue.submit(c); dev.queue.read_buffer(dst, 0, 4); out.append((time.perf_counter() - t) * 1000 / n)
    return min(out)
A, B = pipes(old), pipes(new); quick = "--quick" in sys.argv; worst = (0, "")
for down, way in () if "--only-ms" in sys.argv else (((0, 1), "lying"), ((1, 0), "upright"), ((-1, 0), "upright the other way")):
    for t in ((26.4,) if quick else (3.0, 16.6, 26.4, 37.3, 54.6, 77.7, 94.5, 190.2, 86399.0)):
        for what, presses in (("at rest", []), ("a press just now", [(239, 136, t - .25)]), ("two presses", [(39, 37, t - .6), (439, 235, t - 1.7)])):
            for filled in (True, False):
                setup(t, down, presses, filled); a = picture(A); b = picture(B); d = np.abs(a - b).max(2); say = f"{way}, {t} s, {what}, {'icons' if filled else 'bare'}: {(d > 0).sum()} pixels off, {(d > 8).sum()} by more than 8, at most {d.max()}"
                if d.mean() > worst[0]: worst = (d.mean(), say); keep = (a, b, d)
                if (d > 8).sum() > 40: print("  ", say)
print("the worst:", worst[1] or "every picture the same")
if save and worst[1]: Image.fromarray(np.hstack([keep[0], keep[1], np.repeat(np.clip(keep[2] * 8, 0, 255)[:, :, None], 3, 2)]).astype(np.uint8)).save(save / f"{name}-worst.png")
setup(26.4, (0, 1), [], True); picture(B); print("ms a picture: old %.2f, new %.2f" % (ms(A, "under"), ms(B, "under")) + (", once %.1f" % ms(B, "step") if "step" in B else ""))
