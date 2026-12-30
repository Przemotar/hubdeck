// Pure logic of the settings window, tested without Tauri: control ids, module placement, texts.
// Run with `pnpm test` in app/.

import { describe, expect, it } from "vitest";
import { canRun, controlId, editor, hasState, hubRainbow, inSeason, inSeasonFirst, outOfSeason, pageReachable, presetLights, PRESETS_HIDDEN, pressable, RAINBOW_MS, SEASONS, seasonDates, THEMES, withMonitorNames, showsOn, startShows } from "./engine";
import { stateOfHub, type EngineState } from "./engine";
import { clampToGrid, detachedKinds, keysOfKind, ownedKey, placeModules, rotatedSize, stageBox } from "./layout";
import { actionName, BUILT_IN_LANGUAGES, languageTemplate, localizeAction, localizeError, localizeGame, localizePreset, setLanguage, specialKeyName, t } from "./i18n";
import { ofHub, reduceAll, type DeckSnapshot, type HubInfo, type LiveState, type ModuleInfo, type ModuleKind } from "./deck";
import slotTable from "./slots.generated.json";
import { installedMatches } from "./installed";
import { pageSources } from "./pages";

const mod = (kind: ModuleInfo["kind"], slot: string | null): ModuleInfo => ({ id: `${kind}:x`, kind, serial: "x", firmware: null, slot });

describe("control ids (mirror profile::control_id and Gesture::suffix)", () => {
  it("adds the page only to keys and the gesture as a suffix", () => {
    expect(controlId("keys", 4)).toBe("keys.4");
    expect(controlId("keys", 4, "p1")).toBe("p1/keys.4");
    expect(controlId("dial", 0, "p1")).toBe("dial");
    expect(controlId("knobs", 1, "p1", "hold")).toBe("knobs.1:hold");
    expect(controlId("keys", 2, "p1", "double")).toBe("p1/keys.2:double");
  });

  it("knows which controls press and which actions have a state", () => {
    expect(pressable("keys") && pressable("dial") && pressable("knobs")).toBe(true);
    expect(pressable("faders") || pressable("rollers")).toBe(false);
    expect(hasState("core.mic")).toBe(true);
    expect(hasState("com.example.plugin/count")).toBe(true);
    expect(hasState("core.launch")).toBe(false);
  });
});

describe("module placement", () => {
  it("keeps a saved placement and fits the grid", () => {
    const placed = placeModules([mod("base", null), mod("keys", "2-3")], { "keys@2-3": { col: 0, row: 3, rotation: 0 } });
    expect(placed).toHaveLength(1);
    expect(placed[0]).toMatchObject({ col: 0, row: 3, rotation: 0, source: "user" });
  });

  it("turns footprints and clamps positions", () => {
    expect(rotatedSize("keys", 90)).toEqual([3, 4]);
    expect(rotatedSize("keys", 180)).toEqual([4, 3]);
    // a module may hang over the base's edge but keeps a cell on it
    expect(clampToGrid(3, 5, 4, 3)).toEqual([3, 5]);
    expect(clampToGrid(-9, 9, 4, 3)).toEqual([-3, 5]);
    expect(clampToGrid(0, -2, 3, 4)).toEqual([0, -2]);
  });

  it("puts a module without a known slot somewhere free", () => {
    const placed = placeModules([mod("dial", null), mod("knobs", null)], {});
    expect(placed).toHaveLength(2);
    const [a, b] = placed;
    const overlap = a.col < b.col + b.cols && b.col < a.col + a.cols && a.row < b.row + b.rows && b.row < a.row + a.rows;
    expect(overlap).toBe(false);
  });

  it("places a module in a connector the official app leaves out, hanging over the edge (#4)", () => {
    // keys in 1-1-1 next to faders, knobs and the dial, as on Zendeman's deck: no guess on top of the faders
    const placed = placeModules([mod("keys", "1-1-1"), mod("faders", "2-3"), mod("knobs", "1-3-4"), mod("dial", "1-4-1")], {});
    const keys = placed.find((p) => p.module.kind === "keys")!;
    expect([keys.col, keys.row, keys.rotation, keys.source]).toEqual([2, 0, 90, "table"]);
    expect(keys.col + keys.cols).toBe(5);
    // every module in every connector has a place
    const kinds: ModuleInfo["kind"][] = ["keys", "faders", "knobs", "dial", "rollers"];
    const slots = ["1-1-1", "1-1-2", "1-1-3", "1-1-4", "1-2-1", "1-2-2", "1-2-3", "1-2-4", "1-3-1", "1-3-2", "1-3-3", "1-3-4", "1-4-1", "1-4-2", "1-4-3", "2-1", "2-2", "2-3", "2-4", "3-1", "3-2", "3-3", "4-1", "4-2", "4-3", "4-4"];
    for (const kind of kinds) for (const slot of slots) expect(placeModules([mod(kind, slot)], {})[0].source, `${kind}@${slot}`).toBe("table");
  });
});

