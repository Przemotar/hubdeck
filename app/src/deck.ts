import { useEffect, useReducer } from "react";
import { deckTouched } from "./engine";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type ModuleKind = "base" | "keys" | "faders" | "knobs" | "rollers" | "dial";
export type Orientation = "horizontal" | "vertical";

export interface ModuleInfo {
  id: string;
  kind: ModuleKind;
  serial: string;
  firmware: string | null;
  /** Slot inside the base, e.g. "1-4-3"; null when the platform cannot tell. */
  slot: string | null;
  /** The number of its first control: a second knobs, faders or rollers module goes on from the
   * first's (`knobs.3`); keys, the dial and the base 0. Missing in old snapshots = 0. */
  first?: number;
  /** The hub (base) it hangs from: 1 for the first base ever seen, 2 on for the next ones (their
   * controls are `h2/keys.4`). Missing in old snapshots = 1. */
  hub?: number;
  /** On hub 2 on: its first control number from before multi-hub, when its controls were hub 1's
   * (`keys.15`); only while no hub-1 module holds those numbers (`oldHubMoves`). */
  wasFirst?: number;
}

export interface DeckSnapshot {
  modules: ModuleInfo[];
  orientation: Orientation | null;
  /** Clockwise degrees the base is turned on the desk: the user's choice, else from the sensor. */
  turn: number;
  /** The user's choice of `turn`; null = follow the sensor. */
  turnOverride: number | null;
  unresponsive: string[];
  /** Paused from the tray: keys and dial show their own idle animation. */
  paused: boolean;
  /** Where each fader stands now, by `controlKey`. */
  faders?: Record<string, number>;
  /** While no module is attached yet: ms since the hub began looking (start, resume). */
  lookingMs?: number | null;
  /** Each hub's own base (multi-hub): how it lies and is turned, by hub number. `orientation`,
   * `turn` and `turnOverride` above are hub 1's. */
  hubs?: Record<number, { orientation: Orientation | null; turn: number; turnOverride: number | null; name?: string | null }>;
}

/** Mirrors `UiEvent` in src-tauri/src/deck.rs. */
export type DeckEvent =
  | { type: "snapshot"; deck: DeckSnapshot }
  | { type: "keyDown" | "keyUp" | "knobDown" | "knobUp"; module: string; index: number }
  | { type: "fader"; module: string; index: number; value: number }
  | { type: "knob" | "roller"; module: string; index: number; delta: number }
  | { type: "dial"; module: string; index?: number; delta: number }
  | { type: "dialDown" | "dialUp"; module: string; index?: number };

/** A control on the deck, e.g. `{ module: "keys:MH…", kind: "keys", index: 5 }`. */
export interface ControlRef {
  module: string;
  kind: ModuleKind;
  index: number;
  /** The module's hub; missing = 1. */
  hub?: number;
}

/** Live values shown in the mirror. Counters for endless controls are local, they start at 0. */
export interface LiveState {
  deck: DeckSnapshot;
  pressedKeys: Record<string, boolean>;
  faders: Record<string, number>;
  counters: Record<string, number>;
  /** Last control touched on the hardware; the inspector follows it. */
  lastTouched: ControlRef | null;
  /** Bumped on every roller notch so the UI can flash it. */
  pulses: Record<string, number>;
}

const empty: LiveState = {
  deck: { modules: [], orientation: null, turn: 0, turnOverride: null, unresponsive: [], paused: false },
  pressedKeys: {},
  faders: {},
  counters: {},
  lastTouched: null,
  pulses: {},
};

export const controlKey = (module: string, index: number) => `${module}#${index}`;

/** The hub numbers of the attached modules, in order; `[1]` with one hub or none. */
export function hubsOf(modules: ModuleInfo[]): number[] {
  const hubs = [...new Set(modules.map((m) => m.hub ?? 1))].sort((a, b) => a - b);
  return hubs.length ? hubs : [1];
}

/** The name the user gave hub `hub`, or null (it then shows as its number). */
export const hubName = (deck: DeckSnapshot, hub: number): string | null => deck.hubs?.[hub]?.name ?? null;

/** The longest hub name kept (`HUB_NAME_MAX` in src-tauri/src/deck.rs). */
export const HUB_NAME_MAX = 24;

/** The deck as one hub's: only that hub's modules, and how its own base lies and is turned (the
 * window shows and arranges one hub at a time). The same object when every module is on hub 1. */
