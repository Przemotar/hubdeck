"""The modules of the deck as product renders, for the window's drawing (owner, 2026-12-21: the device drawn better, the old one beside it).

    "C:/Program Files/Blender Foundation/Blender 4.5/blender.exe" -b --factory-startup -P scripts/device/render.py -- <out dir> [samples] [module,...]

Our own models, made here from primitives; nothing of the maker's (no logo, no CAD). One Blender unit is 100 units of the
drawing (a base cell), and every place and size is measured on the real deck and shared with `DeckView.tsx`. Each
module is rendered from straight above with its screens black (what the glass and the body reflect), four times: a module lies
on the base in any of four turns and the light has to stay at the upper left of the window, so the lights go round it. Then
once with its screens white (how much of a screen comes through) and once with one LED alone. `layers.py` turns those into one
picture to lay over the live screens, and one of the light, to tint.
"""
import math
import pathlib
import sys

import bmesh
import bpy

ARGS = sys.argv[sys.argv.index("--") + 1 :]
OUT = pathlib.Path(ARGS[0])
SAMPLES = int(ARGS[1]) if len(ARGS) > 1 else 160
ONLY = ARGS[2].split(",") if len(ARGS) > 2 else ["keys", "knobs", "dial", "rollers", "faders"]
PX = 240  # pixels a unit


# ---------- the studio ----------
def studio():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA"):
        try:
            prefs.compute_device_type = kind
            prefs.get_devices()
            for d in prefs.devices:
                d.use = d.type == kind
            s.cycles.device = "GPU"
            break
        except TypeError:
            continue
    s.cycles.samples = SAMPLES
    s.cycles.use_denoising = True
    s.cycles.max_bounces = 10
    s.cycles.transmission_bounces = 8
    s.render.film_transparent = True
    s.render.image_settings.file_format = "OPEN_EXR"
    s.render.image_settings.color_mode = "RGBA"
    s.render.image_settings.color_depth = "16"
    s.view_settings.view_transform = "Raw"
    w = bpy.data.worlds.new("w")
    s.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.055, 0.058, 0.07, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.22
    # a tall softbox at the upper left, a strip at the right, a low warm kicker: the bevels carry them, the tops stay black
    area("key", (-5.2, 5.0, 4.2), (3.4, 5.6), 420, (1, 0.985, 0.96))
    area("rim", (6.8, 1.2, 2.9), (0.8, 6.5), 190, (0.82, 0.9, 1))
    area("low", (0.5, -7.2, 2.2), (6.5, 0.7), 60, (1, 0.93, 0.85))
    sky()
    return s


def sky():
    """A wide soft gradient overhead, bright at the upper left: a flat glossy top seen from straight above mirrors only this."""
    bpy.ops.mesh.primitive_plane_add(size=16, location=(0, 0, 9))
    o = bpy.context.object
    o.name, o.visible_camera, o.visible_shadow, o.visible_diffuse = "sky", False, False, False
    m = bpy.data.materials.new("sky")
    m.use_nodes = True
    t = m.node_tree
    t.nodes.clear()
    co, sep, add, ramp, em, out = (t.nodes.new(f"ShaderNode{n}") for n in ("TexCoord", "SeparateXYZ", "Math", "ValToRGB", "Emission", "OutputMaterial"))
    t.links.new(co.outputs["Object"], sep.inputs[0])
    add.operation = "SUBTRACT"  # y - x: the upper left is high
    t.links.new(sep.outputs[1], add.inputs[0])
    t.links.new(sep.outputs[0], add.inputs[1])
    div = t.nodes.new("ShaderNodeMapRange")
    div.inputs[1].default_value, div.inputs[2].default_value = -1.2, 3.4
    t.links.new(add.outputs[0], div.inputs[0])
    t.links.new(div.outputs[0], ramp.inputs[0])
    ramp.color_ramp.interpolation = "EASE"
    ramp.color_ramp.elements[0].color = (0, 0, 0, 1)
    ramp.color_ramp.elements[1].color = (0.5, 0.53, 0.6, 1)
    t.links.new(ramp.outputs[0], em.inputs[0])
    em.inputs[1].default_value = 0.13
    t.links.new(em.outputs[0], out.inputs[0])
    o.data.materials.append(m)


