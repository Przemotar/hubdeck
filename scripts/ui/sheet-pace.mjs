// How smooth it is to go into the open windows and out again, on a test copy with his own profiles (virtual modules, off
// screen): from a press to the first new picture, the pictures of the change, the longest stop in it. Three rounds each.
//   node scripts/ui/sheet-pace.mjs [hubdeck.exe] [page] [key]      page: the page's id with the action on its key (fun, 3)
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { chromium } from "playwright-core";
import { screenClean } from "./screen.mjs";

const [exe = "target/test-build/release/hubdeck.exe", page = "fun", key = "3"] = process.argv.slice(2);
const dir = path.join(os.tmpdir(), "hubdeck-sheet-pace"), real = path.join(process.env.APPDATA, "dev.hubdeck.app"), PORT = 9498;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
for (const f of ["profiles", "images", "settings.json", "placements.json", "pet.json", "taste.json", "shader-dir.txt"]) if (fs.existsSync(path.join(real, f))) fs.cpSync(path.join(real, f), path.join(dir, f), { recursive: true });
const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ ...settings, autoSwitch: false }));
const app = spawn(path.resolve(exe), [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
const end = (code) => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), console.log("his screen:", ...screenClean(dir)), process.exit(code));
setTimeout(() => (console.log("FAIL  over 80 s"), end(1)), 80000);
try {
  for (let i = 0; i < 160 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(250);
  let browser;
  for (let i = 0; i < 60 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => sleep(250).then(() => null));
  await sleep(4000);
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
  const tap = async (i) => (await api("POST", "test/input", { kind: "keys", index: i, gesture: "down" }), api("POST", "test/input", { kind: "keys", index: i, gesture: "up" }));
  const film = async (press, ms) => {
    let last = (await api("GET", "deck/keys")).jpeg;
    const from = Date.now(), at = [];
    if (press !== null) await tap(press);
    while (Date.now() - from < ms) {
      const { jpeg } = await api("GET", "deck/keys");
      if (jpeg && jpeg !== last) (at.push(Date.now() - from), (last = jpeg));
      await sleep(8);
    }
    return at;
  };
  const tell = (name, at) => {
    // the change itself takes 650 ms; what comes after it is the windows' own pace (a still one gives no new picture)
    const first = at.filter((v) => v < 1000), turn = [0, ...at.filter((v) => v < 650)], stop = turn.slice(1).map((v, i) => [v - turn[i], turn[i]]).sort((a, b) => b[0] - a[0])[0] ?? [0, 0];
    console.log(`${name.padEnd(26)} first ${String(at[0] ?? "-").padStart(4)} ms, ${turn.length - 1} pictures in the 650 ms of the change (${first.length} in 1 s), longest stop in it ${stop[0]} ms, at ${stop[1]}`);
  };
  await tap(14);
  await sleep(1500);
  console.log("page:", (await api("GET", "state")).page);
  tell("standing, nothing pressed", await film(null, 1500));
  for (let i = 0; i < 3; i++) {
    tell("into the windows", await film(Number(key), 1500));
    await sleep(1200);
    tell("out, a window picked", await film(6, 1500));
    await sleep(800);
  }
  tell("back to the main page", await film(14, 1500));
  end(0);
} catch (e) {
  console.log("FAIL ", e.message.split("\n")[0]);
  end(1);
}