describe("two modules of a kind", () => {
  it("a new module's slot-table place never covers one the user arranged (2026-11-01)", () => {
    // his dial moved by hand where the slot table puts knobs in 1-3-3
    const dial = { ...mod("dial", "1-3-4"), id: "dial:x" };
    const knobs1 = { ...mod("knobs", "1-4-3"), id: "knobs:A" };
    const knobs2 = { ...mod("knobs", "1-3-3"), id: "knobs:B", first: 3 };
    const table = placeModules([knobs2], {})[0];
    const saved = { "dial@1-3-4": { col: table.col, row: table.row, rotation: 0 as const }, "knobs@1-4-3": { col: 0, row: 0, rotation: 0 as const } };
    const placed = placeModules([dial, knobs1, knobs2], saved);
    const d = placed.find((p) => p.module.id === "dial:x")!;
    const k = placed.find((p) => p.module.id === "knobs:B")!;
    expect(d.source).toBe("user");
    expect(k.source).toBe("guess");
    const overlap = !(k.col + k.cols <= d.col || d.col + d.cols <= k.col || k.row + k.rows <= d.row || d.row + d.rows <= k.row);
    expect(overlap).toBe(false);
    // the order stays the kinds' order
    expect(placed.map((p) => p.module.kind)).toEqual(["dial", "knobs", "knobs"]);
  });
});

