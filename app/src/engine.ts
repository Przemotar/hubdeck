import { follow } from "./follow";
import type { LanguagePack } from "./i18n";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ModuleKind } from "./deck";
import { actionName, t, type Key } from "./i18n";

/** Mirrors src-tauri/src/engine/profile.rs. */
export interface Look {
  label?: string;
  icon?: string;
  bg?: string;
  fg?: string;
  /** The icon in its own color; absent = the text color. */
  iconColor?: string;
  /** What the control does and how to set it (the demo's `demo:<id>` are translated). */
  note?: string;
  /** How a picture is drawn: like an icon with the label under it, or over the whole key; absent = by the picture. */
  fit?: "icon" | "fill";
  /** LED of a knob or fader, `#rrggbb`. */
  led?: string;
  /** The LED's brightness follows the value (fader position, volume). */
  ledLevel?: boolean;
  /** How a key's background is drawn; absent = flat. */
  style?: KeyStyle;
  /** LED effect of a knob or fader (one of `LED_EFFECTS`); absent = static. */
  ledEffect?: string;
  /** Effect speed 0..100; one speed per module. */
  ledSpeed?: number;
  /** The user's own picture (name returned by `importImage`); replaces the icon. */
  image?: string;
  /** Where a key's label stands, over the icon as on Stream Deck; absent = under the icon. */
  labelPos?: "top" | "middle" | "bottom";
  /** A key label's size in key pixels (a key is 72); absent = fitted to the key. */
  labelSize?: number;
  /** A key icon's size; absent = as the label leaves room for. */
  iconSize?: "small" | "large";
  /** A gradient key's second color; absent = shades of `bg`. */
  bg2?: string;
  /** A gradient's direction in degrees as in CSS (0 toward the top); absent = 180. */
  angle?: number;
  /** A finish over a key's background. */
  gloss?: "glass" | "matte";
  /** A key label's effect; absent = plain, with a dark edge only over an icon. */
  labelEffect?: "shadow" | "outline" | "plain";
  /** A badge at a key's top right, up to 3 characters. */
  badge?: string;
  /** The badge's color; absent = red. */
  badgeColor?: string;
  /** A frame inside a key's edge in this color. */
  ring?: string;
  /** A pattern over a key's background in the label's color. */
  pattern?: "stripes" | "dots" | "grid" | "noise" | "waves" | "hex";
  /** How strongly the pattern shows, 5..100 (%); absent = 18. */
  patternOpacity?: number;
  /** Built-in motion of a key; in the look while on it moves only then. */
  motion?: "slide" | "pulse" | "shine" | "glow" | "sweep" | "sparkle" | "flow" | "film" | "glitch" | "flicker" | "sparks";
  /** The label's own font, a family on this computer; absent = the deck's font. */
  font?: string;
  /** A whole style for the key (one of `SKINS`): background, texture, light, icon and label together. */
  skin?: Skin;
  /** The icon and the label moved by hand in the full editor, key pixels (-36..36). */
  iconDx?: number;
  iconDy?: number;
  /** The key's icon mirrored left to right (issue #10). */
  iconFlip?: boolean;
  labelDx?: number;
  labelDy?: number;
  /** On a key's hold or double press: what it does with the key's picture (see `showsOn`). */
  shows?: Shows;
  /** Looks by conditions, in order: while one holds, its look's fields win (`rules.rs`). */
  rules?: LookRule[];
}

/** What a look rule waits for (`rules.rs` `Condition`). */
export type RuleCondition =
  | { kind: "metric"; metric: string; above: number }
  | { kind: "playing" }
  | { kind: "micMuted" }
  | { kind: "appFront"; app: string }
  | { kind: "time"; from: string; to: string }
  | { kind: "homeAssistant"; entity: string; op: "is" | "isNot" | "above" | "below"; value: string };

export interface LookRule {
  when: RuleCondition;
  look: Look;
}

/** One picture or a clock across all 15 keys. */
export type Metric = "cpu" | "ram" | "gpu" | "gpuTemp" | "vram";
/** Game mode is switched off for now; mirrors `GAMES_ENABLED` in src-tauri/src/engine/games.rs. */
export const GAMES_ENABLED = false;

export const METRICS: Metric[] = ["cpu", "ram", "gpu", "gpuTemp", "vram"];

/** One picture, a clock or a live graph across all 15 keys. */
export type PanelContent = { kind: "picture"; image: string } | { kind: "clock" } | { kind: "graph"; metric: Metric };

export interface Binding {
  action: string;
  params: Record<string, unknown>;
  look: Look;
  /** Turning fast counts each detent two or three times. */
  accel?: boolean;
  /** Look while the state is on (muted, recording, live, device on); absent = a red version. */
  lookOn?: Look;
  /** A Stream Deck dial action: a plain turn acts as a turn while pressed, and the other way round. */
  swapTurns?: boolean;
}

/** Actions whose keys show a real on/off state. Mirrors `state_of` in the engine. */
export const hasState = (action: string) =>
  ["core.mic", "core.volume", "core.audioDevice", "core.toggle", "spotify.like", "obs.record", "obs.stream", "obs.mute", "obs.scene", "obs.source", "obs.recordPause", "obs.virtualCam", "obs.replayBuffer", "obs.studioMode", "obs.sceneCollection", "obs.profile", "obs.filter", "streamlabs.record", "streamlabs.stream", "streamlabs.replayBuffer", "streamlabs.studioMode", "streamlabs.mute", "streamlabs.scene", "streamlabs.source", "twitch.chatMode", "twitch.shield", "ha.toggle"].includes(action) || action.includes("/");

/** One mode of a dial or knob (the modes action). */
export interface Mode {
  label: string;
  action: string;
  params: Record<string, unknown>;
}

/** A timer that ran out (`engine::Ringing`). */
export interface Ringing {
  profile: string;
  profileName: string;
  /** `keys.3`, `<page>/keys.3` or `dial`. */
  control: string;
  label: string | null;
  page: string | null;
}

export interface Page {
  id: string;
  name: string;
}

/** A function copied to a control the user has, after an import or "Adapt to my modules" (`presets::Moved`). */
export interface Moved {
  label: string;
  /** Control it is bound to in the profile; that binding stays. */
  from: string;
  /** Controls that do it now (one turnable control, or a "+" and "-" key). */
  to: string[];
}

/** An imported profile with what was copied to fit the user's modules. */
/** An imported profile; `runs`: commands, web requests and scripts in it (asked before it is used). */
export type Imported = Profile & { moved: Moved[]; runs?: string[] };

export interface Profile {
  /** The style new keys of this profile start in (a template's look), set in the full key editor. */
  keyStyle?: Look;
  version: number;
  id: string;
  name: string;
  apps: string[];
  /** Control id -> binding; see `controlId` for page and gesture ids. */
  controls: Record<string, Binding>;
  /** Extra key pages (the main page is not listed). */
  pages?: Page[];
  /** Base edge light color while this profile is active; absent = the base's rainbow. */
  edge?: string;
  /** Effect of the base edge light (one of `LED_EFFECTS`); absent = static. */
  edgeEffect?: string;
  edgeSpeed?: number;
  /** Replaces the separate key faces; keys still act. */
  panel?: PanelContent;
  /** Color for the "profile color" light style; absent = one picked from the name. */
  color?: string;
  /** Shown as a tab in the top bar; absent = shown when the profile has no apps. */
  inBar?: boolean;
  /** The living deck's effects on this profile's keys (`canvas.rs`). */
  effects?: DeckEffects;
  /** The profile's own screensaver; absent = the one all profiles share (`saver.rs`). A preset
   * ("preset:<id>") carries its layers, as the engine does not know the presets. */
  saver?: { effect: string; afterMinutes?: number; layers?: FxLayer[] };
}

/** A profile's living-deck effects; mirrors `Effects` in src-tauri/src/engine/profile.rs. */
export interface DeckEffects {
  /** Across the key screen (one of `CANVAS_EFFECTS`). */
  canvas?: string;
  /** What a press does (one of `PRESS_EFFECTS`). */
  reaction?: string;
  /** What lives on the deck now and then (one of `INHABITANTS`). */
  inhabitant?: string;
  /** The effects' colour, `#rrggbb`; absent = each effect's own. */
  tint?: string;
  /** How strong, 0..100; absent = 60. */
  strength?: number;
  /** The layers in drawing order, each with its own options; when present the fields above are not used. */
  layers?: FxLayer[];
  /** The preset's colours on the lights (the edge, then the knobs and faders) while "Lights in the
   * preset's colours" is on; absent = off. The lights' style and the edge's effect stay the user's. */
  lights?: string[];
  /** Which lights take them: "edge", "controls" (knobs and faders); absent = both. A knob or fader with its
   * own colour keeps it (the more particular setting wins). */
  lightsTo?: ("edge" | "controls")[];
  /** The preset's own scene behind what the dial shows, where it has one; absent = yes. */
  dial?: boolean;
  /** The theme the layers came from (shown as picked). */
  theme?: string;
}

/** The scenes that have one of their own for the dial (`dialscene.rs` SCENES; a test keeps the two the same). */
export const DIAL_SCENES: FxKind[] = ["clockwork", "auroraspruce", "circuit", "firststar", "frostpane", "fuji", "gingerbread", "hearth", "koi", "lavalamp", "matrix", "midnightriver", "nebula", "reef", "spectrum", "summernight", "synthwave", "teardown", "tokyorain"];

/** One layer of the living deck (`profile.rs` `Layer`). Options absent = the layer's own default. */
export interface FxLayer {
  kind: FxKind;
  /** Shown; absent = yes. */
  on?: boolean;
  /** Its colour, `#rrggbb`. */
  tint?: string;
  /** 0..100; absent = 60. */
  strength?: number;
  /** 0..100, 50 = its own pace. */
  speed?: number;
  /** 0..100, 50 = its own amount. */
  density?: number;
  /** -100..100: sideways (negative to the left). */
  wind?: number;
  /** It answers presses (koi gather, snow shakes off); absent = yes. */
  react?: boolean;
  /** It wanders (the lamp); absent = it stays at its angle. */
  moving?: boolean;
  /** The side it keeps to (jack-o'-lanterns, cobwebs); absent = right. */
  side?: "left" | "right";
}

/** The scenes with an upright copy, `<kind>-up` (`canvas::UPRIGHT`): composed for the deck standing
 * upright as well as lying (owner, 2026-10-29: copies, the originals kept). */
export const UPRIGHT = ["goldlight", "mist", "mushrooms", "leaves", "woodland", "fuji", "sakura", "koi", "matrix", "synthwave", "circuit", "nebula", "spectrum"] as const;
/** Mirrors `canvas::KINDS`. */
export type FxKind = BaseKind | `${(typeof UPRIGHT)[number]}-up`;
/** The kind a layer behaves as: an upright copy as its original. */
export const baseKind = (kind: FxKind): BaseKind => (kind.endsWith("-up") && (UPRIGHT as readonly string[]).includes(kind.slice(0, -3)) ? (kind.slice(0, -3) as BaseKind) : (kind as BaseKind));
/** A table of the kinds with the upright copies given their original's entry. */
export const withUpright = <T,>(table: Record<BaseKind, T>): Record<FxKind, T> =>
  ({ ...table, ...Object.fromEntries(UPRIGHT.map((k) => [`${k}-up`, table[k]])) }) as Record<FxKind, T>;
type BaseKind =
  | "fog"
  | "rain"
  | "snow"
  | "fireflies"
  | "embers"
  | "ripple"
  | "burst"
  | "bats"
  | "water"
  | "light"
  | "scene"
  | "finish"
  | "fire"
  | "aurora"
  | "aquarium"
  | "cover"
  | "lava"
  | "glass"
  | "frames"
  | "liquid"
  | "frost"
  | "springs"
  | "heart"
  | "flip"
  | "hop"
  | "holo"
  | "relief"
  | "gold"
  | "chrome"
  | "crystal"
  | "mist"
  | "neonrain"
  | "caustics"
  | "pumpkins"
  | "eyes"
  | "ghost"
  | "spider"
  | "webs"
  | "batburst"
  | "ghostrise"
  | "domino"
  | "chain"
  | "firework"
  | "shockwave"
  | "magnet"
  | "bloom"
  | "haunt"
  | "candle"
  | "carved"
  | "stone"
  | "slime"
  | "spectral"
  | "leaves"
  | "storks"
  | "goldlight"
  | "sakura"
  | "lanterns"
  | "ukiyo"
  | "koi"
  | "mushrooms"
  | "woodland"
  | "fuji"
  | "matrix"
  | "code"
  | "synthwave"
  | "ink"
  | "nebula"
  | "spectrum"
  | "circuit"
  | "orbit"
  | "vinyl"
  | "impasto"
  | "hollowhill"
  | "lanternhollow"
  | "tokyorain"
  | "reef"
  | "hearth"
  | "lavalamp"
  | "summernight"
  | "teardown"
  | "clockwork"
  | "midnightriver"
  | "gingerbread"
  | "christmastree"
  | "frostpane"
  | "auroraspruce"
  | "firststar";
/** Where the key panel's frames spend their time, in ms a frame (`engine::frame_cost`). */
/** A look the user saved from the Deck look view ("Moje"). */
export interface MyLook {
  name: string;
  icon: string;
  base: string;
  effects: DeckEffects;
  skin?: string;
}
export interface FrameCost {
  frames: number;
  layers: { kind: string; ms: number }[];
  layersMs: number;
  keysMs: number;
  encodeMs: number;
  sendMs: number;
}
/** A preset this computer's card can run: none of its layers is in `leftOut` (`api.livingLeftOut`). */
export const canRun = (th: { layers: { kind: string }[] }, leftOut: readonly string[]) => !th.layers.some((l) => leftOut.includes(l.kind));
/** Layers drawn on the graphics card (`canvas::GPU_KINDS`). */
export const GPU_KINDS: FxKind[] = ["water", "light", "scene", "finish", "fire", "aurora", "aquarium", "cover", "lava", "glass", "frames", "liquid", "frost", "springs", "heart", "flip", "hop", "holo", "relief", "gold", "chrome", "crystal", "mist", "neonrain", "caustics", "pumpkins", "eyes", "ghost", "spider", "webs", "batburst", "ghostrise", "domino", "chain", "firework", "shockwave", "magnet", "bloom", "haunt", "candle", "carved", "stone", "slime", "spectral", "leaves", "storks", "goldlight", "sakura", "lanterns", "ukiyo", "koi", "mushrooms", "woodland", "fuji", "matrix", "code", "synthwave", "ink", "nebula", "spectrum", "circuit", "orbit", "vinyl", "impasto", "hollowhill", "lanternhollow", "tokyorain", "reef", "hearth", "lavalamp", "summernight", "teardown", "clockwork", "midnightriver", "gingerbread", "christmastree", "frostpane", "auroraspruce", "firststar"];
/**
 * The layer kinds by what they do, as the panel offers them; "blocks" are built on the keys being
 * windows onto one screen (owner, 2026-10-26).
 */
