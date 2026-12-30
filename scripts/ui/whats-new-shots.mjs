// Pictures of What's new in the real window (a hidden copy) and its frame rate: for each scene, the time between frames for one whole loop, by
// requestAnimationFrame, beside the same window with nothing over it. The version is told to the window here.
//   node scripts/ui/whats-new-shots.mjs <hubdeck.exe> <out-dir>
import fs from "node:fs";
import path from "node:path";
import { copy, sleep, tellVersion } from "./hidden-copy.mjs";
const [exe, out] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
const c = await copy(path.resolve(exe), "new-shots", 9681, { env: { HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3,rollers@6.3.3" } }), p = c.page;
try {
  await tellVersion(p, "1.1.0");
  const open = async (lang, v, mark, w = 1280, h = 820) => {
    await p.setViewportSize({ width: w, height: h });
    await p.evaluate(([l, m, v]) => (sessionStorage.setItem("version", v), localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", "dark"), m ? localStorage.setItem("hubdeck.whatsNewSeen", m) : localStorage.removeItem("hubdeck.whatsNewSeen"), 0), [lang, mark, v]);
    await p.reload();
    await p.waitForSelector(".wn-list");
    await sleep(500);
  };
  const play = async (id) => (await p.locator(`[data-new="${id}"]`).evaluate((e) => (e.closest("details") && (e.closest("details").open = true), e.click())), await sleep(300));
  const shot = async (name) => fs.writeFileSync(path.join(out, `${name}.png`), await p.screenshot());
  const pace = (ms) => p.evaluate((ms) => new Promise((done) => { const t = []; const f = (n) => (t.push(n), n - t[0] < ms ? requestAnimationFrame(f) : done((() => { const d = t.slice(1).map((x, i) => x - t[i]).sort((a, b) => a - b); return { fps: Math.round((1000 * d.length) / (t.at(-1) - t[0])), slow: d.filter((x) => x > 25).length, worst: Math.round(d.at(-1)) }; })())); requestAnimationFrame(f); }), ms);
  const rates = {};
  await open("pl", "1.1.0", "1.0");
  for (const id of ["hubs", "lamp", "twitch", "two"]) (await play(id), await sleep(4900), await shot(`jedna-wersja-${id}`));
  await open("pl", "1.1.1", null);
  await sleep(4000);
  await shot("kilka-wersji-start");
  for (const id of ["window", "scenes", "assistant"]) (await play(id), await sleep(id === "window" ? 4300 : 5900), await shot(`kilka-wersji-${id}`));
  await play("lamp");
  await p.locator(".wn-list").evaluate((e) => (e.scrollTop = 0));
  await sleep(4500);
  await shot("lista-zwinieta");
  await p.evaluate(() => document.querySelectorAll(".wn-list details").forEach((d) => (d.open = true)));
  await p.locator(".wn-list section").nth(1).evaluate((e) => e.parentElement.scrollTo(0, e.offsetTop + 120));
  await sleep(500);
  await shot("lista-rozwinieta");
  await open("en", "1.1.1", null);
  await play("assistant");
  await sleep(5900);
  await shot("angielski");
  await open("ja", "1.1.1", null);
  await play("window");
  await sleep(4300);
  await shot("japonski");
  await open("pl", "1.1.1", "1.1", 1000, 720);
  await sleep(4500);
  await shot("okno-1000");
  await open("pl", "1.1.1", null, 1280, 820);
  for (const id of await p.locator(".wn-list [data-new]").evaluateAll((e) => e.map((x) => x.dataset.new))) (await play(id), await sleep(700), (rates[id] = await pace(7500)));
  await p.locator(".wn-x").click();
  await sleep(500);
  rates["without it"] = await pace(5000);
  console.table(rates);
  if (c.errors.length) console.log("errors:", c.errors);
} finally {
  await c.end();
}
