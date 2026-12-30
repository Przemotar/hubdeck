// What people call things elsewhere, typed into the window's search and the action list of the browser demo (`pnpm dev` in
// app/): each leads to what HubDeck has, or to the plugin that was tried.   node scripts/ui/search-words.mjs [url] [out-dir]
import { chromium } from "playwright-core";
const url = process.argv[2] ?? "http://localhost:1460", out = process.argv[3];
const b = await chromium.launch({ channel: "chrome", headless: true });
let bad = 0;
const check = (name, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${name}${more ? `: ${more}` : ""}`));
const p = await b.newPage({ viewport: { width: 1400, height: 900 } });
const errors = [];
p.on("pageerror", (e) => errors.push(e.message));
await p.goto(`${url}/?demo=everyday`);
await p.waitForSelector(".deck-area", { timeout: 60000 });
const top = async (q) => (await p.locator("#find").fill(q), await p.waitForTimeout(80), (await p.locator("#find-0 b").textContent().catch(() => "")) ?? "");
for (const [q, want] of [["volume mixer", "One app's volume"], ["window mover", "Window to a place"], ["world clock", "World clock"], ["cpu temp", "CPU temperature"], ["weather", "Weather"], ["stopwatch", "Stopwatch"], ["speaker mute", "Mute speakers"], ["nanoleaf", "Nanoleaf Controller"], ["voicemod", "Look for “voicemod” among the plugins"], ["voicemeeter", "Look for “voicemeeter” among the plugins"]]) {
  const got = await top(q);
  check(`search on top, ${q}`, got.trim() === want, got);
}
if (out) await top("discord"), await p.screenshot({ path: `${out}/search-discord.png` });
// a ready one opens the action list on itself, there to drag
await top("weather");
await p.keyboard.press("Enter");
await p.waitForTimeout(500);
check("weather opens the action list on it", await p.locator('[data-action-row="core.live#weather"]').isVisible());
if (out) await p.screenshot({ path: `${out}/search-weather.png` });
// the tried plugin opens the plugins on its name, also when that place is open already
await top("discord");
// his own profile of that name first, the plugin under it
await p.locator("#find-list [role=option]", { hasText: "A plugin that works here" }).click();
const words = p.locator(".plugins-bar input");
await words.waitFor();
check("Discord opens the plugins with its name", (await words.inputValue()) === "Discord", await words.inputValue());
await top("voicemod");
await p.keyboard.press("Enter");
await p.waitForTimeout(200);
check("another word goes to the open place too", (await words.inputValue()) === "voicemod", await words.inputValue());
// a key's own list: the weather is chosen with its name and source
const steps = await p.evaluate(() => window.__steps ?? []);
await p.goto(`${url}/?demo=everyday&select=keys.6`);
await p.locator(".inspector .tool", { hasText: "Change" }).first().click();
const list = p.locator("#action-search");
await list.fill("cpu temp");
check("a key's list, cpu temp", await p.locator('.chooser-list [data-action-row]').first().getAttribute("data-action-row") === "core.monitor#cpuTemp");
await list.fill("weather");
await p.locator('[data-action-row="core.live#weather"]').click();
await p.waitForTimeout(400);
const from = await p.locator(".inspector select").first().inputValue().catch(() => "");
check("Weather on a key comes with its source chosen", from === "weather", from);
if (out) await p.screenshot({ path: `${out}/key-weather.png` });
// a lamp's lists: what the network has, and more than one on a knob
await p.locator(".inspector .tool", { hasText: "Change" }).first().click();
await list.fill("philips hue");
await p.locator('[data-action-row="core.lamp"]').click();
await p.waitForTimeout(400);
const lamps = await p.locator(".inspector select").first().locator("option").allTextContents();
check("a lamp's list has rooms and lamps", lamps.some((l) => l.includes("Living room")) && lamps.length === 5, lamps.join(", "));
if (out) await p.locator(".inspector").first().screenshot({ path: `${out}/en-list.png` });
check("counted, never the words", steps.every((s) => /^search\.(picked|none|plugin)$/.test(s)) && steps.includes("search.plugin"), steps.join(" "));
check("no page error", !errors.length, errors.join("; "));
await b.close();
process.exit(bad ? 1 : 0);
