// Pure logic of the settings window, tested without Tauri: control ids, module placement, texts.
// Run with `pnpm test` in app/.

import { describe, expect, it } from "vitest";
import { controlId, splitHub, hubsShowing, moveHub, moveOldHubIds, oldHubMoves, edgeOn, withEdgeOn, seenFrom, shownOn, type EngineState, type Profile, hasState, hubRainbow, inSeason, inSeasonFirst, outOfSeason, pageReachable, pressable, RAINBOW_MS, SEASONS, seasonDates } from "./engine";
import { clampToGrid, detachedKinds, keysOfKind, ownedKey, placeModules, placementKey, rotatedSize } from "./layout";
import { actionName, BUILT_IN_LANGUAGES, languageTemplate, localizeAction, localizeError, localizeGame, localizePreset, setLanguage, specialKeyName, t } from "./i18n";
import { hubName, hubsOf, hubView, type LiveState, type ModuleInfo } from "./deck";

const mod = (kind: ModuleInfo["kind"], slot: string | null): ModuleInfo => ({ id: `${kind}:x`, kind, serial: "x", firmware: null, slot });

describe("more than one hub", () => {
  const a = [mod("base", "1-4-4"), mod("keys", "1-1-1")];
  const b = [mod("base", "1-4-4"), mod("keys", "1-1-1"), mod("faders", "4-2")].map((m) => ({ ...m, id: `${m.id}2`, hub: 2 }));
  const live = { deck: { modules: [...b, ...a] } } as LiveState;

  it("shows one hub at a time", () => {
    expect(hubsOf(live.deck.modules)).toEqual([1, 2]);
    expect(hubsOf([])).toEqual([1]);
    expect(hubView(live, 2).deck.modules).toEqual(b);
    expect(hubView(live, 1).deck.modules).toEqual(a);
    // one hub: the very same state, nothing draws again
    const one = { deck: { modules: a } } as LiveState;
    expect(hubView(one, 1)).toBe(one);
    // each hub's base lies and is turned on its own
    const two = { deck: { modules: [...b, ...a], orientation: "horizontal", turn: 270, turnOverride: null, hubs: { 1: { orientation: "horizontal", turn: 270, turnOverride: null }, 2: { orientation: "vertical", turn: 90, turnOverride: 90 } } } } as unknown as LiveState;
    expect(hubView(two, 2).deck).toMatchObject({ orientation: "vertical", turn: 90, turnOverride: 90 });
    expect(hubView(two, 1).deck).toMatchObject({ orientation: "horizontal", turn: 270, turnOverride: null });
  });

  it("names hubs the user named, and only those", () => {
    const named = { modules: [], hubs: { 1: { orientation: null, turn: 0, turnOverride: null }, 2: { orientation: null, turn: 0, turnOverride: null, name: "Stream" } } } as unknown as LiveState["deck"];
    expect(hubName(named, 2)).toBe("Stream");
    expect(hubName(named, 1)).toBeNull();
    expect(hubName(named, 3)).toBeNull();
    expect(hubName({ modules: [] } as unknown as LiveState["deck"], 1)).toBeNull();
  });

  it("shows and edits the profile the hub in view shows", () => {
    const state = { active: "desk", page: "tools", profiles: [] } as unknown as EngineState;
    // no profile bound to a hub shows: every hub is the deck's, and the state is not copied
    expect(shownOn(state, 2)).toEqual({ profile: "desk", page: "tools" });
    expect(seenFrom(state, 2)).toBe(state);
    expect(hubsShowing(state, "desk", [1, 2])).toEqual([]);
    // Discord's profile took hub 2 over; a hub not listed shows what `0` says
    const split = { ...state, shown: { 0: { profile: "desk", page: "tools" }, 1: { profile: "desk", page: "tools" }, 2: { profile: "discord", page: null } } };
    expect(seenFrom(split, 1)).toBe(split);
    expect(seenFrom(split, 2)).toMatchObject({ active: "discord", page: null });
    expect(shownOn(split, 3)).toEqual({ profile: "desk", page: "tools" });
    expect(hubsShowing(split, "discord", [1, 2, 3])).toEqual([2]);
    expect(hubsShowing(split, "desk", [1, 2, 3])).toEqual([1, 3]);
  });

  it("moves a profile's controls with the hub it is bound to", () => {
    const b = { action: "core.hotkey" } as Profile["controls"][string];
    const p = { id: "p", name: "p", version: 1, apps: [], controls: { "h2/keys.4": b, "h2/tools/keys.0:hold": b, "h2/dial": b, "keys.1": b, "h3/keys.4": { ...b, action: "old" } } } as Profile;
    expect(Object.keys(moveHub(p, 2, 3).controls).sort()).toEqual(["h3/dial", "h3/keys.4", "h3/tools/keys.0:hold", "keys.1"]);
    expect(moveHub(p, 2, 3).controls["h3/keys.4"].action).toBe("core.hotkey");
    expect(Object.keys(moveHub(p, 2, 1).controls).sort()).toEqual(["dial", "h3/keys.4", "keys.4", "tools/keys.0:hold"]);
    // nothing of that hub, or the same hub: the same profile
    expect(moveHub(p, 4, 2)).toBe(p);
    expect(moveHub(p, 2, 2)).toBe(p);
  });

  it("offers to move hub B's controls from before multi-hub to its own ids", () => {
    const b = { action: "core.hotkey" } as Profile["controls"][string];
    // the owner's hubs: hub B's keys were keys.15 .. keys.29, its faders faders.5 .. faders.9
    const modules: ModuleInfo[] = [
      { ...mod("keys", "1-1-1"), id: "keys:KA", hub: 1, first: 0 },
      { ...mod("faders", "2-3"), id: "faders:FA", hub: 1, first: 0 },
      { ...mod("keys", "1-1-3"), id: "keys:KB", hub: 2, first: 0, wasFirst: 15 },
      { ...mod("faders", "4-2"), id: "faders:FB", hub: 2, first: 0, wasFirst: 5 },
    ];
    const controls = { "keys.3": b, "keys.15": b, "keys.29:hold": b, "keys.30": b, "tools/keys.16": b, "faders.5": b, "faders.4": b, "knobs.3": b, "dial.1": b, "h2/keys.1": { ...b, action: "kept" }, "keys.16": b };
    const p = { id: "p", name: "p", version: 1, apps: [], controls } as Profile;
    const moves = oldHubMoves(p, modules);
    expect(moves).toEqual({ "keys.15": "h2/keys.0", "keys.29:hold": "h2/keys.14:hold", "tools/keys.16": "h2/tools/keys.1", "faders.5": "h2/faders.0" });
    const moved = moveOldHubIds(p, moves);
    // an h2/ control already there is never overwritten: keys.16 stays where it was
    expect(moved.controls["h2/keys.1"].action).toBe("kept");
    expect(Object.keys(moved.controls).sort()).toEqual(["dial.1", "faders.4", "h2/faders.0", "h2/keys.0", "h2/keys.1", "h2/keys.14:hold", "h2/tools/keys.1", "keys.16", "keys.3", "keys.30", "knobs.3"]);
    // a hub-2 dial that was dial.1
    expect(oldHubMoves(p, [{ ...mod("dial", "1-4-3"), hub: 2, first: 0, wasFirst: 1 }])).toEqual({ "dial.1": "h2/dial" });
    // no wasFirst (hub 1 really has a second keys module, or never numbered): nothing
    expect(oldHubMoves(p, modules.map((m) => ({ ...m, wasFirst: undefined })))).toEqual({});
    // a profile bound to hub 1 only keeps its ids
    expect(oldHubMoves({ ...p, hubs: [1] }, modules)).toEqual({});
    expect(moveOldHubIds(p, {})).toBe(p);
  });

  it("gives a hub an edge of its own, the others keep the profile's", () => {
    const p = { id: "p", name: "p", version: 1, apps: [], controls: {}, edge: "#ff0000" } as Profile;
    expect(edgeOn(p, 2)).toEqual({ edge: "#ff0000", edgeEffect: undefined, edgeSpeed: undefined });
    const two = withEdgeOn(p, 2, true, { edge: "#00ff00", edgeEffect: "breathing", edgeSpeed: 30 });
    expect(edgeOn(two, 2).edge).toBe("#00ff00");
    expect([edgeOn(two, 1).edge, edgeOn(two, 3).edge, two.edge]).toEqual(["#ff0000", "#ff0000", "#ff0000"]);
    // the profile's own edge (hub 1, and every hub without one) changes, hub 2 keeps its own
    const red = withEdgeOn(two, 1, false, { edge: "#0000ff" });
    expect([red.edge, edgeOn(red, 3).edge, edgeOn(red, 2).edge]).toEqual(["#0000ff", "#0000ff", "#00ff00"]);
    // none of its own any more: back to the profile's, and no empty hubEdges left
    const back = withEdgeOn(red, 2, true, null);
    expect(back.hubEdges).toBeUndefined();
    expect(edgeOn(back, 2).edge).toBe("#0000ff");
  });

  it("arranges each hub on its own", () => {
    expect(placementKey(a[1])).toBe("keys@1-1-1");
    expect(placementKey(b[1])).toBe("h2/keys@1-1-1");
    // hub 1's arrangement does not move hub 2's keys; the slot table still places them
    const saved = { "keys@1-1-1": { col: 0, row: 3, rotation: 0 as const } };
    expect(placeModules(a, saved)[0]).toMatchObject({ row: 3, source: "user" });
    expect(placeModules(b, saved)[0].source).toBe("table");
    expect(placeModules(b, { "h2/keys@1-1-1": { col: 0, row: 2, rotation: 180 } })[0]).toMatchObject({ row: 2, rotation: 180, source: "user" });
    // hub 2's entries are not hub 1's owned modules
    expect(detachedKinds([], { "h2/faders@4-2": { col: 0, row: 0, rotation: 0 } })).toEqual([]);
  });
});

