import { useEffect, useId, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import "../deck.css";
import { controlKey, type ControlRef, type LiveState, type ModuleInfo, type ModuleKind } from "../deck";
import { FADER_COLORS, KNOB_COLORS } from "../identify";
import { api, controlId, WEBKIT_WINDOW, useDialFrame, useKeysFrame, useLeds, useLiveLooks, usePreview, useSaverShown, type Binding, type LedsShown, type LedView, type Look, type Profile } from "../engine";
import { localizeError, t, useLanguage, type Key } from "../i18n";
import { clampToGrid, detachedKinds, detachedModule, FOOTPRINT, GRID_COLS, GRID_ROWS, keysOfKind, MODULE_KINDS, ownedKey, placeModules, placementKey, rotatedSize, type Placed, type Placement, type Rotation } from "../layout";

/*
 * The live deck, drawn as the hardware seen from above (look variant B, chosen 2026-10-11):
 * a base with its light edge, modules with glass keys, a metal dial ring, knobs and faders with
 * their LEDs. Everything is one SVG in base-grid units (100 per cell), so any placement, module
 * rotation and base turn is a transform. A second SVG behind it holds the static, filter-heavy
 * layers (edge glow, board), so live updates do not repaint them.
 */

const U = 100; // one base cell
const MARGIN = 20; // board rim around the grid
const PAD = 14; // room around the board; the glow may spill past the drawing
const GW = GRID_COLS * U;
const GH = GRID_ROWS * U;
const CX = GW / 2;
const CY = GH / 2;

// key windows keep the hardware's 79 x 75 aspect
// sizes measured on the owner's own deck, from straight above (2026-12-21; scripts/device/measure.py,
// the same numbers as the renders in scripts/device/render.py)
const KW = 53;
const KH = 53;
const KGX = 8.5;
const KGY = 9;
const KX0 = 50.5;
const KY0 = 53.5;

const RAINBOW = ["#ff3b3b", "#ffb21a", "#46e06b", "#22d3ee", "#5b7cff", "#c05bff", "#ff3bb4"];

interface Props {
  live: LiveState;
  /** What the LEDs show now (`useLeds`); null = worked out from the profile (the demo). */
  leds?: LedsShown | null;
  selected: ControlRef | null;
  onSelect: (c: ControlRef) => void;
  arranging?: boolean;
  profile?: Profile | null;
  /** Key page shown on the deck; null = the main page. */
  page?: string | null;
  /** An action was dropped from the library onto a control. */
  onDropAction?: (c: ControlRef, action: string) => void;
  /** A key dragged onto another key of its module: it moves there, a swap when that one is set. */
  onMoveKey?: (from: ControlRef, to: ControlRef) => void;
  /** A double click on a control: a page key opens its page. */
  onOpenControl?: (c: ControlRef) => void;
  /** A right click on a control: its menu at the pointer (the control is selected first). */
  onControlMenu?: (c: ControlRef, x: number, y: number) => void;
}

export const ACTION_MIME = "application/x-hubdeck-action";

/** Everything a module drawing needs. */
interface Ctx extends Props {
  m: ModuleInfo;
  /** Unique SVG id for this deck instance. */
  id: (name: string) => string;
  /** Degrees that turn content back upright on screen (undoes module rotation and base turn). */
  upright: number;
  /** Controls take no clicks (the module is being arranged). */
  inert: boolean;
  dropOn: string | null;
  setDropOn: (k: string | null) => void;
  /** Drawn greyed out: a module the user owns that is not attached. */
  muted?: boolean;
  /** Controls that point at something this PC lacks (`profile_check`), by control id: the reasons. */
  issues?: Record<string, string>;
  /** What plugins show on controls now, by control id (over the saved looks). */
  liveLooks: Record<string, Look>;
  /** The key being dragged to another place (`controlKey`), and its setter. */
  keyDrag?: string | null;
  setKeyDrag?: (k: string | null) => void;
}

/** When a key drag ended: the click that follows the release does not select. */
let keyDragEnded = 0;

/**
 * A key pressed and moved more than a few pixels is dragged, as keys are rearranged in the Stream
 * Deck app (Discussions #3, 8bitcanvascode, 2026-10-19); let go over another key of the same module
 * and it moves there. Pointer events, as the drawing is SVG, where HTML5 dragging does not start.
 */
function startKeyDrag(e: React.PointerEvent, ctx: Ctx, c: ControlRef) {
  const [x0, y0] = [e.clientX, e.clientY];
  let moving = false;
  const target = (ev: PointerEvent) => {
    const el = document.elementFromPoint(ev.clientX, ev.clientY)?.closest<SVGGElement>("g.dk-ctl[data-kind='keys']");
    const index = Number(el?.dataset.index);
    return el && el.dataset.module === c.module && index !== c.index ? index : null;
  };
  const move = (ev: PointerEvent) => {
    if (!moving && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 6) return;
    if (!moving) {
      moving = true;
      ctx.setKeyDrag?.(controlKey(c.module, c.index));
    }
    const to = target(ev);
    ctx.setDropOn(to === null ? null : controlKey(c.module, to));
  };
  const end = (ev: PointerEvent | null) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", cancel);
    if (!moving) return;
    ctx.setKeyDrag?.(null);
    ctx.setDropOn(null);
    keyDragEnded = Date.now();
    const to = ev && target(ev);
    if (to !== null && to !== undefined) ctx.onMoveKey?.(c, { ...c, index: to });
  };
  const up = (ev: PointerEvent) => end(ev);
  const cancel = () => end(null);
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up);
  window.addEventListener("pointercancel", cancel);
}

const range = (n: number) => Array.from({ length: n }, (_, i) => i);
const r2 = (n: number) => Math.round(n * 100) / 100;

/** A lit LED in the drawing: its color and the effect it runs (`static`, `breathing`, ...). */
export interface Lit {
  color: string;
  effect: string;
}

/** Effects that run through colors: drawn as a hue cycle. */
const COLOR_EFFECTS = ["rainbow", "cycling", "random", "wave"];

/** A LED as the engine set it; null = dark. */
function litFrom(led: LedView, rainbow: string): Lit | null {
  // HubDeck's own rainbow: the window works the color out from the clock (useLeds sets the variable)
  if (led.effect === "hubRainbow") return { color: "var(--hub-rainbow, #ff3b3b)", effect: "hub" };
  if (led.effect === "off" || led.color === "#000000") return null;
  return COLOR_EFFECTS.includes(led.effect) ? { color: rainbow, effect: "rainbow" } : led;
}

/**
 * LEDs of knobs or faders: what the deck shows now (`shown`, from the engine), else the profile's
 * own colors, else the module's rainbow. null = dark.
 */
export function ledColors(profile: Profile | null | undefined, kind: "knobs" | "faders", arranging: boolean, shown?: LedView[] | null, first = 0): (Lit | null)[] {
  const base = kind === "knobs" ? KNOB_COLORS : FADER_COLORS;
  // the module's rainbow: all its LEDs show the same color and turn through the hues together
  const rainbow = base.map(() => ({ color: RAINBOW[0], effect: "rainbow" }));
  if (arranging) return base.map((color) => ({ color, effect: "static" }));
  if (shown === null) return rainbow;
  if (shown) return base.map((_, i) => (shown[i] ? litFrom(shown[i], RAINBOW[0]) : null));
  const own = base.map((_, i) => profile?.controls[controlId(kind, first + i)]?.look.led ?? null);
  return own.some(Boolean) ? own.map((color) => (color ? { color, effect: "static" } : null)) : rainbow;
}

