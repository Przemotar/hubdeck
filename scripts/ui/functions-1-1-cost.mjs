// What the functions of 1.1 cost: the program without them and the one with them run side by side as hidden test copies, so both
// have the same load of the computer around them, and each function is measured on the deck in the second while the first stays
// as it is. Several rounds each, the median and the spread; a difference inside the spread of two equal copies is noise.
//   node scripts/ui/functions-1-1-cost.mjs <the program before> [the program after] [seconds a round] [rounds]
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { copy, lamps, root, sleep, testBuild } from "./hidden-copy.mjs";

const [before, after = testBuild, seconds = 20, rounds = 6] = process.argv.slice(2);
const usage = (pids) =>
  JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", `@(Get-Process -Id ${pids.join(",")} | ForEach-Object { @{id=$_.Id; cpu=$_.TotalProcessorTime.TotalSeconds; mb=$_.PrivateMemorySize64/1MB; threads=$_.Threads.Count; at=[DateTime]::UtcNow.Ticks/1e7} }) | ConvertTo-Json -Compress`], { encoding: "utf8" }));
const sorted = (a) => [...a].sort((x, y) => x - y);
const mid = (a) => ((s) => (s[(s.length - 1) >> 1] + s[s.length >> 1]) / 2)(sorted(a));
const say = (a, n = 2) => `${mid(a).toFixed(n)} (${sorted(a)[0].toFixed(n)} to ${sorted(a).at(-1).toFixed(n)})`;

const plain = Array.from({ length: 15 }, (_, i) => [`keys.${i}`, "core.media", { command: "playPause" }, { label: `Key ${i}` }]);
for (let i = 0; i < 3; i++) plain.push([`knobs.${i}`, "core.volume", { target: "system" }, { label: `Knob ${i}` }]);
plain.push(["dial", "core.volume", { target: "system" }, { label: "Volume" }]);

const stand = await lamps();
const files = { "secrets.json": { "hue:127.0.0.1:18443": "stand-in-key" } };
// with a level made up, a volume's turn draws as it does on the deck and touches no sound: what any turning costs
const env = { HUBDECK_SAMPLE_LEVEL: "0.35" };
const a = await copy(before, "cost-before", 9477, { files, env }), b = await copy(after, "cost-after", 9478, { files, env });
const rows = [];
try {
  await a.put(plain), await b.put(plain);
  console.log("quiet after the start: 90 s");
  await sleep(90000);
  /** `busy`: something done to the second copy all the while. */
  const measure = async (what, busy) => {
    const cpu = [[], []], gap = [], heard = stand.heard.length;
    let mb = [], threads = [];
    for (let r = 0; r < Number(rounds); r++) {
      const s = usage([a.app.pid, b.app.pid]);
      const until = Date.now() + seconds * 1000;
      while (Date.now() < until) busy ? (await busy(), await sleep(100)) : await sleep(until - Date.now());
      const e = usage([a.app.pid, b.app.pid]);
      const of = (list, c) => list.find((u) => u.id === c.app.pid);
      const load = [a, b].map((c) => (100 * (of(e, c).cpu - of(s, c).cpu)) / (of(e, c).at - of(s, c).at));
      load.forEach((l, i) => cpu[i].push(l));
      gap.push(load[1] - load[0]);
      mb = [a, b].map((c) => of(e, c).mb), (threads = [a, b].map((c) => of(e, c).threads));
    }
    const row = { what, before: say(cpu[0]), after: say(cpu[1]), more: say(gap), mb: mb.map((v) => v.toFixed(1)).join(" / "), threads: threads.join(" / "), lamps: stand.heard.length - heard };
    rows.push(row);
    console.log(JSON.stringify(row));
  };
  const only = async (list) => (await b.put(plain), await b.put(list), await sleep(5000));

  await measure("none of them on the deck");
  await measure("a volume turned 8 times a second, to compare", () => b.input("knobs", 1, "turn", Math.random() < 0.5 ? 1 : -1));
  const file = path.join(b.dir, "n.txt"), clips = path.join(b.dir, "clips");
  fs.mkdirSync(clips);
  await only([["keys.0", "core.counter", { name: "n", file }, { label: "n" }], ["knobs.0", "core.counter", { name: "n" }, {}]]);
  await measure("counter, on the deck");
  await measure("counter, turned 8 times a second", () => b.input("knobs", 0, "turn", 1));
  await only([["keys.0", "core.monitor", { metric: "cpu" }, {}], ["keys.1", "core.monitor", { metric: "ram" }, {}]]);
  await measure("two older monitors on keys, to compare");
  await only([["keys.0", "core.monitor", { metric: "net" }, {}], ["keys.1", "core.monitor", { metric: "disk" }, {}]]);
  await measure("network and disk on keys");
  await only([["keys.0", "core.live", { source: "battery", device: "" }, {}]]);
  await measure("battery on a key");
  await only([["keys.0", "core.clip", { with: "other", keys: "F13", folder: clips }, {}], ["keys.1", "core.windowTo", { where: "left" }, {}]]);
  await measure("clip and a window's place, on the deck");
  await b.input("keys", 0, "press");
  await measure("clip, waiting for its file", async () => (await sleep(1000), b.input("keys", 0, "press")));
  await only([["knobs.0", "core.lamp", { lamp: "elgato:127.0.0.1:19123" }, {}]]);
  await measure("a lamp, on the deck");
  await measure("a lamp, turned 8 times a second (Elgato)", () => b.input("knobs", 0, "turn", Math.random() < 0.5 ? 1 : -1));
  await only([["knobs.0", "core.lamp", { lamp: "hue:127.0.0.1:18443/grouped_light/g1" }, {}]]);
  await measure("a room, turned 8 times a second (Hue)", () => b.input("knobs", 0, "turn", Math.random() < 0.5 ? 1 : -1));
  await only([]);
  await measure("none again, after all of them");
} finally {
  await a.end(), await b.end();
  stand.end();
}
fs.mkdirSync(path.join(root, "logs"), { recursive: true });
fs.writeFileSync(path.join(root, "logs", "functions-1-1-cost.json"), JSON.stringify(rows, null, 1));
console.log("processor: per cent of one core, median (least to most) of the rounds; memory: private MB, before / after");
