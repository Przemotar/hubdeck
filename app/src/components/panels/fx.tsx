import { type FrameCost, FX_OPTIONS, FX_TINT, type FxKind, type FxLayer, fxName, GPU_KINDS, type Look, type Skin, SKIN_MOTION, withUpright } from "../../engine";
import { type Key, t } from "../../i18n";
import { useEffect, useState } from "react";

/** One option of a layer as a slider (0..100, wind -100..100), its default in the middle. */
function FxSlider({ id, label, value, min, max, fallback, show, onChange }: { id: string; label: string; value?: number; min: number; max: number; fallback: number; show: (v: number) => string; onChange: (v: number) => void }) {
  const v = value ?? fallback;
  return (
    <label className="field fx-opt" htmlFor={id}>
      <span className="label">
        {label} <span className="tx2">{show(v)}</span>
      </span>
      <input id={id} type="range" min={min} max={max} step={5} value={v} onChange={(e) => onChange(Number(e.target.value))} />
    </label>
  );
}

/** The options of one switched-on effect (only those its kind listens to). */
export function FxOptions({ layer, onChange }: { layer: FxLayer; onChange: (l: FxLayer) => void }) {
  const opts = FX_OPTIONS[layer.kind];
  const id = `fx-${layer.kind}`;
  return (
    <div className="fx-card-body">
      {opts.includes("strength") && <FxSlider id={`${id}-strength`} label={t("effects.strength")} value={layer.strength} min={10} max={100} fallback={60} show={(v) => `${v}%`} onChange={(strength) => onChange({ ...layer, strength })} />}
      {opts.includes("speed") && <FxSlider id={`${id}-speed`} label={t("effects.speed")} value={layer.speed} min={0} max={100} fallback={50} show={(v) => `${(0.25 * Math.pow(16, v / 100)).toFixed(1)}×`} onChange={(speed) => onChange({ ...layer, speed })} />}
      {opts.includes("density") && <FxSlider id={`${id}-density`} label={t(layer.kind === "bats" ? "effects.often" : layer.kind === "finish" ? "effects.grain" : layer.kind === "scene" ? "effects.stars" : "effects.density")} value={layer.density} min={0} max={100} fallback={50} show={(v) => `${v}%`} onChange={(density) => onChange({ ...layer, density })} />}
      {opts.includes("wind") && <FxSlider id={`${id}-wind`} label={t(layer.kind === "light" ? "effects.angle" : "effects.wind")} value={layer.wind} min={-100} max={100} fallback={0} show={(v) => (v === 0 ? t("effects.calm") : `${v < 0 ? "←" : "→"} ${Math.abs(v)}%`)} onChange={(wind) => onChange({ ...layer, wind })} />}
      {opts.includes("tint") && (
        <div className="row between">
          <label className="check">
            <input type="checkbox" checked={!!layer.tint} onChange={(e) => onChange({ ...layer, tint: e.target.checked ? FX_TINT[layer.kind] : undefined })} />
            {t("effects.tint")}
          </label>
          {layer.tint && (
            <label className="color">
              <input type="color" value={layer.tint} aria-label={t("effects.tint")} onChange={(e) => onChange({ ...layer, tint: e.target.value })} />
              <span className="mono">{layer.tint.toUpperCase()}</span>
            </label>
          )}
        </div>
      )}
      {layer.kind === "finish" && (layer.density ?? 50) > 50 && <p className="help">{t("effects.grainCost")}</p>}
      {opts.includes("moving") && (
        <label className="check">
          <input type="checkbox" checked={layer.moving === true} onChange={(e) => onChange({ ...layer, moving: e.target.checked || undefined })} />
          {t("effects.moving")}
        </label>
      )}
      {opts.includes("side") && (
        <div className="row between">
          <span className="label">{t("effects.side")}</span>
          <span className="seg" role="radiogroup" aria-label={t("effects.side")}>
            {(["left", "right"] as const).map((sd) => (
              <button key={sd} role="radio" aria-checked={(layer.side ?? "right") === sd} className={`tab${(layer.side ?? "right") === sd ? " is-active" : ""}`} onClick={() => onChange({ ...layer, side: sd === "right" ? undefined : sd })}>
                {t(`effects.side.${sd}` as Key)}
              </button>
            ))}
          </span>
        </div>
      )}
      {opts.includes("react") && (
        <label className="check">
          <input type="checkbox" checked={layer.react !== false} onChange={(e) => onChange({ ...layer, react: e.target.checked ? undefined : false })} />
          {t("effects.react")}
        </label>
      )}
      {GPU_KINDS.includes(layer.kind) && <p className="help">{t("effects.gpuHelp")}</p>}
      <button className="tool small ghost align-start" onClick={() => onChange({ kind: layer.kind })}>
        {t("effects.reset")}
      </button>
    </div>
  );
}

