"""Adds a trial scene to the app as a built-in preset kind, at every place a kind is named: canvas.rs
(tint, KINDS, GPU_KINDS, WARM, the shader, presses, moving, BACKDROP_KINDS, HELD_PRESS), engine.ts (the
kind's type, GPU_KINDS, the scene group, NAMED_KINDS, its controls, tint, the preset, its season),
panels/fx.tsx (the kind list, its cost), DeckLook.tsx (the icon) and the names in en/pl/ja. Each place sits
after Tokyo Rain's, as Tokyo Rain was built in from a trial slot (2026-10-30).

    python -I scripts/ui/add-preset-kind.py <spec.json>
spec: {"kind", "shader" (a path), "tint", "preset" (id), "layers" (extra layers after the kind, as TS),
       "comment" (one line over the preset), "season" (or ""), "icon": [name, colour], "ms",
       "names": {"en": [kind name, preset name, help], "pl": [...], "ja": [...]}}
"""

import json
import pathlib
import shutil
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
k = spec["kind"]


def edit(rel, pairs):
    p = ROOT / rel
    s = p.read_text(encoding="utf-8")
    for old, new, count in pairs:
        n = s.count(old)
        if n == 0:
            sys.exit(f"{rel}: not found: {old[:80]!r}")
        s = s.replace(old, new, count if count else n)
    p.write_text(s, encoding="utf-8", newline="\n")


def after_line(s, anchor, new):
    i = s.index(anchor)
    j = s.index("\n", i) + 1
    return s[:j] + new + s[j:]


shutil.copy(spec["shader"], ROOT / "app/src-tauri/src/engine/shaders" / f"{k}.wgsl")
edit("app/src-tauri/src/engine/canvas.rs", [
    ('        "tokyorain" => "#ff3c9a",\n', f'        "tokyorain" => "#ff3c9a",\n        "{k}" => "{spec["tint"]}",\n', 1),
    ('    "tokyorain",\n', f'    "tokyorain",\n    "{k}",\n', 0),
    ('            "tokyorain" => ("tokyorain", include_str!("shaders/tokyorain.wgsl"), (1, 1)),\n',
     f'            "tokyorain" => ("tokyorain", include_str!("shaders/tokyorain.wgsl"), (1, 1)),\n'
     f'            // {spec["comment"]}\n            "{k}" => ("{k}", include_str!("shaders/{k}.wgsl"), (1, 1)),\n', 1),
    # the presses (Cpu::Bursts) and the always-moving match arms
    ('"lanternhollow" | "tokyorain"', f'"lanternhollow" | "tokyorain" | "{k}"', 0),
    ('const HELD_PRESS: &[&str] = &["hollowhill", "lanternhollow", "tokyorain"', f'const HELD_PRESS: &[&str] = &["hollowhill", "lanternhollow", "tokyorain", "{k}"', 1),
])
p = ROOT / "app/src/engine.ts"
s = p.read_text(encoding="utf-8")
s = s.replace('  | "tokyorain"\n', f'  | "tokyorain"\n  | "{k}"\n', 1)
lines = s.split("\n")
for i, line in enumerate(lines):
    if line.startswith("export const GPU_KINDS") or line.startswith('  { group: "scene"') or line.startswith("const NAMED_KINDS"):
        assert '"tokyorain"' in line, line[:40]
        lines[i] = line.replace('"tokyorain"', f'"tokyorain", "{k}"', 1)
s = "\n".join(lines)
s = s.replace("  tokyorain: [],\n", f"  tokyorain: [],\n  {k}: [],\n", 1)
s = s.replace('  tokyorain: "#ff3c9a",\n', f'  tokyorain: "#ff3c9a",\n  {k}: "{spec["tint"]}",\n', 1)
layers = f'[{{ kind: "{k}" }}{(", " + spec["layers"]) if spec.get("layers") else ""}]'
s = s.replace('    id: "japan-tokyo-rain",\n    layers: [{ kind: "tokyorain" }],\n  },\n',
              f'    id: "japan-tokyo-rain",\n    layers: [{{ kind: "tokyorain" }}],\n  }},\n  // {spec["comment"]}\n  {{\n    id: "{spec["preset"]}",\n    layers: {layers},\n  }},\n', 1)
if spec.get("season"):
    s = s.replace('  snowfall: "winter",\n', f'  snowfall: "winter",\n  "{spec["preset"]}": "{spec["season"]}",\n', 1)
p.write_text(s, encoding="utf-8", newline="\n")
edit("app/src/components/panels/fx.tsx", [
    ('  "tokyorain",\n', f'  "tokyorain",\n  "{k}",\n', 1),
    ("  tokyorain: { ms: 1.9, moves: true },\n", f"  tokyorain: {{ ms: 1.9, moves: true }},\n  {k}: {{ ms: {spec['ms']}, moves: true }},\n", 1),
])
edit("app/src/components/DeckLook.tsx", [
    ('"japan-tokyo-rain": ["cloud-rain", "#db2777"],', f'"japan-tokyo-rain": ["cloud-rain", "#db2777"], "{spec["preset"]}": ["{spec["icon"][0]}", "{spec["icon"][1]}"],', 1),
])


def names(lang):
    kn, pn, hp = spec["names"][lang]
    return kn, pn, hp


p = ROOT / "app/src/i18n.ts"
s = p.read_text(encoding="utf-8")
for lang, anchor in (("en", '  "effects.theme.japan-tokyo-rain.help": "A Tokyo street'), ("pl", '  "effects.theme.japan-tokyo-rain.help": "Nocna ulica')):
    kn, pn, hp = names(lang)
    s = after_line(s, anchor, f'  "effects.kind.{k}": {json.dumps(kn, ensure_ascii=False)},\n  "effects.theme.{spec["preset"]}": {json.dumps(pn, ensure_ascii=False)},\n  "effects.theme.{spec["preset"]}.help": {json.dumps(hp, ensure_ascii=False)},\n')
p.write_text(s, encoding="utf-8", newline="\n")
p = ROOT / "app/src/locales/ja.json"
s = p.read_text(encoding="utf-8")
kn, pn, hp = names("ja")
s = after_line(s, '"effects.theme.japan-tokyo-rain.help":', f'"effects.kind.{k}": {json.dumps(kn, ensure_ascii=False)},\n"effects.theme.{spec["preset"]}": {json.dumps(pn, ensure_ascii=False)},\n"effects.theme.{spec["preset"]}.help": {json.dumps(hp, ensure_ascii=False)},\n')
p.write_text(s, encoding="utf-8", newline="\n")
json.loads(s)
# the preset's thumbnails ship: app/public/looks/* is ignored but for the presets offered (session 49:
# the four seasonal presets were left out and a CI release would have shown black tiles)
p = ROOT / ".gitignore"
s = p.read_text(encoding="utf-8")
line = f"!app/public/looks/{spec['preset']}.*\n"
if line not in s:
    s = after_line(s, "!app/public/looks/halloween-hollow.*", line)
    p.write_text(s, encoding="utf-8", newline="\n")
# the export stops on Polish text in a comment: a trial shader's first line often names it in Polish
shader = ROOT / "app/src-tauri/src/engine/shaders" / f"{k}.wgsl"
first = shader.read_text(encoding="utf-8").split("\n", 1)[0]
if any(c in first for c in "ąćęłńóśźż"):
    print(f"{shader.name}: a Polish word in its first comment, write it in English before the export")
print(f"{k} added as {spec['preset']}; make its thumbnails (look-loops) and commit them with .gitignore")
