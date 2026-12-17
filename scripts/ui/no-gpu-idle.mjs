// A PC without a graphics card HubDeck can use, its profile with a scene that needs one: the keys stand still, so
// nothing is to be drawn over and over (session 55, 2026-12-17: the keys were put together anew 20 times a second).
// A test copy of its own (virtual modules, never the focus).
//   node scripts/ui/no-gpu-idle.mjs [path to hubdeck.exe]    # default: the test build
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-no-gpu-idle");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
let failed = 0;
const check = (name, ok, detail) => {
  if (!ok) failed++;
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`);
};
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = async (route, body) => {
  const r = await fetch(`http://127.0.0.1:${read("api-http-port")}/api/${route}`, { method: body ? "POST" : "GET", headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body ? JSON.stringify(body) : undefined });
  const a = await r.json();
  if (!r.ok) throw new Error(`${route}: ${JSON.stringify(a)}`);
  return a;
};
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_NO_GPU: "1" }, stdio: "ignore" });
try {
  for (let i = 0; i < 80 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
  await sleep(2000);
  const made = await api("profiles", { name: "Scene", effects: { layers: [{ kind: "fuji" }] }, controls: { "keys.0": { action: "core.mic", params: {}, look: { label: "Mic" } } } });
  const id = made.profile?.id ?? made.id;
  const same = await api("profiles", { name: "Plain", controls: { "keys.0": { action: "core.mic", params: {}, look: { label: "Mic" } } } });
  const plain = same.profile?.id ?? same.id;
  await api(`profiles/${id}/activate`, {});
  check("the profile has the scene", !!(await api(`profiles/${id}`)).effects?.layers?.length);
  // the copy's processor time over 20 s, with the scene and with the same keys without it
  const cpu = () => Number(execFileSync("powershell", ["-NoProfile", "-Command", `[string]((Get-Process -Name '${path.basename(exe, ".exe")}' | Where-Object { $_.Path -eq '${exe}' -and $_.StartTime -gt (Get-Date).AddMinutes(-5) } | Measure-Object CPU -Sum).Sum).ToString([Globalization.CultureInfo]::InvariantCulture)`], { encoding: "utf8" }));
  const busy = async () => {
    await sleep(4000);
    const at = cpu();
    await sleep(20000);
    return ((cpu() - at) / 20) * 100;
  };
  // the start's own work first (profiles made for the installed apps, the window); then in turns
  await sleep(40000);
  const seen = { scene: [], plain: [] };
  for (const [what, which] of [["plain", plain], ["scene", id], ["plain", plain], ["scene", id]]) {
    await api(`profiles/${which}/activate`, {});
    seen[what].push(await busy());
  }
  const show = (l) => l.map((v) => v.toFixed(2)).join(", ");
  check("keys that stand still cost nothing more", Math.min(...seen.scene) < Math.max(...seen.plain) + 1, `${show(seen.scene)} % of a core with the scene, ${show(seen.plain)} without`);
} catch (e) {
  failed++;
  console.log("stopped:", e.message);
} finally {
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exitCode = failed ? 1 : 0;
