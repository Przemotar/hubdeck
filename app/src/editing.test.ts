import { describe, expect, it } from "vitest";
import { audioChoices, withLook } from "./editing";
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

describe("Audio devices in the picker", () => {
  const twins = [{ id: "{a}", name: "Speakers (USB Audio)" }, { id: "{b}", name: "Speakers (USB Audio)" }, { id: "{c}", name: "Headphones" }];
  it("one name for two devices: each has a value of its own", () => {
    expect(audioChoices(twins, "").map((c) => [c.value, c.label])).toEqual([["{a}", "Speakers (USB Audio) · 1"], ["{b}", "Speakers (USB Audio) · 2"], ["Headphones", "Headphones"]]);
  });
  it("what a key has saved stays picked: a name, or an id", () => {
    expect(audioChoices(twins, "Speakers (USB Audio)")[0].value).toBe("Speakers (USB Audio)");
    expect(audioChoices(twins, "{c}")[2].value).toBe("{c}");
  });
});