/** The base edge: what the deck shows now, else the profile's color; undefined = rainbow. */
function edgeLight(profile: Profile | null | undefined, shown: LedView[] | null | undefined): Lit | null | undefined {
  if (shown === undefined) return profile?.edge ? { color: profile.edge, effect: "static" } : undefined;
  const led = shown?.[0];
  if (!led) return undefined;
  const lit = litFrom(led, RAINBOW[0]);
  return lit?.effect === "rainbow" ? undefined : lit;
}

/**
 * Puts the engine's SVG for a screen inline (so the page's IBM Plex font applies), scaled to the
 * window. Ids, if any, get a prefix so several copies can live in one document.
 */
function inlineSvg(svg: string, prefix: string) {
  const open = svg.match(/<svg\b[^>]*>/);
  const close = svg.lastIndexOf("</svg>");
  if (!open || close < 0) return null;
  const viewBox = open[0].match(/viewBox="([^"]+)"/)?.[1] ?? `0 0 ${open[0].match(/width="(\d+)/)?.[1] ?? 72} ${open[0].match(/height="(\d+)/)?.[1] ?? 72}`;
  const inner = svg
    .slice(open.index! + open[0].length, close)
    .replace(/\bid="([^"]+)"/g, `id="${prefix}$1"`)
    .replace(/url\(#([^)]+)\)/g, `url(#${prefix}$1)`)
    .replace(/href="#([^"]+)"/g, `href="#${prefix}$1"`);
  return { viewBox, inner };
}

function Screen({ svg, prefix, x, y, w, h }: { svg: string; prefix: string; x: number; y: number; w: number; h: number }) {
  // parsed once per picture: a key with a GIF carries the whole file
  const parsed = useMemo(() => inlineSvg(svg, prefix), [svg, prefix]);
  if (!parsed) return null;
  return <svg x={x} y={y} width={w} height={h} viewBox={parsed.viewBox} preserveAspectRatio="none" dangerouslySetInnerHTML={{ __html: parsed.inner }} />;
}

/** One control: click and keyboard select it, library actions drop on it; rings show hover and selection. */
function Ctl(props: { ctx: Ctx; index: number; kind: ModuleKind; label: string; ring: (cls: string) => ReactNode; children: ReactNode; over?: ReactNode; badge?: [number, number] }) {
  // `over`: drawn above the rings of hover and selection (a knob's caption was cut by them)
  const { ctx, index, kind, label, ring, children, over, badge } = props;
  const issue = ctx.issues?.[controlId(kind, index, kind === "keys" ? (ctx.page ?? null) : null)];
  const c: ControlRef = { module: ctx.m.id, kind, index };
  const k = controlKey(c.module, index);
  const selected = ctx.selected?.module === c.module && ctx.selected.index === index;
  const droppable = !!ctx.onDropAction && !ctx.arranging;
  return (
    <g
      className={`dk-ctl${selected ? " is-selected" : ""}${ctx.dropOn === k ? " is-drop" : ""}${ctx.keyDrag === k ? " is-lifted" : ""}${ctx.inert ? " is-inert" : ""}`}
      role="button"
      tabIndex={ctx.inert ? -1 : 0}
      aria-label={label}
      aria-pressed={selected}
      data-kind={kind}
      data-module={c.module}
      data-index={index}
      onPointerDown={kind === "keys" && ctx.onMoveKey && ctx.setKeyDrag && !ctx.inert ? (e) => e.button === 0 && startKeyDrag(e, ctx, c) : undefined}
      onClick={() => Date.now() - keyDragEnded > 300 && ctx.onSelect(c)}
      onDoubleClick={ctx.onOpenControl && !ctx.inert ? () => ctx.onOpenControl?.(c) : undefined}
      onContextMenu={
        ctx.onControlMenu && !ctx.inert
          ? (e) => {
              e.preventDefault();
              ctx.onSelect(c);
              ctx.onControlMenu?.(c, e.clientX, e.clientY);
            }
          : undefined
      }
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          ctx.onSelect(c);
        }
      }}
      onDragOver={
        droppable
          ? (e) => {
              if (e.dataTransfer.types.includes(ACTION_MIME)) {
                e.preventDefault();
                e.dataTransfer.dropEffect = "copy";
                if (ctx.dropOn !== k) ctx.setDropOn(k);
              }
            }
          : undefined
      }
      onDragLeave={droppable ? () => ctx.dropOn === k && ctx.setDropOn(null) : undefined}
      onDrop={
        droppable
          ? (e) => {
              const action = e.dataTransfer.getData(ACTION_MIME);
              ctx.setDropOn(null);
              if (action) {
                e.preventDefault();
                ctx.onDropAction?.(c, action);
              }
            }
          : undefined
      }
    >
      <title>{label}</title>
      {ctx.muted ? <g filter={`url(#${ctx.id("desat")})`}>{children}</g> : children}
      {ring("dk-hov")}
      {ring("dk-sel-glow")}
      {ring("dk-sel")}
      {over && ctx.muted ? <g filter={`url(#${ctx.id("desat")})`}>{over}</g> : over}
      {issue && badge && (
        <g className="dk-check" transform={`rotate(${ctx.upright} ${badge[0]} ${badge[1]})`}>
          <title>{issue}</title>
          <circle cx={badge[0]} cy={badge[1]} r="7" />
          <path d={`M${badge[0]} ${badge[1] - 3.6}v4.2`} />
          <circle className="dot" cx={badge[0]} cy={badge[1] + 3.4} r=".9" />
        </g>
      )}
    </g>
  );
}

/**
 * What a knob, roller or fader does, written next to it on the drawing (owner's pick A): upright
 * whatever the module's turn, `down` units below its point as seen on screen.
 */
/**
 * The LED's color at full brightness, for a caption: a light that shows the level dims with it
 * and its caption went nearly black at a low volume (owner, 2026-10-14).
 */