export const FX_GROUPS: { group: "canvas" | "reaction" | "page" | "inhabitant" | "scene" | "blocks" | "light" | "finish"; kinds: FxKind[] }[] = [
  { group: "canvas", kinds: ["fog", "mist", "rain", "neonrain", "snow", "fireflies", "embers", "fire", "leaves", "sakura"] },
  { group: "reaction", kinds: ["ripple", "water", "burst", "springs", "heart", "domino", "chain", "firework", "shockwave", "magnet", "bloom", "batburst", "ghostrise"] },
  { group: "page", kinds: ["flip"] },
  { group: "inhabitant", kinds: ["bats", "hop", "eyes", "ghost", "spider", "storks"] },
  { group: "scene", kinds: ["scene", "aurora", "aquarium", "cover", "lava", "caustics", "haunt", "goldlight", "woodland", "fuji", "ukiyo", "lanterns", "koi", "matrix", "code", "synthwave", "ink", "nebula", "spectrum", "circuit", "orbit", "vinyl", "impasto", "hollowhill", "lanternhollow", "tokyorain", "reef", "hearth", "lavalamp", "summernight", "teardown", "clockwork", "midnightriver", "gingerbread", "christmastree", "frostpane", "auroraspruce", "firststar"] },
  { group: "blocks", kinds: ["glass", "frames", "liquid", "frost", "pumpkins", "webs", "carved", "stone", "slime", "mushrooms"] },
  { group: "light", kinds: ["light", "holo", "relief", "gold", "chrome", "crystal", "candle", "spectral"] },
  { group: "finish", kinds: ["finish"] },
];
/**
 * Kinds being made anew (owner, 2026-10-26): the panel shows their tile only to a profile that has them on, so it can be switched off.
 */
export const FX_RETIRED: FxKind[] = ["fog"];
/**
 * Kinds built but not yet offered (shown, like the retired ones, only to a profile that has them
 * on). The new fog waited here for the owner's verdict on its film; his "2 a" (2026-10-26) let it in.
 */
export const FX_PENDING: FxKind[] = ["storks"];
/** The options each kind listens to (`canvas.rs`). */
export const FX_OPTIONS: Record<FxKind, ("strength" | "speed" | "density" | "wind" | "tint" | "react" | "moving" | "side")[]> = withUpright({
  fog: ["strength", "speed", "density", "wind", "tint"],
  rain: ["strength", "speed", "density", "wind"],
  snow: ["strength", "speed", "density", "wind"],
  fireflies: ["strength", "speed", "density", "tint"],
  embers: ["strength", "speed", "density", "wind", "tint"],
  ripple: ["strength", "speed", "tint"],
  burst: ["strength", "density", "tint"],
  bats: ["speed", "density", "tint"],
  water: ["strength", "speed", "tint"],
  light: ["strength", "wind", "moving", "speed", "tint"],
  scene: ["strength", "speed", "density", "tint"],
  finish: ["strength", "density", "tint"],
  fire: ["strength", "speed", "density", "wind", "tint"],
  aurora: ["strength", "speed", "tint"],
  aquarium: ["strength", "speed", "tint"],
  cover: ["strength", "speed"],
  lava: ["strength", "speed", "tint"],
  glass: ["strength"],
  frames: ["strength", "speed", "tint"],
  liquid: ["strength", "density", "tint"],
  frost: ["strength", "density"],
  springs: ["strength"],
  heart: ["strength", "tint"],
  flip: ["strength", "speed"],
  hop: ["strength", "speed", "tint"],
  holo: ["strength", "speed"],
  relief: ["strength"],
  gold: ["strength"],
  chrome: ["strength"],
  crystal: ["strength"],
  mist: ["strength", "speed", "density", "wind", "tint"],
  neonrain: ["strength", "speed", "density", "wind", "tint"],
  caustics: ["strength", "speed", "tint"],
  pumpkins: ["strength", "side", "react"],
  eyes: ["strength", "speed", "react"],
  ghost: ["strength", "speed"],
  spider: ["strength", "speed", "react"],
  webs: ["strength", "side"],
  batburst: ["strength"],
  ghostrise: ["strength"],
  domino: ["strength"],
  chain: ["strength", "tint"],
  firework: ["strength", "tint"],
  shockwave: ["strength", "tint"],
  magnet: ["strength"],
  bloom: ["strength"],
  haunt: ["strength"],
  candle: ["strength"],
  carved: ["strength"],
  stone: ["strength"],
  slime: ["strength"],
  spectral: ["strength"],
  leaves: ["strength", "speed", "density", "wind", "react"],
  storks: ["strength", "speed", "density"],
  goldlight: ["strength", "speed"],
  sakura: ["strength", "speed", "density", "wind", "tint", "react"],
  lanterns: ["strength", "speed", "wind"],
  ukiyo: ["strength", "speed"],
  koi: ["strength", "speed", "react"],
  mushrooms: ["strength", "react"],
  woodland: ["strength", "speed"],
  fuji: ["strength", "speed"],
  matrix: ["strength", "speed", "react"],
  code: ["strength", "speed", "react"],
  synthwave: ["strength", "speed", "react"],
  ink: ["strength", "speed", "react"],
  nebula: ["strength", "speed", "react"],
  spectrum: ["strength", "speed", "react"],
  circuit: ["strength", "speed", "react"],
  orbit: ["strength", "speed", "react"],
  vinyl: ["strength", "speed", "react"],
  impasto: ["strength", "speed", "react"],
  hollowhill: [],
  lanternhollow: [],
  tokyorain: [],
  reef: [],
  hearth: [],
  lavalamp: [],
  summernight: [],
  teardown: [],
  clockwork: [],
  midnightriver: [],
  gingerbread: [],
  christmastree: [],
  frostpane: [],
  auroraspruce: [],
  firststar: [],
});
/** Each kind's own colour (`canvas.rs` `default_tint`). */
export const FX_TINT: Record<FxKind, string> = withUpright({
  fog: "#7a4fc0",
  rain: "#8fd8ff",
  snow: "#8fd8ff",
  fireflies: "#c8f060",
  embers: "#ff7a1a",
  ripple: "#8fd8ff",
  burst: "#ff7a1a",
  bats: "#8fd8ff",
  water: "#8fd8ff",
  light: "#fff1d6",
  scene: "#3a4a8a",
  finish: "#ffb070",
  fire: "#ff7a1a",
  aurora: "#9a60ff",
  aquarium: "#2a8fb0",
  cover: "#ffffff",
  lava: "#ff5030",
  glass: "#ffffff",
  frames: "#ffe2b0",
  liquid: "#38b6ff",
  frost: "#ffffff",
  springs: "#ffffff",
  heart: "#ff4f8b",
  flip: "#ffffff",
  hop: "#ffd36b",
  holo: "#ffffff",
  relief: "#ffffff",
  gold: "#ffffff",
  chrome: "#ffffff",
  crystal: "#ffffff",
  mist: "#9fb4ff",
  neonrain: "#ff3cac",
  caustics: "#7fe8ff",
  pumpkins: "#ff8a1a",
  eyes: "#d8ff40",
  ghost: "#bcd8ff",
  spider: "#e0e0ee",
  webs: "#e0e0ee",
  batburst: "#7a4fc0",
  ghostrise: "#bcd8ff",
  domino: "#ffffff",
  chain: "#b48cff",
  firework: "#ffffff",
  shockwave: "#ffffff",
  magnet: "#ffffff",
  bloom: "#ffffff",
  haunt: "#ffffff",
  candle: "#ff8a2a",
  carved: "#ff8a2a",
  stone: "#ffffff",
  slime: "#6cff8a",
  spectral: "#6cff8a",
  leaves: "#ffb43c",
  storks: "#ffffff",
  goldlight: "#ffb43c",
  sakura: "#ffb7cf",
  lanterns: "#ff6a3a",
  ukiyo: "#f4ecd2",
  koi: "#ff7a2a",
  mushrooms: "#c87a3a",
  woodland: "#ffd27a",
  fuji: "#ff5a3a",
  matrix: "#3cff7a",
  code: "#7fb4ff",
  synthwave: "#ff3cd2",
  ink: "#4a7aff",
  nebula: "#8f7aff",
  spectrum: "#3cff9a",
  circuit: "#3ce8ff",
  orbit: "#6aa8ff",
  vinyl: "#ff4a6a",
  impasto: "#f2c440",
  hollowhill: "#ff8a2a",
  lanternhollow: "#ffa03a",
  tokyorain: "#ff3c9a",
  reef: "#2aa8e0",
  hearth: "#ff8a1e",
  lavalamp: "#ff5a2a",
  summernight: "#d8e860",
  teardown: "#f2b25c",
  clockwork: "#e6b45a",
  midnightriver: "#ffcf6b",
  gingerbread: "#ffb26b",
  christmastree: "#ffb85a",
  frostpane: "#a8d8ff",
  auroraspruce: "#5fe8a8",
  firststar: "#ffcf6a",
});
/**
 * Themes: one click puts their layers on the deck with their palette (owner, 2026-10-26); the key styles stay. The layers show as switched-on tiles and stay adjustable.
 */
export const THEMES: { id: string; layers: FxLayer[] }[] = [
  // Halloween for 0.2.0, each one scene made by the skill's agents (owner, 2026-10-29: of Halloween,
  // R2 X2a and R4 C+ stay; 2026-10-30 "2 a": the three below hidden)
  {
    id: "halloween-hill",
    layers: [{ kind: "hollowhill" }],
  },
  {
    id: "halloween-hollow",
    layers: [{ kind: "lanternhollow" }],
  },
  // A: a haunted landscape through the fifteen windows, the moon, bats, fog, pumpkins below
  {
    id: "halloween-night",
    layers: [
      { kind: "scene", tint: "#6a3aa0", density: 45 },
      { kind: "haunt" },
      { kind: "mist", tint: "#9a7ae0", strength: 50, density: 30, wind: 15 },
      { kind: "pumpkins" },
      { kind: "bats" },
      { kind: "ghost" },
      { kind: "burst" },
    ],
  },
  // B: every key a lantern: candle light from below, carved glowing edges, pumpkins, a big web
  {
    id: "halloween-lanterns",
    layers: [
      { kind: "scene", tint: "#2a1640", density: 25 },
      { kind: "pumpkins" },
      { kind: "webs" },
      { kind: "candle" },
      { kind: "carved" },
      { kind: "spider" },
      { kind: "batburst" },
    ],
  },
  // C: every key spooky: stone frames, oozing slime, spectral icons, eyes, ghosts out of the keys
  {
    id: "halloween-spooky",
    layers: [
      { kind: "mist", tint: "#5fd27a", strength: 45, density: 30, wind: -10 },
      { kind: "eyes" },
      { kind: "webs" },
      { kind: "spectral" },
      { kind: "stone" },
      { kind: "slime" },
      { kind: "ghostrise" },
    ],
  },
  // Poland A: golden autumn: low golden light over a line of autumn trees, leaves tumbling down,
  // settling on the icons, a press blowing them away (owner, 2026-10-26)
  {
    id: "poland-autumn",
    layers: [
      { kind: "goldlight" },
      { kind: "mist", tint: "#f2c98a", strength: 20, density: 20, wind: 10 },
      { kind: "mushrooms" },
      { kind: "leaves" },
    ],
  },
  // Poland B: a mushroom hunt inside an old forest in the morning: trunks through all three rows,
  // shafts of sun, ground fog, ferns, mushrooms on the floor, a few leaves (session 35)
  {
    id: "poland-hunt",
    layers: [{ kind: "woodland" }, { kind: "mushrooms" }, { kind: "leaves", density: 20 }],
  },
  // Japan A after the owner's reference picture (2026-10-26, the Japanese mood): a day with
  // Fuji, the red sun, cherry branches, a torii in the lake, petals falling
  {
    id: "japan-sakura",
    layers: [{ kind: "fuji" }, { kind: "sakura", density: 30 }],
  },
  // Japan B: a koi pond: koi under the icons gathering at a pressed key, petals drifting over it
  {
    id: "japan-koi",
    layers: [{ kind: "koi" }, { kind: "sakura", density: 35 }],
  },
  // Tokyo Rain: a night street of neon boards seen through wet glass, a press lights a sign over the key
  // (owner, 2026-10-30: from its trial slot into 0.2.0)
  {
    id: "japan-tokyo-rain",
    layers: [{ kind: "tokyorain" }],
  },
  // Aquarium: a reef in the late light, once a screensaver, a preset with a press since the owner's word of 2026-12-23
  {
    id: "calm-aquarium",
    layers: [{ kind: "reef" }],
  },
  // Fireplace: a stone hearth with a kettle and a cat, once a screensaver, a preset with a press since the owner's word of 2026-12-23
  {
    id: "calm-fireplace",
    layers: [{ kind: "hearth" }],
  },
  // the show-piece (owner, 2026-12-17): the watch runs by itself at the windows' edges, the dial gets its balance
  {
    id: "clockwork",
    layers: [{ kind: "clockwork" }],
  },
  // Lava Lamp: the inside of the lamp from very near, once a screensaver, a preset with a press since the owner's word of 2026-12-23
  {
    id: "calm-lava-lamp",
    layers: [{ kind: "lavalamp" }],
  },
  // Summer Night: a meadow after dusk with fireflies, once a screensaver, a preset with a press since the owner's word of 2026-12-23
  {
    id: "calm-summer-night",
    layers: [{ kind: "summernight" }],
  },
  // Teardown (owner, 2026-12-24): the deck with its lid off, twelve large parts drawn by code alone
  {
    id: "teardown",
    layers: [{ kind: "teardown" }],
  },
  // Midnight over the River, New Year's Eve: a first version and a fresh maker's second pass; a written show of 48 s, the town turns its windows out for the great willow (session 51, 2026-12-15)
  {
    id: "newyear-midnight",
    layers: [{ kind: "midnightriver" }],
  },
  // Gingerbread Village, Christmas: a first version and a fresh maker's second pass; skaters, a snowman, a cookie moon somebody eats (session 51, 2026-12-15)
  {
    id: "christmas-gingerbread",
    layers: [{ kind: "gingerbread" }],
  },
  // First Star Window, Christmas: Christmas Eve through a 15-pane cottage window, a lit tree, the first
  // star over a church; a press lets gold and red tinsel out of its pane (owner, 2026-11-27: picked blind, released before its season)
  {
    id: "christmas-first-star",
    // the snow layer settles on the icons and a press knocks it off (owner, 2026-11-27: more interaction)
    layers: [{ kind: "firststar" }, { kind: "snow" }],
  },
  // The Tree in the Room, Christmas: a context-free maker's close-up, pulled back over two passes on the owner's words (owner, 2026-11-28)
  {
    id: "christmas-tree",
    layers: [{ kind: "christmastree" }],
  },
  // Aurora over the Spruces, winter: a context-free maker's scene after one judge+improve pass, picked blind (owner, 2026-11-28)
  {
    id: "winter-aurora",
    layers: [{ kind: "auroraspruce" }],
  },
  // Frost Pane, winter: made by Gemini 4 Neon in the open round, its first version picked blind over its second (owner, 2026-11-28)
  {
    id: "winter-frost-pane",
    layers: [{ kind: "frostpane" }],
  },
  // for developers, gamers, creators, sim players and musicians (owner's "1 a", 2026-10-26), each
  // pair side by side
  {
    id: "matrix-rain",
    layers: [{ kind: "matrix" }],
  },
  {
    id: "dev-editor",
    layers: [{ kind: "code" }],
  },
  {
    id: "neon-synthwave",
    layers: [{ kind: "synthwave" }],
  },
  {
    id: "neon-circuit",
    layers: [{ kind: "circuit" }],
  },
  {
    id: "studio-ink",
    layers: [{ kind: "ink" }],
  },
  {
    id: "studio-impasto",
    layers: [{ kind: "impasto" }],
  },
  {
    id: "space-nebula",
    layers: [{ kind: "nebula" }],
  },
  {
    id: "space-orbit",
    layers: [{ kind: "orbit" }],
  },
  {
    id: "music-spectrum",
    layers: [{ kind: "spectrum" }],
  },
  {
    id: "music-vinyl",
    layers: [{ kind: "vinyl" }],
  },
];
/** The presets kept (owner, 2026-10-29) each get an upright copy, `<id>-up`: the same layers, the scenes with an upright copy
 * swapped for it; the originals stay as they are. */
