import { describe, expect, it } from "vitest";
import { follow } from "./follow";

const tick = () => new Promise((r) => setTimeout(r));
const setup = () => {
  const seen: string[] = [];
  let say: (v: string) => void = () => {};
  let answer: (v: string) => void = () => {};
  let unlistened = 0;
  const stop = follow<string>(
    async (on) => ((say = on), () => void unlistened++),
    () => new Promise((r) => (answer = r)),
    (v) => seen.push(v),
  );
  return { seen, stop, say: (v: string) => say(v), answer: (v: string) => answer(v), unlistened: () => unlistened };
};

describe("follow", () => {
  it("shows the answer, then each change", async () => {
    const f = setup();
    await tick();
    f.answer("rainbow");
    await tick();
    f.say("orange");
    expect(f.seen).toEqual(["rainbow", "orange"]);
  });
  it("an answer older than a change does not cover it", async () => {
    const f = setup();
    await tick();
    f.say("orange");
    f.answer("rainbow");
    await tick();
    expect(f.seen).toEqual(["orange"]);
  });
  it("is quiet once stopped", async () => {
    const f = setup();
    await tick();
    f.stop();
    f.answer("rainbow");
    f.say("orange");
    await tick();
    expect(f.seen).toEqual([]);
    expect(f.unlistened()).toBe(1);
  });
});
