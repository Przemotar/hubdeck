// Every scene of the window's list on the real deck, one after the other: the running HubDeck tries a draft with his keys over it, some
// presses are played, and the log's `deck:` line of the last ten seconds says the rate, the drawing, the sending and the size.
// Nothing of his changes: the draft is discarded and his profile comes back.
//   node scripts/deck-scenes.mjs [id,id...]      # ~17 s a scene; mean processor of HubDeck beside each
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const root = path.resolve(import.meta.dirname, ".."), win = process.platform === "win32", sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const data = win ? path.join(process.env.APPDATA, "dev.hubdeck.app") : path.join(os.homedir(), "Library/Application Support/dev.hubdeck.app");
const log = win ? path.join(process.env.LOCALAPPDATA, "dev.hubdeck.app/logs/hubdeck.log") : path.join(os.homedir(), "Library/Logs/dev.hubdeck.app/hubdeck.log");
const read = (f) => fs.readFileSync(path.join(data, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then(async (r) => { const j = await r.json(); if (!r.ok) throw new Error(`${url}: ${JSON.stringify(j).slice(0, 300)}`); return j; });
const source = fs.readFileSync(path.join(root, "app/src/engine.ts"), "utf8");
const hidden = new Set([...source.match(/PRESETS_HIDDEN = new Set\(\[(.*?)\]/s)[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]));
const themes = source.slice(source.indexOf("export const THEMES"), source.indexOf("\n];", source.indexOf("export const THEMES")));
const only = process.argv[2]?.split(",");
const scenes = [...themes.matchAll(/id: "([^"]+)",\s*layers: (\[[\s\S]*?\]),?\n/g)].map((m) => ({ id: m[1], layers: Function(`return ${m[2]}`)() })).filter((s) => (only ? only.includes(s.id) : !hidden.has(s.id)));
// processor time so far in seconds, of HubDeck alone (macOS, Linux)
const cpu = () => {
  if (win) return 0;
  const line = execFileSync("ps", ["-Ao", "time=,command="], { encoding: "utf8" }).split("\n").find((l) => /MacOS\/hubdeck --hidden|\/hubdeck --hidden/.test(l) && !/--guard/.test(l));
  return line ? line.trim().split(/\s+/)[0].replace(",", ".").split(":").reduce((a, v) => a * 60 + Number(v), 0) : 0;
};
const state = await api("GET", "state"), own = await api("GET", `profiles/${state.active}`);
let bad = 0;
for (const s of scenes) {
  let id;
  try {
    id = (await api("POST", "profiles", { name: `scene ${s.id}`, controls: Object.fromEntries(Object.entries(own.controls).filter(([k]) => !k.includes("/"))), draft: true, effects: { layers: s.layers, theme: s.id } })).profile.id;
    await api("POST", `profiles/${id}/try`);
    await sleep(5500);
    const from = fs.statSync(log).size, before = cpu(), at = Date.now();
    for (let i = 0; i < 5; i++) (await api("POST", "effects/press", { key: (i * 4) % 15 }).catch(() => {}), await sleep(2300));
    const share = (100 * (cpu() - before)) / ((Date.now() - at) / 1000), text = fs.readFileSync(log).subarray(from).toString("utf8");
    const line = text.split("\n").filter((l) => / deck: /.test(l)).at(-1)?.split("deck: ")[1] ?? "no line (stands still)";
    const [, keys, ms, send, kb, dial] = /keys ([\d.]+)\/s.*?\(([\d.]+) ms to draw.*?; ([\d.]+) to send, (\d+) KB.*?dial ([\d.]+)\/s/.exec(line) ?? [];
    const wrong = text.split("\n").filter((l) => /\[(WARN|ERROR)\]|panicked/.test(l));
    const ok = Number(keys) >= 23 && !wrong.length;
    if (!ok) bad++;
    console.log(`${ok ? "ok  " : "LOOK"} ${s.id.padEnd(24)} keys ${keys}/s  draw ${ms} ms  send ${send} ms  ${kb} KB  dial ${dial}/s  cpu ${share.toFixed(1)} %${wrong.length ? `  ${wrong[0].slice(0, 200)}` : ""}${keys ? "" : `  ${line}`}`);
  } catch (e) {
    bad++;
    console.log(`LOOK ${s.id}: ${e.message}`);
  } finally {
    if (id) await api("POST", `drafts/${id}/discard`).catch((e) => console.log(`draft ${id} not discarded: ${e.message}`));
  }
}
await api("POST", "try/end").catch(() => {});
console.log(`back on ${(await api("GET", "state")).active === state.active ? "his profile" : "ANOTHER PROFILE"}; ${bad} of ${scenes.length} to look at`);
process.exit(bad ? 1 : 0);