export function readable(color: string | null | undefined): string | undefined {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(color ?? "");
  if (!m) return undefined;
  const rgb = [m[1], m[2], m[3]].map((h) => parseInt(h, 16));
  const top = Math.max(...rgb);
  if (top < 24) return undefined;
  // same hue, brightest channel at full, a little toward white so dark hues stay legible
  const lift = rgb.map((v) => Math.round((v / top) * 255 * 0.8 + 255 * 0.2));
  return `#${lift.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

function CtlLabel({ ctx, x, y, down, text, color, outward }: { ctx: Ctx; x: number; y: number; down: number; text?: string; color?: string | null; outward?: boolean }) {
  if (!text || ctx.arranging) return null;
  const a = (ctx.upright * Math.PI) / 180;
  // `outward`: the label ends a track that runs along the module's y. When the track lies across
  // the screen, the text sits just above it and ends at the track's end, running back along it:
  // centred on the end it covered the slot, and past the end there is no room in the module
  // (a turned fader's caption sat on its slot, 2026-10-15)
  const along = Math.sin(a);
  const across = outward && Math.abs(along) > 0.5;
  const anchor = across ? (along > 0 ? "end" : "start") : "middle";
  const lift = across ? -22 : down;
  // screen-down in the module's own frame: (0, 1) turned by `upright`
  const [lx, ly] = [r2(x - Math.sin(a) * lift), r2(y + Math.cos(a) * lift)];
  const shown = text.replace(/\s+/g, " ").trim();
  const short = shown.length > 12 ? `${shown.slice(0, 11)}…` : shown;
  return (
    <text className="dk-ctl-label" x={lx} y={ly} textAnchor={anchor} dominantBaseline="central" transform={`rotate(${ctx.upright} ${lx} ${ly})`} style={readable(color) ? { fill: readable(color) } : undefined}>
      {short}
    </text>
  );
}

/**
 * The caption of a knob, roller or fader: its label, else what its action says (the app of a
 * volume, "System", "Scroll"...), since assistants and users often leave turning controls unnamed.
 */
function caption(b: Binding | undefined): string | undefined {
  if (!b) return undefined;
  if (b.look.label) return b.look.label;
  const p = (b.params ?? {}) as Record<string, unknown>;
  const app = typeof p.app === "string" && p.app ? p.app.replace(/\.(exe|app)$/i, "") : "";
  if (b.action === "core.volume") return app ? app.charAt(0).toUpperCase() + app.slice(1) : t(`caption.volume.${p.target === "mic" || p.target === "others" || p.target === "front" ? p.target : "system"}` as Key);
  const words: Record<string, Key> = { "core.scroll": "caption.scroll", "core.seek": "caption.seek", "core.media": "caption.media", "core.brightness": "caption.brightness", "core.deckBrightness": "caption.brightness", "core.profile": "caption.profiles", "core.page": "caption.pages", "core.nextPage": "caption.pages", "core.previousPage": "caption.pages", "core.hotkey": "caption.keys" };
  return words[b.action] ? t(words[b.action]) : undefined;
}

const nameOf = (kind: ModuleKind, i: number, look?: Look) => `${t(`control.${kind}`)}${kind === "dial" && i === 0 ? "" : ` ${i + 1}`}${look?.label ? ` · ${look.label}` : ""}`;

/** How a module lies on the screen, clockwise, in quarter turns: its picture was lit for that. */
const turnOf = (ctx: Ctx) => ((((Math.round(-ctx.upright / 90) % 4) + 4) % 4) * 90) as 0 | 90 | 180 | 270;

/**
 * A module as it was rendered (`scripts/device/render.py`, Blender; owner, 2026-12-21: the device drawn better): the case, the
 * glass and what they reflect, see-through where a screen lies under glass, so the live pictures are drawn below it. One
 * picture for each quarter turn, as the light stays at the upper left of the window.
 */
function Body({ ctx, kind, w, h, x = 0, y = 0 }: { ctx: Ctx; kind: string; w: number; h: number; x?: number; y?: number }) {
  return <image href={`/device/${kind}-${turnOf(ctx)}.webp`} x={x} y={y} width={w} height={h} preserveAspectRatio="none" pointerEvents="none" />;
}

/** The light of one LED and its spill on the case, in its colour (`mask`: the id of the rendered light). */
function Glow({ mask, led, x, y, w, h, level = 1 }: { mask: string; led: Lit; x: number; y: number; w: number; h: number; level?: number }) {
  return (
    <g className={`dk-fx-${led.effect}`} opacity={level} pointerEvents="none">
      <g transform={`translate(${x} ${y})`} mask={`url(#${mask})`}>
        <rect width={w} height={h} style={{ fill: led.color }} />
      </g>
    </g>
  );
}

// the picture fills the clear cap to its glass edge
const KP = 1;
const KPH = 1.75;
/** What is under a key's screen, and the four corners outside its rounded window in that colour, laid over the picture. A `clip-path`
 * did the same, and the graphics card compiled it for half a second at the first Look after an install (2026-12-24: 610 ms, 195
 * without). The dial needs neither: its case covers all but the round screen. */
const BEHIND = "#050506";
const CORNERS = (() => {
  // one unit past the window's edges, so nothing of the picture's own soft edge is left there
  const [l, t, r, b, q] = [KP, KPH, KW - KP, KH - KPH, 8];
  const at = (x: number, y: number, sx: number, sy: number) =>
    `M${x - sx} ${y - sy}H${x + sx * q}V${y}A${q} ${q} 0 0 ${sx === sy ? 0 : 1} ${x} ${y + sy * q}H${x - sx}z`;
  return at(l, t, 1, 1) + at(r, t, -1, 1) + at(r, b, -1, -1) + at(l, b, 1, -1);
})();

/** `mirror.src` is the `#id` of the panel picture, held once in the keys' defs. */
/** A GIF on a key plays in the window itself, as in Stream Deck's window, not as a stream of the
 * deck's pictures (owner, 2026-10-16). */
const GIFS_IN_WINDOW = false; // WINDOW_PLAYS_GIFS in engine/mod.rs: smooth, but WebView2 440-600 MB instead of ~320
const playsItself = (look?: Look) => GIFS_IN_WINDOW && !!look?.image && /\.gif$/i.test(look.image);

function KeyFace({ ctx, i, look, mirror }: { ctx: Ctx; i: number; look?: Look; mirror?: { src: string; rect: [number, number, number, number]; saver?: boolean; frame?: string } | null }) {
  const own = playsItself(look) && !mirror?.saver;
  const svg = usePreview("key", own && look ? { ...look, image: `${look.image}#anim` } : look);
  const [pw, ph] = [KW - 2 * KP, KH - 2 * KPH];
  if (mirror && !own) {
    // this key's window cut out of the picture the hardware got (live values, covers, clocks);
    // the whole picture is there, only cut by the clip, so it takes no clicks: the key's own cap
    // does (its box spans the whole panel; a key drag looks up the key under the pointer)
    const [rx, ry, rw, rh] = mirror.rect;
    return (
      <g pointerEvents="none">
        <svg x={KP} y={KPH} width={pw} height={ph} viewBox={`${rx} ${ry} ${rw} ${rh}`} preserveAspectRatio="none">
          {/* a new <use> for each frame: WebKit (the macOS window) does not repaint a <use> whose
              image changed its address, the old action stayed on the key until another profile
              and back (issue #9, 2026-10-23) */}
          <use key={WEBKIT_WINDOW ? mirror.frame : undefined} href={mirror.src} />
        </svg>
        <path d={CORNERS} fill={BEHIND} />
      </g>
    );
  }
  if (svg) {
    // a key turned a quarter shows its upright picture in a window that is taller than wide
    // as on the hardware (render.rs panel_tiles): the square picture keeps its proportions,
    // centred in the cap, and the key's background fills the rest (2026-10-15, the owner: icons
    // looked flattened; the picture was stretched to the cap's 79x75)
    const side = Math.min(pw, ph);
    const bg = look?.style === "outline" ? "#0c0b10" : look?.bg ?? "#1f1d26";
    return (
      <g>
        <rect x={KP} y={KPH} width={pw} height={ph} fill={bg} />
        <g transform={`rotate(${ctx.upright} ${KW / 2} ${KH / 2})`}>
          <Screen svg={svg} prefix={`${ctx.id("k")}${i}-`} x={(KW - side) / 2} y={(KH - side) / 2} w={side} h={side} />
        </g>
        <path d={CORNERS} fill={BEHIND} />
      </g>
    );
  }
  return look?.label ? (
    <text className="dk-face-text" x={KW / 2} y={KH / 2 + 4} textAnchor="middle" transform={`rotate(${ctx.upright} ${KW / 2} ${KH / 2})`}>
      {look.label}
    </text>
  ) : (
    <text className="dk-face-num" x={KW / 2} y={KH / 2 + 5} textAnchor="middle" transform={`rotate(${ctx.upright} ${KW / 2} ${KH / 2})`}>
      {i + 1}
    </text>
  );
}

