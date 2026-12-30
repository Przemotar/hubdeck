// "Build my deck step by step" on a hidden copy in three languages: every group, name, description and source is a text of the window's (no
// English in Polish and Japanese), the chips narrow the cards as they did, a typed word of the language finds its card.
//   node scripts/ui/builder-words.mjs <hubdeck.exe> [out-dir]
import fs from "node:fs";
import path from "node:path";
import { copy, sleep } from "./hidden-copy.mjs";
const [exe, out = "logs/builder-words"] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const c = await copy(path.resolve(exe), "builder-words", 9685, { env: { HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3" } }), p = c.page;
const said = {}, WORD = { en: "stopwatch", pl: "stoper", ja: "ストップウォッチ" };
try {
  await p.setViewportSize({ width: 1280, height: 820 });
  for (const lang of ["en", "pl", "ja"]) {
    await p.evaluate((l) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.whatsNewSeen", "99.0"), 0), lang);
    await p.reload();
    await p.waitForSelector(".sh-rail");
    await sleep(800);
    await p.keyboard.press("Control+k");
    await p.keyboard.type(lang === "pl" ? "Zbuduj" : lang === "ja" ? "自分で" : "Build");
    await sleep(300);
    await p.locator(".find-row").first().click();
    await p.waitForSelector(".builder-card");
    await sleep(600);
    const cards = () => p.locator(".builder-card").count(), texts = () => p.locator(".builder-group-title, .builder-card h5, .builder-does, .builder-source").allInnerTexts();
    said[lang] = await texts();
    const all = await cards(), chips = p.locator(".builder-chip"), after = [];
    fs.writeFileSync(path.join(out, `${lang}-dial.png`), await p.screenshot());
    for (let i = 0; i < 3; i++) (await chips.nth(i).click(), await sleep(150), after.push(await cards()));
    await p.locator(".builder-input input").fill(WORD[lang]);
    await sleep(150);
    check(`${lang}: the chips and a typed word narrow the cards`, after[0] > 0 && after[0] < all && after[1] > 0 && after[2] === all && (await cards()) === 1, `${all} cards; ${after.join(", ")}; "${WORD[lang]}" ${await cards()}`);
    await p.locator(".builder-input input").fill("");
    await p.locator(".builder-step").nth(1).click();
    await sleep(300);
    said[lang].push(...(await texts()));
    fs.writeFileSync(path.join(out, `${lang}-knob.png`), await p.screenshot());
    check(`${lang}: no key stands for a text`, !said[lang].some((x) => /^builder\./.test(x)));
    await p.locator(".builder-head .tool.ghost").click();
    await sleep(500);
  }
  const SAME = /^(Pomodoro|Zoom)$|^Essentials for/;
  for (const lang of ["pl", "ja"]) {
    const left = said[lang].filter((x, i) => x === said.en[i] && !SAME.test(x));
    check(`${lang}: nothing stays in English`, said[lang].length === said.en.length && !left.length, left.length ? left.join(" | ") : `${said[lang].length} texts`);
  }
  check("no errors in the window", !c.errors.length, c.errors[0]);
} catch (e) {
  fs.writeFileSync(path.join(out, "failed.png"), await p.screenshot().catch(() => Buffer.alloc(0)));
  check("the walk", false, e.message.split("\n").slice(0, 2).join(" "));
} finally {
  await c.end();
}
process.exit(bad ? 1 : 0);