const UPRIGHT_THEMES = ["poland-autumn", "poland-hunt", "japan-sakura", "japan-koi", "matrix-rain", "neon-synthwave", "neon-circuit", "space-nebula", "music-spectrum"];
/** The upright copies whose scene draws its own falling things (Fuji's petals off its branches, the
 * mushroom hunt's leaves off its canopy; the koi pond has none, owner 2026-10-29): that layer is left
 * out of the copy. Fuji's new scene (2026-12-16) throws a press's petals itself, anywhere on the deck. */
const OWN_FALL: Record<string, FxKind> = { "japan-koi": "sakura", "japan-sakura": "sakura" };
for (const id of UPRIGHT_THEMES) {
  // right after its original, so the two stand side by side
  const at = THEMES.findIndex((x) => x.id === id);
  if (at >= 0) {
    const layers = THEMES[at].layers.filter((l) => l.kind !== OWN_FALL[id]);
    THEMES.splice(at + 1, 0, { id: `${id}-up`, layers: layers.map((l) => ((UPRIGHT as readonly string[]).includes(l.kind) ? { ...l, kind: `${l.kind}-up` as FxKind } : l)) });
  }
}
/** The upright copies drawn anew as one picture for both turns (`canvas.rs` `REDRAWN`): they replace their
 * originals in the list and carry the original's name, without "(upright)" (owner, 2026-10-30, "2/ b"). */
export const REDRAWN_THEMES = ["poland-hunt", "japan-sakura", "japan-koi"];
/** A name without its group ("Japan: koi pond" -> "Koi pond"; owner, 2026-10-30, "1. a": the names were too
 * long; Elgato's screensavers have short names of their own). */
const bare = (name: string) => {
  const s = name.replace(/^[^:：]+[:：]\s*/, "");
  return s.charAt(0).toUpperCase() + s.slice(1);
};
/** A preset's name: an upright copy is its original's, with "(upright)" unless it was drawn anew. */
export const themeTitle = (id: string): string => {
  const base = id.endsWith("-up") && UPRIGHT_THEMES.includes(id.slice(0, -3)) ? id.slice(0, -3) : null;
  if (!base) return bare(t(`effects.theme.${id}` as Key));
  const name = bare(t(`effects.theme.${base}` as Key));
  return REDRAWN_THEMES.includes(base) ? name : t("effects.upright", { name });
};
/** The kinds named by `effects.kind.<kind>` (the ones added in session 33). */
const NAMED_KINDS: FxKind[] = ["fire", "aurora", "aquarium", "cover", "lava", "glass", "frames", "liquid", "frost", "springs", "heart", "flip", "hop", "holo", "relief", "gold", "chrome", "crystal", "mist", "neonrain", "caustics", "pumpkins", "eyes", "ghost", "spider", "webs", "batburst", "ghostrise", "domino", "chain", "firework", "shockwave", "magnet", "bloom", "haunt", "candle", "carved", "stone", "slime", "spectral", "leaves", "storks", "goldlight", "sakura", "lanterns", "ukiyo", "koi", "mushrooms", "woodland", "fuji", "matrix", "code", "synthwave", "ink", "nebula", "spectrum", "circuit", "orbit", "vinyl", "impasto", "hollowhill", "lanternhollow", "tokyorain", "reef", "hearth", "lavalamp", "summernight", "teardown", "clockwork", "midnightriver", "gingerbread", "christmastree", "frostpane", "auroraspruce", "firststar"];
export const fxGroup = (kind: FxKind) => FX_GROUPS.find((g) => g.kinds.includes(baseKind(kind)))?.group ?? "canvas";

/** A layer kind's name as the window shows it. */
export const fxName = (kind: FxKind): string =>
  baseKind(kind) !== kind ? t("effects.upright", { name: fxName(baseKind(kind)) }) :
  NAMED_KINDS.includes(kind) ? t(`effects.kind.${kind}` as Key) :
  t((kind === "ripple" || kind === "water" ? `effects.reaction.${kind}` : kind === "burst" ? "effects.reaction.embers" : kind === "bats" ? "effects.inhabitant.bats" : kind === "light" || kind === "scene" || kind === "finish" ? `effects.${kind}.${kind}` : `effects.canvas.${kind}`) as Key);

/** A profile's layers: its own list, or the three fixed places of before as layers. */
export function layersOf(fx?: DeckEffects | null): FxLayer[] {
  if (!fx) return [];
  if (fx.layers?.length) return fx.layers;
  const common = { tint: fx.tint, strength: fx.strength };
  const out: FxLayer[] = [];
  // the water first, as the engine drew it: the other layers lie on the bent picture
  if (fx.reaction === "ripple") out.push({ kind: "ripple", ...common });
  if (fx.canvas && (FX_GROUPS[0].kinds as string[]).includes(fx.canvas)) out.push({ kind: fx.canvas as FxKind, ...common });
  if (fx.inhabitant === "bats") out.push({ kind: "bats", ...common });
  if (fx.reaction === "embers") out.push({ kind: "burst", ...common });
  return out;
}

/** Mirror `canvas::CANVASES`, `REACTIONS` and `INHABITANTS` in src-tauri/src/engine/canvas.rs. */
export const CANVAS_EFFECTS = ["fog", "rain", "snow", "fireflies", "embers"] as const;
export const PRESS_EFFECTS = ["ripple", "embers"] as const;
export const INHABITANTS = ["bats"] as const;
/** Canvas effects that flash now and then (the window warns of them): rain's lightning. */
export const FLASHING_EFFECTS = ["rain", "chain"];

/** Mirrors `render::SKINS`; each with the motion it was made with (`render.rs` `key_motion`). */
export const SKINS = ["film", "glitch", "neon", "glass", "pumpkin"] as const;
export type Skin = (typeof SKINS)[number];
export const SKIN_MOTION: Record<Skin, Look["motion"]> = { film: "film", glitch: "glitch", neon: "flicker", glass: "shine", pumpkin: undefined };
/** Key motions that flicker or flash (the window warns of them). */
export const FLASHING_MOTIONS = ["glitch", "flicker"];

/** One reaction of the lights. */
export interface Reaction {
  on: boolean;
  color: string;
}

/** The deck's lights: one style, one brightness, reactions (Settings > Lights). */
export interface LightSettings {
  style: string;
  color: string;
  brightness: number;
  react: { mic: Reaction; live: Reaction; agents: Reaction; timer: Reaction; call: Reaction; levels: boolean };
  /** The rainbow is drawn by HubDeck (the window shows exactly what the deck does), not by each module. */
  hubRainbow?: boolean;
  /** Lights to the music: how dark between beats and from how loud a part they light up, 0..100. */
  musicDim?: number;
  musicFrom?: number;
  /** "predict" (the default) or "react" (the first way, to compare). */
  musicMode?: string;
  /** How early a predicted beat flashes, ms; snares flash whiter. */
  musicLead?: number;
  musicWhite?: boolean;
  /** Knobs and faders flash with the edge too. */
  musicKnobs?: boolean;
  musicFaders?: boolean;
}

/** One step of a multi-action. */
export interface Step {
  action: string;
  params: Record<string, unknown>;
  /** Milliseconds to wait before this step. */
  delay: number;
  /** Run only when this holds; "" = always. Mirrors `condition_holds` in the engine. */
  when?: string;
}

export type KeyStyle = "flat" | "gradient" | "glass" | "outline";
export const KEY_STYLES: KeyStyle[] = ["flat", "gradient", "glass", "outline"];

/** Background and text color pairs offered in the look editor. */
export const BACKGROUNDS: [bg: string, fg: string][] = [
  ["#1f1d26", "#f0eef6"],
  ["#2b2733", "#f0eef6"],
  ["#1d2b3a", "#e6f0ff"],
  ["#1f3326", "#e6ffef"],
  ["#3a1f22", "#ffe6e8"],
  ["#33301f", "#fff6d6"],
  ["#2a1f33", "#f3e6ff"],
  ["#7c5cff", "#ffffff"],
  ["#2f6fed", "#ffffff"],
  ["#16a36a", "#ffffff"],
  ["#e5484d", "#ffffff"],
  ["#f5a524", "#1a1406"],
  ["#f0eef6", "#17171c"],
  ["#000000", "#ffffff"],
];

/** Hardware LED effects; mirrors `leds::EFFECTS` in src-tauri/src/engine/leds.rs. */
export const LED_EFFECTS = ["static", "breathing", "strobe", "blink", "cycling", "random", "wave", "water", "rainbow", "music"] as const;

export const STEP_CONDITIONS = ["", "micMuted", "micOn", "soundMuted", "soundOn", "obsRecording", "obsNotRecording", "obsStreaming", "obsNotStreaming"] as const;

export interface ProfileSummary {
  id: string;
  name: string;
  apps: string[];
  /** Shown as a tab in the top bar (absent in old states: profiles without apps are). */
  inBar?: boolean;
  /** A draft of the deck assistant: not in the bar, not switched to, until picked. */
  draft?: boolean;
  /** Made at once for an installed app ("Ready for your apps"). */
  ready?: boolean;
  /** Switches in when its app comes to the front (off for a ready profile until switched on). */
  switchIn?: boolean;
  /** The colours of its first page's 15 keys, null where a key is empty. */
  keys?: (string | null)[];
  /** The hub it is for, one after the first (`EngineState.hubs`). */
  hub?: string;
}

/** One of several hubs: what `EngineState` says of the first one, for each. */
export interface HubState {
  id: string;
  /** The user's name for it; null = "Hub 2", by its place in the list. */
  name: string | null;
  active: string | null;
  fallback: string | null;
  home: string | null;
  autoApp: string | null;
  page: string | null;
  /** It shows the first hub's profile. */
  same: boolean;
  /** The parts of its look that are its own: `lights`, `motion`, `saver`, `text`. */
  own: string[];
  /** Pictures a second its scene is held to while all of them are too much for this computer; 0: it stands. */
  slowed?: number;
}

/** What the deck assistant's scan found and the text its first message sends. */
export interface AssistantScan {
  used: [string, number, number][];
  /** Since when the time in front is counted (local, `2026-10-12 16:30`). */
  since: string;
  /** Installed apps HubDeck has a shortcut pack or a preset for. */
  known: string[];
  modules: string[];
  /** Owned but not attached now (the assistant builds for `modules`). */
  detached: string[];
  profiles: string[];
  /** What goes with the first message: the apps used most, the deck, the taste notes. */
  text: string;
  /** The same without the app list ("Send without the app list"). */
  deckText: string;
}

/** What the deck assistant runs on (read on this computer, nothing sent). */
export interface AssistantInfo {
  cli: string | null;
  version: string | null;
  loggedIn: boolean;
  authMethod: string | null;
  plan: string | null;
  email: string | null;
  model: string | null;
  session: string | null;
  /** Tokens in the conversation's context and the model's window (0 before the first answer). */
  contextUsed: number;
  contextWindow: number;
  folder: string;
  command: string;
  rules: string;
  /** Picked in HubDeck; null = Claude Code's default. */
  chosenModel: string | null;
  chosenEffort: string | null;
  /** Claude Code's own defaults from its settings. */
  defaultModel: string | null;
  defaultEffort: string | null;
  /** More power: Claude Code's own tools, each command and web fetch asked in the window. */
  power: boolean;
}

/** What a running answer of the deck assistant reports. */
/** An idea the assistant proposes, shown as a card to pick. */
export interface Idea {
  title: string;
  app: string;
  pitch: string;
  extras: string[];
  /** A few sample keys to draw on the card. */
  keys: { label: string; icon: string }[];
  /** The whole deck sketched; HubDeck makes a draft of it. */
  deck?: unknown;
}

export type AssistantEvent =
  | { kind: "context"; used: number; window: number }
  | { kind: "model"; model: string }
  | { kind: "text"; text: string; choices: string[]; ideas: Idea[] }
  /** A piece of the message being written; the `text` event replaces it. */
  | { kind: "delta"; text: string }
  /** An idea (propose_idea, or a quick sketch HubDeck made itself) with its draft. */
  | { kind: "idea"; idea: Idea; draft: string | null; dropped: string[] }
  /** It changes the deck (`change_deck`): ways to put on trial; `target` null: a new deck. `scene`: worn first, "none" takes it off. */
  | { kind: "change"; target: string | null; ways: { name: string; profile: Profile; scene: string | null }[] }
  /** Answers as buttons; with `multiple` the user ticks several (or all) and sends them together. */
  | { kind: "choices"; choices: string[]; multiple: boolean }
  | { kind: "remembered"; text: string }
  /** More power: Claude Code wants to run a command, fetch a page...; the user answers. */
  | { kind: "permission"; id: number; tool: string; detail: string }
  | { kind: "tool"; name: string }
  | { kind: "done" }
  | { kind: "error"; message: string };

