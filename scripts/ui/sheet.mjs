// The open windows and the clipboard over the keys, on a test copy (virtual modules, off screen): a key opens the sheet,
// the same key and the dial's press close it, a key under it does not do its own job, the settings in the window are kept.
// The windows shown are the ones open on this computer: their pictures are compared here and never saved, none is brought
// forward (a test copy holds it back).   LOAD=1 measures the processor, too.
//   node scripts/ui/sheet.mjs [hubdeck.exe] [out-dir]
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe"));
const out = path.resolve(process.argv[3] ?? path.join(root, "logs", "sheets", "walk"));
const dir = path.join(os.tmpdir(), "hubdeck-sheet"), PORT = 9479, LOAD = !!process.env.LOAD;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const look = (label, bg = "#204060") => ({ label, bg, fg: "#ffffff" });
const controls = { dial: { action: "core.volume", params: {}, look: {} } };
for (let i = 0; i < 15; i++) (controls[`keys.${i}`] = { action: "core.page", params: { page: "two" }, look: look(`A${i}`) }), (controls[`two/keys.${i}`] = { action: "core.page", params: { page: "" }, look: look(`B${i}`, "#702020") });
controls["keys.0"] = { action: "core.windows", params: { show: "all", apps: [], pictures: "live", never: [] }, look: look("Windows") };
controls["keys.1"] = { action: "core.clipboard", params: {}, look: look("Clipboard") };
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "s.json"), JSON.stringify({ id: "s", name: "Sheets", apps: [], pages: [{ id: "two", name: "Two" }], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "s", fallback: "s" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
let bad = 0, browser;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => {
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  check("nothing came up on the owner's screen", ...screenClean(dir));
  process.exit(bad ? 1 : 0);
};
setTimeout(() => (check("the walk ends in time", false), done()), 110000);
const cpu = () => Number(spawnSync("powershell", ["-NoProfile", "-c", `(Get-Process -Id ${app.pid}).CPU.ToString([cultureinfo]::InvariantCulture)`]).stdout.toString());
/** The copy's windows that show a look, wherever they are. */
const peeks = () => Number(spawnSync("powershell", ["-NoProfile", "-c", `Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class W{public delegate bool F(IntPtr h,IntPtr l);[DllImport("user32.dll")]public static extern bool EnumWindows(F f,IntPtr l);[DllImport("user32.dll")]public static extern int GetClassName(IntPtr h,StringBuilder s,int n);[DllImport("user32.dll")]public static extern int GetWindowThreadProcessId(IntPtr h,out int p);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);public static int N(int pid){int n=0;EnumWindows((h,l)=>{var s=new StringBuilder(64);GetClassName(h,s,64);int p;GetWindowThreadProcessId(h,out p);if(p==pid&&s.ToString()=="HubDeckWindowPeek"&&IsWindowVisible(h))n++;return true;},IntPtr.Zero);return n;}}'; [W]::N(${app.pid})`]).stdout.toString().trim() || -1);
const load = async (ms) => { const [a, t] = [cpu(), Date.now()]; await sleep(ms); return `${((cpu() - a) / ((Date.now() - t) / 1000) * 100).toFixed(1)} % of a core`; };
try {
  for (let i = 0; i < 160 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(250);
  for (let i = 0; i < 60 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => sleep(250).then(() => null));
  let win;
  for (let i = 0; i < 60 && !win; i++) (win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))) || (await sleep(250));
  win.on("pageerror", (e) => check("no error in the page", false, e.message));
  win.setDefaultTimeout(15000);
  await win.evaluate(() => localStorage.setItem("hubdeck.whatsNewSeen", "99.0"));
  await win.waitForSelector('[data-place="look"]');
  await sleep(1500);
  for (const b of await win.locator(".sheet-backdrop button, .confirm button").all()) await b.click({ timeout: 500 }).catch(() => {});
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
  const input = (kind, index, gesture, value) => api("POST", "test/input", { kind, index, gesture, value });
  const tap = async (i) => (await input("keys", i, "down"), input("keys", i, "up"));
  const keys = async () => (await api("GET", "deck/keys")).jpeg;
  const page = async () => (await api("GET", "state")).page ?? "";
  /** Until the picture is `is` (or, `not`, another one). */
  const until = async (is, not = false, ms = 5000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(60)) if (((await keys()) === is) !== not) return true; return false; };
  // the copy makes profiles and compiles scenes for its first half minute; a sheet left alone closes after as long
  await sleep(LOAD ? 25000 : 2500);
  const plain = await keys();
  await tap(0);
  check("the key lays the windows over the keys", await until(plain, true));
  await sleep(2500);
  if (LOAD) console.log("      open:", await load(8000));
  await tap(5);
  await sleep(700);
  check("a key under it does not do its own job", (await page()) === "", `page "${await page()}"`);
  check("a picked window gives the keys back", await until(plain));
  await tap(0);
  await until(plain, true);
  await sleep(900);
  await tap(0);
  check("the same key closes it", await until(plain));
  await tap(0);
  await until(plain, true);
  await sleep(900);
  await input("dial", 0, "press");
  check("so does the dial's press", await until(plain));
  // a key held is a look at its window, on a test copy far off the screen: the sheet stays, nothing is brought forward
  await tap(0);
  await until(plain, true);
  await sleep(900);
  const [laid, round] = [await keys(), (await api("GET", "deck/dial")).jpeg];
  await input("keys", 5, "down");
  await sleep(900);
  const [looks, says] = [await keys(), (await api("GET", "deck/dial")).jpeg];
  // the dial names the window: looked at and not kept, for it is one of his
  check("a held key looks at its window: the others stand back, the dial says which", Buffer.from(looks, "base64").length < Buffer.from(laid, "base64").length * 0.9 && says !== round, `${laid.length} -> ${looks.length}`);
  check("its picture is over the screen's place", peeks() === 1, `${peeks()} window(s)`);
  await input("keys", 5, "up");
  await sleep(700);
  check("let go, it is gone and the windows are still laid out", peeks() === 0 && (await keys()) !== plain && (await api("GET", "deck/dial")).jpeg === round);
  await tap(5);
  check("a short press still picks", await until(plain));
  await tap(1);
  await sleep(1500);
  const empty = await keys();
  check("the clipboard opens, empty on a test copy", empty !== plain);
  fs.writeFileSync(path.join(out, "clipboard-empty.jpg"), Buffer.from(empty, "base64"));
  await tap(1);
  check("and closes", await until(plain));
  if (LOAD) console.log("      closed:", await load(6000));
  await tap(7);
  await sleep(900);
  check("then a key does its own job again", (await page()) === "two");
  await tap(7);
  await win.locator('[data-place="deck"]').click();
  await win.locator('.dk-ctl[aria-label*="Windows"]').first().click();
  await win.locator("#param-pictures").selectOption("names");
  await win.locator("#param-never").click();
  await win.getByRole("button", { name: "Type its name instead" }).click();
  await win.locator("#param-never").fill("keepass.exe");
  await win.getByRole("button", { name: "Add an app" }).last().click();
  await win.locator("#param-show").selectOption("chosen");
  await sleep(800);
  await win.screenshot({ path: path.join(out, "settings.png") });
  const kept = JSON.parse(fs.readFileSync(path.join(dir, "profiles", "s.json"), "utf8")).controls["keys.0"].params;
  check("the settings are kept", kept.pictures === "names" && kept.show === "chosen" && kept.never?.[0] === "keepass.exe", JSON.stringify(kept));
  await win.locator('.dk-ctl[aria-label*="Clipboard"]').first().click();
  await win.getByRole("button", { name: "Forget what was copied" }).click();
  check("what was copied can be forgotten from the window", await win.getByRole("button", { name: "Forgotten" }).waitFor({ timeout: 5000 }).then(() => true, () => false));
  // the graphics driver's loader writes errors of its own
  const wrong = fs.readdirSync(path.join(dir, "logs")).flatMap((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8").split("\n")).filter((l) => /panicked|ERROR/.test(l) && !l.includes("wgpu_hal"));
  check("no error in the log", !wrong.length, wrong[0]?.slice(0, 200) ?? "");
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
done();
