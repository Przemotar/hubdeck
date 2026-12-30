// Twitch through an app of the user's own, walked as somebody does it who has never seen it: a hidden test copy of the program
// (no deck, never the focus) with a stand-in for Twitch on this computer, in English and Polish, dark and light. No real
// Twitch, no browser of the user's, nothing on his clipboard. The pictures go to private/funkcje-1-1/twitch/.
//   node scripts/ui/twitch-setup.mjs [hubdeck.exe]              # default: the test build
//   node scripts/ui/twitch-setup.mjs http://localhost:1460      # the browser demo: the window alone, quick
import { chromium } from "playwright-core";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { copy, root, sleep, testBuild } from "./hidden-copy.mjs";
import { screenClean } from "./screen.mjs";

const target = process.argv[2] ?? testBuild;
const demo = target.startsWith("http");
const out = path.join(root, "private", "funkcje-1-1", "twitch");
fs.mkdirSync(out, { recursive: true });
let bad = 0, all = 0;
const check = (what, ok, more = "") => (all++, ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));

// Twitch, as far as a sign-in goes. The first letter of the ID says how it ends: t = the type Confidential, i = an ID nobody
// has, d = not approved, anything else signs in after two questions
const asked = [];
const waits = {};
const twitch = http.createServer((q, r) => {
  let body = "";
  q.on("data", (d) => (body += d));
  q.on("end", () => {
    const form = new URLSearchParams(body), id = form.get("client_id") ?? q.headers["client-id"] ?? "", how = id[0];
    asked.push(`${q.method} ${q.url} ${body}`);
    const say = (code, v) => (r.writeHead(code, { "content-type": "application/json" }), r.end(JSON.stringify(v)));
    const no = (message, status = 400) => say(status, { status, message });
    if (q.url === "/oauth2/device") return how === "i" ? no("invalid client") : ((waits[id] = 2), say(200, { device_code: "dev", expires_in: 1800, interval: 1, user_code: "HBDKTEST", verification_uri: "https://www.twitch.tv/activate?device-code=HBDKTEST" }));
    if (q.url === "/oauth2/token" && form.get("grant_type") === "refresh_token") return how === "t" ? no("missing client secret", 403) : say(200, { access_token: "a2", refresh_token: "r2", expires_in: 14400 });
    if (q.url === "/oauth2/token") return waits[id]-- > 0 ? no("authorization_pending") : how === "d" ? no("access_denied") : say(200, { access_token: "a1", refresh_token: "r1", expires_in: 14400 });
    if (q.url === "/helix/users") return say(200, { data: [{ id: "42", login: "anna", display_name: "Anna" }] });
    no("not in the stand-in", 404);
  });
});
await new Promise((r) => twitch.listen(0, "127.0.0.1", r));