/** A suggestion HubDeck made on its own (an app without a deck, a new kind of module). */
export interface Nudge {
  subject: string;
  kind: "app" | "module" | "unused";
  /** The app's program, the module kind, or the control (`knobs.2`). */
  exe: string;
  name: string;
  hours: number;
  /** `unused`: the deck's name and the day it was kept. */
  deck?: string;
  since?: string;
}

/** An app of the user's that HubDeck listens to. */
export interface AppSource {
  id: string;
  name: string;
  exe?: string;
  status: string;
  events?: string;
  actions?: { id: string; label: string; icon?: string; method?: string; url?: string; link?: string }[];
}
export interface AppItem {
  id: string;
  label?: string;
  state?: string;
  text?: string;
  value?: number;
}
export interface AppsState {
  apps: AppSource[];
  /** By name, like `launcher.1`. */
  states: Record<string, AppItem>;
}

/** What the assistant remembers about the user's taste (`taste.json`, on this computer). */
export interface Taste {
  notes: { text: string; by: "assistant" | "user"; at: string }[];
  history: { title: string; app: string; outcome: "kept" | "thrown"; at: string }[];
}

/** An app to link to a profile: open now or seen in front recently, with its icon. */
export interface AppInfo {
  exe: string;
  path: string;
  title: string;
  lastSeen: number;
  running: boolean;
  /** Sends sound out now (macOS). */
  playing?: boolean;
  /** Small PNG data URI. */
  icon?: string;
  /** The program's own name ("Google Chrome"), when it has one. */
  name?: string;
}

/** A change on trial: its name, which way of how many, the profile it changes (null: a new one). */
export interface ChangeShown {
  name: string;
  at: number;
  of: number;
  target: string | null;
}

/** A change that was kept: what was before it can come back. */
export interface ChangeLine {
  id: string;
  name: string;
  /** Seconds since 1970. */
  at: number;
  profile: string;
}

export interface EngineState {
  profiles: ProfileSummary[];
  active: string | null;
  /** The home profile at start. */
  fallback: string | null;
  /** The profile the user picked by hand; app profiles give back to it. */
  home: string | null;
  /** The app whose own profile took over, e.g. `Photoshop.exe`; null while the home profile shows. */
  autoApp: string | null;
  /** "Keep this profile": no automatic switching. */
  pinned: boolean;
  autoSwitch: boolean;
  /** Profiles that made themselves and the user has not looked at yet (ids). */
  autoMade?: string[];
  /** Apps that connected themselves and the user has not looked at yet (their names). */
  appsJoined?: string[];
  /** Profiles make themselves for apps with a preset and for games. */
  autoProfiles?: boolean;
  /** The draft shown on the deck for a try. */
  trying?: string | null;
  /** The change on trial (`changes.rs`): Keep, Another way or Undo. */
  change?: ChangeShown | null;
  /** A draft that was on the deck for a try when HubDeck stopped: the window offers it back. */
  interruptedTry?: string | null;
  /** Comparing drafts on the deck: [which one, of how many]. */
  comparing?: [number, number] | null;
  /** Timers that ran out, wherever they are (another page or profile); the window can stop them. */
  ringing?: Ringing[];
  /** A call is on and the deck stays on its profile. */
  inCall?: boolean;
  /** During a call the deck shows the call app's profile. */
  callSwitch?: boolean;
  /** Plugins and other programs may run controls and actions (`run`, Settings > Plugins). */
  apiRun?: boolean;
  /** Less movement on the deck and in the window; null = never set (the system's setting is taken). */
  foreground: string;
  /** Key page shown on the deck; null = the main page. */
  page: string | null;
  /** The first-run welcome was dismissed. */
  onboarded: boolean;
  /** The deck is in game mode. */
  playing: boolean;
  /** Every hub, the first one first; missing while there is one. What stands above is the first one's. */
  hubs?: HubState[];
}

/** The state as hub `id` has it: its profile, its page, the profiles that are for it, and what is tried on it. With one hub the
 * very same object. */
export function stateOfHub(state: EngineState | null, id: string | undefined): EngineState | null {
  const at = state?.hubs?.findIndex((h) => h.id === id) ?? -1;
  if (!state?.hubs || at < 0) return state;
  const { active, fallback, home, autoApp, page, same } = state.hubs[at];
  const first = at === 0 || same;
  const profiles = state.profiles.filter((p) => (first ? !p.hub : p.hub === id));
  const here = profiles.some((p) => p.id === state.trying);
  const tried = here ? {} : { trying: null, change: null, comparing: null };
  return { ...state, active, fallback, home, autoApp, page, profiles, ...tried };
}

/** The hub the window shows, for what the window reads and changes there (`App` says it before anything below is drawn). */
let shownHub: string | undefined;
export function showHub(id: string | undefined) {
  if (id !== shownHub) lastScreens = null;
  shownHub = id;
}

export interface GameSummary {
  id: string;
  name: string;
  about: string;
  icon: string;
  best: number | null;
}

export type IconMaterial = "enamel" | "glass" | "clay" | "line";

/** Look > Motion: what moves across the deck (`engine/motion.rs`). */
export interface Motion {
  page: boolean;
  kind: "cards" | "wave" | "into";
  /** Percent of the usual speed. */
  speed: number;
  around: boolean;
  song: boolean;
  songSeconds: number;
  songColours: boolean;
  /** What plays in a browser or any other program counts, too. */
  songAny: boolean;
  /** A key held down lends the dial its one thing (`grip.rs`). */
  hold: boolean;
  /** A knob without a job takes the volume of a program that plays (`catch.rs`). */
  catch: boolean;
  /** The key that is mostly pressed next lights up (`next.rs`). */
  next: boolean;
  /** An empty key held down keeps the place one is at (`keep.rs`). */
  keep: boolean;
  /** What takes the dial while it matters (`moments.rs`). */
  moments: Record<"on" | "call" | "shot" | "claude" | "download" | "timer" | "song", boolean>;
}

export type DialStyle = "steel" | "plain";

export interface Screens {
  brightness: number;
  blankAfterMinutes: number;
  blankWhenLocked: boolean;
  /** How app icons show on keys: like an icon with the name, the whole key, the whole key with the name. */
  appIcons?: "icon" | "fill" | "fillLabel";
  /** What HubDeck's own icons are made of. */
  iconMaterial?: IconMaterial;
  /** The dial's face for a level and for one of several. */
  dialFace?: DialStyle;
  /** The font for text on the deck, a family on this computer ("" = HubDeck's own). */
  deckFont?: string;
  /** Dates and hours the deck writes by itself; "" = as this computer. */
  dateOrder?: "" | "dmy" | "mdy";
  clockHours?: "" | "24" | "12";
  /** The screensaver all profiles share ("" = none) and after how many idle minutes it starts. */
  saver?: string;
  saverAfterMinutes?: number;
  /** A preset's layers when `saver` is one ("preset:<id>"). */
  saverLayers?: FxLayer[];
  /** The dial and the lights while it runs. */
  saverDial?: "clock" | "same" | "off";
  saverLights?: "scene" | "same" | "off";
}

/** A screensaver that is a preset (owner, 2026-10-30): "preset" follows
 * the profile's own look from Deck look, "preset:<id>" is that preset; drawn without answering presses (the
 * first touch only wakes the deck). */
export const SAVER_FROM_LOOK = "preset";
/** The user's own picture or GIF across the keys: `picture:<name>` (a name `importImage` gave). */
export const saverPicture = (effect: string) => (effect.startsWith("picture:") ? effect.slice(8) : null);
/** Screensavers that became the preset of the same subject (owner, 2026-12-22): the engine draws a saved one as that, the window shows it so. */
const SAVER_NOW: Record<string, string> = { aurora: "preset:winter-aurora", neon: "preset:japan-tokyo-rain", snowfall: "preset:winter-frost-pane", haunted: "preset:halloween-hill", aquarium: "preset:calm-aquarium", lava: "preset:calm-lava-lamp", fire: "preset:calm-fireplace", fireflies: "preset:calm-summer-night" };
export const saverPreset = (effect: string) => (effect.startsWith("preset:") ? effect.slice(7) : null);
/** HubDeck's Discord server, through the project site's one address (`site/discord/`). */
export const DISCORD = "https://przemotar.github.io/hubdeck/discord";

/** A season, by month and day, both ends in; it may run over the new year. */
export type Season = { from: [number, number]; to: [number, number] };
/** The seasons of seasonal presets and screensavers (owner, 2026-11-27: out of its season one is not
 * switched off but folded into "Out of season" below the rest, still there to pick). */
export const SEASONS: Record<"autumn" | "halloween" | "christmas" | "winter" | "newYear", Season> = {
  // the autumn presets fold in December (owner, 2026-11-28)
  autumn: { from: [9, 1], to: [11, 30] },
  halloween: { from: [10, 1], to: [11, 5] },
  christmas: { from: [12, 1], to: [1, 6] },
  winter: { from: [12, 1], to: [2, 29] },
  newYear: { from: [12, 27], to: [1, 2] },
};
export type SeasonId = keyof typeof SEASONS;
/** Which season a preset or a screensaver scene belongs to, by its id without "-up". */
const SEASON_OF: Record<string, SeasonId> = {
  "halloween-hill": "halloween",
  "halloween-hollow": "halloween",
  "halloween-night": "halloween",
  "halloween-lanterns": "halloween",
  "halloween-spooky": "halloween",
  haunted: "halloween",
  snowfall: "winter",
  "newyear-midnight": "newYear",
  "christmas-gingerbread": "christmas",
  "christmas-tree": "christmas",
  "poland-autumn": "autumn",
  "poland-hunt": "autumn",
  "winter-frost-pane": "winter",
  "winter-aurora": "winter",
  "christmas-first-star": "christmas",
};
export const seasonOf = (id: string): SeasonId | undefined => SEASON_OF[id.replace(/-up$/, "")];
/** A season's mark on a preset tile (owner, 2026-11-28, "b": seasonal presets first, each with a small
 * mark of its season in the tile's corner). */
export const SEASON_ICON: Record<SeasonId, string> = { autumn: "leaf", halloween: "ghost", christmas: "star", winter: "snowflake", newYear: "sparkles" };
/** The list with the presets in their season first, the rest in their order (a stable sort). */
export function inSeasonFirst<T extends { id: string }>(list: T[], date = new Date()): T[] {
  const first = (id: string) => (seasonOf(id) && !outOfSeason(id, date) ? 0 : 1);
  return list.map((x, i) => [x, i] as const).sort((a, b) => first(a[0].id) - first(b[0].id) || a[1] - b[1]).map(([x]) => x);
}
export function inSeason(s: Season, date: Date): boolean {
  const day = (m: number, d: number) => m * 100 + d;
  const today = day(date.getMonth() + 1, date.getDate());
  const from = day(...s.from);
  const to = day(...s.to);
  return from <= to ? today >= from && today <= to : today >= from || today <= to;
}
/** A seasonal preset or scene whose season is not on now. */
export const outOfSeason = (id: string, date = new Date()): boolean => {
  const s = seasonOf(id);
  return !!s && !inSeason(SEASONS[s], date);
};
/** A season's dates in the window's language: "Oct 1 – Nov 5" in English, day first in Polish. */
export function seasonDates(s: SeasonId, locale: string): string {
  const one = ([m, d]: [number, number]) => {
    const at = new Date(2000, m - 1, d);
    try {
      return at.toLocaleDateString(locale, { month: "short", day: "numeric" });
    } catch {
      return at.toLocaleDateString("en", { month: "short", day: "numeric" });
    }
  };
  return `${one(SEASONS[s].from)} – ${one(SEASONS[s].to)}`;
}

/** The presets Deck look offers (the rest are kept for profiles that still wear them). */
export const PRESETS_HIDDEN = new Set(["poland-autumn", "poland-hunt-up", "halloween-hollow", "halloween-night", "halloween-lanterns", "halloween-spooky", "poland-hunt", "japan-sakura", "japan-koi", "poland-autumn-up", "matrix-rain-up", "neon-synthwave-up", "neon-circuit-up", "space-nebula-up", "music-spectrum-up", "dev-editor", "studio-ink", "studio-impasto", "space-orbit", "music-vinyl", "christmas-tree"]);
/** A preset's thumbnail id: an upright copy lying draws what its original draws; one drawn anew has its own. */
export const presetThumb = (id: string) => (REDRAWN_THEMES.includes(id.replace(/-up$/, "")) ? id : id.replace(/-up$/, ""));

/** Each preset's colours for the lights (owner's "1 a", 2026-10-30): the edge's, then the knobs' and faders'.
 * Hues measured in its moving thumbnail (`scripts/ui/preset-colours.py`), the most present first unless a preset
 * beside it in the list has the same one: seven of eighteen were one orange, and the edge did not tell them apart
 * (2026-12-22). Keyed by the preset without "-up". */
export const PRESET_LIGHTS: Record<string, string[]> = {
  "halloween-hill": ["#5c26ff", "#ff8126"],
  "halloween-hollow": ["#ff7926"],
  "poland-autumn": ["#ffd426"],
  "poland-hunt": ["#beff26", "#ffc926"],
  "japan-sakura": ["#ff2638", "#ff26a5"],
  "japan-koi": ["#5cff26", "#ff5c26"],
  "japan-tokyo-rain": ["#ff268b", "#26c9ff"],
  "calm-aquarium": ["#26c9ff"],
  "calm-fireplace": ["#ff6726"],
  "calm-lava-lamp": ["#ff2681", "#ff4326"],
  "calm-summer-night": ["#2681ff", "#ffed26"],
  "christmas-first-star": ["#265cff", "#ffb026"],
  "christmas-tree": ["#ff8126"],
  "christmas-gingerbread": ["#ff6726", "#ffc926"],
  "newyear-midnight": ["#265cff", "#ff8b26"],
  "winter-aurora": ["#26ffc9"],
  "winter-frost-pane": ["#2681ff"],
  "matrix-rain": ["#26ff81"],
  "neon-synthwave": ["#ff26d4", "#c926ff"],
  "neon-circuit": ["#26beff", "#ff26a5"],
  teardown: ["#ff8826"],
  clockwork: ["#2664ff", "#ffa526"],
  "space-nebula": ["#ff8126", "#26c9ff"],
  "music-spectrum": ["#265cff", "#ff5c26"],
};
/** The scenes the tour's finale offers (owner's "1 a", 2026-12-21): three unlike each other, and in its
 * season a seasonal one takes the first place (the aurora before the gingerbread village: its icons read best,
 * and it is what people wear most in the reports). */
