// The Mac's permission bar in the demo window: it asks, and after "Allow" it says how to add HubDeck by hand (macOS 27.3 and later).
//   node scripts/ui/mac-access.mjs [folder of the built window] [out-dir]
import { chromium } from "playwright-core";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const dist = path.resolve(process.argv[2] ?? path.join(root, "app", "dist")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "mac-access"));
fs.mkdirSync(out, { recursive: true });
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".json": "application/json", ".wasm": "application/wasm" };
const server = http.createServer((q, a) => {
  const f = path.join(dist, decodeURIComponent(new URL(q.url, "http://x").pathname).replace(/\/$/, "/index.html"));
  if (!f.startsWith(dist) || !fs.existsSync(f)) return a.writeHead(404).end();
  a.writeHead(200, { "Content-Type": TYPES[path.extname(f)] ?? "application/octet-stream" }).end(fs.readFileSync(f));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const browser = await chromium.launch({ channel: "msedge", headless: true });
try {
  await Promise.all(["en", "pl", "ja"].flatMap((language) => ["light", "dark"].map(async (theme) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 820 } });
    await page.addInitScript(([l, t]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", t)), [language, theme]);
    await page.goto(`http://127.0.0.1:${server.address().port}/?demo&banner=access`);
    const bar = page.locator(".banner.is-info").filter({ hasText: "HubDeck" }).first();
    await bar.waitFor({ timeout: 15000 });
    const before = await bar.innerText();
    await bar.locator("button").first().click();
    await page.waitForTimeout(300);
    const after = await bar.innerText();
    check(`${language} ${theme}: the steps come after the press`, before !== after && after.includes("+") && after.includes("27.3"));
    const fits = await bar.evaluate((e) => e.scrollWidth <= e.clientWidth && e.getBoundingClientRect().right <= innerWidth);
    check(`${language} ${theme}: nothing is cut`, fits);
    await page.screenshot({ path: path.join(out, `${language}-${theme}.png`) });
    await page.close();
  })));
} finally {
  await browser.close();
  server.close();
}
process.exit(bad ? 1 : 0);