def area(name, at, size, watts, col):
    d = bpy.data.lights.new(name, "AREA")
    d.shape, d.size, d.size_y, d.energy, d.color = "RECTANGLE", size[0], size[1], watts, col
    o = bpy.data.objects.new(name, d)
    o.location = at
    direction = -o.location.copy()
    o.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(o)


# ---------- materials ----------
def mat(name, col=(0.01, 0.01, 0.012), rough=0.3, metal=0.0, coat=0.0, trans=0.0, ior=1.45, emit=None, aniso=0.0, bump=0.0, scale=300, spec=0.5):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*col, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    b.inputs["Coat Weight"].default_value = coat
    b.inputs["Coat Roughness"].default_value = 0.03
    b.inputs["Transmission Weight"].default_value = trans
    b.inputs["IOR"].default_value = ior
    b.inputs["Specular IOR Level"].default_value = spec
    b.inputs["Anisotropic"].default_value = aniso
    if emit is not None:
        b.inputs["Emission Color"].default_value = (1, 1, 1, 1)
        b.inputs["Emission Strength"].default_value = emit
    if aniso:
        # turned metal: the grain runs round the middle, so the light stands in it as two fans
        tan = t.nodes.new("ShaderNodeTangent")
        tan.direction_type, tan.axis = "RADIAL", "Z"
        t.links.new(tan.outputs[0], b.inputs["Tangent"])
    if bump:
        n, u = t.nodes.new("ShaderNodeTexNoise"), t.nodes.new("ShaderNodeBump")
        n.inputs["Scale"].default_value = scale
        u.inputs["Strength"].default_value = bump
        u.inputs["Distance"].default_value = 0.004
        t.links.new(n.outputs[0], u.inputs["Height"])
        t.links.new(u.outputs[0], b.inputs["Normal"])
    return m


# ---------- shapes ----------
def outline(w, h, r, n=14):
    pts = []
    for cx, cy, a0 in ((w / 2 - r, h / 2 - r, 0), (-w / 2 + r, h / 2 - r, 90), (-w / 2 + r, -h / 2 + r, 180), (w / 2 - r, -h / 2 + r, 270)):
        for i in range(n + 1):
            a = math.radians(a0 + 90 * i / n)
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return pts


def inset(pts, d):
    """The outline moved in by `d`, each point along the middle of its two sides."""
    out, n = [], len(pts)
    for i, (x, y) in enumerate(pts):
        (ax, ay), (bx, by) = pts[i - 1], pts[(i + 1) % n]
        tx, ty = bx - ax, by - ay
        q = math.hypot(tx, ty) or 1
        out.append((x - ty / q * d, y + tx / q * d))
    return out


def prism(name, pts, z0, z1, m, bev=0.0, at=(0, 0), seg=8, low=None):
    """An outline raised from z0 to z1 with a round upper edge of radius `bev` (`low`: how far down it runs, for a flatter
    curve). Blender's own bevel only cut the walls into strips here, no edge ever turned to the light (2026-12-21)."""
    me, bm = bpy.data.meshes.new(name), bmesh.new()
    rows = [(0.0, z0)]
    if bev:
        low = low or bev
        rows += [(bev * (1 - math.cos(t)), z1 - low + low * math.sin(t)) for t in (math.pi / 2 * i / seg for i in range(seg + 1))]
    else:
        rows.append((0.0, z1))
    rings = [[bm.verts.new((x, y, z)) for x, y in (inset(pts, d) if d else pts)] for d, z in rows]
    n = len(pts)
    bm.faces.new(list(reversed(rings[0]))).smooth = False
    bm.faces.new(rings[-1]).smooth = False
    for lo, hi in zip(rings, rings[1:]):
        for i in range(n):
            j = (i + 1) % n
            bm.faces.new((lo[i], lo[j], hi[j], hi[i])).smooth = True
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    o.location = (*at, 0)
    if m:
        me.materials.append(m)
    bpy.context.collection.objects.link(o)
    return o