function Keys({ ctx }: { ctx: Ctx }) {
  const { m, live, profile, page, arranging, id } = ctx;
  // what the hardware shows right now, while this profile and page are on the deck
  const frame = useKeysFrame(profile?.id, page, m.id);
  const shown = useSaverShown();
  const at = (i: number): [number, number] => [KX0 + (i % 5) * (KW + KGX), KY0 + Math.floor(i / 5) * (KH + KGY)];
  // a second keys module shows Key 16-30 (owner, 2026-11-02)
  const first = m.first ?? 0;
  const lookAt = (i: number) => {
    const cid = controlId("keys", first + i, page ?? null);
    return ctx.liveLooks[cid] ?? profile?.controls[cid]?.look;
  };
  return (
    <>
      {/* the panel picture the hardware got, once: each key shows its window of it (fifteen
          copies of each frame made WebKit decode and repaint it fifteen times) */}
      {frame && (
        <defs>
          <image id={id("kpanel")} href={frame.src} x="0" y="0" width="480" height="272" />
        </defs>
      )}
      {/* the screens first, under the module's glass */}
      <g pointerEvents="none">
        {range(15).map((i) => {
          const n = first + i;
          const [x, y] = at(i);
          return (
            <g key={i} className={ctx.keyDrag === controlKey(m.id, n) ? "dk-face is-lifted" : "dk-face"} transform={`translate(${x} ${y})`}>
              <rect width={KW} height={KH} rx="12" fill={BEHIND} />
              {arranging ? (
                <>
                  <rect x={KP} y={KPH} width={KW - 2 * KP} height={KH - 2 * KPH} fill="#2a2733" />
                  <rect x={KW / 2 - 8} y={KPH} width="16" height="5" fill="#c4b5fd" />
                  <text className="dk-face-num is-big" x={KW / 2} y={KH / 2 + 9} textAnchor="middle" transform={`rotate(${ctx.upright} ${KW / 2} ${KH / 2})`}>
                    {n + 1}
                  </text>
                </>
              ) : (
                <KeyFace
                  ctx={ctx}
                  i={n}
                  look={lookAt(i)}
                  mirror={
                    // while the deck shows its screensaver, the window shows what the keys do
                    // (owner's pick 1a, 2026-10-18), not the screensaver's frames; a preview he
                    // asked for shows as the deck shows it (2026-10-27)
                    (!shown || shown.preview) && frame && frame.rects[i] ? { src: `#${id("kpanel")}`, rect: frame.rects[i], frame: frame.src } : null
                  }
                />
              )}
            </g>
          );
        })}
      </g>
      <Body ctx={ctx} kind="keys" w={400} h={300} />
      {range(15).map((i) => {
        const n = first + i;
        const [x, y] = at(i);
        return (
          <Ctl key={i} ctx={ctx} index={n} kind="keys" label={nameOf("keys", n, lookAt(i))} badge={[x + KW - 3, y + 3]} ring={(cls) => <rect className={cls} x={x - 4} y={y - 4} width={KW + 8} height={KH + 8} rx="14" />}>
            <rect x={x} y={y} width={KW} height={KH} rx="10" fill="transparent" />
            {live.pressedKeys[controlKey(m.id, n)] && <rect className="dk-pressed" x={x} y={y} width={KW} height={KH} rx="10" />}
          </Ctl>
        );
      })}
    </>
  );
}

/** What moves on a knob: its light, its mark, a press. */
function Knob({ ctx, x, y, led, angle, pressed, number }: { ctx: Ctx; x: number; y: number; led: Lit | null; angle: number; pressed: boolean; number?: number }) {
  return (
    <>
      <circle cx={x} cy={y} r="33" fill="transparent" />
      {led && <Glow mask={ctx.id("knobled")} led={led} x={x - 50} y={y - 50} w={100} h={100} />}
      {/* the ring's brightest line: an LED behind its diffuser, not a flat band of colour */}
      {led && <circle cx={x} cy={y} r="26.2" fill="none" stroke="#fff" strokeOpacity=".42" strokeWidth="2" filter={`url(#${ctx.id("led")})`} pointerEvents="none" />}
      {number ? (
        <text className="dk-face-num is-big" x={x} y={y + 7} textAnchor="middle" transform={`rotate(${ctx.upright} ${x} ${y})`}>
          {number}
        </text>
      ) : (
        <line x1={x} y1={y - 9} x2={x} y2={y - 16} stroke="#fff" strokeOpacity=".9" strokeWidth="1.8" strokeLinecap="round" transform={`rotate(${angle} ${x} ${y})`} />
      )}
      {pressed && <circle className="dk-pressed" cx={x} cy={y} r="20" />}
    </>
  );
}

// physical order in the module's own frame: knob 2 top left, knob 1 top right, knob 3 below
// (confirmed with the identify colors on 2026-10-09)
const KNOB_AT: [number, number][] = [
  [147.5, 63.4],
  [52.5, 63.4],
  [100, 137.2],
];

function Knobs({ ctx }: { ctx: Ctx }) {
  const { m, live, profile, arranging, leds } = ctx;
  // a second knobs module: its own controls, numbered on from the first's (knobs.3 ..)
  const first = m.first ?? 0;
  const colors = ledColors(profile, "knobs", !!arranging, leds?.[m.id], first);
  return (
    <>
      <Body ctx={ctx} kind="knobs" w={200} h={200} />
      {[1, 0, 2].map((i) => {
        const [x, y] = KNOB_AT[i];
        const n = first + i;
        const k = controlKey(m.id, n);
        const look = profile?.controls[controlId("knobs", n)]?.look;
        return (
          <Ctl key={i} ctx={ctx} index={n} kind="knobs" label={nameOf("knobs", n, look)} badge={[x + 26, y - 26]} ring={(cls) => <circle className={cls} cx={x} cy={y} r="33.5" />} over={<CtlLabel ctx={ctx} x={x} y={y} down={38} text={caption(profile?.controls[controlId("knobs", n)])} color={colors[i]?.effect === "hub" ? null : colors[i]?.color} />}>
            <Knob ctx={ctx} x={x} y={y} led={colors[i]} angle={(live.counters[k] ?? 0) * 12} pressed={!!live.pressedKeys[k]} number={arranging ? n + 1 : undefined} />
          </Ctl>
        );
      })}
    </>
  );
}

/** The dial's round screen. */
const DIAL_SCREEN = 50;

