// What the window's cards and the search say of themselves for the usage reports, in the browser demo (`pnpm dev` in app/): each
// step once, in its order, and never a word somebody typed.   node scripts/ui/steps.mjs [http://localhost:1460]
import { chromium } from "playwright-core";
const url = process.argv[2] ?? "http://localhost:1460", b = await chromium.launch({ channel: "chrome", headless: true });
let bad = 0;
const run = async (name, query, want, f) => {
  const p = await b.newPage(), errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  await p.goto(`${url}/?demo=everyday${query}`);
  await p.waitForSelector(".deck-area", { timeout: 30000 }).catch(() => {});
  await p.waitForTimeout(500);
  await f(p);
  await p.waitForTimeout(300);
  const got = (await p.evaluate(() => window.__steps ?? [])).join(" "), ok = got === want && !errors.length;
  if (!ok) bad++;
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}: ${got}${ok ? "" : ` (wanted: ${want}) ${errors.join("; ")}`}`);
  await p.close();
};
const card = (p) => p.waitForSelector(".letter", { timeout: 30000 });
await Promise.all([
  run("a message, with a step back", "&letter=due", "card.seen card.form card.sent", async (p) => { await card(p); await p.locator(".letter-go").click(); await p.locator(".letter .tool.ghost").click(); await p.locator(".letter-go").click(); await p.locator(".letter textarea").fill("Hi"); await p.locator(".letter-go").click(); await p.waitForTimeout(300); }),
  run("the coffee, then closed", "&letter=due", "card.seen card.coffee", async (p) => { await card(p); await p.locator(".letter-coffee").click(); await p.keyboard.press("Escape"); }),
  run("never again", "&letter=due", "card.seen card.never", async (p) => { await card(p); await p.locator(".letter-never").click(); }),
  run("the form from Settings is no step from the card", "", "card.sent", async (p) => { await p.evaluate(() => window.dispatchEvent(new Event("hubdeck:letter"))); await p.locator(".letter textarea").fill("Hi"); await p.locator(".letter-go").click(); await p.waitForTimeout(300); }),
  run("a search that finds, one that does not", "", "search.picked search.none", async (p) => { await p.locator("#find").fill("volume"); await p.keyboard.press("Enter"); await p.waitForTimeout(400); await p.locator("#find").fill("qqzzxx my secret"); await p.waitForTimeout(1900); }),
]);
await b.close();
process.exit(bad ? 1 : 0);