export function finaleScenes(date = new Date()): string[] {
  const all = ["space-nebula", "japan-koi-up", "clockwork"];
  const seasonal = ["halloween-hill", "winter-aurora"].find((id) => !outOfSeason(id, date));
  return seasonal ? [seasonal, ...all.slice(0, 2)] : all;
}
/** A preset as a profile's effects, the lights in its colours. */
export function effectsOfPreset(id: string): DeckEffects {
  return { theme: id, layers: (THEMES.find((x) => x.id === id)?.layers ?? []).map((l) => ({ ...l })), lights: presetLights(id) };
}
export const presetLights = (id: string | null | undefined) => (id ? PRESET_LIGHTS[id.replace(/-up$/, "")] : undefined);

/** The screensaver a profile shows: its own or the shared one, and after how many minutes. */
export function saverOf(profile: Profile | null | undefined, shared: Screens | null): { effect: string; afterMinutes: number; own: boolean } {
  const now = (id: string) => SAVER_NOW[id] ?? id;
  const all = { effect: now(shared?.saver ?? ""), afterMinutes: shared?.saverAfterMinutes ?? 5 };
  if (!profile?.saver) return { ...all, own: false };
  return { effect: now(profile.saver.effect), afterMinutes: profile.saver.afterMinutes ?? all.afterMinutes, own: true };
}

/** The lights' settings, kept fresh for the Music chip under the deck. */
const lightsListeners = new Set<(l: LightSettings) => void>();
export const lightsChanged = (l: LightSettings) => lightsListeners.forEach((f) => f(l));
export function useLightSettings(): LightSettings | null {
  const [l, setL] = useState<LightSettings | null>(null);
  useEffect(() => {
    if (!inTauri()) return;
    api.lights().then(setL, () => {});
    lightsListeners.add(setL);
    return () => void lightsListeners.delete(setL);
  }, []);
  return l;
}

/** The shared screen settings, kept fresh for the chip under the deck. */
const screensListeners = new Set<(s: Screens) => void>();
// the last ones read, so a panel opened later starts with them instead of an empty first frame
// (owner, 2026-10-30: the Screensaver panel flashed for a moment: the window had no right panel while
// it read them)
let lastScreens: Screens | null = null;
export const knownScreens = () => lastScreens;
export const screensChanged = (s: Screens) => ((lastScreens = s), screensListeners.forEach((l) => l(s)));
export function useScreens(): Screens | null {
  const [s, setS] = useState<Screens | null>(lastScreens);
  useEffect(() => {
    if (!inTauri()) return;
    api.screens().then((v) => ((lastScreens = v), setS(v)), () => {});
    screensListeners.add(setS);
    return () => void screensListeners.delete(setS);
  }, []);
  return s;
}

export type TourFocus = "games" | "streaming" | "calls" | "music" | "mixed";

/** One part of the deck the tour walks through. */
export interface TourStop {
  id: string;
  keep: boolean;
  look: number;
  looks: number;
  controls: string[];
  tryControl: string | null;
}

export interface TourSuggestion {
  focus: TourFocus;
  games: number;
  obs: boolean;
  call: "discord" | "teams" | "zoom" | null;
  music: string | null;
  kit: TourView["kit"];
  mac: boolean;
}

/** One thing to touch and decide about (`tour.rs` Step). */
export interface TourStep {
  id: "sound" | "mic" | "apps" | "look" | "rest";
  /** What the words are about: `knobs`, `faders`, `dial` or `keys` for the sound, else nothing. */
  on: string;
  /** The part of the deck it decides about. */
  stop: string;
  control: string | null;
  label: string;
  others: string[];
  /** The part's looks to give in its place. */
  instead: number[];
}

export interface TourView {
  steps: TourStep[];
  draft: string;
  focus: TourFocus;
  kit: "faders" | "dialKnobs" | "keys" | "none";
  mac: boolean;
  stops: TourStop[];
  call: "discord" | "teams" | "zoom" | null;
  music: string | null;
  games: number;
  rollers: boolean;
}

/** A plugin in the open-source catalog (Settings > Plugins > Catalog). */
export interface CatalogPlugin {
  id: string;
  name: string;
  author: string;
  description: string;
  repository: string;
  icon: string;
  aiAssisted: boolean;
  /** Checked in HubDeck on these systems ("Windows", "Windows, macOS"); null = not tried yet. */
  tried?: string | null;
  /** Its page on Elgato Marketplace, when it is there. */
  elgato?: string | null;
  /** Its place among Elgato Marketplace's most downloaded plugins (1 = most). */
  popular?: number | null;
  /** Where the catalog has it from. */
  source: "elgato" | "openaction" | "github" | string;
  /** Its GitHub repository's stars and last change (YYYY-MM-DD), when known. */
  stars?: number | null;
  updated?: string | null;
  /** The systems its manifest or Elgato names ("Windows", "macOS"); empty = not known. */
  systems: string[];
  /** One of the tab's categories ("Audio", "Music", "Streaming"...). */
  category?: string | null;
  /** It has actions for the dial and the knobs. */
  dial: boolean;
}

/** A Stream Deck plugin on this computer: in the Stream Deck app's folder, or a file opened with HubDeck. */
export interface LocalPlugin {
  id: string;
  name: string;
  author: string;
  version: string;
  /** Its icon as a data URI. */
  icon?: string | null;
  /** Why HubDeck cannot run it; null: it can. */
  problem?: string | null;
}

export interface PluginInfo {
  id: string;
  name: string;
  version: string;
  actions: number;
  status: string;
  connected: boolean;
  restarts: number;
  permissions: string[];
  cpu: number | null;
  memoryMb: number | null;
  /** Stopped on the Plugins page. */
  held: boolean;
  /** It brings a ready layout for 15 keys. */
  layout?: boolean;
}

export interface PresetSummary {
  id: string;
  name: string;
  description: string;
  /** A profile for testing the hardware, listed apart. */
  test?: boolean;
  /** `start`, `streaming`, `photo`, `video`, `games`, `tools`, `showcase`, `test`. */
  group?: string;
}

export type InputKind = "press" | "turn" | "slide";

export type ParamDef = {
  key: string;
  label: string;
  default: unknown;
  help?: string;
  when?: [string, string[]];
} & (
  | { type: "text"; multiline: boolean }
  | { type: "target" }
  | { type: "hotkey" }
  | { type: "select"; options: [string, string][] }
  | { type: "number"; min: number; max: number; step: number }
  | { type: "profile" }
  | { type: "app" }
  | { type: "apps" }
  | { type: "cutout" }
  | { type: "page" }
  | { type: "steps" }
  | { type: "modes" }
  | { type: "midiPort" }
  | { type: "audioDevice" }
  | { type: "game" }
  | { type: "secret" }
  | { type: "place" }
  | { type: "picture" }
  | { type: "petFit" }
  | { type: "named"; what: string }
);

/** A part of a window, in shares of its size (`cutout.rs`). */
export interface CutOut {
  exe: string;
  path: string;
  title: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

/** An app or game installed on this PC (`installed_list`). */
export interface InstalledItem {
  name: string;
  target: string;
  exe: string;
  source: string;
  cover?: string;
  icon?: string;
}

export interface ActionDef {
  id: string;
  name: string;
  group: string;
  description: string;
  inputs: InputKind[];
  params: ParamDef[];
  icon: string;
  /** One of its choices already made, under a name of its own (`words.ts`). */
  ready?: boolean;
}

/** Ready-made profiles put on the deck for a try (draft ids): the trying bar offers Add for them,
 * and one left without Add is thrown away (owner's 1a, 2026-10-20). */
export const triedPresets = new Set<string>();

/** Plugins installed in this session (Plugins tab): their actions come first in the library,
 * marked New (owner's 1a, 2026-10-18: "Use it" after Install). */
const newPlugins: string[] = [];
const newPluginsListeners = new Set<() => void>();
export function markPluginNew(id: string) {
  if (!newPlugins.includes(id)) newPlugins.unshift(id);
  newPluginsListeners.forEach((l) => l());
}
export const newPluginIds = () => newPlugins;
export function onNewPlugins(l: () => void) {
  newPluginsListeners.add(l);
  return () => {
    newPluginsListeners.delete(l);
  };
}
/** The library group of a plugin's actions (its actions are `<plugin id>/<action>`). */
export const pluginGroup = (actions: ActionDef[], pluginId: string) => actions.find((a) => a.id.startsWith(`${pluginId}/`))?.group ?? null;

export interface Catalog {
  actions: ActionDef[];
  specialKeys: string[];
  /** The icon colour of a key with each action, by its group. */
  colors?: Record<string, string>;
  /** Pictures of plugin groups in the library, by group name. */
  groupIcons?: Record<string, string>;
}

export interface IconDef {
  name: string;
  svg: string;
}

/** Which inputs a control produces. */
export const CONTROL_INPUTS: Record<ModuleKind, InputKind[]> = {
  base: [],
  keys: ["press"],
  dial: ["press", "turn"],
  knobs: ["press", "turn"],
  faders: ["slide"],
  rollers: ["turn"],
};

/** A key can do one step of what a knob turns (`turnOnPress`, exec.rs): a volume, a brightness, a scroll. */
export const stepsOnPress = (action: ActionDef) => action.inputs.includes("turn") && action.params.some((p) => p.key === "step" || p.key === "amount") && !action.params.some((p) => p.key === "press");

export const actionFits = (action: ActionDef, kind: ModuleKind) => action.inputs.some((i) => CONTROL_INPUTS[kind].includes(i)) || (kind === "keys" && stepsOnPress(action));

/** On a key an action that is only turned does a step up at a press: without it the key would do nothing. Elsewhere a press is a press again. */
export function onKey(action: ActionDef, b: Binding, kind: ModuleKind): Binding {
  if (!stepsOnPress(action)) return b;
  if (kind !== "keys") return b.params.turnOnPress ? stepKey(action, b, 0) : b;
  return !action.inputs.includes("press") && !b.params.turnOnPress ? stepKey(action, b, 1) : b;
}

/** The binding as a key that steps `way` (1, -1), or that does the action's own press (0): its label says the step. */
export function stepKey(action: ActionDef, b: Binding, way: number, params: Record<string, unknown> = {}): Binding {
  const next: Record<string, unknown> = { ...b.params, ...params, turnOnPress: way };
  if (!way) delete next.turnOnPress;
  const p = action.params.find((x) => x.key === "step" || x.key === "amount");
  const unit = p?.key === "step" ? (/\(([^)]+)\)$/.exec(p.label)?.[1] ?? "") : "";
  const size = Number(next[p?.key ?? ""] ?? p?.default ?? 1);
  const name = (b.look.label ?? "").replace(/\s*[+−][\d.]+( ?(%|dB))?$/, "");
  const icon = ["volume-1", "volume-2"].includes(b.look.icon ?? "") ? (way < 0 ? "volume-1" : "volume-2") : b.look.icon;
  return { ...b, params: next, look: { ...b.look, icon, label: way ? `${name} ${way < 0 ? "−" : "+"}${size}${unit ? ` ${unit}` : ""}`.trim() : name } };
}

export type Gesture = "tap" | "hold" | "double";

/** What a hold or a double press does with the key's picture: on the key while held (a double press switches it), until the same gesture again, or nothing. */
export type Shows = "held" | "stays" | "no";
/** Actions that are something to look at. Mirrors `can_show` in the engine (`stacked.rs`). */
const LOOKED_AT = ["core.clock", "core.monitor", "core.nowPlaying", "core.live", "core.state"];
export const canShow = (action: string) => LOOKED_AT.includes(action);
/** What this binding of a hold or a double press does with the picture. Mirrors `shows` in the engine. */
export function showsOn(gesture: Gesture, b: Binding): Shows {
  if (gesture === "tap" || !canShow(b.action)) return "no";
  const lookedAt: Shows = gesture === "hold" ? "held" : "stays";
  if (b.look.shows === "no" || b.look.shows === "stays") return b.look.shows;
  if (b.look.shows) return lookedAt;
  return b.action === "core.clock" && ["", "none"].includes(String(b.params.press ?? "")) ? lookedAt : "no";
}
/** What a hold or a double press just given this action starts with: it shows, but a song's key is there to skip. */
export const startShows = (gesture: Gesture, action: string): Shows | undefined => (gesture === "tap" || !canShow(action) ? undefined : action === "core.nowPlaying" ? "no" : gesture === "hold" ? "held" : "stays");

/**
 * Control id used in profiles: `keys.4`, `dial`, `knobs.1`. Keys on an extra page get the page
 * prefix (`p1a2b3c4d/keys.4`); a hold or double press gets a suffix (`keys.4:hold`). Mirrors
 * `profile::control_id` and `Gesture::suffix` in the engine.
 */
/** Whether something on the deck opens `page`: a Go to page binding for it anywhere, Next page on
 * the page before it or Previous page on the one after, or a dial, knob or roller bound to
 * Next/Previous page — those belong to no page, so stepping with one reaches every page
 * (owner's pick 1a, 2026-10-16: the window says so when nothing does). The main page always
 * counts as reachable: the deck starts on it. */
export function pageReachable(profile: { pages?: { id: string }[]; controls: Record<string, { action: string; params?: Record<string, unknown> }> }, page: string | null): boolean {
  if (page === null) return true;
  const order = [null, ...(profile.pages ?? []).map((p) => p.id)];
  const at = order.indexOf(page);
  if (at < 0) return true;
  const onPage = (p: string | null, action: string) => Array.from({ length: 15 }, (_, i) => (["tap", "hold", "double"] as const).map((g) => profile.controls[controlId("keys", i, p, g)])).flat().some((b) => b?.action === action);
  // a dial, knob or roller is the same on every page (`profile::control_id`): one Next or Previous
  // binding steps through all of them, whichever page is shown
  if (Object.entries(profile.controls).some(([id, b]) => /^(?:dial|knobs|rollers)(?:[.:]|$)/.test(id) && (b.action === "core.nextPage" || b.action === "core.previousPage"))) return true;
  if (Object.values(profile.controls).some((b) => b.action === "core.page" && b.params?.page === page)) return true;
  return onPage(order[at - 1], "core.nextPage") || (at + 1 < order.length && onPage(order[at + 1], "core.previousPage"));
}