/**
 * The order the engine draws effects in, whatever order they were switched on (owner, 2026-10-26:
 * categories with effects switched on and off, not a stack of layers): the scene at the back, the
 * water and the ripple bending what is under them, across the keys, the press's sparks, the
 * visitors, the lamp, the finish on top.
 */
export const FX_ORDER: FxKind[] = [
  "goldlight",
  "woodland",
  "fuji",
  "matrix",
  "code",
  "synthwave",
  "ink",
  "nebula",
  "spectrum",
  "circuit",
  "orbit",
  "vinyl",
  "impasto",
  "hollowhill",
  "lanternhollow",
  "tokyorain",
  "reef",
  "hearth",
  "lavalamp",
  "summernight",
  "teardown",
  "clockwork",
  "midnightriver",
  "gingerbread",
  "christmastree",
  "frostpane",
  "auroraspruce",
  "firststar",
  "ukiyo",
  "koi",
  "scene",
  "aurora",
  "aquarium",
  "cover",
  "lava",
  "caustics",
  "haunt",
  "lanterns",
  "storks",
  "liquid",
  "glass",
  "water",
  "ripple",
  "fog",
  "mist",
  "rain",
  "neonrain",
  "snow",
  "fireflies",
  "embers",
  "fire",
  "leaves",
  "sakura",
  "burst",
  "bats",
  "hop",
  "light",
  "frames",
  "holo",
  "relief",
  "gold",
  "chrome",
  "crystal",
  "candle",
  "spectral",
  "frost",
  "heart",
  "finish",
  "springs",
  "pumpkins",
  "webs",
  "stone",
  "carved",
  "slime",
  "mushrooms",
  "eyes",
  "ghost",
  "spider",
  "batburst",
  "ghostrise",
  "bloom",
  "magnet",
  "shockwave",
  "chain",
  "firework",
  "domino",
  "flip",
];

/**
 * What each effect costs a frame on the CPU (ms, release build, the whole panel, 2026-10-26
 * `canvas_cost`), and whether it moves the whole screen all the time (more to send each picture).
 * The water and the ripple cost only for a few seconds after a press.
 */
