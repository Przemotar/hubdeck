import { pathToFileURL } from "node:url";
const { chromium } = await import(pathToFileURL(process.argv[2] + "/node_modules/playwright-core/index.mjs"));
import fs from "node:fs"; import path from "node:path"; import os from "node:os";
const cache = path.join(os.homedir(), "AppData/Local/ms-playwright");
const find = (d) => { for (const e of fs.readdirSync(d, { withFileTypes: true })) { const p = path.join(d, e.name); if (e.isDirectory()) { const f = find(p); if (f) return f; } else if (/^(chrome-headless-shell|headless_shell)\.exe$/.test(e.name)) return p; } };
const out = process.argv[3];
const b = await chromium.launch({ executablePath: find(cache) });
for (const [name, w, h, extra] of [["wide", 1280, 820, ""], ["small", 1000, 700, ""], ["light", 1280, 820, "&theme=light"]]) {
  const p = await b.newPage({ viewport: { width: w, height: h }, colorScheme: name === "light" ? "light" : "dark" });
  p.on("pageerror", (e) => console.log("page error", e.message));
  await p.goto("http://localhost:1460/?demo=welcome" + extra); await p.waitForTimeout(900);
  await p.evaluate(() => localStorage.removeItem("hubdeck.guideSeen"));
  const y = p.getByRole("button", { name: /Yes, make my deck/ }); if (await y.isVisible()) { await y.click(); await p.waitForTimeout(200); } await p.getByRole("button", { name: /Make my deck/ }).click({ timeout: 5000 }); await p.waitForTimeout(600);
  await p.screenshot({ path: `${out}/${name}-1.png` });
  for (let i = 0; i < 9 && (await p.getByRole("button", { name: "Next", exact: true }).isVisible()); i++) { await p.getByRole("button", { name: "Next", exact: true }).click(); await p.waitForTimeout(150); }
  await p.waitForTimeout(900); await p.screenshot({ path: `${out}/${name}-finale.png` });
  await p.getByRole("button", { name: "See my deck" }).click(); await p.waitForTimeout(300);
  await p.getByRole("button", { name: /Use as my home profile|Keep this deck/ }).click(); await p.waitForTimeout(700);
  await p.screenshot({ path: `${out}/${name}-tip.png` }); await p.close();
}
await b.close();