function Dial({ ctx }: { ctx: Ctx }) {
  const { m, live, profile, arranging, id } = ctx;
  // a second dial is its own control, `dial.1` (owner, 2026-11-02)
  const index = m.first ?? 0;
  const cid = controlId("dial", index);
  const look = ctx.liveLooks[cid] ?? profile?.controls[cid]?.look;
  const preview = usePreview("dial", look && (look.label || look.icon) ? look : profile ? { label: profile.name } : undefined);
  // what the hardware shows right now (the clock's time, a live value, a cover), when this profile
  // is the one on the deck; the saved look's preview otherwise
  const frame = useDialFrame(profile?.id, m.id);
  const k = controlKey(m.id, index);
  const turns = live.counters[k] ?? 0;
  const pressed = !!live.pressedKeys[k];
  const [cx, cy] = [100, 100];
  const r = DIAL_SCREEN;
  return (
    <>
      {/* the screen, then the dial over it: the glass, the ridged grip, the case */}
      <g pointerEvents="none">
        <circle cx={cx} cy={cy} r={r + 1} fill={`url(#${id("scr")})`} />
        {arranging ? (
          <g>
            <path d={`M${cx} ${cy - 34}l18 24h-11v24h-14v-24h-11z`} fill="#c4b5fd" />
            <text className="dk-face-num" x={cx} y={cy + 34} textAnchor="middle">
              {t("deck.top")}
            </text>
          </g>
        ) : frame ? (
          <image href={frame} x={cx - r} y={cy - r} width={2 * r} height={2 * r} />
        ) : preview ? (
          <g transform={`rotate(${ctx.upright} ${cx} ${cy})`}>
            <Screen svg={preview} prefix={`${id("d")}-`} x={cx - r} y={cy - r} w={2 * r} h={2 * r} />
          </g>
        ) : (
          <text className="dk-face-text" x={cx} y={cy + 4} textAnchor="middle" transform={`rotate(${ctx.upright} ${cx} ${cy})`}>
            {t("deck.dial")}
          </text>
        )}
      </g>
      <Body ctx={ctx} kind="dial" w={200} h={200} />
      <Ctl ctx={ctx} index={index} kind="dial" label={nameOf("dial", index, look)} badge={[cx + 62, cy - 62]} ring={(cls) => <circle className={cls} cx={cx} cy={cy} r="85.5" />}>
        <circle cx={cx} cy={cy} r="82" fill="transparent" />
        {/* the mark on the grip, so a turn is seen */}
        <rect x={cx - 1.2} y={cy - 82} width="2.4" height="5" rx="1.2" fill="#fff" opacity=".75" transform={`rotate(${turns * 12} ${cx} ${cy})`} />
        {pressed && <circle className="dk-pressed" cx={cx} cy={cy} r={r} />}
      </Ctl>
    </>
  );
}

/** A long pill with a recessed trough: two ribbed cylinders with end caps, a ribbed coupling between them. */
function Rollers({ ctx }: { ctx: Ctx }) {
  const { m, live, profile } = ctx;
  return (
    <>
      <Body ctx={ctx} kind="rollers" w={400} h={100} />
      {range(2).map((i) => {
        // a second rollers module: rollers.2, rollers.3
        const n = (m.first ?? 0) + i;
        const [x0, x1] = i === 0 ? [45, 183] : [217, 355];
        const k = controlKey(m.id, n);
        // a notch moves the ribs a fifth of their spacing, so the direction is visible; the sign
        // follows how the owner sees his rollers turn
        const phase = ((((live.counters[k] ?? 0) * 0.2) % 1) + 1) % 1;
        const ribs = range(14)
          .map((n) => r2(50 + 18 * Math.sin(-Math.PI / 2 + ((n + phase) * Math.PI) / 14)))
          .filter((y) => y > 32.5 && y < 67.5)
          .map((y) => `M${x0 + 1} ${y}H${x1 - 1}`)
          .join("");
        const pulse = live.pulses[k] ?? 0;
        const look = profile?.controls[controlId("rollers", n)]?.look;
        return (
          <Ctl key={i} ctx={ctx} index={n} kind="rollers" label={nameOf("rollers", n, look)} badge={[x1 - 2, 28]} ring={(cls) => <rect className={cls} x={x0 - 5} y="26" width={x1 - x0 + 10} height="48" rx="10" />}>
            <rect x={x0} y="29" width={x1 - x0} height="42" rx="3" fill="transparent" />
            {/* the ribs that move with a turn, faint over the still ones */}
            {(live.counters[k] ?? 0) !== 0 && <path d={ribs} stroke="#fff" strokeOpacity=".1" strokeWidth=".9" />}
            {pulse > 0 && <rect key={pulse} className="dk-flash" x={x0} y="31" width={x1 - x0} height="38" rx="3" />}
            <CtlLabel ctx={ctx} x={(x0 + x1) / 2} y={50} down={0} text={caption(profile?.controls[controlId("rollers", n)])} />
          </Ctl>
        );
      })}
    </>
  );
}

/** Five slots in a recessed tray; half-cylinder caps with a ribbed front; the LED glows in the slot below the cap. */
function Faders({ ctx }: { ctx: Ctx }) {
  const { m, live, profile, arranging, id, leds } = ctx;
  // a second faders module: faders.5 .. faders.9
  const first = m.first ?? 0;
  const colors = ledColors(profile, "faders", !!arranging, leds?.[m.id], first);
  const [top, bottom] = [42, 162];
  return (
    <>
      <Body ctx={ctx} kind="faders" w={400} h={200} />
      {range(5).map((i) => {
        const n = first + i;
        const cx = 56 + i * 72;
        const value = live.faders[controlKey(m.id, n)];
        const v = value ?? 50;
        const ty = bottom - ((bottom - top) * v) / 100;
        const look = profile?.controls[controlId("faders", n)]?.look;
        const color = colors[i]?.color;
        // the engine's colors already follow the value; the profile's alone do not
        const level = look?.ledLevel && value !== undefined && !leds?.[m.id] ? 0.25 + (0.75 * value) / 100 : 1;
        return (
          <Ctl key={i} ctx={ctx} index={n} kind="faders" label={nameOf("faders", n, look)} badge={[cx + 20, 26]} ring={(cls) => <rect className={cls} x={cx - 28} y="20" width="56" height="160" rx="12" />}>
            <rect x={cx - 28} y="20" width="56" height="160" fill="transparent" />
            {/* the LED lit in the slot below the cap */}
            {colors[i] && (
              <>
                <clipPath id={id(`fcut${i}`)}>
                  <rect x={cx - 30} y={ty} width="60" height={Math.max(0, 200 - ty)} />
                </clipPath>
                <g clipPath={`url(#${id(`fcut${i}`)})`}>
                  <Glow mask={id("faderled")} led={colors[i]!} x={cx - 30} y={0} w={60} h={200} level={level} />
                </g>
              </>
            )}
            {/* the cap's soft shadow from stacked rounded rects (no blur filter: a cap moving 25 times a second re-ran it) */}
            <rect x={cx - 24} y={ty - 13} width="48" height="31" rx="12" fill="#000" opacity=".18" />
            <rect x={cx - 21.5} y={ty - 11} width="43" height="26.5" rx="9.5" fill="#000" opacity=".3" />
            <Body ctx={ctx} kind="fadercap" x={cx - 25} y={ty - 18.5} w={50} h={36} />
            <CtlLabel ctx={ctx} x={cx} y={bottom + 14} down={0} text={caption(profile?.controls[controlId("faders", n)])} color={color} outward />
          </Ctl>
        );
      })}
    </>
  );
}

const DRAW: Partial<Record<ModuleKind, (p: { ctx: Ctx }) => ReactNode>> = { keys: Keys, faders: Faders, knobs: Knobs, dial: Dial, rollers: Rollers };