def box(name, w, h, z0, z1, r, m, bev=0.0, at=(0, 0), seg=8, low=None):
    return prism(name, outline(w, h, r), z0, z1, m, bev, at, seg, low)


def round_(name, r, z0, z1, m, bev=0.0, at=(0, 0), n=128, teeth=0, deep=0.0):
    pts = []
    for i in range(n):
        a = 2 * math.pi * i / n
        q = r
        if teeth:
            q -= deep * (0.5 - 0.5 * math.tanh(4 * math.cos(a * teeth)))
        pts.append((q * math.cos(a), q * math.sin(a)))
    return prism(name, pts, z0, z1, m, bev, at)


def ring(name, r0, r1, z, m, at=(0, 0), n=128, up=0.03):
    me, bm = bpy.data.meshes.new(name), bmesh.new()
    prof = [(r0, z), (r0 + (r1 - r0) * 0.25, z + up), (r0 + (r1 - r0) * 0.75, z + up), (r1, z)]
    rows = [[bm.verts.new((q * math.cos(2 * math.pi * i / n), q * math.sin(2 * math.pi * i / n), h)) for i in range(n)] for q, h in prof]
    for a, b in zip(rows, rows[1:]):
        for i in range(n):
            f = bm.faces.new((a[i], b[i], b[(i + 1) % n], a[(i + 1) % n]))
            f.smooth = True
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    o.location = (*at, 0)
    me.materials.append(m)
    bpy.context.collection.objects.link(o)
    return o


def cut(o, tool):
    d = o.modifiers.new("cut", "BOOLEAN")
    d.object, d.operation, d.solver = tool, "DIFFERENCE", "EXACT"
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier="cut")
    bpy.data.objects.remove(tool)
    # the cut's own flat faces stay flat, the bevels smooth
    for f in o.data.polygons:
        f.use_smooth = 0.02 < abs(f.normal.z) < 0.999


def rod(name, length, r, z, m, at=(0, 0), ribs=0, deep=0.0, bev=0.02):
    """A lying cylinder along x; `ribs`: lengthwise grooves."""
    o = round_(name, r, -length / 2, length / 2, m, bev, (0, 0), n=ribs * 8 if ribs else 96, teeth=ribs, deep=deep)
    o.rotation_euler = (0, math.pi / 2, 0)
    o.location = (at[0], at[1], z)
    return o


# ---------- the modules ----------
def materials():
    return {
        "piano": mat("piano", (0.0035, 0.0035, 0.0042), 0.16, coat=1.0),
        "matte": mat("matte", (0.0028, 0.0028, 0.0034), 0.6, bump=0.12, scale=900, spec=0.16),
        "dark": mat("dark", (0.0006, 0.0006, 0.0008), 0.35),
        "satin": mat("satin", (0.008, 0.008, 0.01), 0.33, spec=0.6),
        "grain": mat("grain", (0.006, 0.006, 0.0075), 0.42, bump=0.35, scale=420, spec=0.4),
        "roll": mat("roll", (0.011, 0.011, 0.0125), 0.42, spec=0.5),
        "rubber": mat("rubber", (0.008, 0.008, 0.009), 0.55, bump=0.1, scale=700),
        "metal": mat("metal", (0.075, 0.075, 0.082), 0.27, metal=1.0, aniso=0.85),
        "steel": mat("steel", (0.03, 0.03, 0.034), 0.3, metal=1.0),
        "plate": mat("plate", (0.018, 0.0155, 0.0135), 0.42, metal=0.35, bump=0.5, scale=26),
        "glass": mat("glass", (1, 1, 1), 0.015, trans=1.0, ior=1.33),
        "screen": mat("screen", (0, 0, 0), 0.6, emit=0.0),
        "led": mat("led", (0.035, 0.035, 0.04), 0.4, emit=0.0),
        # what an LED shines on, when its light is taken alone: paler than the case, so the spill is seen
        "catch": mat("catch", (0.16, 0.16, 0.16), 0.6),
    }


