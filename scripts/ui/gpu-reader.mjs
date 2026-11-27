// NVIDIA readings come from a process of their own (#15: a fault in nvml.dll after a wake ended
// HubDeck 0.2.3): on a test copy (virtual modules, its window hidden, never the focus) the reader
// starts and gives readings, killing it leaves HubDeck running and a new reader comes back, and the
// reader ends when HubDeck does. Needs an NVIDIA card and driver (the owner's PC).
//   node scripts/ui/gpu-reader.mjs [path to hubdeck.exe]    # default: the test build
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-gpu-reader");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const ps = (cmd) => execFileSync("powershell", ["-NoProfile", "-Command", cmd], { encoding: "utf8" }).trim();
/** The reader under HubDeck's process: [pid, private MB] or null. */
const reader = (parent) => {
  const out = ps(`$c = Get-CimInstance Win32_Process -Filter "ParentProcessId=${parent}" | Where-Object { $_.CommandLine -match '--gpu-reader' } | Select-Object -First 1; if ($c) { $p = Get-Process -Id $c.ProcessId; "$($c.ProcessId) $($p.PrivateMemorySize64)" }`);
  if (!out) return null;
  const [pid, bytes] = out.split(/\s+/).map(Number);
  return { pid, mb: bytes / 1048576 };
};
const alive = (pid) => ps(`if (Get-Process -Id ${pid} -ErrorAction SilentlyContinue) { "yes" }`) === "yes";
const log = () => {
  const logs = path.join(dir, "logs");
  if (!fs.existsSync(logs)) return "";
  return fs.readdirSync(logs).map((f) => fs.readFileSync(path.join(logs, f), "utf8")).join("\n");
};

const results = [];
const check = (name, ok, detail) => {
  results.push(ok);
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`);
};

fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
console.log(`exe: ${exe}`);
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir }, stdio: "ignore" });
try {
  let first = null;
  for (let i = 0; i < 40 && !first; i++) {
    await sleep(500);
    first = reader(app.pid);
  }
  check("the reader runs under HubDeck", !!first, first ? `pid ${first.pid}, ${first.mb.toFixed(1)} MB private` : "none");
  await sleep(3000);
  const gave = log().match(/NVIDIA readings from their own process \(pid (\d+)\): (.*)/);
  check("HubDeck got a reading from it", !!gave && /load: Some/.test(gave[2]), gave ? gave[2] : "no line in the log");
  if (first) {
    execFileSync("taskkill", ["/PID", String(first.pid), "/F"], { stdio: "ignore" });
    await sleep(1500);
    check("HubDeck runs on after the reader was killed", alive(app.pid));
    check("the log says the reader stopped", /the NVIDIA reader stopped/.test(log()), (log().match(/.*the NVIDIA reader stopped.*/) ?? [""])[0].slice(0, 160));
    let second = null;
    for (let i = 0; i < 20 && !second; i++) {
      await sleep(500);
      const r = reader(app.pid);
      if (r && r.pid !== first.pid) second = r;
    }
    check("a new reader comes back within 10 s", !!second, second ? `pid ${second.pid}` : "none");
    await sleep(2500);
    const lines = [...log().matchAll(/NVIDIA readings from their own process \(pid (\d+)\)/g)].map((m) => Number(m[1]));
    check("the new reader gives readings", !!second && lines.includes(second.pid), lines.join(", "));
    execFileSync("taskkill", ["/PID", String(app.pid), "/F"], { stdio: "ignore" });
    let gone = false;
    for (let i = 0; i < 10 && !gone; i++) {
      await sleep(500);
      gone = !second || !alive(second.pid);
    }
    check("the reader ends when HubDeck does", gone);
  }
} finally {
  try {
    execFileSync("taskkill", ["/PID", String(app.pid), "/T", "/F"], { stdio: "ignore" });
  } catch {}
}
const failed = results.filter((r) => !r).length;
console.log(failed ? `${failed} of ${results.length} FAILED` : `all ${results.length} passed`);
process.exit(failed ? 1 : 0);