export const FX_COST: Record<FxKind, { ms: number; moves: boolean }> = withUpright({
  fog: { ms: 2.2, moves: true },
  rain: { ms: 0.3, moves: true },
  snow: { ms: 0.2, moves: true },
  fireflies: { ms: 0.5, moves: true },
  embers: { ms: 2.4, moves: true },
  ripple: { ms: 0.6, moves: false },
  water: { ms: 0.4, moves: false },
  burst: { ms: 0.2, moves: false },
  bats: { ms: 0.1, moves: false },
  light: { ms: 0.5, moves: true },
  scene: { ms: 0.4, moves: true },
  finish: { ms: 0.4, moves: false },
  fire: { ms: 0.5, moves: true },
  aurora: { ms: 0.5, moves: true },
  aquarium: { ms: 0.5, moves: true },
  cover: { ms: 0.5, moves: true },
  lava: { ms: 0.5, moves: true },
  glass: { ms: 0.5, moves: true },
  frames: { ms: 0.5, moves: true },
  liquid: { ms: 0.5, moves: true },
  frost: { ms: 0.5, moves: true },
  springs: { ms: 0.4, moves: false },
  heart: { ms: 0.4, moves: false },
  flip: { ms: 0.5, moves: false },
  hop: { ms: 0.5, moves: true },
  holo: { ms: 0.5, moves: true },
  relief: { ms: 0.5, moves: true },
  gold: { ms: 0.5, moves: true },
  chrome: { ms: 0.5, moves: true },
  crystal: { ms: 0.5, moves: true },
  mist: { ms: 0.5, moves: true },
  neonrain: { ms: 0.5, moves: true },
  caustics: { ms: 0.6, moves: true },
  pumpkins: { ms: 0.5, moves: true },
  eyes: { ms: 0.5, moves: true },
  ghost: { ms: 0.5, moves: true },
  spider: { ms: 0.5, moves: true },
  webs: { ms: 0.4, moves: true },
  batburst: { ms: 0.4, moves: false },
  ghostrise: { ms: 0.4, moves: false },
  domino: { ms: 0.4, moves: false },
  chain: { ms: 0.4, moves: false },
  firework: { ms: 0.4, moves: false },
  shockwave: { ms: 0.4, moves: false },
  magnet: { ms: 0.4, moves: false },
  bloom: { ms: 0.4, moves: false },
  haunt: { ms: 0.5, moves: true },
  candle: { ms: 0.5, moves: true },
  carved: { ms: 0.5, moves: true },
  stone: { ms: 0.4, moves: false },
  slime: { ms: 0.5, moves: true },
  spectral: { ms: 0.5, moves: true },
  leaves: { ms: 0.6, moves: true },
  storks: { ms: 0.5, moves: true },
  goldlight: { ms: 0.6, moves: true },
  sakura: { ms: 0.6, moves: true },
  lanterns: { ms: 0.5, moves: true },
  ukiyo: { ms: 0.5, moves: true },
  koi: { ms: 0.6, moves: true },
  mushrooms: { ms: 0.5, moves: false },
  woodland: { ms: 0.7, moves: true },
  fuji: { ms: 2.5, moves: true },
  matrix: { ms: 0.7, moves: true },
  code: { ms: 0.7, moves: true },
  synthwave: { ms: 0.7, moves: true },
  ink: { ms: 0.7, moves: true },
  nebula: { ms: 0.7, moves: true },
  spectrum: { ms: 0.7, moves: true },
  circuit: { ms: 2.1, moves: true },
  orbit: { ms: 0.7, moves: true },
  vinyl: { ms: 0.7, moves: true },
  impasto: { ms: 0.7, moves: true },
  hollowhill: { ms: 1.9, moves: true },
  lanternhollow: { ms: 1.9, moves: true },
  tokyorain: { ms: 1.9, moves: true },
  reef: { ms: 2.8, moves: true },
  hearth: { ms: 2.8, moves: true },
  lavalamp: { ms: 1.0, moves: true },
  summernight: { ms: 2.6, moves: true },
  teardown: { ms: 3.5, moves: true },
  clockwork: { ms: 2.0, moves: true },
  midnightriver: { ms: 2.0, moves: true },
  gingerbread: { ms: 3.7, moves: true },
  christmastree: { ms: 2.6, moves: true },
  frostpane: { ms: 3.0, moves: true },
  auroraspruce: { ms: 2.6, moves: true },
  firststar: { ms: 2.6, moves: true },
});

/** A key's look in a skin (with the motion it was made with) or in none (its own motion goes too). */
export function skinned(look: Look, skin: Skin | undefined): Look {
  const own = look.skin && look.motion === SKIN_MOTION[look.skin];
  if (!skin) return { ...look, skin: undefined, motion: own ? undefined : look.motion };
  return { ...look, skin, motion: SKIN_MOTION[skin] ?? (own ? undefined : look.motion) };
}

