import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import shared from "../src-tauri/src/engine/sdcatalog.json";
import fixture from "./demo/fixture.json";
import { newBinding, type ActionDef } from "./engine";
import { search } from "./find";
import { setLanguage } from "./i18n";
import { ALSO_CALLED, PLUGIN_FOR, pluginOffers, READY, readyAction, readyOf } from "./words";

const actions = fixture.catalog.actions as unknown as ActionDef[];
const all = () => [
  ...readyOf(actions).map((r) => ({ id: r.row, title: r.def.name, where: "", words: r.words, icon: "", order: 0 })),
  ...actions.map((a) => ({ id: a.id, title: a.name, where: a.group, words: ALSO_CALLED[a.id] ?? "", icon: "", order: 1 })),
];
const first = (q: string) => search(all(), q)[0]?.id;
afterEach(() => setLanguage("en"));

describe("what people call things elsewhere leads to what HubDeck has", () => {
  it.each([
    ["volume mixer", "core.volume#appVolume"],
    ["window mover", "core.windowTo"],
    ["world clock", "core.clock#worldClock"],
    ["cpu temp", "core.monitor#cpuTemp"],
    ["weather", "core.live#weather"],
    ["stopwatch", "core.clock#stopwatch"],
    ["speaker mute", "core.volume#speakerMute"],
    ["audio switcher", "core.audioDevice"],
    ["soundboard", "core.sound"],
    ["countdown", "core.timer"],
    ["steam", "core.game"],
    ["philips hue", "core.lamp"],
    ["key light", "core.lamp"],
    ["mouse battery", "core.live#battery"],
    ["webcam", "core.camera"],
    ["death counter", "core.counter"],
    ["shadowplay", "core.clip"],
    ["network speed", "core.monitor#net"],
    ["pogoda", "core.live#weather"],
    ["mikser głośności", "core.volume#appVolume"],
    ["wycisz głośnik", "core.volume#speakerMute"],
    ["stoper", "core.clock#stopwatch"],
    ["天気", "core.live#weather"],
    ["音量ミキサー", "core.volume#appVolume"],
  ])("%s", (query, id) => expect(first(query)).toBe(id));

  it("every word is of an action that exists, every choice is one it has", () => {
    const ids = new Set(actions.map((a) => a.id));
    expect(Object.keys(ALSO_CALLED).filter((id) => !ids.has(id))).toEqual([]);
    expect(readyOf(actions).length).toBe(READY.length);
  });

  it("a ready one puts its choice and its own name on the key, a plain id nothing", () => {
    setLanguage("pl");
    const weather = newBinding(readyAction(actions, "core.live#weather")!);
    expect(weather).toMatchObject({ action: "core.live", params: { source: "weather" }, look: { label: "Pogoda", icon: "cloud-sun" } });
    expect(newBinding(readyAction(actions, "core.live")!).params.source).toBe("url");
  });
});

describe("the plugin for what HubDeck does not have", () => {
  const tried = shared.tried as Record<string, string>;
  const on = (platform: string) => vi.stubGlobal("navigator", { platform, userAgent: "" });
  beforeEach(() => on("Win32"));
  afterEach(() => vi.unstubAllGlobals());
  it.each(["MacIntel", "Linux x86_64"])("none is offered where they were not tried: %s", (platform) => {
    on(platform);
    expect(pluginOffers(actions)).toEqual([]);
  });
  it("each was tried on Windows and works", () => expect(PLUGIN_FOR.filter((p) => !tried[p.id]?.includes("Windows"))).toEqual([]));
  it("found by the program's name", () => {
    const offer = (q: string) => search(pluginOffers(actions), q, 1)[0]?.plugin.id;
    expect(offer("discord")).toBe("me.amankhanna.oadiscord");
    expect(offer("discord mixer")).toBe("cz.danol.discordmixer");
    // nobody tried one that works: no plugin is named
    expect(offer("voicemod")).toBeUndefined();
    expect(offer("voicemeeter")).toBeUndefined();
  });
  it("not offered once it is installed", () => {
    const mine = [{ id: "me.amankhanna.oadiscord/mute" } as ActionDef];
    expect(search(pluginOffers(mine), "discord", 1)[0].plugin.id).toBe("cz.danol.discordmixer");
  });
});