const WORDS = {
  en: { signIn: "Sign in", needs: "needs sign-in", type: "Confidential", id: "does not know this ID", denied: "not approved", as: "Connected as Anna", address: "That is an address", short: "no whole ID", code: "HBDKTEST", off: "Disconnect", chat: "Chat message" },
  pl: { signIn: "Zaloguj się", needs: "wymaga zalogowania", type: "typ poufny", id: "nie zna tego identyfikatora", denied: "nie dostał zgody", as: "Połączono jako Anna", address: "To jest adres", short: "nie jest cały", code: "HBDKTEST", off: "Rozłącz", chat: "Wiadomość na czacie" },
};
const ID = (c) => c + "0123456789abcdefghij012345678";
let app, browser;
try {
  let page;
  if (demo) {
    browser = await chromium.launch({ channel: "chrome", headless: true });
    page = await browser.newPage();
  } else {
    app = await copy(target, "twitch-setup", 9476, { env: { HUBDECK_TWITCH_STAND_IN: `http://127.0.0.1:${twitch.address().port}` } });
    page = app.page;
  }
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.setDefaultTimeout(20000);
  for (const lang of ["en", "pl"]) {
    const w = WORDS[lang];
    for (const theme of ["dark", "light"]) {
      const name = `${lang}-${theme}`;
      await page.setViewportSize({ width: 1280, height: 1250 });
      const open = async (panel) => {
        if (demo) await page.goto(`${target}/?demo=everyday&panel=${panel}&lang=${lang}&theme=${theme}`);
        await page.evaluate(([l, t]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", t)), [lang, theme]);
        await page.reload();
        await page.waitForSelector(".sh-rail");
        // the first start's guide, on a copy that has never run
        await page.keyboard.press("Escape");
        if (panel === "connections") {
          await page.locator('[data-place="services"]').click();
          await page.locator('[data-tab="connections"]').click();
        } else await page.locator('[data-place="deck"]').click();
        await sleep(300);
      };
      const row = page.locator("#svc-twitch"), field = page.locator("#twitch-id"), says = page.locator("#svc-twitch .step p.help.is-wrong");
      await open("connections");
      if (!(await row.evaluate((d) => d.open))) await row.locator("summary").first().click();
      await sleep(300);
      check(`${name}: eight steps`, (await row.locator(".step").count()) === 8);
      const cut = (await clipped(page)).filter((c) => /Twitch|HubDeck|Copy|Kopiuj|Client|localhost|Application/i.test(c.text));
      check(`${name}: nothing cut`, !cut.length, JSON.stringify(cut.slice(0, 3)));
      await row.screenshot({ path: path.join(out, `${name}-1-steps.png`) });
      check(`${name}: the name to copy is one of its own`, /^HubDeck \w{3,}$/.test(await page.locator("#twitch-name").inputValue()));
      await field.fill("https://dev.twitch.tv/console");
      check(`${name}: an address is told apart`, (await says.first().innerText()).includes(w.address));
      await field.fill("abc");
      check(`${name}: a piece of an ID, too`, (await says.first().innerText()).includes(w.short));
      check(`${name}: no sign-in without an ID`, await row.getByRole("button", { name: w.signIn }).isDisabled());
      for (const [letter, word] of [["i", w.id], ["t", w.type], ["d", w.denied]]) {
        await field.fill(ID(letter));
        await says.filter({ hasText: word }).waitFor();
        check(`${name}: ${word}`, true);
        if (letter === "t") await row.screenshot({ path: path.join(out, `${name}-2-wrong-type.png`) });
      }
      // an ID inside the address of the app's own page there: the sign-in begins by itself
      await field.fill(`https://dev.twitch.tv/console/apps/${ID("a")}`);
      if (!demo) {
        await row.getByText(w.code).waitFor();
        check(`${name}: the code of Twitch's page is shown`, true);
        await row.screenshot({ path: path.join(out, `${name}-3-approve.png`) });
      }
      await row.getByText(w.as).waitFor();
      check(`${name}: signed in, by name`, true);
      await row.screenshot({ path: path.join(out, `${name}-4-connected.png`) });
      if (!demo) {
        const kept = JSON.parse(fs.readFileSync(path.join(app.dir, "settings.json"), "utf8")).twitchClientId;
        check(`${name}: the ID is kept`, kept === ID("a"), kept);
        await row.getByRole("button", { name: w.off }).click();
        await sleep(300);
      }
      // before the sign-in the action list says so, and leads there
      await open("deck");
      await page.locator("#find").fill(w.chat);
      await page.keyboard.press("Enter");
      const action = page.locator('[data-action-row="twitch.chat"]');
      await action.waitFor();
      check(`${name}: the action list says it needs a sign-in`, (await action.innerText()).includes(w.needs), (await action.innerText()).replace(/\n/g, " | "));
      await action.scrollIntoViewIfNeeded();
      await sleep(2600);
      await page.locator(".inspector").first().screenshot({ path: path.join(out, `${name}-5-actions.png`) });
      await page.locator(".chooser-group .svc-line button", { hasText: /./ }).first().click();
      check(`${name}: Connect beside them opens these steps`, await page.locator(".svc-sheet #svc-twitch .step").first().isVisible());
    }
  }
  check("no page error", !errors.length, errors.join("; "));
  if (!demo) {
    check("no secret was ever sent", !asked.some((a) => /secret/.test(a)));
    check("no ID, code or token in the log", !/HBDKTEST|0123456789abcdefghij/.test(app.log()));
  }
} finally {
  await browser?.close().catch(() => {});
  await app?.end();
  twitch.close();
}
if (!demo) check("nothing came up on the owner's screen", ...screenClean(app.dir));
console.log(`${all - bad}/${all}; pictures in ${out}`);
process.exit(bad ? 1 : 0);