/** The deck's frame budget at 24 pictures a second, ms. */
const FRAME_BUDGET_MS = 1000 / 24;

/**
 * The frame cost debugger (owner, 2026-10-27: the ms each effect or layer adds and what the
 * heavy work is made of; his "ok" to the sketch):
 * each layer's ms a frame, the heaviest marked, and the frame's parts, live once a second (the
 * panel asks; the load bar uses the same numbers). Its open state is kept per viewer. Shown nowhere
 * since the Living deck panel gave way to the Deck look view; kept until the owner picks whether
 * the frame's parts (keys, JPEG, USB send) get a place there.
 */
export function FrameCostView({ cost }: { cost: FrameCost | null }) {
  const [open, setOpen] = useState(() => {
    try {
      return localStorage.getItem("hubdeck.frameCost") === "1";
    } catch {
      return false;
    }
  });
  useEffect(() => {
    try {
      localStorage.setItem("hubdeck.frameCost", open ? "1" : "0");
    } catch {
      /* private window: the state is not kept */
    }
  }, [open]);
  const rows = cost?.layers ?? [];
  const heaviest = rows.reduce((m, r) => (r.ms > m ? r.ms : m), 0);
  const parts = cost ? [cost.layersMs, cost.keysMs, cost.encodeMs] : [];
  const total = parts.reduce((a, b) => a + b, 0);
  // the effects against the heaviest effect, the picture's parts against the largest part: one
  // scale for both left the effects' bars a sliver beside "Effects together"
  const partScale = Math.max(...parts, cost?.sendMs ?? 0, 0.5);
  const name = (kind: string) => (kind === "halo" ? t("effects.cost.halo") : fxName(kind as FxKind));
  const bar = (label: string, ms: number, scale: number, extra?: string, mark?: boolean) => (
    <div className={`fx-cost-row${mark ? " is-heaviest" : ""}`} key={label}>
      <span className="fx-cost-name">{label}</span>
      <span className="fx-load-bar" aria-hidden="true">
        <i style={{ width: `${Math.min(100, (ms / scale) * 100)}%` }} />
      </span>
      <span className="fx-cost-ms mono">{t("effects.cost.ms", { ms: ms.toFixed(ms < 10 ? 2 : 1) })}</span>
      <span className="fx-cost-note">{extra ?? ""}</span>
    </div>
  );
  return (
    <details className="fx-cost" open={open} onToggle={(e) => setOpen((e.currentTarget as HTMLDetailsElement).open)}>
      <summary title={t("effects.cost.help")}>
        <span>{t("effects.cost")}</span>
        {cost && <span className="mono fx-cost-total">{t("effects.cost.total", { ms: total.toFixed(1), budget: FRAME_BUDGET_MS.toFixed(1) })}</span>}
      </summary>
      {!cost ? (
        <p className="help">{t("effects.cost.waiting")}</p>
      ) : (
        <div className="fx-cost-body">
          <span className="label">{t("effects.cost.layers")}</span>
          {rows.map((r) => bar(name(r.kind), r.ms, Math.max(heaviest, 0.5), r.ms === heaviest && rows.length > 1 ? t("effects.cost.heaviest") : undefined, r.ms === heaviest && rows.length > 1))}
          <span className="label">{t("effects.cost.frame")}</span>
          {bar(t("effects.cost.layersTotal"), cost.layersMs, partScale)}
          {bar(t("effects.cost.keys"), cost.keysMs, partScale)}
          {bar(t("effects.cost.encode"), cost.encodeMs, partScale)}
          {bar(t("effects.cost.send"), cost.sendMs, partScale, t("effects.cost.ownThread"))}
        </div>
      )}
    </details>
  );
}
