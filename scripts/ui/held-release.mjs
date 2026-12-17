// A key's release goes to what was pressed, whatever the deck shows by then (2026-12-17). A test copy of its
// own (virtual modules, never the focus, nothing runs on this computer): the log says which action each half
// of a press ran.
//   keys.0 on the main page "talk while held", keys.0 on the second page another "while held" action;
//   the page changes while keys.0 is down; then a hold with "talk while held" under it.
//   node scripts/ui/held-release.mjs [path to hubdeck.exe]    # default: the test build
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-held-release");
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
  const r = await fetch(`http://127.0.0.1:${read("api-http-port")}/api/${route}`, {
    method: body ? "POST" : "GET",
    headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" },
    body: body ? JSON.stringify(body) : undefined,
  });
  const answer = await r.json();
  if (!r.ok) throw new Error(`${route}: ${JSON.stringify(answer)}`);
  return answer;
};
const log = () => (fs.existsSync(path.join(dir, "logs", "hubdeck.log")) ? fs.readFileSync(path.join(dir, "logs", "hubdeck.log"), "utf8") : "");
// the actions run since `from`, as the test copy logs them instead of running them
const ran = (from) => [...log().slice(from).matchAll(/test copy: (\S+) not run/g)].map((m) => m[1]);
const key = (index, gesture) => api("test/input", { kind: "keys", index, gesture, value: 1 });

const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir }, stdio: "ignore" });
try {
  for (let i = 0; i < 80 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
  await sleep(3000);
  const look = (label) => ({ label });
  const talk = { action: "core.mic", params: { mode: "pushToTalk" }, look: look("Talk") };
  const made = await api("profiles", {
    name: "Held release",
    pages: [{ id: "two", name: "Two" }],
    controls: {
      "keys.0": talk,
      "keys.1": { action: "core.page", params: { page: "two" }, look: look("Two") },
      "keys.2": { action: "core.hotkey", params: { keys: "F13" }, look: look("Tap") },
      "keys.2:hold": talk,
      "two/keys.0": { action: "obs.mute", params: { mode: "pushToTalk", input: "Mic" }, look: look("OBS") },
      "two/keys.1": { action: "core.page", params: { page: "" }, look: look("Back") },
    },
  });
  await api(`profiles/${made.profile?.id ?? made.id}/activate`, {});
  await sleep(1500);
  const half = async (name, steps, wanted) => {
    const from = log().length;
    for (const s of steps) {
      if (typeof s === "number") await sleep(s);
      else await key(...s);
      await sleep(250);
    }
    const got = ran(from);
    check(name, JSON.stringify(got) === JSON.stringify(wanted), got.join(", ") || "nothing");
  };
  await half("a press and its release on one page", [[0, "down"], [0, "up"]], ["core.mic", "core.mic"]);
  await half("the page changes while the key is down: its release is still the microphone's", [[0, "down"], [1, "press"], [0, "up"]], ["core.mic", "core.mic"]);
  await half("the other page's key has its own press and release", [[0, "down"], [0, "up"]], ["obs.mute", "obs.mute"]);
  await half("a release without a press here runs nothing", [[0, "up"]], []);
  await key(1, "press");
  await sleep(400);
  await half("talk while held under a hold ends with the key", [[2, "down"], 700, [2, "up"]], ["core.mic", "core.mic"]);
  await half("the same key's tap", [[2, "press"]], ["core.hotkey"]);
} finally {
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exitCode = failed ? 1 : 0;