export function controlId(kind: ModuleKind, index: number, page: string | null = null, gesture: Gesture = "tap") {
  // the first dial is `dial`; a second one `dial.1` (deck.rs `dial_id`)
  const base = kind === "dial" ? (index ? `dial.${index}` : "dial") : `${kind}.${index}`;
  const paged = page && kind === "keys" ? `${page}/${base}` : base;
  return gesture === "tap" ? paged : `${paged}:${gesture}`;
}

/** Controls that can be pressed, and so have hold and double press gestures. */
export const pressable = (kind: ModuleKind) => kind === "keys" || kind === "knobs" || kind === "dial";

/** A binding for an action with its defaults and a sensible look. */
/** One look of the dial gallery: a real dial setting, its captions and a preview with sample values. */
export interface DialFace {
  id: string;
  caption: string;
  captionPl: string;
  binding: Binding;
  /** What turning, a press, a double press and a hold do on this look. */
  gestures: { kind: "turn" | "press" | "double" | "hold"; what: string; whatPl: string }[];
  svg: string;
}

/** The actions most people use, shown first in the library and the action list. */
export const POPULAR_ACTIONS = ["core.hotkey", "core.launch", "core.media", "core.volume", "core.mic", "core.profile", "core.page", "core.text", "core.multi", "core.clock", "core.nowPlaying", "core.game"];

/** Params most people never change: folded under "More options" (`key`, or `action:key` for one action). */
export const ADVANCED_PARAMS = new Set(["step", "amount", "hold", "popup", "core.hotkey:mode", "core.run:folder", "core.run:window", "core.launch:back"]);

/** Params only a turning control uses (hidden on keys). */
export const TURN_PARAMS = new Set(["clockwise", "counterClockwise", "held"]);

/** Shortcuts picked by name: label key, Windows keys, macOS keys (null = none there), icon. */
export const COMMON_SHORTCUTS: [string, string, string | null, string][] = [
  ["copy", "Ctrl+C", "Cmd+C", "copy"],
  ["paste", "Ctrl+V", "Cmd+V", "clipboard-paste"],
  ["cut", "Ctrl+X", "Cmd+X", "scissors"],
  ["undo", "Ctrl+Z", "Cmd+Z", "undo-2"],
  ["redo", "Ctrl+Y", "Cmd+Shift+Z", "redo-2"],
  ["save", "Ctrl+S", "Cmd+S", "save"],
  ["find", "Ctrl+F", "Cmd+F", "search"],
  ["selectAll", "Ctrl+A", "Cmd+A", "text-select"],
  ["newTab", "Ctrl+T", "Cmd+T", "plus"],
  ["closeTab", "Ctrl+W", "Cmd+W", "x"],
  ["reopenTab", "Ctrl+Shift+T", "Cmd+Shift+T", "rotate-ccw"],
  ["screenshot", "Win+Shift+S", "Cmd+Shift+4", "camera"],
  ["taskView", "Win+Tab", "Ctrl+Up", "layers"],
  ["desktop", "Win+D", "F11", "monitor"],
  ["lock", "Win+L", "Ctrl+Cmd+Q", "lock"],
  ["clipboard", "Win+V", null, "clipboard-list"],
  ["emoji", "Win+.", "Ctrl+Cmd+Space", "smile"],
  ["explorer", "Win+E", null, "folder"],
  ["gameBar", "Win+G", null, "gamepad-2"],
  ["clip", "Win+Alt+G", null, "video"],
];

export function newBinding(action: ActionDef): Binding {
  const params: Record<string, unknown> = {};
  for (const p of action.params) params[p.key] = p.default;
  // a plugin's action (`<plugin>/<action>`) starts with no label, as in Stream Deck: it draws its
  // own picture, and a Stream Deck plugin gets the label as its title (owner's 1a, 2026-10-20)
  if (action.id.includes("/")) return { action: action.id, params, look: { icon: action.icon } };
  // the icon in its group's colour, as on the ready-made profiles: a grey key had to be read to be found
  const colour = groupColours[action.id];
  return { action: action.id, params, look: { label: startLabel(action.ready ? action.name : actionName(action)), icon: action.icon, ...(colour ? { bg: "#1b1a20", fg: "#e6e4ee", iconColor: colour } : {}) } };
}

/** Each action's icon colour by its group (`house.rs`), from the catalog. */
let groupColours: Record<string, string> = {};
export const groupColour = (action: string) => groupColours[action];

/** A new key's label: the action's whole name where two lines hold it ("Open" stood for three actions), else its first words. */
export function startLabel(name: string): string {
  const words = name.replace(/\s*\(.*\)$/, "").split(" ");
  let out = words[0];
  for (const w of words.slice(1)) {
    if (`${out} ${w}`.length > 20) break;
    out += ` ${w}`;
  }
  // no word that only leads to the next one
  for (let last = ""; last !== out; ) [last, out] = [out, out.replace(/ (\/|a|an|the|this|of|to|in|on|from|and|or|i|w|na|do|z|lub|tej|tego)$/i, "")];
  return out;
}

export const inTauri = () => "__TAURI_INTERNALS__" in window;

/** One LED as the deck shows it now: `#rrggbb` and its effect (`static`, `breathing`, ..., `off`). */
export interface LedView {
  color: string;
  effect: string;
}

/** What the knob, fader and base LEDs show now, by module id; null = the module's own rainbow. */
export type LedsShown = Record<string, LedView[] | null>;

/** The last time HubDeck ended without quitting (written by its guard process). */
/** The weekly usage report (`engine/insights.rs`): off until the user says yes. */
export interface InsightsView {
  /** This build has a server for the reports. */
  available: boolean;
  on: boolean;
  ask: boolean;
  sent: string | null;
  /** The report says how long an action stands on the deck and which places of the window are opened. */
  wider: boolean;
  /** Who said yes to the shorter list is asked whether it may. */
  askWider: boolean;
}
/** Twitch: the user's own app ID ("" = none), whether this build has one of HubDeck's, signed in. */
export interface TwitchStatus {
  clientId: string;
  builtIn: boolean;
  connected: boolean;
}
export interface CrashReport {
  at: string;
  restarted: boolean;
  /** Its exit code in hex (Windows) and how long it had run; not in a report of 1.0.1 and older. */
  exit?: string | null;
  ranSeconds?: number;
  panic: string | null;
  log: string[];
}

/**
 * One edit after another, each made on what is stored at that moment: a panel that stays open keeps a copy
 * from when it was opened, and saving the whole copy wiped what others changed meanwhile (2026-12-17: "Fill
 * empty keys" and then a new name took the keys away; a click on a screensaver put the brightness back).
 */
export function editor<T>(read: () => Promise<T>, write: (value: T) => Promise<unknown>) {
  let last: Promise<unknown> = Promise.resolve();
  return (change: (value: T) => T): Promise<void> => {
    const next = last.catch(() => {}).then(async () => void (await write(change(await read()))));
    last = next;
    return next;
  };
}
const profileEditors = new Map<string, ReturnType<typeof editor<Profile>>>();
/** Change some fields of a stored profile; the rest stays as it is stored now. */
export function editProfile(id: string, change: (p: Profile) => Profile): Promise<void> {
  let edit = profileEditors.get(id);
  if (!edit) profileEditors.set(id, (edit = editor(() => api.profile(id), (p) => api.saveProfile(p))));
  return edit(change);
}
/** Change some of the screen settings, as [`editProfile`] does for a profile. */
export const editScreens = editor<Screens>(() => api.screens(), (s) => api.setScreens(s));

