import { describe, expect, it } from "vitest";
import fixture from "./demo/fixture.json";
import { actionFits, newBinding, onKey, stepKey, stepsOnPress, type ActionDef } from "./engine";

const actions = fixture.catalog.actions as unknown as ActionDef[];
const def = (id: string) => actions.find((a) => a.id === id)!;

describe("one step of a turning action on a plain key", () => {
  it("is for what is turned by a step: volumes, brightness, scroll; not for what a press does another way", () => {
    expect(actions.filter(stepsOnPress).map((a) => a.id).sort()).toEqual(["core.brightness", "core.camera", "core.lamp", "core.monitorVolume", "core.scroll", "core.volume", "ha.brightness", "midi.cc", "obs.volume", "streamlabs.volume"]);
    expect(actionFits(def("core.brightness"), "keys")).toBe(true);
    expect(actionFits(def("core.brightness"), "base")).toBe(false);
  });
  it("says its step in the label, and takes it off again", () => {
    const volume = def("core.volume");
    const game = { ...newBinding(volume), look: { label: "Game", icon: "volume-2" } };
    const up = stepKey(volume, game, 1, { step: 5 });
    expect(up).toMatchObject({ params: { turnOnPress: 1, step: 5 }, look: { label: "Game +5 %", icon: "volume-2" } });
    const down = stepKey(volume, up, -1);
    expect(down).toMatchObject({ params: { turnOnPress: -1, step: 5 }, look: { label: "Game −5 %", icon: "volume-1" } });
    const mute = stepKey(volume, down, 0);
    expect(mute.look.label).toBe("Game");
    expect("turnOnPress" in mute.params).toBe(false);
    expect(stepKey(def("obs.volume"), newBinding(def("obs.volume")), 1).look.label).toMatch(/\+1 dB$/);
    expect(stepKey(def("core.scroll"), { action: "core.scroll", params: { amount: 3 }, look: { label: "Down" } }, -1).look.label).toBe("Down −3");
  });
  it("on a key what is only turned steps from the start; on a knob a press is a press again", () => {
    const light = def("core.brightness");
    expect(onKey(light, newBinding(light), "keys").params.turnOnPress).toBe(1);
    expect(onKey(def("core.volume"), newBinding(def("core.volume")), "keys").params.turnOnPress).toBeUndefined();
    const key = stepKey(def("core.volume"), newBinding(def("core.volume")), 1);
    expect(onKey(def("core.volume"), key, "knobs").params.turnOnPress).toBeUndefined();
    expect(onKey(def("core.hotkey"), newBinding(def("core.hotkey")), "keys").params.turnOnPress).toBeUndefined();
  });
});