def shell(w, h, M, r=0.2, z=0.5):
    """The glossy case with its fat rounded edge."""
    return box("case", w - 0.05, h - 0.05, 0, z, r, M["piano"], bev=0.1, seg=10)


# Sizes measured on the owner's own deck (2026-12-21: the rollers are not that thick): his photos from straight above,
# straightened over the base's grid (`measure.py`), a unit is one cell of the base. The drawing (`DeckView.tsx`) has the same.
KW, KH = 0.53, 0.53  # a clear cap
KPX, KPY = 0.615, 0.62  # from one cap to the next
KX, KY = 0.77, 0.8  # the middle of the first
SCREEN = (0.51, 0.495)  # what of the panel a cap shows, its glass edge included


def keys(M):
    case = shell(4, 3, M)
    # the matte plate lies level with the case, a hairline round it: the keys are in no tray
    cut(case, box("t", 3.4, 2.43, 0.4, 1, 0.05, None))
    box("floor", 3.385, 2.415, 0.3, 0.492, 0.045, M["matte"], bev=0.006)
    for i in range(15):
        at = (KX + (i % 5) * KPX - 2, 1.5 - (KY + (i // 5) * KPY))
        # a black gasket round every cap
        box("gasket", KW + 0.056, KH + 0.056, 0.45, 0.512, 0.125, M["dark"], bev=0.014, at=at)
        box("screen", *SCREEN, 0.45, 0.515, 0.08, M["screen"], at=at)
        # a clear cap: thick, soft-edged
        box("cap", KW, KH, 0.519, 0.69, 0.1, M["glass"], bev=0.04, at=at, low=0.06)
    box("slot", 3.07, 0.27, 0.45, 0.494, 0.02, M["dark"], at=(-0.01, -1.082))
    box("plate", 2.81, 0.205, 0.45, 0.499, 0.012, M["plate"], bev=0.006, at=(-0.014, -1.084))


KNOBS = [(0.475, 0.366), (-0.475, 0.366), (0.0, -0.372)]
RING = (0.215, 0.3)


def tray(case, M):
    """The square shallow dip knobs and the dial stand in."""
    cut(case, box("t", 1.58, 1.58, 0.455, 1, 0.06, None))
    box("floor", 1.58, 1.58, 0.3, 0.457, 0.06, M["grain"])


def knobs(M):
    tray(shell(2, 2, M), M)
    # fine traces that run from knob to knob and meet in the middle
    for x, y in KNOBS:
        q = math.hypot(x, y)
        for k in (-0.03, 0, 0.03):
            t = box("trace", q * 0.92, 0.005, 0.45, 0.4595, 0.002, M["dark"], at=(x / 2 - y / q * k, y / 2 + x / q * k))
            t.rotation_euler = (0, 0, math.atan2(y, x))
    for at in KNOBS:
        ring("led", *RING, 0.46, M["led"], at, up=0.03)
        round_("knurl", 0.222, 0.45, 1.12, M["steel"], 0.02, at, n=56 * 8, teeth=56, deep=0.01)
        round_("cap", 0.2, 1.06, 1.145, M["metal"], 0.016, at)


def dial(M):
    tray(shell(2, 2, M), M)
    ring("glow", 0.8, 0.84, 0.47, M["led"], up=0.01)
    round_("grip", 0.825, 0.46, 0.98, M["rubber"], 0.035, n=64 * 10, teeth=64, deep=0.024)
    round_("bezel", 0.785, 0.9, 1.05, M["satin"], 0.022)
    round_("under", 0.748, 0.95, 1.053, M["dark"])
    round_("screen", 0.5, 0.95, 1.056, M["screen"])
    round_("cap", 0.752, 1.062, 1.13, M["glass"], 0.03, n=192)


def rollers(M):
    case = shell(4, 1, M)
    cut(case, box("t", 3.56, 0.57, 0.24, 1, 0.08, None))
    box("floor", 3.56, 0.57, 0.05, 0.25, 0.08, M["dark"])
    for x in (-0.86, 0.86):
        rod("roll", 1.36, 0.19, 0.42, M["roll"], (x, 0), ribs=22, deep=0.014)
    # satin ends and two collars in the middle, a little thicker than the rollers
    for x, w in ((-1.652, 0.23), (1.652, 0.23), (-0.094, 0.14), (0.094, 0.14)):
        rod("collar", w, 0.203, 0.42, M["satin"], (x, 0), bev=0.028)
    rod("axle", 0.1, 0.15, 0.42, M["dark"], (0, 0), bev=0.01)


FADERS = [-1.44 + 0.72 * i for i in range(5)]


def faders(M):
    case = shell(4, 2, M)
    cut(case, box("t", 3.68, 1.68, 0.45, 1, 0.12, None))
    box("floor", 3.68, 1.68, 0.3, 0.452, 0.12, M["matte"])
    for x in FADERS:
        box("track", 0.09, 1.46, 0.3, 0.455, 0.045, M["dark"], at=(x, -0.02))


def faderled(M):
    """One slot's light by itself, on the same floor."""
    box("floor", 0.7, 2, 0.3, 0.452, 0.01, M["catch"])
    box("led", 0.04, 1.4, 0.3, 0.46, 0.02, M["led"], at=(0, -0.02))


def knobled(M):
    """One ring's light by itself, with the knob that shades it."""
    box("floor", 1.1, 1.1, 0.3, 0.452, 0.01, M["catch"])
    ring("led", *RING, 0.46, M["led"], up=0.03)
    round_("knurl", 0.222, 0.45, 1.12, M["steel"], 0.02, n=56 * 8, teeth=56, deep=0.01)


def fadercap(M):
    """The cap by itself: it moves."""
    box("cap", 0.4, 0.25, 0.3, 0.62, 0.07, M["rubber"], bev=0.05)
    for i in range(4):
        box("rib", 0.3, 0.016, 0.6, 0.635, 0.006, M["steel"], bev=0.006, at=(0, 0.045 - 0.032 * i))


SIZE = {"keys": (4, 3), "knobs": (2, 2), "dial": (2, 2), "rollers": (4, 1), "faders": (4, 2), "fadercap": (0.5, 0.36), "knobled": (1, 1), "faderled": (0.6, 2)}
LIGHT_ONLY = ("knobled", "faderled")


def emission(m, v):
    m.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value = v


def main():
    names = ONLY + (["fadercap", "faderled"] if "faders" in ONLY else []) + (["knobled"] if "knobs" in ONLY else [])
    for name in names:
        s = studio()
        M = materials()
        globals()[name](M)
        w, h = SIZE[name]
        cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
        cam.data.type, cam.data.ortho_scale = "ORTHO", max(w, h)
        cam.location = (0, 0, 12)
        bpy.context.collection.objects.link(cam)
        s.camera = cam
        s.render.resolution_x, s.render.resolution_y = int(w * PX), int(h * PX)
        # the lights hang on one arm, turned round the module
        arm = bpy.data.objects.new("arm", None)
        bpy.context.collection.objects.link(arm)
        lights = [o for o in bpy.data.objects if o.type == "LIGHT" or o.name == "sky"]
        for o in lights:
            o.parent = arm
        world = s.world.node_tree.nodes["Background"].inputs[1]
        base = world.default_value

        def shot(what, turn=0, screen=0.0, led=0.0, room=True):
            emission(M["screen"], screen)
            emission(M["led"], led)
            for o in lights:
                o.hide_render = not room
            world.default_value = base if room else 0
            # the module lies `turn` degrees clockwise in the window: seen from it, the light went the other way
            arm.rotation_euler = (0, 0, math.radians(turn))
            s.render.filepath = str(OUT / f"{name}-{what}.exr")
            bpy.ops.render.render(write_still=True)
            print("rendered", name, what, flush=True)

        if name in LIGHT_ONLY:
            shot("light", led=1.0, room=False)
            continue
        for turn in (0, 90, 180, 270):
            shot(f"{turn}", turn)
        if name in ("keys", "dial"):
            shot("white", screen=1.0)
        if name == "dial":
            shot("light", led=1.0, room=False)


main()