/** Static defs shared by the drawing (gradients, filters, clips). */
function Defs({ id, edge }: { id: (n: string) => string; edge: string | undefined }) {
  const stops = edge ? [edge, edge] : RAINBOW;
  return (
    <defs>
      <linearGradient id={id("edge")} gradientUnits="userSpaceOnUse" x1={-MARGIN} y1={-MARGIN} x2={GW + MARGIN} y2={GH + MARGIN}>
        {stops.map((c, i) => (
          <stop key={i} offset={i / (stops.length - 1)} style={{ stopColor: c }} />
        ))}
      </linearGradient>
      <filter id={id("blur")} x="-25%" y="-25%" width="150%" height="150%">
        <feGaussianBlur stdDeviation="19" />
      </filter>
      <filter id={id("led")} x="-20%" y="-20%" width="140%" height="140%">
        <feGaussianBlur stdDeviation="0.9" />
      </filter>
      <filter id={id("soft")} x="-50%" y="-50%" width="200%" height="200%">
        <feGaussianBlur stdDeviation="3" />
      </filter>
      <filter id={id("sh")} x="-20%" y="-20%" width="140%" height="160%">
        <feDropShadow dx="0" dy="22" stdDeviation="22" floodColor="#000" style={{ floodOpacity: "var(--dk-shade, 0.8)" }} />
      </filter>
      <filter id={id("noise")} x="0" y="0" width="100%" height="100%">
        <feTurbulence type="fractalNoise" baseFrequency=".9" numOctaves="2" stitchTiles="stitch" />
        <feColorMatrix values="0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 .55 0" />
        <feComposite in2="SourceAlpha" operator="in" />
      </filter>
      <linearGradient id={id("board")} x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stopColor="#25242c" />
        <stop offset="1" stopColor="#121116" />
      </linearGradient>
      <linearGradient id={id("sheen")} x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stopColor="#fff" stopOpacity=".09" />
        <stop offset=".45" stopColor="#fff" stopOpacity="0" />
      </linearGradient>
      <radialGradient id={id("scr")} cx=".5" cy=".4" r=".62">
        <stop offset="0" stopColor="#1a1524" />
        <stop offset="1" stopColor="#050408" />
      </radialGradient>
      <radialGradient id={id("halo-desk")}>
        <stop offset="0" style={{ stopColor: edge ?? "#8b5cf6" }} stopOpacity=".3" />
        <stop offset=".55" style={{ stopColor: edge ?? "#8b5cf6" }} stopOpacity=".1" />
        <stop offset="1" style={{ stopColor: edge ?? "#8b5cf6" }} stopOpacity="0" />
      </radialGradient>
      <filter id={id("desat")}>
        <feColorMatrix type="saturate" values=".12" />
        <feComponentTransfer>
          <feFuncA type="linear" slope=".8" />
        </feComponentTransfer>
      </filter>
      <mask id={id("knobled")} maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100">
        <image href="/device/knobled-light.webp" width="100" height="100" />
      </mask>
      <mask id={id("faderled")} maskUnits="userSpaceOnUse" x="0" y="0" width="60" height="200">
        <image href="/device/faderled-light.webp" width="60" height="200" />
      </mask>
    </defs>
  );
}

const span = (cells: number) => cells * U;

interface DeckViewProps extends Props {
  saved: Record<string, Placement>;
  /** Stores a placement; null forgets the entry. */
  onPlace: (key: string, placement: Placement | null) => void;
  arranging: boolean;
  /** The Edge chip under the deck, and the base's rim in the drawing, open the lights' settings
   * (owner's pick 5a; 2026-10-16 he tried to click the rim itself). */
  onEdge?: () => void;
  /** Opens the living deck's panel (effects across the keys, key styles). */
  /** Opens the screensaver's panel. */
  /** A click on the drawing away from every control: nothing selected, as in Stream Deck. */
  onDeselect?: () => void;
}

interface Drag {
  id: string;
  /** Pointer at the start, in base-grid units. */
  x: number;
  y: number;
  col: number;
  row: number;
}

const NO_LOOKS: Record<string, Look> = {};

/** What `profile_check` flags in a profile (a missing program, sound, picture, device), by control id. */
/** How long after a start "Connecting to your deck" shows before "No MasterHUB found" (a restart
 * takes every module back in about 6 s). */
const CONNECTING_MS = 15000;

/** True while the hub has been looking for less than `CONNECTING_MS`; turns false by itself. */
function useConnecting(lookingMs: number | null | undefined): boolean {
  const left = lookingMs == null ? 0 : CONNECTING_MS - lookingMs;
  const [over, setOver] = useState(false);
  useEffect(() => {
    setOver(left <= 0);
    if (left <= 0) return;
    const timer = window.setTimeout(() => setOver(true), left);
    return () => window.clearTimeout(timer);
  }, [left]);
  return left > 0 && !over;
}

