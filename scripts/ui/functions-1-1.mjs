// The functions of 1.1 on a hidden test copy (no deck, never the focus, nothing of the user's touched), in English and Polish: a
// counter with its file, what goes over the network and the disks, a step on a plain key, a window to its place (the copy's own,
// far off the screens), the PowerPoint preset, a clip that is said to be saved only when its file is there, a camera made up, a
// battery that runs low, and lamps that stand in on this computer (scripts/device/lamps-standin.py). Twitch: twitch-setup.mjs.
// The pictures go to private/funkcje-1-1/<function>/. What each costs: functions-1-1-cost.mjs.
//   node scripts/ui/functions-1-1.mjs [hubdeck.exe]              # default: the test build
import fs from "node:fs";
import path from "node:path";
import { copy, lamps, root, sleep, testBuild } from "./hidden-copy.mjs";
import { screenClean } from "./screen.mjs";

const exe = process.argv[2] ?? testBuild;
let bad = 0, all = 0;
const check = (what, ok, more = "") => (all++, ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more !== "" ? `: ${more}` : ""}`));

const stand = await lamps();
try {
  for (const lang of ["en", "pl"]) {
    const pl = lang === "pl", say = (en, polish) => (pl ? polish : en);
    const env = { HUBDECK_SAMPLE_BATTERY: `${say("Mouse", "Mysz")}=72,${say("Headset", "Słuchawki")}=18`, HUBDECK_SAMPLE_LEVEL: "0.35" };
    // the bridge knows this copy already: pairing is a unit test's (`lamps.rs`)
    const files = { "secrets.json": { "hue:127.0.0.1:18443": "stand-in-key" } };
    const c = await copy(exe, `1-1-${lang}`, lang === "en" ? 9479 : 9480, { env, files, settings: { language: lang, apiRun: true } });
    try {
      const { page, api, input, invoke, put, dir } = c;
      await page.setViewportSize({ width: 1400, height: 1000 });
      await page.evaluate((l) => localStorage.setItem("hubdeck.language", l), lang);
      await page.reload();
      await page.waitForSelector(".deck-area");
      await page.keyboard.press("Escape");
      const shot = async (what, name, target) => {
        const to = path.join(root, "private", "funkcje-1-1", what);
        fs.mkdirSync(to, { recursive: true });
        await target.screenshot({ path: path.join(to, `${lang}-${name}.png`) });
      };
      const module = (kind) => page.locator(`.dk-ctl[data-kind=${kind}]`).first().locator("xpath=ancestor::*[local-name()='svg'][last()]");
      const control = (kind, index) => page.locator(`.dk-ctl[data-kind=${kind}][data-index="${index}"]`);
      const deck = (what, name) => shot(what, name, page.locator(".deck-area"));
      const settings = async (what, name, kind, index) => {
        await control(kind, index).click();
        await sleep(900);
        // an app's field takes the focus, and its place on the page with it
        await page.evaluate(() => document.querySelectorAll(".inspector, .inspector *, :has(.inspector)").forEach((e) => (e.scrollTop = 0)));
        await sleep(200);
        await shot(what, name, page.locator(".inspector").first());
      };
      const label = async (control) => (await api(`profiles/${(await invoke("engine_state")).active}`)).controls[control]?.look.label;
      /** The colour a key has now, in the picture the deck gets: red, green, blue near its left edge. */
      const colour = async (n) => {
        const { jpeg, rects } = await api("deck/keys");
        return page.evaluate(async ([jpeg, [x, y, w, h]]) => {
          const img = new Image();
          img.src = `data:image/jpeg;base64,${jpeg}`;
          await img.decode();
          const c = Object.assign(document.createElement("canvas"), { width: img.width, height: img.height }).getContext("2d");
          c.drawImage(img, 0, 0);
          return [...c.getImageData(Math.round(x + w * 0.1), Math.round(y + h / 2), 1, 1).data].slice(0, 3);
        }, [jpeg, rects[n]]);
      };
      const red = async (n) => (([a, b, c]) => a > 1.6 * b && a > 1.6 * c && a > 60)(await colour(n));
      const green = async (n) => (([a, b, c]) => b > 1.6 * a && b > 1.1 * c && b > 50)(await colour(n));
      /** The dial back at its own picture, after what it said of a trouble. */
      const quiet = () => until("quiet", async () => !(await api("test/opening"))?.trouble, 60);
      const trouble = async (words) => until(words, async () => (await api("test/opening"))?.trouble?.includes(words), 24);
      const until = async (what, wanted, tries = 40) => {
        for (let i = 0; i < tries; i++) if (await wanted()) return true;
        else await sleep(250);
        return false;
      };

      // ---- a counter: two keys, a knob and the dial count one thing, one of them has the file
      const file = path.join(dir, "deaths.txt"), name = say("Deaths", "Śmierci");
      await put([
        ["keys.0", "core.counter", { name, file }, { label: name, icon: "target" }],
        ["keys.1", "core.counter", { name, press: "down" }, { label: say("One less", "O jedną mniej"), icon: "minus" }],
        ["knobs.0", "core.counter", { name }, { label: name }],
        ["dial", "core.counter", { name }, { label: name }],
      ]);
      const number = () => (fs.existsSync(file) ? fs.readFileSync(file, "utf8") : "none");
      const counted = async (what, wanted) => check(`${lang}: ${what}`, await until(what, () => number() === wanted, 12), number());
      await input("knobs", 0, "turn", 4);
      await counted("a knob counts up, the file of the key beside it has it", "4");
      await input("dial", 0, "turn", -1);
      await counted("the dial counts the same thing down", "3");
      await input("keys", 0, "press");
      await counted("a press counts one up", "4");
      await input("keys", 1, "press");
      await counted("the key for down has no file of its own, the file is right still", "3");
      await input("knobs", 0, "turn", 10), await input("knobs", 0, "turn", 4);
      await counted("fast turns are all counted", "17");
      await sleep(2500);
      await deck("counter", "deck");
      await settings("counter", "settings", "keys", 0);
      await input("keys", 0, "down");
      await counted("a hold sets it back", "0");
      await input("keys", 0, "up");
      await sleep(400);
      check(`${lang}: letting go counts nothing`, number() === "0", number());
      fs.writeFileSync(file, "a note of the user's");
      await input("keys", 0, "press");
      await sleep(900);
      check(`${lang}: a file with other text stays as it is`, number() === "a note of the user's", number());
      await deck("counter", "refused");

      // ---- network, disk, a step on a key
      await put([
        ["keys.1", "core.monitor", { metric: "net" }, { label: say("Net", "Sieć") }],
        ["keys.2", "core.monitor", { metric: "disk" }, { label: say("Disk", "Dysk") }],
        ["dial", "core.monitor", { metric: "net" }, {}],
        ["keys.6", "core.volume", { target: "app", app: "game.exe", step: 5, turnOnPress: 1 }, { label: say("Game +5 %", "Gra +5 %"), icon: "volume-2" }],
        ["keys.7", "core.volume", { target: "app", app: "game.exe", step: 5, turnOnPress: -1 }, { label: say("Game −5 %", "Gra −5 %"), icon: "volume-1" }],
      ]);
      await sleep(8000);
      await deck("network-disk", "deck");
      await settings("network-disk", "settings", "keys", 1);
      await settings("step-on-a-key", "settings", "keys", 6);
      await page.locator("#step-press").selectOption("-1");
      check(`${lang}: the label says the step`, await until("step", async () => (await label("keys.6")).endsWith("−5 %"), 12), await label("keys.6"));
      await deck("step-on-a-key", "deck");

      // ---- a window to its place: the copy's own, 30000 points left of the screens
      await put([["keys.8", "core.windowTo", { where: "leftThird", app: path.basename(exe) }, { label: say("Left third", "Lewa 1/3"), icon: "layout-grid" }]]);
      await input("keys", 8, "press");
      let placed;
      await until("placed", async () => (placed = (await api("test/held")).placed));
      check(`${lang}: the window lies where it was asked`, placed?.done && placed.asked.every((v, i) => Math.abs(v - placed.is[i]) <= 1), JSON.stringify(placed));
      await sleep(600);
      await page.setViewportSize({ width: 1400, height: 1000 });
      await put([["keys.8", "core.windowTo", { where: "own", part: "10, 0, 60", app: path.basename(exe) }, { label: say("My part", "Moje miejsce"), icon: "layout-grid" }]]);
      await input("keys", 8, "press");
      await sleep(900);
      await deck("window-to-a-place", "wrong-part");
      await settings("window-to-a-place", "settings", "keys", 8);

      // ---- a clip: the walk is the recorder
      const clips = path.join(dir, "clips");
      fs.mkdirSync(path.join(clips, "Game"), { recursive: true });
      await put([["keys.4", "core.clip", { with: "other", keys: "F13", folder: clips }, { label: say("Clip", "Klip"), icon: "film" }]]);
      await input("keys", 4, "press");
      await sleep(1500);
      check(`${lang}: nothing is said to be saved yet`, !(await green(4)) && !(await red(4)), await colour(4));
      await deck("clip", "saving");
      fs.writeFileSync(path.join(clips, "Game", "1.mp4"), "clip");
      check(`${lang}: saved, once the file is there`, await until("saved", () => green(4), 24), await colour(4));
      await deck("clip", "saved");
      await settings("clip", "settings", "keys", 4);
      await sleep(8000);
      await input("keys", 4, "press");
      check(`${lang}: not saved, when none came`, await until("not saved", () => red(4), 80), await colour(4));
      check(`${lang}: and the dial says it in the window's language`, await trouble(say("The clip is not saved", "Klip się nie zapisał")));
      await sleep(300);
      await deck("clip", "not-saved");

      // ---- a camera, made up here
      await put([
        ["knobs.1", "core.camera", { what: "zoom" }, { label: "Zoom" }],
        ["dial", "core.volume", { target: "system" }, { label: say("Volume", "Głośność") }],
      ]);
      await quiet();
      await input("knobs", 1, "turn", 3);
      await sleep(500);
      await deck("camera", "deck");
      await settings("camera", "settings", "knobs", 1);

      // ---- batteries: one is low, the dial says it once
      await put([
        ["keys.9", "core.live", { source: "battery", device: say("Mouse", "Mysz") }, { label: say("Mouse", "Mysz"), icon: "gamepad-2" }],
        ["keys.10", "core.live", { source: "battery", device: say("Headset", "Słuchawki") }, { label: say("Headset", "Słuchawki"), icon: "headphones" }],
      ]);
      check(`${lang}: the dial says which one is low`, await trouble(say("left in its battery", "baterii")), JSON.stringify(await api("test/opening")));
      await sleep(600);
      check(`${lang}: the low one is red, the other is not`, (await red(10)) && !(await red(9)), `${await colour(9)} / ${await colour(10)}`);
      await deck("battery", "deck");
      await settings("battery", "settings", "keys", 10);

      // ---- lamps: each maker's, then all three on one knob
      await put([
        ["knobs.2", "core.lamp", { lamp: "elgato:127.0.0.1:19123" }, { label: say("Desk", "Biurko") }],
        ["knobs.0", "core.lamp", { lamp: "hue:127.0.0.1:18443/grouped_light/g1", held: "colour" }, { label: say("Living room", "Salon") }],
        ["knobs.1", "core.lamp", { lamp: "govee:127.0.0.1:14003" }, { label: say("Strip", "Pasek") }],
        ["keys.11", "core.lamp", { lamp: "elgato:127.0.0.1:19123", lamp2: "hue:127.0.0.1:18443/grouped_light/g1", lamp3: "govee:127.0.0.1:14003" }, { label: say("All lamps", "Wszystkie"), icon: "lightbulb" }],
      ]);
      const heard = async (what, lamp, wanted, name) => {
        const from = stand.heard.length;
        await what();
        // the picture while the dial still says it, however busy the computer is
        if (name && (await until(name, () => stand.heard.length > from, 24))) await sleep(150), await deck("lamps", name);
        await sleep(1700);
        const got = stand.heard.slice(from).filter((h) => h.lamp === lamp).map((h) => h.got);
        const last = got.at(-1);
        check(`${lang}: ${lamp}, ${wanted}`, !!last && JSON.stringify(got).includes(wanted), `${got.length} command(s), ${JSON.stringify(last)}`);
        return got;
      };
      const held = async (n, by) => (await api("run", { control: `knobs.${n}`, kind: "down" }), await api("run", { control: `knobs.${n}`, kind: "turn", value: by }), await api("run", { control: `knobs.${n}`, kind: "up" }));
      await quiet();
      await heard(() => input("knobs", 2, "turn", 5), "elgato", '"brightness":', "brightness");
      await heard(() => held(2, 3), "elgato", '"temperature":', "warmth");
      await heard(() => input("knobs", 0, "turn", 4), "hue", '"dimming":');
      await heard(() => held(0, 10), "hue", '"color":', "colour");
      await heard(() => input("knobs", 1, "turn", 3), "govee", '"brightness"');
      await heard(() => held(1, 3), "govee", '"colorTemInKelvin"');
      const from = stand.heard.length;
      await input("keys", 11, "press");
      await sleep(1700);
      const off = stand.heard.slice(from);
      check(`${lang}: one press switches all three`, ["elgato", "hue", "govee"].every((l) => off.filter((h) => h.lamp === l).length === 1), JSON.stringify(off.map((h) => [h.lamp, h.got])));
      // a step of a multi-action has no release of its own
      const steps = stand.heard.length;
      await put([["keys.12", "core.multi", { steps: [{ action: "core.lamp", params: { lamp: "elgato:127.0.0.1:19123" } }] }, { label: "Multi" }]]);
      await input("keys", 12, "press");
      await sleep(900);
      check(`${lang}: a lamp in a multi-action is switched`, stand.heard.slice(steps).length === 1, JSON.stringify(stand.heard.slice(steps)));
      await settings("lamps", "settings", "knobs", 0);
      await put([["knobs.2", "core.lamp", { lamp: "elgato:127.0.0.1:19999" }, { label: say("Desk", "Biurko") }]]);
      await input("knobs", 2, "turn", 5);
      check(`${lang}: a lamp that is gone: the dial says so`, await trouble(say("It does not answer", "Nie odpowiada")));
      await deck("lamps", "gone");

      // ---- the PowerPoint preset
      const made = await invoke("preset_add", { id: "powerpoint", kinds: null, draft: false });
      await api(`profiles/${made.id}/activate`, {});
      await quiet();
      await sleep(1500);
      check(`${lang}: the preset is on the deck`, (await invoke("engine_state")).active === made.id);
      await deck("powerpoint", "deck");

      const log = c.log();
      check(`${lang}: no trouble in the log`, !/panicked|ERROR/.test(log), (log.match(/.*(panicked|ERROR).*/) ?? [""])[0]);
      check(`${lang}: no address of a lamp and no key in the log`, !/127\.0\.0\.1:1[89]\d\d\d|stand-in-key/.test(log), (log.match(/.*(127\.0\.0\.1:1[89]\d\d\d|stand-in-key).*/) ?? [""])[0]);
      check(`${lang}: no page error`, !c.errors.length, c.errors.join("; "));
    } finally {
      await c.end();
      check(`${lang}: nothing came up on the owner's screen`, ...screenClean(c.dir));
    }
  }
} finally {
  stand.end();
}
console.log(`${all - bad}/${all}`);
process.exit(bad ? 1 : 0);
