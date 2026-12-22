import { describe, expect, it } from "vitest";
import { keyPanels, keysModuleOf, keysModules, withLook } from "./editing";
import type { ModuleInfo } from "./deck";
import type { Look } from "./engine";

describe("Paste look", () => {
  it("carries colors, the light and the style, keeps the label, icon and picture", () => {
    const to = { label: "Mute", icon: "mic", bg: "#000000", led: "#ff0000", image: "a.png" };
    const from: Look = { label: "Other", icon: "music", bg: "#123456", fg: "#ffffff", led: "#00ff00", ledEffect: "breathing", style: "glass" };
    expect(withLook(to, from)).toEqual({ label: "Mute", icon: "mic", image: "a.png", bg: "#123456", fg: "#ffffff", led: "#00ff00", ledEffect: "breathing", style: "glass" });
  });
  it("a color the copied control leaves unset is unset here too (its look, not a mix)", () => {
    expect(withLook({ bg: "#000000", iconColor: "#ff00ff" }, { fg: "#ffffff" })).toEqual({ fg: "#ffffff" });
  });
});

describe("the full editor's key panels", () => {
  const mod = (kind: ModuleInfo["kind"], first?: number): ModuleInfo => ({ id: `${kind}:${first}`, kind, serial: "x", firmware: null, slot: null, first });
  it("only the attached keys modules, the second alone too: it keeps its numbers", () => {
    expect(keysModules([mod("base", 0), mod("keys", 0)])).toEqual([0]);
    expect(keysModules([mod("keys", 15), mod("keys", 0)])).toEqual([0, 1]);
    expect(keysModules([mod("keys", 15), mod("dial", 0)])).toEqual([1]);
  });
  it("without a keys module, and in an old snapshot without numbers: keys 1-15", () => {
    expect(keysModules([mod("base", 0), mod("knobs", 3)])).toEqual([0]);
    expect(keysModules([mod("keys")])).toEqual([0]);
  });
  it("a panel for each module, in the module's order, on the page", () => {
    const [first, second] = keyPanels(null, [0, 1]);
    expect([first.length, first[0], first[14]]).toEqual([15, "keys.0", "keys.14"]);
    expect([second.length, second[0], second[14]]).toEqual([15, "keys.15", "keys.29"]);
    expect(keyPanels("p2", [1]).map((ids) => ids[5])).toEqual(["p2/keys.20"]);
  });
  it("tells which module a key is on", () => {
    expect(["keys.0", "keys.14", "keys.15", "p2/keys.29"].map(keysModuleOf)).toEqual([0, 0, 1, 1]);
  });
});