function useIssues(profile: Profile | null | undefined): Record<string, string> {
  const [issues, setIssues] = useState<Record<string, string>>({});
  const signature = profile ? profile.id + JSON.stringify(profile.controls) : "";
  useEffect(() => {
    if (!profile || !("__TAURI_INTERNALS__" in window)) return setIssues({});
    let current = true;
    api.checkProfile(profile.id).then(
      (list) => {
        if (!current) return;
        const map: Record<string, string> = {};
        // a hold or double press shows on its control too
        for (const i of Array.isArray(list) ? list : []) {
          const id = i.control.split(":")[0];
          const message = localizeError(i.message);
          map[id] = map[id] ? `${map[id]}
${message}` : message;
        }
        setIssues(map);
      },
      () => current && setIssues({}),
    );
    return () => {
      current = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [signature]);
  return issues;
}

export function DeckView(props: DeckViewProps) {
  useLanguage();
  const { live, saved, onPlace, arranging, profile } = props;
  const uid = useId().replace(/[^a-zA-Z0-9]/g, "");
  const id = (n: string) => `dk${uid}-${n}`;
  const [drag, setDrag] = useState<Drag | null>(null);
  const [dragTo, setDragTo] = useState<{ col: number; row: number } | null>(null);
  const [dropOn, setDropOn] = useState<string | null>(null);
  const [keyDrag, setKeyDrag] = useState<string | null>(null);
  const baseRef = useRef<SVGGElement>(null);
  const issues = useIssues(profile);
  // what plugins show now, only for the profile they are for (the assistant draws other profiles)
  const shown = useLiveLooks();
  const liveLooks = profile && shown.profile === profile.id ? shown.looks : NO_LOOKS;
  const leds = useLeds();
  const placed = placeModules(live.deck.modules, saved);
  const hasBase = live.deck.modules.some((m) => m.kind === "base");
  // the first seconds after a start the hub is still taking the deck: "Connecting", then "No MasterHUB"
  const connecting = useConnecting(live.deck.lookingMs);

  const shelf = arranging ? null : <Shelf {...props} id={id} dropOn={dropOn} setDropOn={setDropOn} issues={issues} />;
  if (!hasBase && placed.length === 0) {
    return (
      <div className="dk">
        <div className="deck-empty">
          <p>{t(connecting ? "deck.connectingTitle" : "deck.noneTitle")}</p>
          <p className="muted">{t(connecting ? "deck.connecting" : "deck.none")}</p>
        </div>
        {shelf}
      </div>
    );
  }

  /** Clockwise degrees the whole base drawing is turned on screen, in -90..180. */
  const baseTurn = live.deck.turn === 270 ? -90 : live.deck.turn;
  const sideways = Math.abs(baseTurn) === 90;
  const bw = (sideways ? GH : GW) + 2 * MARGIN;
  const bh = (sideways ? GW : GH) + 2 * MARGIN;
  // modules hanging over the base's edge widen the drawing on that side (keys in 1-1-1, #4)
  const over = placed.reduce(
    (o, p) => {
      const col = drag?.id === p.module.id && dragTo ? dragTo.col : p.col;
      const row = drag?.id === p.module.id && dragTo ? dragTo.row : p.row;
      return { l: Math.max(o.l, -col * U), t: Math.max(o.t, -row * U), r: Math.max(o.r, (col + p.cols) * U - GW), b: Math.max(o.b, (row + p.rows) * U - GH) };
    },
    { l: 0, t: 0, r: 0, b: 0 },
  );
  // the same overhang as seen on screen once the base is turned (clockwise: left goes to the top)
  const turns = ((baseTurn + 360) % 360) / 90;
  const sides = [over.t, over.r, over.b, over.l];
  const [ot, or, ob, ol] = [0, 1, 2, 3].map((i) => sides[(i - turns + 4) % 4]);
  const vb = [CX - bw / 2 - PAD - ol, CY - bh / 2 - PAD - ot, bw + 2 * PAD + ol + or, bh + 2 * PAD + ot + ob];
  const baseId = live.deck.modules.find((m) => m.kind === "base")?.id;
  const edgeLit = edgeLight(profile, baseId && leds ? leds[baseId] : undefined);
  // dark when the edge is off, the rainbow when undefined
  const edge = edgeLit === null ? "#1c1c21" : edgeLit?.color;

  /** Pointer position in base-grid units (undoes the base turn and the scaling). */
  const toBase = (clientX: number, clientY: number) => {
    const ctm = baseRef.current?.getScreenCTM();
    if (!ctm) return { x: 0, y: 0 };
    const p = new DOMPoint(clientX, clientY).matrixTransform(ctm.inverse());
    return { x: p.x, y: p.y };
  };

  const commit = (p: Placed, col: number, row: number, rotation: Rotation) => {
    const key = placementKey(p.module);
    if (!key) return;
    const [cols, rows] = rotatedSize(p.module.kind, rotation);
    const [c, r] = clampToGrid(col, row, cols, rows);
    onPlace(key, { col: c, row: r, rotation });
  };

  const viewBox = vb.join(" ");
  const stageStyle = { "--dk-ratio": vb[2] / vb[3] } as CSSProperties;

  return (
    <div
      className={`dk${arranging ? " is-arranging" : ""}${live.deck.paused ? " is-paused" : ""}${!arranging && detachedKinds(live.deck.modules, saved).length ? " has-shelf" : ""}`}
      onClick={(e) => {
        // the click a key drag ends with lands on the drawing around the keys: the moved key stays selected
        if (!arranging && Date.now() - keyDragEnded > 300 && !(e.target as Element).closest(".dk-ctl, .dk-rim, button, a, input")) props.onDeselect?.();
      }}
    >
      <div className="dk-stage" style={stageStyle}>
        {/* static layers: light on the desk, edge glow, the board */}
        <svg className="dk-layer dk-back" viewBox={viewBox} aria-hidden="true">
          <Defs id={(n) => id(`b-${n}`)} edge={edge} />
          <ellipse cx={CX} cy={CY} rx={bw * 0.62} ry={bh * 0.68} fill={`url(#${id("b-halo-desk")})`} />
          <ellipse cx={CX} cy={CY + bh / 2 + 18} rx={bw / 2} ry="22" style={{ fill: edge ?? "#8b5cf6" }} opacity=".12" filter={`url(#${id("b-blur")})`} />
          <g transform={`rotate(${baseTurn} ${CX} ${CY})`}>
            <rect className="dk-edge-glow" opacity=".32" x={-MARGIN} y={-MARGIN} width={GW + 2 * MARGIN} height={GH + 2 * MARGIN} rx="30" fill="none" stroke={`url(#${id("b-edge")})`} strokeWidth="14" filter={`url(#${id("b-blur")})`} />
            <rect x={-MARGIN} y={-MARGIN} width={GW + 2 * MARGIN} height={GH + 2 * MARGIN} rx="30" fill={`url(#${id("b-board")})`} filter={`url(#${id("b-sh")})`} />
            <rect x={-MARGIN} y={-MARGIN} width={GW + 2 * MARGIN} height={GH + 2 * MARGIN} rx="30" fill="#000" filter={`url(#${id("b-noise")})`} opacity=".07" />
            <rect x={-MARGIN + 1.5} y={-MARGIN + 1.5} width={GW + 2 * MARGIN - 3} height={GH + 2 * MARGIN - 3} rx="28.5" fill="none" stroke={`url(#${id("b-edge")})`} strokeWidth="3" />
            <rect x={-MARGIN + 1.5} y={-MARGIN + 1.5} width={GW + 2 * MARGIN - 3} height={GH + 2 * MARGIN - 3} rx="28.5" fill="none" stroke="#fff" strokeOpacity=".45" strokeWidth=".7" />
            <rect className="dk-edge-inner" opacity=".35" x={-13} y={-13} width={GW + 26} height={GH + 26} rx="24" fill="none" stroke={`url(#${id("b-edge")})`} strokeWidth="5" filter={`url(#${id("b-soft")})`} />
            <rect x={-7} y={-7} width={GW + 14} height={GH + 14} rx="19" fill="#060608" />
          </g>
        </svg>

        {/* live layer: modules and controls */}
        <svg className="dk-layer dk-front" viewBox={viewBox} role="group" aria-label={t("module.base")}>
          <Defs id={id} edge={edge} />
          <g ref={baseRef} transform={`rotate(${baseTurn} ${CX} ${CY})`}>
            {!arranging && props.onEdge && (
              <rect className="dk-rim" x={-MARGIN / 2 - 4} y={-MARGIN / 2 - 4} width={GW + MARGIN + 8} height={GH + MARGIN + 8} rx="26" onClick={props.onEdge}>
                <title>{t("deck.edgeOpen")}</title>
              </rect>
            )}
            {arranging &&
              range(GRID_COLS * GRID_ROWS).map((i) => <rect key={`cell${i}`} className="dk-cell" x={(i % GRID_COLS) * U + 6} y={Math.floor(i / GRID_COLS) * U + 6} width={U - 12} height={U - 12} rx="10" />)}
            {placed.map((p) => {
              const Draw = DRAW[p.module.kind];
              if (!Draw) return null;
              const moving = drag?.id === p.module.id && dragTo;
              const col = moving ? dragTo.col : p.col;
              const row = moving ? dragTo.row : p.row;
              const canArrange = arranging && !!p.module.slot;
              const [x, y, w, h] = [col * U, row * U, span(p.cols), span(p.rows)];
              const [w0, h0] = [span(p.baseCols), span(p.baseRows)];
              const ctx: Ctx = { ...props, leds, m: p.module, id, upright: -(p.rotation + baseTurn), inert: canArrange, dropOn, setDropOn, keyDrag, setKeyDrag, issues, liveLooks };
              const labelTurn = -baseTurn;
              // the slot's top edge and top right corner as seen on screen, in base units
              const at = (up: number, right: number) => {
                const a = (labelTurn * Math.PI) / 180;
                const [ux, uy] = [Math.round(Math.sin(a)), -Math.round(Math.cos(a))];
                const [rx, ry] = [Math.round(Math.cos(a)), Math.round(Math.sin(a))];
                const halfUp = (Math.abs(ux) * w + Math.abs(uy) * h) / 2;
                const halfRight = (Math.abs(rx) * w + Math.abs(ry) * h) / 2;
                const [cx, cy] = [x + w / 2, y + h / 2];
                const [du, dr] = [halfUp - up, right ? halfRight - right : 0];
                return [cx + ux * du + rx * dr, cy + uy * du + ry * dr];
              };
              const [nx, ny] = at(22, 0);
              const [bx, by] = at(26, 26);
              const [qx, qy] = at(18, 18);
              return (
                <g
                  key={p.module.id}
                  className={`dk-slot${canArrange ? " is-draggable" : ""}${moving ? " is-moving" : ""}`}
                  onPointerDown={(e) => {
                    if (!canArrange) return;
                    e.currentTarget.setPointerCapture(e.pointerId);
                    const at = toBase(e.clientX, e.clientY);
                    setDrag({ id: p.module.id, x: at.x, y: at.y, col: p.col, row: p.row });
                    setDragTo({ col: p.col, row: p.row });
                  }}
                  onPointerMove={(e) => {
                    if (!drag || drag.id !== p.module.id) return;
                    const at = toBase(e.clientX, e.clientY);
                    const [c, r] = clampToGrid(drag.col + Math.round((at.x - drag.x) / U), drag.row + Math.round((at.y - drag.y) / U), p.cols, p.rows);
                    if (c !== dragTo?.col || r !== dragTo?.row) setDragTo({ col: c, row: r });
                  }}
                  onPointerUp={() => {
                    if (drag?.id === p.module.id && dragTo) commit(p, dragTo.col, dragTo.row, p.rotation);
                    setDrag(null);
                    setDragTo(null);
                  }}
                >
                  <g transform={`translate(${x + w / 2} ${y + h / 2}) rotate(${p.rotation}) translate(${-w0 / 2} ${-h0 / 2})`}>
                    <Draw ctx={ctx} />
                  </g>
                  {arranging && (
                    <>
                      <rect className="dk-arrange-frame" x={x + 3} y={y + 3} width={w - 6} height={h - 6} rx="15" />
                      <text className="dk-arrange-name" x={nx} y={ny} textAnchor="middle" dominantBaseline="middle" transform={`rotate(${labelTurn} ${nx} ${ny})`}>
                        {/* the slot code only in the tooltip: it means nothing to most people */}
                        {p.module.slot && <title>{p.module.slot}</title>}
                        {t(`kind.${p.module.kind}`)}
                        {!p.module.slot && ` · ${t("deck.slotUnknown")}`}
                      </text>
                      {canArrange && (
                        <g
                          className="dk-rotate"
                          role="button"
                          tabIndex={0}
                          aria-label={t("deck.rotate", { kind: t(`kind.${p.module.kind}`) })}
                          onPointerDown={(e) => e.stopPropagation()}
                          onClick={() => commit(p, p.col, p.row, ((p.rotation + 90) % 360) as Rotation)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" || e.key === " ") {
                              e.preventDefault();
                              commit(p, p.col, p.row, ((p.rotation + 90) % 360) as Rotation);
                            }
                          }}
                        >
                          <title>{t("deck.rotate", { kind: t(`kind.${p.module.kind}`) })}</title>
                          <circle cx={bx} cy={by} r="17" />
                          <path d="M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5" transform={`translate(${bx - 12} ${by - 12}) rotate(${labelTurn} 12 12)`} />
                        </g>
                      )}
                    </>
                  )}
                  {!p.known && !arranging && (
                    <g className="dk-unknown">
                      <title>{t("deck.guessed")}</title>
                      <circle cx={qx} cy={qy} r="11" />
                      <text x={qx} y={qy} textAnchor="middle" dominantBaseline="central" transform={`rotate(${labelTurn} ${qx} ${qy})`}>
                        ?
                      </text>
                    </g>
                  )}
                </g>
              );
            })}
            <rect x={-MARGIN} y={-MARGIN} width={GW + 2 * MARGIN} height={GH + 2 * MARGIN} rx="30" fill={`url(#${id("sheen")})`} pointerEvents="none" />
          </g>
        </svg>
      </div>
      {shelf}
    </div>
  );
}

