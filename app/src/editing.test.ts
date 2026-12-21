import { describe, expect, it } from "vitest";
import { keyPanels, withLook } from "./editing";
import type { Binding, Look } from "./engine";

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
  const key: Binding = { action: "core.hotkey", params: {}, look: {} };
  it("one module and nothing on keys 16-30: one panel of keys 1-15, in the module's order", () => {
    const panels = keyPanels({ "keys.0": key, "keys.14": key }, null, 15);
    expect(panels.length).toBe(1);
    expect(panels[0][0]).toBe("keys.0");
    expect(panels[0][14]).toBe("keys.14");
  });
  it("a second module attached: a second panel of keys 16-30, bound or not", () => {
    const panels = keyPanels({ "keys.0": key }, null, 30);
    expect(panels.length).toBe(2);
    expect(panels[1][0]).toBe("keys.15");
    expect(panels[1][14]).toBe("keys.29");
  });
  it("a binding on keys 16-30 of this page shows the second panel without the module", () => {
    expect(keyPanels({ "keys.0": key, "keys.20": key }, null, 15).length).toBe(2);
    expect(keyPanels({ "keys.0": key, "p2/keys.20": key }, null, 15).length).toBe(1);
    expect(keyPanels({ "p2/keys.20": key }, "p2", 15)[1][5]).toBe("p2/keys.20");
  });
  it("other gestures of keys 16-30 do not count (the editor changes the press)", () => {
    expect(keyPanels({ "keys.20:hold": key }, null, 15).length).toBe(1);
  });
});
