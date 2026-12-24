import { api, FX_GROUPS, FX_PENDING, FX_RETIRED, themeTitle, THEMES, type FxKind, type FxLayer } from "./engine";

// What the scenes' panel (LookScenes.tsx) and the dev mixer of elements (DeckLook.tsx) share.

/** Elements taken off the lists (owner, 2026-10-28: the pumpkins looked ugly, the frames round the
 * lanterns cheap, and the scenes of the presets taken off); shown only where one is still on. */
export const GONE: FxKind[] = ["pumpkins", "carved", "code", "ink", "impasto", "orbit", "vinyl",
  // his pass through the elements (2026-10-28): backgrounds cover aquarium, haunted landscape, ukiyo-e moon;
  // blocks frames and light, stone frames; light gold, chrome, crystal; presses heart on like, firework (for
  // New Year's Eve), color bloom
  "cover", "haunt", "ukiyo", "frames", "stone", "gold", "chrome", "crystal", "heart", "firework", "bloom", "flip", "finish"];
/** The lights on the icons offered with the keys' style, one at a time. */
export const LIGHTS = ((FX_GROUPS.find((g) => g.group === "light")?.kinds ?? []) as FxKind[]).filter((k) => !FX_RETIRED.includes(k) && !FX_PENDING.includes(k) && !GONE.includes(k));

/** Looks being tried as presets (owner, 2026-10-29): one per `x-<name>.wgsl` in the shader folder, named in its `trials.json`;
 * only where trial layers run (a test build, `living_trials`). */
export type Trial = { id: string; name: string; layers: FxLayer[] };
let trials: Trial[] = [];
export const loadTrials = (): Promise<Trial[]> =>
  api.livingTrials().then(
    (list) => (trials = (Array.isArray(list) ? list : []).map(([kind, name]) => ({ id: `trial:${kind}`, name, layers: [{ kind: kind as FxKind }] }))),
    () => trials,
  );
export const themeOf = (id: string | null) => THEMES.find((x) => x.id === id) ?? trials.find((x) => x.id === id);
export const themeName = (id: string) => trials.find((x) => x.id === id)?.name ?? themeTitle(id);