/** A module drawn on its own, unrotated: the shelf and the first-run tiles. */
export function ModuleSvg({ ctx, className }: { ctx: Ctx; className?: string }) {
  const Draw = DRAW[ctx.m.kind];
  const [cols, rows] = FOOTPRINT[ctx.m.kind];
  if (!Draw) return null;
  return (
    <svg className={className} aria-hidden={ctx.inert || undefined} viewBox={`0 0 ${cols * U} ${rows * U}`} style={{ aspectRatio: `${cols} / ${rows}` }}>
      <Defs id={ctx.id} edge={undefined} />
      <Draw ctx={ctx} />
    </svg>
  );
}

/** A small, non-interactive picture of a module kind. */
export function ModuleThumb({ kind, muted }: { kind: ModuleKind; muted?: boolean }) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, "");
  const live: LiveState = { deck: { modules: [], orientation: null, turn: 0, turnOverride: null, unresponsive: [], paused: false }, pressedKeys: {}, faders: {}, counters: {}, lastTouched: null, pulses: {} };
  const ctx: Ctx = { live, selected: null, onSelect: () => {}, m: detachedModule(kind), id: (n) => `th${uid}-${n}`, upright: 0, inert: true, dropOn: null, setDropOn: () => {}, muted, liveLooks: {} };
  return <ModuleSvg ctx={ctx} className="dk-thumb" />;
}

/**
 * Modules the user owns that are not attached: drawn greyed beside the deck, their controls
 * selectable and editable like attached ones (profiles bind controls by kind).
 */
function Shelf(props: DeckViewProps & { id: (n: string) => string; dropOn: string | null; setDropOn: (k: string | null) => void; issues: Record<string, string> }) {
  const { live, saved, onPlace } = props;
  const [picking, setPicking] = useState(false);
  const kinds = detachedKinds(live.deck.modules, saved);
  const attached = new Set(live.deck.modules.map((m) => m.kind));
  const addable = MODULE_KINDS.filter((k) => !attached.has(k) && !kinds.includes(k));
  if (kinds.length === 0 && addable.length === 0) return null;
  return (
    <section className="dk-shelf" aria-label={t("shelf.title")}>
      {kinds.map((kind) => {
        const ctx: Ctx = { ...props, m: detachedModule(kind), id: (n) => props.id(`s${kind}-${n}`), upright: 0, inert: false, muted: true, issues: props.issues, liveLooks: {} };
        return (
          <figure key={kind} className={`dk-shelf-item is-${kind}`}>
            <ModuleSvg ctx={ctx} className="dk-shelf-art" />
            <figcaption>
              <b>{t(`module.${kind}`)}</b>
              <span>{t("shelf.notAttached")}</span>
            </figcaption>
            <button className="dk-shelf-remove" aria-label={t("shelf.remove", { kind: t(`module.${kind}`) })} title={t("shelf.remove", { kind: t(`module.${kind}`) })} onClick={() => keysOfKind(saved, kind).forEach((k) => onPlace(k, null))}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M18 6 6 18M6 6l12 12" />
              </svg>
            </button>
          </figure>
        );
      })}
      {addable.length > 0 && (
        <div className={`dk-shelf-add${picking ? " is-open" : ""}`}>
          {picking ? (
            <>
              <span className="dk-shelf-ask">{t("shelf.pick")}</span>
              <div className="dk-shelf-kinds">
                {addable.map((kind) => (
                  <button key={kind} onClick={() => (onPlace(ownedKey(kind), { col: 0, row: 0, rotation: 0 }), setPicking(false))}>
                    <ModuleThumb kind={kind} />
                    {t(`module.${kind}`)}
                  </button>
                ))}
              </div>
              <button className="dk-shelf-cancel" onClick={() => setPicking(false)}>
                {t("calib.cancel")}
              </button>
            </>
          ) : (
            <button className="dk-shelf-plus" onClick={() => setPicking(true)}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M5 12h14M12 5v14" />
              </svg>
              {t("shelf.add")}
            </button>
          )}
        </div>
      )}
    </section>
  );
}