describe("texts", () => {
  it("uses English unless Polish is picked, with Polish plurals", () => {
    setLanguage("en");
    expect(t("topbar.modules", { count: 1 })).toBe("1 module");
    expect(t("topbar.modules", { count: 3 })).toBe("3 modules");
    setLanguage("pl");
    expect(t("topbar.modules", { count: 1 })).toBe("1 moduł");
    expect(t("topbar.modules", { count: 2 })).toBe("2 moduły");
    expect(t("topbar.modules", { count: 5 })).toBe("5 modułów");
    expect(t("topbar.modules", { count: 12 })).toBe("12 modułów");
    expect(t("topbar.modules", { count: 22 })).toBe("22 moduły");
    expect(localizeGame("mole", "name", "Mole")).toBe("Krety");
    expect(localizeGame("unknown", "name", "Unknown")).toBe("Unknown");
    setLanguage("en");
  });

  it("uses a language file of the user's own, English for what it leaves out (Discussions #3)", () => {
    const ja = {
      name: "日本語",
      strings: { "topbar.settings": "設定", "topbar.modules": { other: "{count} 個のモジュール" }, "topbar.plugins": 42 },
      actions: { "core.nextPage": { name: "次のページ" } },
      groups: { Media: "メディア" },
      presets: { cs2: { name: "CS2 日本語" } },
      games: { mole: { name: "モグラ" } },
      keys: { PlayPause: "再生/一時停止" },
    };
    setLanguage("ja", ja);
    expect(t("topbar.settings")).toBe("設定");
    expect(t("topbar.modules", { count: 1 })).toBe("1 個のモジュール");
    expect(t("topbar.plugins")).toBe("Plugins");
    expect(t("topbar.calibrate")).toBe("Calibrate keys");
    expect(actionName({ id: "core.nextPage", name: "Next page" })).toBe("次のページ");
    expect(actionName({ id: "core.previousPage", name: "Previous page" })).toBe("Previous page");
    expect(localizeAction({ id: "x", name: "X", group: "Media", description: "d", inputs: [], params: [], icon: "" }).group).toBe("メディア");
    expect(localizePreset({ id: "cs2", name: "CS2", description: "e" } as never).name).toBe("CS2 日本語");
    expect(localizeGame("mole", "name", "Mole")).toBe("モグラ");
    expect(specialKeyName("PlayPause")).toBe("再生/一時停止");
    expect(localizeError("this plugin is encrypted for Elgato's Stream Deck app; other apps cannot read it")).toContain("encrypted");
    setLanguage("ja");
    expect(t("topbar.settings")).toBe("Settings");
    setLanguage("en");
  });

  it("has Japanese for every English text, with the same {words}", async () => {
    const ja = await BUILT_IN_LANGUAGES.ja.load();
    const en = languageTemplate([], [], []).strings as Record<string, unknown>;
    const text = (v: unknown) => (typeof v === "string" ? v : ((v as { other?: string })?.other ?? ""));
    const words = (v: unknown) => [...text(v).matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
    const missing = Object.keys(en).filter((k) => !(k in ja.strings));
    expect(missing, "add these to app/src/locales/ja.json").toEqual([]);
    const differ = Object.keys(en).filter((k) => words(en[k]) !== words(ja.strings[k]));
    expect(differ).toEqual([]);
    setLanguage("ja", ja);
    expect(t("topbar.settings")).toBe("設定");
    expect(t("topbar.modules", { count: 3 })).toBe("3 個のモジュール");
    setLanguage("en");
  });

  it("makes a language file with every English text", () => {
    const file = languageTemplate([{ id: "core.nextPage", name: "Next page", group: "HubDeck", description: "d", inputs: [], params: [{ key: "k", label: "L", type: "select", options: [["a", "A"]] } as never], icon: "" }], [], [{ id: "mole", name: "Mole", about: "a" }]);
    expect(file.strings["topbar.settings"]).toBe("Settings");
    expect(file.actions?.["core.nextPage"]).toEqual({ name: "Next page", description: "d", params: { k: { label: "L", options: { a: "A" } } } });
    expect(file.groups).toEqual({ HubDeck: "HubDeck" });
    expect(file.games?.mole?.name).toBe("Mole");
  });

  it("names the special keys for people, in both languages", () => {
    setLanguage("en");
    expect(specialKeyName("PlayPause")).toBe("Play/Pause");
    expect(specialKeyName("NumSubtract")).toBe("Num −");
    expect(specialKeyName("Num5")).toBe("Num 5");
    expect(specialKeyName("F13")).toBe("F13");
    setLanguage("pl");
    expect(specialKeyName("PrevTrack")).toBe("Poprzedni utwór");
    // no Polish of its own: the English name
    expect(specialKeyName("NumAdd")).toBe("Num +");
    setLanguage("en");
  });
});

describe("several hubs", () => {
  const hub = (id: string, turn: number, more = {}) => ({ id, name: null, attached: true, refused: false, leftOut: 0, same: false, orientation: null, turn, turnOverride: null, ...more });
  const live = (modules: ModuleInfo[], hubs?: HubInfo[]) => ({ deck: { modules, orientation: null, turn: 0, turnOverride: null, unresponsive: [], paused: false, hubs } }) as unknown as LiveState;

  it("draws every module in every slot whole, whichever way its hub is turned", () => {
    const pairs = Object.keys(slotTable).filter((k) => k.includes("@"));
    expect(pairs.length).toBeGreaterThan(100);
    for (const pair of pairs) {
      const [kind, slot] = pair.split("@");
      const placed = placeModules([mod(kind as ModuleKind, slot)], {});
      expect(placed[0].source).toBe("table");
      for (const turn of [0, 90, 180, 270]) {
        const [x, y, w, h] = stageBox(placed, turn).box;
        const [cos, sin] = [Math.round(Math.cos((turn * Math.PI) / 180)), Math.round(Math.sin((turn * Math.PI) / 180))];
        // the board's corners and the module's, turned round the board's middle
        for (const p of [placed[0], { col: -0.2, row: -0.2, cols: 4.4, rows: 6.4 }])
          for (const [cx, cy] of [[p.col, p.row], [p.col + p.cols, p.row], [p.col, p.row + p.rows], [p.col + p.cols, p.row + p.rows]].map(([c, r]) => [c * 100 - 200, r * 100 - 300])) {
            const at = [200 + cx * cos - cy * sin, 300 + cx * sin + cy * cos];
            expect(at[0] >= x && at[0] <= x + w && at[1] >= y && at[1] <= y + h, `${pair} at ${turn}: ${at} in ${[x, y, w, h]}`).toBe(true);
          }
      }
    }
  });

  it("leaves one hub's deck as it is and shows one of several alone", () => {
    const one = live([mod("keys", "2-3")]);
    expect(ofHub(one, "h-1")).toBe(one);
    const two = live([{ ...mod("keys", "2-3"), hub: "h-1" }, { ...mod("dial", "1-3-4"), hub: "h-1" }, { ...mod("keys", "3-3"), id: "keys:2", hub: "h-2" }], [hub("h-1", 270), hub("h-2", 90)]);
    // the dial of hub 1 is not one that is missing on hub 2
    const hub2 = ofHub(two, "h-2").deck;
    expect(detachedKinds(hub2.modules, { "dial@1-3-4": { col: 0, row: 0, rotation: 0 } }, hub2.elsewhere)).toEqual([]);
    expect(ofHub(two, null).deck).toMatchObject({ turn: 270, modules: [{ kind: "keys" }, { kind: "dial" }], elsewhere: ["keys"] });
    expect(ofHub(two, "h-2").deck).toMatchObject({ turn: 90, modules: [{ id: "keys:2" }], elsewhere: ["keys", "dial"] });
    // the one picked is off, or handed back to its firmware: the first that is there
    const off = live(two.deck.modules.slice(2), [hub("h-1", 270, { attached: false }), hub("h-2", 90), hub("h-9", 0, { refused: true })]);
    for (const id of ["h-1", "h-9", null]) expect(ofHub(off, id).deck.turn).toBe(90);
    // modules before their base
    expect(ofHub(live(two.deck.modules, [hub("h-1", 0), hub("h-2", 180, { attached: false })]), "h-2").deck.turn).toBe(180);
  });

  it("numbers every control as its own hub's profile has it", () => {
    const start = live([]);
    const modules = [{ ...mod("keys", "2-3"), id: "keys:1", first: 0, own: 0, hub: "h-1" }, { ...mod("keys", "2-3"), id: "keys:2", first: 15, own: 0, hub: "h-2" }, { ...mod("faders", "1-1-3"), id: "faders:2", first: 5, own: 0, hub: "h-2" }];
    const deck = { ...start.deck, modules, hubs: [hub("h-1", 0), hub("h-2", 0)], faders: { "faders:2#6": 40 } } as DeckSnapshot;
    const seen = reduceAll(start, [{ type: "snapshot", deck }, { type: "keyDown", module: "keys:2", index: 17 }, { type: "fader", module: "faders:2", index: 9, value: 70 }]);
    expect(seen.deck.modules.map((m) => [m.first, m.onDeck])).toEqual([[0, 0], [0, 15], [0, 5]]);
    expect(seen.pressedKeys).toEqual({ "keys:2#2": true });
    expect(seen.faders).toEqual({ "faders:2#1": 40, "faders:2#4": 70 });
    expect(seen.lastTouched).toEqual({ module: "faders:2", kind: "faders", index: 4 });
    // with one hub nothing is numbered anew: a second keys module goes on from the first's
    const one = { ...start.deck, hubs: undefined, modules: [{ ...mod("keys", "2-3"), id: "keys:2", first: 15 }] } as DeckSnapshot;
    const alone = reduceAll(start, [{ type: "snapshot", deck: one }, { type: "keyDown", module: "keys:2", index: 17 }]);
    expect(alone.deck).toBe(one);
    expect(alone.pressedKeys).toEqual({ "keys:2#17": true });
  });

  it("shows each hub its own profile, page and profiles, and a try only where it is", () => {
    const profile = (id: string, of?: string) => ({ id, name: id, apps: [], ...(of ? { hub: of } : {}) });
    const on = (id: string, active: string, more = {}) => ({ id, name: null, active, fallback: active, home: active, autoApp: null, page: null, same: false, own: [], ...more });
    const state = { profiles: [profile("desk"), profile("desk-2", "h-2"), profile("draft", "h-2")], active: "desk", page: "tools", trying: "draft", hubs: [on("h-1", "desk", { page: "tools" }), on("h-2", "draft")] } as unknown as EngineState;
    expect(stateOfHub(state, "h-1")).toMatchObject({ active: "desk", page: "tools", trying: null, profiles: [{ id: "desk" }] });
    expect(stateOfHub(state, "h-2")).toMatchObject({ active: "draft", page: null, trying: "draft", profiles: [{ id: "desk-2" }, { id: "draft" }] });
    // it wears the first one's profile: the first one's profiles are its choice
    const same = { ...state, hubs: [state.hubs![0], on("h-2", "desk", { same: true, page: "tools" })] } as EngineState;
    expect(stateOfHub(same, "h-2")).toMatchObject({ active: "desk", page: "tools", profiles: [{ id: "desk" }] });
    // one hub: the very same object
    const one = { ...state, hubs: undefined };
    expect(stateOfHub(one, undefined)).toBe(one);
  });
});

describe("owned modules that are not attached", () => {
  const at = { col: 0, row: 0, rotation: 0 as const };
  it("lists remembered and owned kinds without an attached module, once per kind", () => {
    const saved = { "faders@1-1-3": at, "keys@2-3": at, "keys@1-1-1": at, [ownedKey("dial")]: at };
    expect(detachedKinds([mod("keys", "2-3")], saved)).toEqual(["faders", "dial"]);
    expect(detachedKinds([], saved)).toEqual(["keys", "faders", "dial"]);
    expect(keysOfKind(saved, "keys").sort()).toEqual(["keys@1-1-1", "keys@2-3"]);
    expect(ownedKey("rollers")).toBe("rollers@owned");
  });
});

describe("engine messages in Polish", () => {
  it("translates known messages and keeps the rest", () => {
    setLanguage("pl");
    expect(localizeError('cannot open "notes.txt": not found')).toBe("Nie można otworzyć „notes.txt”: not found");
    expect(localizeError("stopped (exit code: 1)")).toBe("zatrzymana (kod 1)");
    expect(localizeError("Install vJoy to use the deck as a joystick: https://x")).toBe("Zainstaluj vJoy, aby używać decka jako joysticka: https://x");
    expect(localizeError("something new")).toBe("something new");
    setLanguage("en");
    expect(localizeError("pick a game first")).toBe("pick a game first");
  });
});


describe("HubDeck's rainbow", () => {
  it("goes round with the clock like the engine's (leds::rainbow_rgb)", () => {
    expect(hubRainbow(0)).toBe("rgb(255, 0, 0)");
    expect(hubRainbow(RAINBOW_MS / 3)).toBe("rgb(0, 255, 0)");
    expect(hubRainbow(RAINBOW_MS)).toBe("rgb(255, 0, 0)");
  });
});

import { readable } from "./components/DeckView";

describe("captions of dimmed lights", () => {
  it("keep the hue at full brightness", () => {
    expect(readable("#0a1a33")).toBe("#5b9bff");
    const lifted = readable("#081a10")!;
    expect(parseInt(lifted.slice(1, 3), 16) + parseInt(lifted.slice(3, 5), 16) + parseInt(lifted.slice(5, 7), 16)).toBeGreaterThan(300);
    expect(readable("#05100a")).toBeUndefined(); // nearly off: the caption keeps its own light color
    expect(readable("#000000")).toBeUndefined();
    expect(readable(null)).toBeUndefined();
  });
});

describe("a page nothing on the deck opens (owner's pick 1a, 2026-10-16)", () => {
  const b = (action: string, params: Record<string, unknown> = {}) => ({ action, params });
  const pages = [{ id: "p1" }, { id: "p2" }];
  it("counts Next on the page before, Previous on the one after and Go to page anywhere", () => {
    expect(pageReachable({ pages, controls: {} }, null)).toBe(true);
    expect(pageReachable({ pages, controls: {} }, "p1")).toBe(false);
    expect(pageReachable({ pages, controls: { "keys.14": b("core.nextPage") } }, "p1")).toBe(true);
    expect(pageReachable({ pages, controls: { "keys.14": b("core.nextPage") } }, "p2")).toBe(false);
    expect(pageReachable({ pages, controls: { "p2/keys.10": b("core.previousPage") } }, "p1")).toBe(true);
    expect(pageReachable({ pages, controls: { "p1/keys.3": b("core.page", { page: "p2" }) } }, "p2")).toBe(true);
  });
  it("counts a dial, knob or roller stepping through the pages, from anywhere", () => {
    // the dial is the same on every page, so one Next or Previous binding reaches them all
    expect(pageReachable({ pages, controls: { dial: b("core.nextPage") } }, "p1")).toBe(true);
    expect(pageReachable({ pages, controls: { dial: b("core.nextPage") } }, "p2")).toBe(true);
    expect(pageReachable({ pages, controls: { "knobs.0": b("core.previousPage") } }, "p1")).toBe(true);
    expect(pageReachable({ pages, controls: { "knobs.0": b("core.previousPage") } }, "p2")).toBe(true);
    expect(pageReachable({ pages, controls: { "rollers.0": b("core.nextPage") } }, "p2")).toBe(true);
    // a hold on the key before it opens the page too, but only the one after it
    expect(pageReachable({ pages, controls: { "keys.14:hold": b("core.nextPage") } }, "p1")).toBe(true);
    expect(pageReachable({ pages, controls: { "keys.14:hold": b("core.nextPage") } }, "p2")).toBe(false);
  });
});

describe("questions before something that cannot be undone", () => {
  // window.confirm in HubDeck's window returns a promise an `if` takes as yes (a profile was
  // deleted without a question, 2026-10-18): confirmed() from confirm.ts waits for the answer
  it("never uses window.confirm", () => {
    const sources = import.meta.glob(["./**/*.{ts,tsx}", "!./demo/**", "!./**/*.test.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;
    expect(Object.keys(sources).length).toBeGreaterThan(10);
    expect(Object.entries(sources).filter(([, text]) => text.includes("window.confirm(")).map(([file]) => file)).toEqual([]);
  });
  // the system's dialogs only through confirm.ts: a test copy must never show one on the owner's
  // screen (2026-10-23)
  it("opens the system's dialogs only through confirm.ts", () => {
    const sources = import.meta.glob(["./**/*.{ts,tsx}", "!./demo/**", "!./**/*.test.ts", "!./confirm.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;
    expect(Object.entries(sources).filter(([, text]) => text.includes("@tauri-apps/plugin-dialog")).map(([file]) => file)).toEqual([]);
  });
});

describe("seasons (owner, 2026-11-27: out of season a preset folds, it does not go)", () => {
  it("knows a season inside one year and over the new year", () => {
    expect(inSeason(SEASONS.halloween, new Date(2026, 9, 1))).toBe(true);
    expect(inSeason(SEASONS.halloween, new Date(2026, 10, 5))).toBe(true);
    expect(inSeason(SEASONS.halloween, new Date(2026, 10, 6))).toBe(false);
    expect(inSeason(SEASONS.christmas, new Date(2026, 11, 1))).toBe(true);
    expect(inSeason(SEASONS.christmas, new Date(2027, 0, 6))).toBe(true);
    expect(inSeason(SEASONS.christmas, new Date(2027, 0, 7))).toBe(false);
    expect(inSeason(SEASONS.christmas, new Date(2026, 10, 30))).toBe(false);
    expect(inSeason(SEASONS.winter, new Date(2028, 1, 29))).toBe(true);
    expect(inSeason(SEASONS.winter, new Date(2027, 2, 1))).toBe(false);
  });
  it("folds a seasonal preset and its upright copy out of season, never a plain one", () => {
    const nov27 = new Date(2026, 10, 27);
    expect(outOfSeason("halloween-hill", nov27)).toBe(true);
    expect(outOfSeason("halloween-hill-up", nov27)).toBe(true);
    expect(outOfSeason("halloween-hill", new Date(2026, 9, 20))).toBe(false);
    expect(outOfSeason("snowfall", nov27)).toBe(true);
    expect(outOfSeason("snowfall", new Date(2026, 11, 2))).toBe(false);
    expect(outOfSeason("japan-tokyo-rain", nov27)).toBe(false);
    // autumn folds in December (owner, 2026-11-28)
    expect(outOfSeason("poland-autumn", nov27)).toBe(false);
    expect(outOfSeason("poland-hunt-up", new Date(2026, 11, 1))).toBe(true);
    expect(outOfSeason("poland-autumn", new Date(2027, 8, 1))).toBe(false);
    expect(outOfSeason("christmas-first-star", new Date(2026, 11, 1))).toBe(false);
    expect(outOfSeason("winter-aurora", nov27)).toBe(true);
    // Christmas to Jan 6, New Year's Eve from Dec 27 to Jan 2
    expect(outOfSeason("christmas-gingerbread", nov27)).toBe(true);
    expect(outOfSeason("christmas-gingerbread", new Date(2027, 0, 6))).toBe(false);
    expect(outOfSeason("newyear-midnight", new Date(2026, 11, 26))).toBe(true);
    expect(outOfSeason("newyear-midnight", new Date(2026, 11, 27))).toBe(false);
    expect(outOfSeason("newyear-midnight", new Date(2027, 0, 2))).toBe(false);
    expect(outOfSeason("newyear-midnight", new Date(2027, 0, 3))).toBe(true);
  });
  it("puts the presets in their season first, the rest in their order (owner, 2026-11-28)", () => {
    const list = ["japan-tokyo-rain", "matrix-rain", "christmas-first-star", "winter-aurora", "halloween-hill"].map((id) => ({ id }));
    const dec2 = new Date(2026, 11, 2);
    expect(inSeasonFirst(list, dec2).map((x) => x.id)).toEqual(["christmas-first-star", "winter-aurora", "japan-tokyo-rain", "matrix-rain", "halloween-hill"]);
    expect(inSeasonFirst(list, new Date(2026, 6, 1)).map((x) => x.id)).toEqual(list.map((x) => x.id));
  });
  it("has another light on the edge for every two presets side by side, at any time of the year (owner, 2026-12-22)", () => {
    const hue = (hex: string) => {
      const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
      const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
      return (60 * (max === r ? (g - b) / d + 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4)) % 360;
    };
    const offered = THEMES.filter((th) => !PRESETS_HIDDEN.has(th.id));
    for (const day of [new Date(2026, 6, 1), new Date(2026, 8, 20), new Date(2026, 9, 20), new Date(2026, 11, 2), new Date(2026, 11, 29), new Date(2027, 1, 1)]) {
      const shown = [offered.filter((th) => !outOfSeason(th.id, day)), offered.filter((th) => outOfSeason(th.id, day))];
      for (const row of [inSeasonFirst(shown[0], day), shown[1]]) {
        row.slice(1).forEach((th, i) => {
          const [a, b] = [row[i], th].map((x) => hue(presetLights(x.id)![0]));
          const apart = Math.min(Math.abs(a - b), 360 - Math.abs(a - b));
          expect(apart, `${day.toDateString()}: ${row[i].id} and ${th.id}`).toBeGreaterThan(25);
        });
      }
    }
  });
  it("says a season's dates in the window's language", () => {
    expect(seasonDates("halloween", "en")).toBe("Oct 1 – Nov 5");
    expect(seasonDates("christmas", "pl")).toMatch(/^1 gru – 6 sty$/);
  });
});

describe("the monitors' own names beside their numbers", () => {
  const options: [string, string][] = [["all", "Wszystkie monitory"], ["1", "Monitor 1"], ["2", "Monitor 2"]];
  it("stay numbers until the monitors answer, and where one gives no name", () => {
    expect(withMonitorNames(options, [])).toEqual(options);
    expect(withMonitorNames(options, [{ value: "1", label: "DELL U2723QE" }, { value: "2", label: "" }])).toEqual([["all", "Wszystkie monitory"], ["1", "Monitor 1: DELL U2723QE"], ["2", "Monitor 2"]]);
  });
  it("give a monitor past the listed ones its own line, in the window's language", () => {
    expect(withMonitorNames([["1", "モニター 1"]], [{ value: "1", label: "" }, { value: "4", label: "LG" }])).toEqual([["1", "モニター 1"], ["4", "モニター 4: LG"]]);
  });
});

describe("the lists of installed apps (#28: they ended at H)", () => {
  const apps = Array.from({ length: 400 }, (_, i) => ({ name: `${String.fromCharCode(65 + Math.floor((i * 26) / 400))} app ${i}`, target: `C:/a${i}.exe`, exe: `C:/a${i}.exe`, source: "startMenu" }));
  it("show every app, to the last letter", () => {
    const shown = installedMatches(apps, "");
    expect(shown).toHaveLength(400);
    expect(shown[399].name).toMatch(/^Z/);
  });
  it("narrow by the search and leave out the apps listed above them", () => {
    const z = installedMatches(apps, "  z APP ");
    expect(z.length > 0 && z.every((i) => i.name.startsWith("Z"))).toBe(true);
    expect(installedMatches(apps, "", (i) => i.name.startsWith("A")).some((i) => i.name.startsWith("A"))).toBe(false);
    expect(installedMatches(null, "")).toEqual([]);
  });
});

describe("a new page copied from another (#20)", () => {
  it("offers the pages that have keys, the main one called like its profile", () => {
    const b = { action: "core.launch", params: {}, look: {} };
    const p = { id: "d", name: "Everyday desk", version: 1, apps: [], pages: [{ id: "t", name: "Tools" }, { id: "e", name: "Empty" }], controls: { "keys.0": b, dial: b, "t/keys.3:hold": b } } as unknown as Parameters<typeof pageSources>[0];
    expect(pageSources(p).map((s) => [s.key, s.page, s.name])).toEqual([
      ["d/", null, "Everyday desk"],
      ["d/t", "t", "Tools"],
    ]);
    expect(pageSources({ ...p, controls: { dial: b } } as unknown as typeof p)).toEqual([]);
  });
});

describe("presets a card cannot run (DirectX 12 without Vulkan)", () => {
  it("leaves out only the presets with such a layer", () => {
    const ids = (out: string[]) => THEMES.filter((th) => canRun(th, out)).map((th) => th.id);
    const gone = THEMES.map((th) => th.id).filter((id) => !ids(["midnightriver", "gingerbread"]).includes(id));
    expect(gone.sort()).toEqual(["christmas-gingerbread", "newyear-midnight"]);
    expect(ids([])).toHaveLength(THEMES.length);
  });
});

describe("edits of what is stored (a panel left open never puts an old copy back)", () => {
  it("makes each edit on what is stored now, one after another", async () => {
    let stored: Record<string, number> = { keys: 2, name: 0 };
    const wait = () => new Promise((r) => setTimeout(r, 2));
    const edit = editor(
      async () => (await wait(), stored),
      async (v) => (await wait(), void (stored = v)),
    );
    const first = edit((v) => ({ ...v, name: 1 }));
    const second = edit((v) => ({ ...v, edge: 5 }));
    stored = { ...stored, keys: 12 };
    await Promise.all([first, second]);
    expect(stored).toEqual({ keys: 12, name: 1, edge: 5 });
  });
  it("goes on after one that failed", async () => {
    let stored = 1;
    let fail = true;
    const edit = editor(async () => stored, async (v: number) => {
      if (fail) throw new Error("disk full");
      stored = v;
    });
    await expect(edit((v) => v + 1)).rejects.toThrow("disk full");
    fail = false;
    await edit((v) => v + 1);
    expect(stored).toBe(2);
  });
});

describe("a new key's label", () => {
  it("is the whole name where two lines hold it", async () => {
    const { startLabel } = await import("./engine");
    expect(["Open windows", "Someone's here", "Show / hide source", "Remove from this playlist", "Volume", "Seek in a player", "Stream title and game", "Replay buffer on / off", "Multi action switch"].map(startLabel)).toEqual(["Open windows", "Someone's here", "Show / hide source", "Remove", "Volume", "Seek in a player", "Stream title", "Replay buffer", "Multi action switch"]);
    expect(startLabel("Go to page (x)")).toBe("Go to page");
  });
});

describe("calibration's arrows", () => {
  it("move the drawing the way the user sees, however the keys module stands", async () => {
    const { inPanel } = await import("./components/Calibration");
    // a module turned clockwise by a quarter has its columns running down: to the user's right is up its rows
    expect(inPanel(1, 0, 0)).toEqual([1, 0]);
    expect(inPanel(1, 0, 90)).toEqual([0, -1]);
    expect(inPanel(0, 1, 90)).toEqual([1, 0]);
    expect(inPanel(1, 0, 180)).toEqual([-1, 0]);
    expect(inPanel(1, 0, -90)).toEqual([0, 1]);
    expect(inPanel(0, -1, 450)).toEqual(inPanel(0, -1, 90));
  });
});

describe("a hold or a double press on the key's picture", () => {
  const hold = (action: string, params = {}, shows?: "held" | "stays" | "no") => showsOn("hold", { action, params, look: { shows } });
  it("says the same as the engine (stacked.rs)", () => {
    expect([hold("core.monitor", { press: "open" }), hold("core.nowPlaying"), hold("core.clock", { press: "stopwatchReset" }), hold("core.live")]).toEqual(["no", "no", "no", "no"]);
    expect([hold("core.clock"), hold("core.clock", { press: "none" }), hold("core.clock", {}, "no")]).toEqual(["held", "held", "no"]);
    expect([hold("core.monitor", {}, "held"), hold("core.monitor", {}, "stays"), hold("core.hotkey", {}, "held")]).toEqual(["held", "stays", "no"]);
    expect([showsOn("double", { action: "core.clock", params: {}, look: { shows: "held" } }), showsOn("tap", { action: "core.clock", params: {}, look: { shows: "held" } })]).toEqual(["stays", "no"]);
  });
  it("starts a new one so that it shows, but a song's key skips", () => {
    expect([startShows("hold", "core.monitor"), startShows("double", "core.clock"), startShows("hold", "core.nowPlaying"), startShows("hold", "core.hotkey"), startShows("tap", "core.clock")]).toEqual(["held", "stays", "no", undefined, undefined]);
  });
});