export const api = {
  /** The key screen's pictures a second and HubDeck's CPU since the last call. */
  deckRate: () => invoke<{ fps: number; cpu: number | null }>("deck_rate"),
  frameCost: () => invoke<FrameCost>("frame_cost"),
  livingGpu: () => invoke<boolean>("living_gpu"),
  gpuLeftAlone: () => invoke<boolean>("gpu_left_alone"),
  /** The scenes this computer's card cannot run (a Windows PC without a Vulkan driver): `canRun`. */
  livingLeftOut: () => invoke<FxKind[]>("living_left_out"),
  /** A place where scenes are picked is open: the engine makes ready the ones nobody wears. */
  livingPicking: () => void invoke("living_picking").catch(() => {}),
  livingTrials: () => invoke<[string, string][]>("living_trials"),
  saverTry: (effect: string, layers?: FxLayer[]) => invoke("saver_try", { effect, layers: layers ?? null }),
  /** Try a look on the deck without saving it (the Deck look view); null goes back. */
  effectsTry: (effects: DeckEffects | null, bare = false) => invoke("effects_try", { effects, bare }),
  effectsPress: (key: number) => invoke("effects_press", { key }),
  looksList: () => invoke<MyLook[]>("looks_list"),
  looksSave: (looks: MyLook[]) => invoke("looks_save", { looks }),
  state: () => invoke<EngineState>("engine_state"),
  leds: () => invoke<LedsShown>("leds_get"),
  redraw: () => invoke("engine_redraw"),
  profile: (id: string) => invoke<Profile>("profile_get", { id }),
  saveProfile: (profile: Profile) => edited(invoke("profile_save", { profile })),
  createProfile: (name: string, from?: string) => invoke<Profile>("profile_create", { name, from: from ?? null }),
  deleteProfile: (id: string) => invoke("profile_delete", { id }),
  activate: (id: string) => invoke("profile_activate", { id }),
  autoSeen: () => invoke("auto_seen"),
  crashReport: () => invoke<CrashReport | null>("crash_report"),
  crashSeen: () => invoke("crash_seen"),
  /** The author's card (`engine/letter.rs`). */
  letterDue: () => invoke<boolean>("letter_due"),
  letterShown: () => invoke<void>("letter_shown"),
  letterNever: () => invoke<void>("letter_never"),
  letterSend: (kind: string, text: string, contact: string, details?: string) => invoke<void>("letter_send", { kind, text, contact, details: details ?? null }),
  letterCoffee: () => invoke<void>("letter_coffee"),
  insights: () => invoke<InsightsView>("insights_get"),
  insightsReport: (asked: boolean) => invoke<unknown>("insights_report", { asked }),
  /** Whether the report of who said yes before 0.3.0 may say more. */
  insightsWider: (yes: boolean) => invoke<InsightsView>("insights_wider", { yes }),
  /** A place of the window was opened (counted only after a yes to it). */
  insightsPlace: (place: string) => invoke<void>("insights_place", { place }),
  /** Something came up in the window or was pressed there (`insights.rs` STEPS); the engine drops it without a yes to it. */
  insightsStep: (step: string) => void invoke<void>("insights_step", { step }).catch(() => {}),
  /** How far the first start's guide is, kept on this computer. */
  insightsFirstStart: (at: string) => void invoke<void>("insights_first_start", { at }).catch(() => {}),
  insightsSet: (on: boolean) => invoke<InsightsView>("insights_set", { on }),
  insightsCrash: (text: string) => invoke<void>("insights_crash", { text }),
  timerStop: (profile: string, control: string) => invoke("timer_stop", { profile, control }),
  appsSeen: () => invoke("apps_seen"),
  callSwitchSet: (on: boolean) => invoke("call_switch_set", { on }),
  apiRunSet: (on: boolean) => invoke("api_run_set", { on }),
  autostart: () => invoke<boolean>("autostart_get"),
  autostartSet: (on: boolean) => invoke<boolean>("autostart_set", { on }),
  pressesCounting: () => invoke<boolean>("presses_counting"),
  pressesCountSet: (on: boolean) => invoke("presses_count_set", { on }),
  languageSet: (language: string) => invoke("language_set", { language }),
  languages: () => invoke<{ code: string; name: string }[]>("languages_list"),
  languageFile: (code: string) => invoke<LanguagePack>("language_file", { code }),
  languageTemplate: (template: unknown) => invoke<string>("language_template", { template }),
  languagesOpenFolder: () => invoke("languages_open_folder"),
  dialGallery: () => invoke<DialFace[]>("dial_gallery"),
  aiPrompt: (name: string, exe: string, target: string, picture: string | null, language: string) => invoke<string>("ai_prompt", { name, exe, target, picture, language }),
  /** Runs Claude Code with HubDeck's tools only; rejects with "no-cli" when it is not installed. */
  aiBuild: (prompt: string) => invoke<string>("ai_build", { prompt }),
  suggestions: (profile: string, control: string) => invoke<Binding[]>("suggestions", { profile, control }),
  profileFill: (profile: string, page: string | null) => invoke<number>("profile_fill", { profile, page }),
  autoSet: (on: boolean) => invoke("auto_set", { on }),
  settings: (s: { autoSwitch?: boolean; fallback?: string }) => invoke("settings_set", { autoSwitch: s.autoSwitch ?? null, fallback: s.fallback ?? null }),
  setBinding: (profile: string, control: string, binding: Binding | null) => edited(invoke("binding_set", { profile, control, binding })),
  /** Several controls at once, changed on the engine's copy of the profile (null clears one). */
  setBindings: (profile: string, bindings: Record<string, Binding | null>) => edited(invoke("bindings_set", { profile, bindings })),
  lookTemplates: () => invoke<{ name: string; look: Look }[]>("look_templates_get"),
  recentIcons: () => invoke<string[]>("recent_icons"),
  keyPngSave: (look: Look, path: string) => invoke("key_png_save", { look, path }),
  exportKeysPack: (profile: string, page: string | null, path: string) => invoke<number>("keys_export_pack", { profile, page, path }),
  recentIconAdd: (icon: string) => invoke<string[]>("recent_icon_add", { icon }),
  setLookTemplates: (templates: { name: string; look: Look }[]) => invoke("look_templates_set", { templates }),
  catalog: () =>
    invoke<Catalog>("actions_list").then((c) => {
      groupColours = c.colors ?? {};
      return c;
    }),
  icons: () => invoke<IconDef[]>("icons_list"),
  preview: (screen: "key" | "dial", look: Look, t?: number) => invoke<string>("preview_svg", { screen, look, t: t ?? null }),
  exportProfile: (id: string, path: string) => invoke("profile_export", { id, path }),
  /** Import a file as a new profile, adapted to the user's modules; `moved` says what was copied where. */
  importProfile: (path: string) => invoke<Imported>("profile_import", { path }),
  /** "Adapt to my modules": what was copied where (empty: nothing had to move). */
  adaptProfile: (id: string) => invoke<Moved[]>("profile_adapt", { id }),
  setPage: (page: string | null) => invoke("page_set", { page, hub: shownHub }),
  importImage: (path: string) => invoke<string>("image_import", { path }),
  imageThumb: (name: string) => invoke<string | null>("image_thumb", { name }),
  petPreview: (params: Record<string, unknown>) => invoke<string[]>("pet_preview", { params }),
  appIcon: (path: string) => invoke<string>("app_icon", { path }),
  pin: (pinned: boolean) => invoke("profile_pin", { pinned }),
  lights: () => invoke<LightSettings>("lights_get", { hub: shownHub }),
  installed: (refresh: boolean) => invoke<{ apps: InstalledItem[]; games: InstalledItem[] }>("installed_list", { refresh }),
  installedPicture: (item: InstalledItem) => invoke<string>("installed_picture", { item }),
  /** A new profile for one app: its preset or a starter for its kind, adapted to `kinds`. */
  profileForApp: (exe: string, name: string, target: string, picture: string | null, kinds?: string[]) =>
    invoke<Profile>("profile_for_app", { exe, name, target, picture, kinds: kinds && kinds.length ? kinds : null }),
  checkProfile: (id: string) => invoke<{ control: string; message: string }[]>("profile_check", { id }),
  setLights: (lights: LightSettings) => invoke("lights_set", { lights, hub: shownHub }).then(() => lightsChanged(lights)),
  apps: () => invoke<AppInfo[]>("apps_list"),
  presets: () => invoke<PresetSummary[]>("presets_list"),
  /** `kinds`: the module kinds the user has (attached and owned); the preset is adapted to them. */
  addPreset: (id: string, kinds?: string[], draft = false) => invoke<Profile>("preset_add", { id, kinds: kinds && kinds.length ? kinds : null, draft }),
  macroRecordStart: () => invoke("macro_record_start"),
  /** The keys pressed since the start, as Hotkey steps with the pauses between them. */
  macroRecordStop: () => invoke<Step[]>("macro_record_stop"),
  onboardingDone: () => invoke("onboarding_done"),
  integrations: () =>
    invoke<{ obsUrl: string; obsPasswordSet: boolean; obsConnected: boolean; haUrl: string; haTokenSet: boolean; streamlabsUrl: string; streamlabsTokenSet: boolean }>("integrations_get"),
  midiPorts: () => invoke<string[]>("midi_ports"),
  audioDevices: () => invoke<[{ id: string; name: string; default: boolean }[], { id: string; name: string; default: boolean }[]]>("audio_devices"),
  plugins: () => invoke<PluginInfo[]>("plugins_list"),
  pluginStop: (id: string) => invoke("plugin_stop", { id }),
  pluginStart: (id: string) => invoke("plugin_start", { id }),
  /** Stop a plugin, take its actions out and delete its folder. */
  pluginUninstall: (id: string) => invoke("plugin_uninstall", { id }),
  /** Where a plugin's actions stand in the profiles. */
  pluginUses: (id: string) => invoke<{ profile: string; pages: Profile["pages"]; control: string; label: string | null }[]>("plugin_uses", { id }),
  /** macOS: may HubDeck send keys and type (Accessibility)? */
  accessibilityOk: () => invoke<boolean>("accessibility_ok"),
  /** macOS: ask for Accessibility with the system's dialog. */
  accessibilityAsk: () => invoke<boolean>("accessibility_ask"),
  /** Install a Stream Deck plugin file; returns its id. */
  sdLayoutMake: (plugin: string) => invoke<string>("sd_layout_make", { plugin }),
  sdInstall: (path: string) => invoke<string>("sd_install", { path }),
  /** The catalog of open-source Stream Deck / OpenAction plugins (downloaded on request). */
  sdCatalog: () => invoke<CatalogPlugin[]>("sd_catalog"),
  /** Download a catalog plugin and install it; returns its id. */
  sdCatalogInstall: (id: string) => invoke<string>("sd_catalog_install", { id }),
  /** A plugin file dropped on the window: its bytes kept in a temp file; returns that file's path. */
  sdDropFile: (name: string, bytes: Uint8Array) => invoke<string>("sd_drop_file", bytes, { headers: { "x-name": encodeURIComponent(name) } }),
  /** The plugins Elgato's Stream Deck app installed on this computer. */
  sdStreamDeck: () => invoke<LocalPlugin[]>("sd_stream_deck"),
  /** Copy one of the Stream Deck app's plugins into HubDeck and start it; returns its id. */
  sdImport: (id: string) => invoke<string>("sd_import", { id }),
  /** What a plugin file holds, without installing it. */
  sdPeek: (path: string) => invoke<LocalPlugin>("sd_peek", { path }),
  /** Plugin files opened with HubDeck (a double click) since the window last asked. */
  sdOpened: () => invoke<string[]>("sd_opened"),
  /** What is on this computer, for the assistant's examples. */
  tourSuggest: (language: string) => invoke<TourSuggestion>("tour_suggest", { language }),
  tourDone: () => invoke<boolean>("tour_done"),
  /** Make the deck for this focus and show it on the deck (a draft). */
  tourStart: (language: string) => invoke<TourView>("tour_start", { language }),
  /** The step about programs (`ask`, `show`, `off`), or the microphone back as it was (`mic`). */
  tourStage: (stage: string) => invoke("tour_stage", { stage }),
  /** Keep or leave out a part, or pick its look; the deck follows. */
  /** The finale's living deck: a preset's layers on the tour's deck, null = plain keys. */
  tourScene: (effects: DeckEffects | null) => invoke<TourView>("tour_scene", { effects }),
  tourSet: (stop: string, keep: boolean | null, look: number | null) => invoke<TourView>("tour_set", { stop, keep, look }),
  tourSound: (on: boolean) => invoke("tour_sound", { on }),
  /** Point at a control on the hardware (`keys.5`, `knobs.2`, `dial`); null stops it. */
  tourHighlight: (control: string | null) => invoke("tour_highlight", { control }),
  /** Keep the deck (and make it home) or throw it away; returns the profile id when kept. */
  /** `apps`: the ready profiles of programs come up with their programs from now on. */
  tourFinish: (keep: boolean, home: boolean, apps = false) => invoke<string | null>("tour_finish", { keep, home, apps }),
  tourExit: () => invoke("tour_exit"),
  /** A Stream Deck action's settings page for a control, or null. */
  sdInspector: (control: string, action: string, settings: unknown) => invoke<string | null>("sd_inspector", { control, action, settings }),
  assistantScan: () => invoke<AssistantScan>("assistant_scan"),
  /** What the assistant runs on: Claude Code, the account and plan, the session, how it starts. */
  assistantInfo: (language: string) => invoke<AssistantInfo>("assistant_info", { language }),
  assistantSet: (model: string | null, effort: string | null) => invoke("assistant_set", { model, effort }),
  assistantSend: (message: string, scan: string | null, language: string) => invoke("assistant_send", { message, scan, language }),
  assistantStop: () => invoke("assistant_stop"),
  assistantReset: () => invoke("assistant_reset"),
  /** The personal tour as a draft, made at once; its id. */
  assistantTour: (language: string) => invoke<string>("assistant_tour", { language }),
  tasteGet: () => invoke<Taste>("taste_get"),
  /** The user's own apps HubDeck listens to, and what they report now (docs/APP-CONTRACT.md). */
  appsState: () => invoke<AppsState>("apps_state"),
  appConnect: (url: string) => invoke<AppSource>("app_connect", { url }),
  appRemove: (id: string) => invoke("app_remove", { id }),
  appContractPrompt: () => invoke<string>("app_contract_prompt"),
  assistantPermit: (id: number, choice: "once" | "talk" | "deny") => invoke("assistant_permit", { id, choice }),
  assistantPowerSet: (on: boolean) => invoke("assistant_power_set", { on }),
  nudgeGet: () => invoke<Nudge | null>("nudge_get"),
  nudgeAct: (subject: string, action: "later" | "never" | "off" | "done") => invoke("nudge_act", { subject, action }),
  nudgeEnable: (on: boolean) => invoke("nudge_enable", { on }),
  nudgeEnabled: () => invoke<boolean>("nudge_enabled"),
  /** One app's quick sketch as a draft (a suggestion's "Show me a sketch"); its id. */
  assistantSketchApp: (exe: string, name: string, language: string) => invoke<string>("assistant_sketch_app", { exe, name, language }),
  tasteSet: (notes: string[]) => invoke<Taste>("taste_set", { notes }),
  tasteForget: () => invoke<Taste>("taste_forget"),
  /** Put a change of `target` (null: a new profile) on the deck, on trial; the first way shows. */
  changeTry: (target: string | null, ways: { name: string; profile: Profile }[]) => invoke<ChangeShown>("change_try", { target, ways }),
  changeOther: () => invoke<ChangeShown>("change_other"),
  changeEnd: (keep: boolean) => edited(invoke("change_end", { keep })),
  changes: () => invoke<ChangeLine[]>("changes"),
  /** What worked by itself for the first time (`tips.rs`), to be asked about once; null: nothing to ask now. */
  tipGet: () => invoke<string | null>("tip_get"),
  tipAnswer: (id: string, keep: boolean) => edited(invoke("tip_answer", { id, keep })),
  changeBack: (id: string) => edited(invoke("change_back", { id })),
  tryProfile: (id: string | null) => invoke("profile_try", { id }),
  /** Icons of linked programs also when they were not in front lately (game folders, covers). */
  /** A few icons in each material, as pictures, for the choice in Deck look. */
  /** Icons as the deck draws them, by name; none when they are plain lines there. */
  iconPictures: (names: string[]) => invoke<[string, string][]>("icon_pictures", { names }),
  dialStyles: () => invoke<[DialStyle, string][]>("dial_styles"),
  iconMaterials: () => invoke<[IconMaterial, string[]][]>("icon_materials"),
  appIcons: (exes: string[]) => invoke<Record<string, string | null>>("app_icons", { exes }),
  /** Drafts from the assistant's sketches: (title, draft id) of each made. */
  sketchesMake: (ideas: Idea[]) => invoke<[string, string][]>("sketches_make", { ideas }),
  /** Compare drafts on the deck (the dial flips them); null stops. */
  /** Put drafts on the deck to compare from the one at `at` (the dial flips them); null stops. */
  compareDrafts: (ids: string[] | null, at = 0) => invoke("compare_drafts", { ids, at }),
  /** "Use this" (keep: on the deck as home; a new version of one of the user's decks replaces
   * it, `replaced` = its name) or throw the draft away. */
  /** "Switch in with the app" of a ready profile. */
  profileSwitchIn: (id: string, on: boolean) => invoke("profile_switch_in", { id, on }),
  settleDraft: (id: string, keep: boolean) => invoke<{ id: string; replaced: string | null } | null>("draft_settle", { id, keep }),
  /** A web or mail link in the system's browser or mail app (a test copy only logs it). */
  clipsForget: () => invoke("clips_forget"),
  nextForget: () => invoke("next_forget"),
  /** The user draws a box on the screen; null when they changed their mind. */
  cutPick: () => invoke<CutOut | null>("cut_pick"),
  openLink: (url: string) => invoke("open_link", { url }),
  games: () => invoke<GameSummary[]>("games_list"),
  backups: () => invoke<{ id: string; when: string; reason: string; profiles: number }[]>("backups_list"),
  backupNow: () => invoke<string>("backup_now"),
  profilesDir: () => invoke<[string, boolean]>("profiles_dir_get"),
  setProfilesDir: (dir: string | null) => invoke("profiles_dir_set", { dir }),
  motion: () => invoke<Motion>("motion_get", { hub: shownHub }),
  setMotion: (motion: Motion) => invoke("motion_set", { motion, hub: shownHub }),
  screens: () => invoke<Screens>("screens_get", { hub: shownHub }),
  /** The official MasterHUB app runs now: two apps cannot drive the deck at once. */
  officialRunning: () => invoke<boolean>("official_running"),
  setScreens: (screens: Screens) => invoke("screens_set", { screens, hub: shownHub }).then(() => screensChanged(screens)),
  /** macOS: no icon in the Dock. */
  dockHidden: () => invoke<boolean>("dock_hidden"),
  dockHide: (hide: boolean) => invoke("dock_hide", { hide }),
  deckFonts: () => invoke<string[]>("deck_fonts"),
  restoreBackup: (id: string) => invoke("backup_restore", { id }),
  playGames: (on: boolean) => invoke("games_play", { on }),
  wheel: () => invoke<string[]>("wheel_get"),
  setWheel: (choices: string[]) => invoke<string[]>("wheel_set", { choices }),
  openPluginsFolder: () => invoke("plugins_open_folder"),
  spotifyStatus: () => invoke<[string, boolean]>("spotify_status"),
  musicTest: () => invoke("music_test"),
  spotifyConnect: (clientId: string) => invoke<{ name: string; premium: boolean | null }>("spotify_connect", { clientId }),
  spotifyDisconnect: () => invoke("spotify_disconnect"),
  setHomeAssistant: (url: string, token: string | null) => invoke("homeassistant_set", { url, token }),
  setStreamlabs: (url: string, token: string | null) => invoke("streamlabs_set", { url, token }),
  twitchStatus: () => invoke<TwitchStatus>("twitch_status"),
  /** Signs in with this ID ("": the one of this build) and says who it is; fails with a word of `TWITCH_TROUBLE` or a sentence. */
  twitchConnect: (clientId: string) => invoke<string>("twitch_connect", { clientId }),
  twitchDisconnect: () => invoke("twitch_disconnect"),
  setIntegrations: (obsUrl: string, obsPassword: string | null) => invoke("integrations_set", { obsUrl, obsPassword }),
  /** A new page, empty or with the keys of another one (`from.page` null = that profile's main page). */
  createPage: (profile: string, name: string, from: { profile: string; page: string | null } | null = null) => invoke<Page>("page_create", { profile, name, from }),
  renamePage: (profile: string, page: string, name: string) => invoke("page_rename", { profile, page, name }),
  deletePage: (profile: string, page: string) => invoke("page_delete", { profile, page }),
  /** Move a page to index `to` among the profile's extra pages (the main page stays first); its keys stay put. */
  reorderPages: (profile: string, page: string, to: number) => invoke("page_reorder", { profile, page, to }),
  addWayToPage: (profile: string, page: string) => invoke("page_add_way", { profile, page }),
  pauseDeck: (paused: boolean) => invoke("deck_pause", { paused }),
  /** `hub`: one of several, by its id. */
  setBaseTurn: (turn: number | null, hub?: string) => invoke("base_turn_set", { turn, hub }),
  /** The hub the window shows: the live picture of the keys is its. */
  hubShown: (hub: string) => void invoke("hub_shown", { hub }).catch(() => {}),
  renameHub: (hub: string, name: string) => invoke("hub_rename", { hub, name }),
  /** The first hub's profile on this one, or its own. */
  hubSame: (hub: string, same: boolean) => invoke("hub_same", { hub, same }),
  /** Lets go of a hub that is not attached; its profiles stay. */
  forgetHub: (hub: string) => invoke("hub_forget", { hub }),
  /** A part of this hub's look its own, or as on the first hub again. */
  hubStyle: (hub: string, part: string, own: boolean) => invoke("hub_style", { hub, part, own }),
  /** A copy of the whole profile for another hub, on it at once. */
  copyProfile: (id: string, hub: string) => invoke<Profile>("profile_copy", { id, hub }),
  restartModule: (kind: string) => invoke("module_restart", { kind }),
};