export function hubView(state: LiveState, hub: number): LiveState {
  const modules = state.deck.modules.filter((m) => (m.hub ?? 1) === hub);
  if (hub === 1 && modules.length === state.deck.modules.length) return state;
  return { ...state, deck: { ...state.deck, modules, ...(state.deck.hubs?.[hub] ?? {}) } };
}

function kindOf(state: LiveState, module: string): ModuleKind {
  return state.deck.modules.find((m) => m.id === module)?.kind ?? (module.split(":")[0] as ModuleKind);
}

/** The control last touched, the same object while it is the same control: a fader reports dozens
 * of times a second and a new object each time re-selected it in the window (2026-10-15). */
function touched(state: LiveState, module: string, kind: ControlRef["kind"], index: number): ControlRef {
  const t = state.lastTouched;
  if (t && t.module === module && t.kind === kind && t.index === index) return t;
  const hub = state.deck.modules.find((m) => m.id === module)?.hub;
  return hub && hub > 1 ? { module, kind, index, hub } : { module, kind, index };
}

function reduce(state: LiveState, ev: DeckEvent): LiveState {
  switch (ev.type) {
    case "snapshot":
      // the faders' places as the engine knows them; a newer move wins
      return { ...state, deck: ev.deck, faders: { ...(ev.deck.faders ?? {}), ...state.faders } };
    case "keyDown":
    case "keyUp": {
      const pressedKeys = { ...state.pressedKeys, [controlKey(ev.module, ev.index)]: ev.type === "keyDown" };
      const lastTouched = ev.type === "keyDown" ? touched(state, ev.module, kindOf(state, ev.module), ev.index) : state.lastTouched;
      return { ...state, pressedKeys, lastTouched };
    }
    case "fader":
      return {
        ...state,
        faders: { ...state.faders, [controlKey(ev.module, ev.index)]: ev.value },
        lastTouched: touched(state, ev.module, "faders", ev.index),
      };
    case "knob":
    case "roller": {
      const key = controlKey(ev.module, ev.index);
      return {
        ...state,
        counters: { ...state.counters, [key]: (state.counters[key] ?? 0) + ev.delta },
        pulses: { ...state.pulses, [key]: (state.pulses[key] ?? 0) + 1 },
        lastTouched: touched(state, ev.module, ev.type === "knob" ? "knobs" : "rollers", ev.index),
      };
    }
    case "knobDown":
    case "knobUp":
      return {
        ...state,
        pressedKeys: { ...state.pressedKeys, [controlKey(ev.module, ev.index)]: ev.type === "knobDown" },
        lastTouched: touched(state, ev.module, "knobs", ev.index),
      };
    case "dial": {
      const key = controlKey(ev.module, ev.index ?? 0);
      return {
        ...state,
        counters: { ...state.counters, [key]: (state.counters[key] ?? 0) + ev.delta },
        lastTouched: touched(state, ev.module, "dial", ev.index ?? 0),
      };
    }
    case "dialDown":
    case "dialUp":
      return {
        ...state,
        pressedKeys: { ...state.pressedKeys, [controlKey(ev.module, ev.index ?? 0)]: ev.type === "dialDown" },
        lastTouched: touched(state, ev.module, "dial", ev.index ?? 0),
      };
  }
}

/** Snapshot once, then follow `deck://event`. Works in a plain browser too (empty deck). */
/** Several deck events at once: applied in one go, so the window draws once per screen frame. */
function reduceAll(state: LiveState, events: DeckEvent[]): LiveState {
  return events.reduce(reduce, state);
}

export function useDeck(): LiveState {
  const [state, dispatch] = useReducer(reduceAll, empty);
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    // a fader reports ~25 times a second and each report redrew the whole window (WebKit could
    // not keep up, 2026-10-15): events wait for the next screen frame and go in together
    let queued: DeckEvent[] = [];
    let frame = 0;
    const flush = () => {
      frame = 0;
      const batch = queued;
      queued = [];
      dispatch(batch);
    };
    listen<DeckEvent>("deck://event", (e) => {
      (window as unknown as { __deckEvent?: () => void }).__deckEvent?.();
      deckTouched();
      queued.push(e.payload);
      if (!frame) frame = requestAnimationFrame(flush);
    }).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    invoke<DeckSnapshot>("deck_snapshot").then((deck) => dispatch([{ type: "snapshot", deck }]));
    return () => {
      cancelled = true;
      if (frame) cancelAnimationFrame(frame);
      unlisten?.();
    };
  }, []);
  return state;
}
