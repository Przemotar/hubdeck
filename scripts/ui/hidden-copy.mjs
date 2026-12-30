// A hidden test copy of the program for a walk: no deck but virtual modules, off every screen, a folder of its own.
//   const c = await copy(exe, "name", 9479, { env, files, settings });  ...  await c.end();
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import readline from "node:readline";

export const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
export const testBuild = path.join(root, "target", "test-build", "release", "hubdeck.exe");
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function copy(program, name, port, { env = {}, files = {}, settings = {} } = {}) {
  const dir = path.join(os.tmpdir(), `hubdeck-${name}`);
  // the window's own processes let go of the folder a moment after the program ended
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 });
  fs.mkdirSync(dir, { recursive: true });
  const all = { "settings.json": { onboarded: true, autoSwitch: false, autoProfiles: false, ...settings }, ...files };
  for (const [f, v] of Object.entries(all)) fs.writeFileSync(path.join(dir, f), JSON.stringify(v));
  const app = spawn(program, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), ...env }, stdio: "ignore" });
  let browser, page;
  const errors = [];
  const end = async () => {
    await browser?.close().catch(() => {});
    app.kill();
    await sleep(1000);
  };
  for (let i = 0; i < 60 && !page; i++) {
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => undefined);
    page = browser?.contexts()[0]?.pages().find((x) => /tauri.localhost|localhost:14\d\d/.test(x.url()));
    if (!page) await browser?.close().catch(() => {}), await sleep(1000);
  }
  if (!page) {
    await end();
    throw new Error("the test copy's window did not come up");
  }
  page.on("pageerror", (e) => errors.push(e.message));
  await sleep(3000);
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (route, body) =>
    fetch(`http://127.0.0.1:${read("api-http-port")}/api/${route}`, { method: body ? "POST" : "GET", headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body ? JSON.stringify(body) : undefined }).then((r) => r.json());
  const invoke = (cmd, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args ?? {}]);
  /** Bindings of the active profile: [control, action, params, look]. */
  const put = async (list) => {
    const state = await invoke("engine_state");
    const id = state.active ?? state.profiles[0].id;
    for (const [control, action, params, look] of list) {
      const r = await api(`profiles/${id}/controls`, { control, binding: { action, params, look } });
      if (r.error) throw new Error(`${control} does not take ${action}: ${r.error}`);
    }
  };
  const input = (kind, index, gesture, value) => api("test/input", { kind, index, gesture, value });
  const log = () => fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  return { app, page, dir, errors, api, invoke, put, input, log, end };
}

/** Tells the window its version (`plugin:app|version`), so that a build says what a later release will; the counters' steps are kept, too. */
export const tellVersion = (page, first) =>
  page.addInitScript((first) => {
    const real = window.fetch;
    window.__steps = JSON.parse(sessionStorage.getItem("steps") ?? "[]");
    window.fetch = (url, init) => {
      const at = decodeURIComponent(String(url?.url ?? url));
      if (/ipc.*plugin:app\|version$/.test(at)) return Promise.resolve(new Response(JSON.stringify(sessionStorage.getItem("version") ?? first), { headers: { "Tauri-Response": "ok", "Content-Type": "application/json" } }));
      if (/ipc.*insights_step$/.test(at)) sessionStorage.setItem("steps", JSON.stringify(window.__steps = [...window.__steps, Object.values(JSON.parse(new TextDecoder().decode(typeof init.body === "string" ? new TextEncoder().encode(init.body) : init.body)))[0]]));
      return real(url, init);
    };
  }, first);

/** The lamps that stand in, and every command they got. */
export async function lamps(seconds = 3600) {
  const python = path.join(root, ".venv", process.platform === "win32" ? "Scripts/python.exe" : "bin/python");
  const run = spawn(python, ["-X", "utf8", path.join(root, "scripts", "device", "lamps-standin.py"), String(seconds)], { stdio: ["ignore", "pipe", "inherit"] });
  const heard = [];
  await new Promise((ready, no) => {
    readline.createInterface({ input: run.stdout }).on("line", (l) => (l === "ready" ? ready() : heard.push(JSON.parse(l))));
    run.on("exit", (code) => no(new Error(`the lamps' stand-in ended (${code})`)));
  });
  return { heard, end: () => run.kill() };
}
