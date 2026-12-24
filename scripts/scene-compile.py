"""How long one scene takes to compile through each way the app can open a graphics card: Vulkan, OpenGL and
DirectX 12 (a Windows PC without a Vulkan driver). Through DirectX 12 a scene can take minutes where Vulkan takes
two seconds, and the deck stands still meanwhile (Midnight over the River, 2026-12-16).

    python -I scripts/scene-compile.py <scene.wgsl> [--limit 30]

The second number is what the compiler itself worked: on a busy PC the first one doubles, compare the second.
Each way runs in a process of its own and is stopped after `--limit` seconds. Exit code 1 when one is over the
limit or fails. Needs the `wgpu` package (docs/SETUP.md). The driver keeps what it compiled: a second run of the
same file is quicker, so the first number after a change counts."""
import argparse
import pathlib
import re
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent


def one(scene: str, backend: str) -> None:
    import wgpu

    gpu_rs = (ROOT / "app/src-tauri/src/engine/gpu.rs").read_text(encoding="utf-8")
    prelude = re.search(r'const PRELUDE: &str = r#"(.*?)"#;', gpu_rs, re.S).group(1)
    cards = [a for a in wgpu.gpu.enumerate_adapters_sync() if a.info["backend_type"] == backend and a.info["adapter_type"] != "CPU"]
    if not cards:
        print("not here")
        return
    device = cards[0].request_device_sync()
    body = pathlib.Path(scene).read_text(encoding="utf-8")
    ro, rw = {"type": "read-only-storage"}, {"type": "storage"}
    # the bindings of `ShaderLayer::compile` in gpu.rs
    buffers = [{"type": "uniform"}, ro, rw, ro, ro, ro, ro, rw]
    layout = device.create_bind_group_layout(entries=[{"binding": i, "visibility": wgpu.ShaderStage.COMPUTE, "buffer": b} for i, b in enumerate(buffers)])
    layout = device.create_pipeline_layout(bind_group_layouts=[layout])
    started, worked = time.time(), time.process_time()
    module = device.create_shader_module(code=prelude + "\n" + body)
    for entry in ("step", "under", "over"):
        if f"fn {entry}(" in body:
            device.create_compute_pipeline(layout=layout, compute={"module": module, "entry_point": entry})
    print(f"{time.time() - started:.1f} s, {time.process_time() - worked:.1f} s of the processor")


def main() -> None:
    sys.stdout.reconfigure(errors="replace")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("scene")
    ap.add_argument("--limit", type=float, default=30)
    ap.add_argument("--one", help=argparse.SUPPRESS)
    args = ap.parse_args()
    if args.one:
        one(args.scene, args.one)
        return
    bad = False
    for backend in ("Vulkan", "OpenGL", "D3D12"):
        try:
            run = subprocess.run([sys.executable, "-I", __file__, args.scene, "--one", backend], capture_output=True, text=True, timeout=args.limit + 5, errors="replace")
            said = run.stdout.strip().splitlines()[-1] if run.returncode == 0 and run.stdout.strip() else "FAILED: " + (run.stderr.strip()[-600:] or "no word")
        except subprocess.TimeoutExpired:
            said = f"OVER {args.limit:.0f} s"
        bad |= said.startswith(("FAILED", "OVER"))
        print(f"{backend:7} {said}")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