describe("control ids (mirror profile::control_id and Gesture::suffix)", () => {
  it("adds the page only to keys and the gesture as a suffix", () => {
    expect(controlId("keys", 4)).toBe("keys.4");
    expect(controlId("keys", 4, "p1")).toBe("p1/keys.4");
    expect(controlId("dial", 0, "p1")).toBe("dial");
    expect(controlId("knobs", 1, "p1", "hold")).toBe("knobs.1:hold");
    expect(controlId("keys", 2, "p1", "double")).toBe("p1/keys.2:double");
    // another hub (multi-hub): its hub in front of all the rest, as deck.rs and profile.rs make it
    expect(controlId("keys", 4, null, "tap", 2)).toBe("h2/keys.4");
    expect(controlId("keys", 4, "p1", "hold", 2)).toBe("h2/p1/keys.4:hold");
    expect(controlId("dial", 0, "p1", "tap", 3)).toBe("h3/dial");
    expect(controlId("keys", 4, null, "tap", 1)).toBe("keys.4");
    expect(splitHub("h2/p1/keys.4")).toEqual([2, "p1/keys.4"]);
    expect(splitHub("p1/keys.4")).toEqual([1, "p1/keys.4"]);
    expect(splitHub("h1/keys.4")).toEqual([1, "h1/keys.4"]);
    // spellings that are never written name no hub
    for (const id of ["h+2/keys.4", "h02/keys.4", "h0/keys.4", "h/keys.4"]) expect(splitHub(id)).toEqual([1, id]);
    expect(splitHub("h20/keys.4")).toEqual([20, "keys.4"]);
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
  });
  it("puts the presets in their season first, the rest in their order (owner, 2026-11-28)", () => {
    const list = ["japan-tokyo-rain", "matrix-rain", "christmas-first-star", "winter-aurora", "halloween-hill"].map((id) => ({ id }));
    const dec2 = new Date(2026, 11, 2);
    expect(inSeasonFirst(list, dec2).map((x) => x.id)).toEqual(["christmas-first-star", "winter-aurora", "japan-tokyo-rain", "matrix-rain", "halloween-hill"]);
    expect(inSeasonFirst(list, new Date(2026, 6, 1)).map((x) => x.id)).toEqual(list.map((x) => x.id));
  });
  it("says a season's dates in the window's language", () => {
    expect(seasonDates("halloween", "en")).toBe("Oct 1 – Nov 5");
    expect(seasonDates("christmas", "pl")).toMatch(/^1 gru – 6 sty$/);
  });
});