export interface EngineView {
  /** As the hub the window shows has it. */
  state: EngineState | null;
  /** Of all hubs, and which of them the window shows (missing with one). */
  whole: EngineState | null;
  hub?: string;
  profile: Profile | null;
  catalog: Catalog | null;
  icons: IconDef[];
  error: { control: string; message: string; why?: string; name?: string; hub?: string } | null;
  closeError: () => void;
  reloadProfile: () => void;
}

/** Engine state, the active profile, the catalog and the latest action error: those of the hub `hub`, of several. */
export function useEngine(hub?: string): EngineView {
  const [whole, setState] = useState<EngineState | null>(null);
  const state = useMemo(() => stateOfHub(whole, hub), [whole, hub]);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [icons, setIcons] = useState<IconDef[]>([]);
  const [error, setError] = useState<EngineView["error"]>(null);

  useEffect(() => {
    if (!inTauri()) return;
    api.catalog().then(setCatalog);
    api.icons().then(setIcons);
    const unlisten = [
      // a plugin was installed: its actions join the library
      listen("engine://catalog", () => api.catalog().then(setCatalog)),
      listen<NonNullable<EngineView["error"]>>("engine://error", (e) => setError(e.payload)),
    ];
    const state = follow<EngineState>((on) => listen<EngineState>("engine://state", (e) => on(e.payload)), api.state, setState);
    return () => (state(), unlisten.forEach((p) => p.then((u) => u())));
  }, []);

  const reloadProfile = useCallback(() => {
    if (state?.active) api.profile(state.active).then(setProfile).catch(() => setProfile(null));
  }, [state?.active]);

  // the active profile is re-read whenever the engine reports a change
  useEffect(() => {
    if (state?.active) api.profile(state.active).then(setProfile).catch(() => setProfile(null));
    else setProfile(null);
  }, [state]);

  // the profiles seen on each hub: another hub picked shows its own at once, not the one before until it is read
  const seen = useRef(new Map<string, Profile>());
  if (profile) seen.current.set(profile.id, profile);
  const shown = state?.hubs && profile?.id !== state.active ? (seen.current.get(state.active ?? "") ?? null) : profile;
  return { state, whole, hub, profile: shown, catalog, icons, error: error?.hub && error.hub !== hub ? null : error, closeError: () => setError(null), reloadProfile };
}

/** A monitor as `names_list` gives it: its number (from 1) and its own name, empty when it gives none. */
export type MonitorName = { value: string; label: string };
/** The monitor choices with the monitors' own names beside their numbers; a monitor past the ones
 * listed gets a line of its own. */
export function withMonitorNames(options: [string, string][], names: MonitorName[]): [string, string][] {
  const word = options.find(([v]) => v === "1")?.[1] ?? "Monitor 1";
  const out = new Map(options);
  for (const { value, label } of names) {
    const base = out.get(value) ?? word.replace("1", value);
    out.set(value, label ? `${base}: ${label}` : base);
  }
  return [...out];
}

/** How long HubDeck's rainbow takes to go round (the same as `leds::RAINBOW_MS`). */
export const RAINBOW_MS = 10_000;

/** HubDeck's rainbow color at a moment (ms since 1970), worked out as the engine does. */
export function hubRainbow(ms: number): string {
  const h = ((ms % RAINBOW_MS) / RAINBOW_MS) * 6;
  const x = Math.round((1 - Math.abs((h % 2) - 1)) * 255);
  const [r, g, b] = [[255, x, 0], [x, 255, 0], [0, 255, x], [0, x, 255], [x, 0, 255], [255, 0, x]][Math.min(5, Math.floor(h))];
  return `rgb(${r}, ${g}, ${b})`;
}

/** The LEDs as the engine last set them on the deck (null outside the app, e.g. the demo). */
export function useLeds(): LedsShown | null {
  const [leds, setLeds] = useState<LedsShown | null>(null);
  // HubDeck's rainbow: the same clock as the engine, so the drawing and the deck show one color
  const hub = !!leds && Object.values(leds).some((l) => l?.some((x) => x.effect === "hubRainbow"));
  useEffect(() => {
    if (!hub) return;
    // set on the deck drawings only: on the whole page it made WebKit restyle and repaint the
    // window ten times a second (hover lagged on macOS, 2026-10-13)
    // and it waits while the pointer moves: each step repaints the drawing's filters (~80 ms in
    // WebKit), which made hovering the panels lag; the deck itself keeps its rainbow
    // the same while typing or scrolling (owner, 2026-10-14: typing in the assistant lagged)
    const tick = () => {
      if (userBusy()) return;
      const color = hubRainbow(Date.now());
      document.querySelectorAll<HTMLElement>(".dk").forEach((el) => el.style.setProperty("--hub-rainbow", color));
    };
    tick();
    const timer = window.setInterval(tick, 100);
    return () => window.clearInterval(timer);
  }, [hub]);
  useEffect(() => {
    if (!inTauri()) return;
    return follow<LedsShown>((on) => listen<LedsShown>("engine://leds", (e) => on(e.payload)), api.leds, setLeds);
  }, []);
  return leds;
}

/** What plugins show on the active profile's controls right now (by control id): the deck drawing
 *  uses these over the saved looks. */
export type LiveLooks = { profile: string; looks: Record<string, Look> };
export function useLiveLooks(): LiveLooks {
  const [looks, setLooks] = useState<LiveLooks>({ profile: "", looks: {} });
  useEffect(() => {
    if (!inTauri()) return;
    return follow<LiveLooks | null>((on) => listen<LiveLooks>("engine://looks", (e) => on(e.payload)), () => invoke("live_looks"), (v) => v?.looks && setLooks(v));
  }, []);
  return looks;
}

interface DialFrame {
  profile: string | null;
  module: string;
  jpeg: string;
}

/** When the user last moved the pointer, typed or scrolled in the window (ms since 1970). Each
 * repaint of the deck drawing re-runs its filters (~80 ms in WebKit), so live pictures and the
 * rainbow wait while the user works (hovering lagged on macOS, 2026-10-13 and 2026-10-15). */
let lastInput = 0;
if (typeof window !== "undefined") {
  const onInput = () => (lastInput = Date.now());
  (["pointermove", "keydown", "wheel"] as const).forEach((type) => window.addEventListener(type, onInput, { passive: true }));
}
const INPUT_QUIET_MS = 1200;
/** The deck itself counts as the user working: turning and sliding redraw the drawing too. */
export function deckTouched() {
  lastInput = Date.now();
}
/** WebView2 (Windows) draws the deck at 160 frames a second with the pictures coming in (release
 * gate, 2026-10-16): there nothing waits, or the screensaver and GIFs stood still while the
 * pointer moved over the window (the owner, 2026-10-16). */
const waitsForUser = typeof navigator === "undefined" || !navigator.userAgent.includes("Edg/");
/** The window is WebKit (macOS), not WebView2. */
export const WEBKIT_WINDOW = waitsForUser;
function userBusy(): boolean {
  return waitsForUser && Date.now() - lastInput < INPUT_QUIET_MS && Date.now() > editedUntil;
}
/** A change made in the window (an action, a look, a profile) shows on the deck's picture at once,
 * not after the pointer rests: on macOS the new action's picture came 2-5 s late while the mouse
 * moved (issue #9, sotomskir, 2026-10-26). */
let editedUntil = 0;
const EDIT_SHOWS_MS = 3000;
function edited<T>(p: Promise<T>): Promise<T> {
  editedUntil = Date.now() + EDIT_SHOWS_MS;
  return p;
}

/** Something stands over the whole window (What's new): the drawing of the deck behind it waits. */
let covered = false;
export function coverDeck(on: boolean) {
  covered = on;
}

/** A live JPEG from the engine as an object URL, the previous one released. As data URIs each
 * frame (16 a second) stayed in WebKit's memory: the window's page grew to 930 MB in 17 minutes
 * and went black (2026-10-15). While the user works the newest frame waits. Through a channel, not
 * an event: as events the page grew ~19 MB a minute while the deck moved (2026-10-16). */
function useLiveJpeg<F extends { jpeg: string; module: string }>(which: "keys" | "dial", module: string): { frame: F; url: string } | null {
  const [shown, setShown] = useState<{ frame: F; url: string } | null>(null);
  useEffect(() => {
    if (!inTauri()) return;
    let pending: F | null = null;
    let current: string | null = null;
    let alive = true;
    // a picture goes on the page only once it is decoded, the last one staying until then: swapped
    // in undecoded, the keys flashed empty at 20 pictures a second (owner, 2026-10-27); pictures that come while one decodes keep only the newest
    let decoding = false;
    let waiting: F | null = null;
    const show = (f: F) => {
      if (decoding) {
        waiting = f;
        return;
      }
      decoding = true;
      const bytes = Uint8Array.from(atob(f.jpeg), (c) => c.charCodeAt(0));
      const url = URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" }));
      const img = new Image();
      img.src = url;
      img
        .decode()
        .catch(() => {})
        .then(() => {
          decoding = false;
          if (!alive) {
            URL.revokeObjectURL(url);
            return;
          }
          (window as unknown as { __mirrorFrame?: () => void }).__mirrorFrame?.();
          const old = current;
          current = url;
          setShown({ frame: f, url });
          // the old picture goes once the new one is in the page
          if (old) window.setTimeout(() => URL.revokeObjectURL(old), 1000);
          if (waiting) {
            const next = waiting;
            waiting = null;
            show(next);
          }
        });
    };
    const offer = (f: F) => {
      // the other module of a kind has its own drawing: its picture in place of this one's made both blink
      if (!alive || f.module !== module) return;
      if (covered || userBusy()) pending = f;
      else show(f);
    };
    const timer = window.setInterval(() => {
      if (pending && !covered && !userBusy()) {
        const f = pending;
        pending = null;
        show(f);
      }
    }, 250);
    const channel = new Channel<F>();
    channel.onmessage = offer;
    invoke<F | null>("mirror_listen", { which, channel }).then((f) => f && offer(f)).catch(() => {});
    return () => {
      alive = false;
      window.clearInterval(timer);
      invoke("mirror_unlisten", { id: channel.id }).catch(() => {});
      if (current) URL.revokeObjectURL(current);
    };
  }, [which, module]);
  return shown;
}

/** The screensaver on the deck's keys now, for the window to draw it itself (src/saver.ts); null
 * while none runs. */
/** End the screensaver on the deck, as a touch of the deck does. */
export const saverEnd = () => (inTauri() ? invoke("saver_end").catch(() => {}) : Promise.resolve());

export function useSaverShown(): { effect: string; color: string; preview?: boolean } | null {
  const [shown, setShown] = useState<{ effect: string; color: string; preview?: boolean } | null>(null);
  useEffect(() => {
    if (!inTauri()) return;
    type Saver = { effect: string; color: string; preview?: boolean } | null;
    return follow<Saver>((on) => listen<Saver>("engine://saver", (e) => on(e.payload)), () => invoke("saver_shown"), setShown);
  }, []);
  return shown;
}

/** A clock in seconds that ticks `fps` times a second while `on`. */
export function useTicker(on: boolean, fps: number): number {
  const [t, setT] = useState(0);
  useEffect(() => {
    if (!on) return;
    const start = performance.now();
    const timer = window.setInterval(() => setT((performance.now() - start) / 1000), 1000 / fps);
    return () => window.clearInterval(timer);
  }, [on, fps]);
  return t;
}

/** The dial's picture exactly as the hardware shows it (live values, covers, animations), for the
 * profile on the deck; null when another profile is shown or nothing came yet. */
export function useDialFrame(profile: string | undefined, module: string): string | null {
  const shown = useLiveJpeg<DialFrame>("dial", module);
  if (!shown || !profile || shown.frame.profile !== profile || shown.frame.module !== module) return null;
  return shown.url;
}

interface KeysFrame {
  profile: string | null;
  page: string | null;
  module: string;
  jpeg: string;
  rects: [number, number, number, number][];
}

/** The key panel's picture exactly as the hardware shows it, with each key's window in it, for the
 * profile and page on the deck; null otherwise. */
export function useKeysFrame(profile: string | undefined, page: string | null | undefined, module: string): { src: string; rects: KeysFrame["rects"] } | null {
  const shown = useLiveJpeg<KeysFrame>("keys", module);
  if (!shown || !profile || shown.frame.profile !== profile || (shown.frame.page ?? null) !== (page ?? null) || shown.frame.module !== module) return null;
  return { src: shown.url, rects: shown.frame.rects };
}

const previewCache = new Map<string, string>();
/** Changes when a setting that changes how looks are drawn changes, so previews are drawn again. */
let previewSalt = "";
export function setPreviewSalt(salt: string) {
  previewSalt = salt;
}

/** The exact SVG the hardware shows for a look (cached). */
export function usePreview(screen: "key" | "dial", look: Look | undefined): string | null {
  const key = look ? `${screen}:${previewSalt}:${JSON.stringify(look)}` : null;
  const [svg, setSvg] = useState<string | null>(key ? previewCache.get(key) ?? null : null);
  useEffect(() => {
    if (!key || !look || !inTauri()) {
      setSvg(null);
      return;
    }
    const cached = previewCache.get(key);
    if (cached) {
      setSvg(cached);
      return;
    }
    let live = true;
    api.preview(screen, look).then((raw) => {
      const s = inWindow(raw);
      previewCache.set(key, s);
      if (live) setSvg(s);
    });
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return svg;
}

export const svgDataUrl = (svg: string) => `data:image/svg+xml;utf8,${encodeURIComponent(inWindow(svg))}`;

/** A deck drawing for the window: the deck's own font is the only one the renderer has, the window
 * may not have it at all, and without a fallback the browser drew its serif (2026-10-14). */
export const inWindow = (svg: string) => svg.replace(/font-family="Outfit"/g, 'font-family="Outfit, IBM Plex Sans, system-ui, Segoe UI, Helvetica Neue, Arial, sans-serif"');

/** Actions not offered yet (`WAITING` in actions.rs): a key that has one goes on working and can be edited. */
const ACTIONS_WAITING = new Set(["core.crank"]);
export const offeredActions = (catalog: { actions: ActionDef[] } | null | undefined): ActionDef[] => (catalog?.actions ?? []).filter((a) => !ACTIONS_WAITING.has(a.id));
