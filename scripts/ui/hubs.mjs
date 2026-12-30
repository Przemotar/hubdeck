// Several hubs on a test copy with virtual modules: what each module shows, lights and runs (part "devices"), plugging in and out while it
// runs (part "changes"), the window (part "window"), each hub's own profiles, pages, lights and what brings the old way back (part
// "profiles") and a moving scene on one, two and three of them (part "scenes": alone on the PC, its numbers are a measurement). Every keys module of the profile looks the same (Key 16 as Key 1), so a hub's
// picture must be the very picture one hub gives for a module that lies the same way. `GET /api/test/ran` says which control ran.
//   node scripts/ui/hubs.mjs <hubdeck.exe> [devices] [changes] [window] [profiles] [scenes]      (none named: all, one after the other; pictures in logs/hubs/)
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "debug", "hubdeck.exe"));
const parts = process.argv.slice(3).length ? process.argv.slice(3) : ["devices", "changes", "window", "profiles", "scenes"];
const shots = path.join(root, "logs", "hubs");
const table = JSON.parse(fs.readFileSync(path.join(root, "app", "src", "slots.generated.json"), "utf8"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const sha = (x) => createHash("sha256").update(x).digest("hex").slice(0, 12);
const COUNT = { keys: 15, dial: 1, knobs: 3, faders: 5, rollers: 2 };
const LED = { knobs: ["#ff2200", "#00ff66", "#2266ff"], faders: ["#ffcc00", "#00ccff", "#ffcc00", "#00ccff", "#ffcc00"] };

const results = [];
const check = (name, ok, detail) => (results.push(!!ok), (!ok || process.env.HUBS_ALL) && console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`), !!ok);

/** Waits for a state, never for a time: the first answer of `read` that `good` lets through; the last one after 15 s. */
async function until(read, good) {
  let last;
  for (const end = Date.now() + 15000; ; await sleep(80)) {
    last = await read();
    if (good(last) || Date.now() > end) return last;
  }
}

/** A hub of a setup: its controller, its serial number, how it lies and `kind@slot` for each module. */
const hub = (n, mods, more = {}) => ({ c: `c${n}`, base: `B${n}`, lies: "horizontal", top: "6", ...more, mods: mods.map((m, i) => (typeof m === "string" ? { kind: m.split("@")[0], slot: m.split("@")[1], serial: `${m[0].toUpperCase()}${n}${i}` } : m)) });
const spec = (hubs) =>
  hubs
    .flatMap((h) => [h.noBase ? null : `base@${h.c}/${h.top}.1.4.4#${h.base}!${h.lies}`, ...h.mods.map((m) => `${m.kind}@${h.c}/${h.top}.${m.slot.replaceAll("-", ".")}#${m.serial}`)])
    .filter(Boolean)
    .join(",");
const FULL = ["keys@2-3", "dial@1-3-4", "knobs@1-4-3", "rollers@3-3"];

function profile() {
  const icons = ["play", "mic", "folder", "volume-2", "camera", "star", "bell", "sun", "moon", "home"];
  const controls = {};
  for (let n = 0; n < 16; n++) {
    for (let i = 0; i < 15; i++) controls[`keys.${n * 15 + i}`] = { action: "obs.mute", params: { mode: "pushToTalk", input: "Mic" }, look: { label: `K${i + 1}`, icon: icons[i % 10], bg: `#${(0x203040 + i * 0x070b05).toString(16)}` } };
    controls[n ? `dial.${n}` : "dial"] = { action: "core.scroll", params: {}, look: { label: "Dial", icon: "star", bg: "#203040" } };
    for (let i = 0; i < 3; i++) controls[`knobs.${n * 3 + i}`] = { action: "core.scroll", params: {}, look: { led: LED.knobs[i] } };
    for (let i = 0; i < 5; i++) controls[`faders.${n * 5 + i}`] = { action: "core.volume", params: {}, look: { led: LED.faders[i] } };
    for (let i = 0; i < 2; i++) controls[`rollers.${n * 2 + i}`] = { action: "core.scroll", params: {}, look: {} };
  }
  return { id: "hubs", name: "Hubs", apps: [], controls };
}

class Copy {
  constructor(part, port) {
    this.port = port;
    this.dir = path.join(os.tmpdir(), `hubdeck-hubs-${part}`);
  }

  async fresh() {
    for (const end = Date.now() + 90000; fs.existsSync(this.dir); await sleep(500)) {
      try {
        fs.rmSync(this.dir, { recursive: true, force: true });
      } catch (e) {
        if (Date.now() > end) throw e;
      }
    }
    fs.mkdirSync(path.join(this.dir, "profiles"), { recursive: true });
    fs.writeFileSync(path.join(this.dir, "profiles", "hubs.json"), JSON.stringify(profile()));
    // (a picture stands still: no page motion, and no light on the key mostly pressed next, which this walk's own presses teach it)
    const settings = { active: "hubs", motion: { page: false, next: false, song: false }, fallback: "hubs", pinned: true, autoSwitch: false, autoProfiles: false, onboarded: true, autostartOffered: true, checkUpdates: false, blankWhenLocked: false, callSwitch: false, language: "en", lights: { style: "color", color: "#8b7cf6" } };
    fs.writeFileSync(path.join(this.dir, "settings.json"), JSON.stringify(settings));
  }

  async start(modules) {
    for (const f of ["api-http-port", "api-port"]) fs.rmSync(path.join(this.dir, f), { force: true });
    this.app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: this.dir, HUBDECK_CDP_PORT: String(this.port), HUBDECK_VIRTUAL_MODULES: modules }, stdio: "ignore" });
    await until(() => fs.existsSync(path.join(this.dir, "api-http-port")), Boolean);
    this.api = fs.readFileSync(path.join(this.dir, "api-http-port"), "utf8").trim();
    this.token = fs.readFileSync(path.join(this.dir, "api-token"), "utf8").trim();
    for (let i = 0; i < 80 && !this.win; i++) {
      this.browser = await chromium.connectOverCDP(`http://127.0.0.1:${this.port}`).catch(() => undefined);
      this.win = this.browser?.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
      if (!this.win) (await this.browser?.close().catch(() => {}), await sleep(500));
    }
    await this.win.setViewportSize({ width: 1280, height: 820 });
    await this.win.locator(".dk").first().waitFor({ timeout: 60000 });
    await this.win.locator(".wn-x").click({ timeout: 3000 }).catch(() => {});
    for (const label of [/^Not now$/, /^Got it$/, /^Skip/, /^Close$/]) await this.win.getByRole("button", { name: label }).first().click({ timeout: 300 }).catch(() => {});
  }

  async stop() {
    await this.post("quit", {}).catch(() => {});
    const gone = async (test, ms) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(200)) if (await test()) return true; };
    if (!(await gone(() => this.app.exitCode !== null || this.app.signalCode, 15000))) spawnSync("taskkill", ["/F", "/T", "/PID", String(this.app.pid)]);
    await this.browser?.close().catch(() => {});
    this.win = this.browser = undefined;
    // the web view lets the port go a moment later: the next copy's page would come up in it
    if (!(await gone(() => fetch(`http://127.0.0.1:${this.port}/json/version`).then(() => false, () => true), 30000))) throw new Error("the web view did not end");
  }

  async call(method, p, body) {
    const r = await fetch(`http://127.0.0.1:${this.api}/api/${p}`, { method, headers: { Authorization: `Bearer ${this.token}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) });
    return r.json();
  }
  get = (p) => this.call("GET", p);
  post = (p, body) => this.call("POST", p, body);
  invoke = (name, args) => this.win.evaluate(([n, a]) => window.__TAURI_INTERNALS__.invoke(n, a), [name, args]);
  snapshot = () => this.invoke("deck_snapshot");
  plug = (hubs) => this.post("test/modules", { modules: spec(hubs) });
  hubs = async () => (await this.snapshot()).hubs ?? [];

  state = () => this.invoke("engine_state");

  /** What ran at one use of a control, by the deck's number: the profile and what the control is called in it. */
  async uses(kind, index, gesture) {
    await this.get("test/ran");
    const sent = await this.post("test/input", { kind, index, gesture, value: gesture === "slide" ? 20 + Math.floor(Math.random() * 60) : 1 });
    if (!sent.ok) return [sent.error];
    const ran = [];
    await until(async () => (ran.push(...(await this.get("test/ran")).ran), ran), (r) => r.length >= (gesture === "press" ? 2 : 1));
    return ran.map((r) => `${r.profile} ${r.control}`);
  }
}

const control = (kind, n) => (kind === "dial" ? (n ? `dial.${n}` : "dial") : `${kind}.${n}`);
/** How a picture is turned for a module of this slot on a hub turned so: undoes both. */
const upright = (m, turn) => (720 - (table[`${m.kind}@${m.slot}`]?.rotation ?? 0) - turn) % 360;

/** Everything of one setup: hubs, slots, turns, numbers, pictures, lights, input. `pictures`: (kind, rotation) -> the picture one hub gave. */
async function deviceSetup(copy, name, hubs, pictures) {
  await copy.plug(hubs);
  const many = hubs.length > 1;
  let s = await copy.snapshot();
  const idOf = (h) => s.modules.find((m) => m.id === `base:${h.base}`)?.hub ?? null;
  for (const h of hubs) if (h.turn !== undefined) await copy.invoke("base_turn_set", { turn: h.turn, hub: idOf(h) ?? undefined });
  s = await copy.snapshot();
  // other setups' hubs stay remembered: they are there, grey
  check(`${name}: ${hubs.length} attached`, !many || s.hubs.filter((h) => h.attached).length === hubs.length, JSON.stringify(s.hubs?.map((h) => [h.id, h.attached])));
  const firsts = {};
  for (const h of hubs) {
    const info = s.hubs?.find((x) => x.id === idOf(h));
    const turn = h.turn ?? { horizontal: 270, vertical: 180, none: 0 }[h.lies];
    const now = info ? info.turn : s.turn;
    check(`${name}: ${h.base} turned ${turn}`, now === turn, String(now));
    for (const m of h.mods) {
      const got = s.modules.find((x) => x.id === `${m.kind}:${m.serial}`);
      if (!check(`${name}: ${m.serial} on ${h.base} in ${m.slot}`, got && got.slot === m.slot && (got.hub ?? null) === idOf(h), JSON.stringify(got))) continue;
      m.first = got.first;
      m.own = got.own ?? got.first;
      check(`${name}: ${m.serial} has a number of its own only beside another hub`, many === (got.own !== undefined), String(got.own));
      check(`${name}: ${m.kind} from ${got.first} once`, !(firsts[m.kind] ??= new Set()).has(got.first));
      firsts[m.kind].add(got.first);
    }
    // the keys: the window gets those of the hub it shows
    const keys = h.mods.filter((m) => m.kind === "keys").sort((a, b) => a.first - b.first)[0];
    if (many) await copy.invoke("hub_shown", { hub: idOf(h) });
    const picture = async (m) => {
      const frame = m.kind === "keys" ? await copy.get("deck/keys") : (await copy.get("test/dials")).dials.find((d) => d.module === `dial:${m.serial}`);
      return frame?.module === `${m.kind}:${m.serial}` ? sha(frame.jpeg) : null;
    };
    for (const m of [keys, ...h.mods.filter((x) => x.kind === "dial")].filter(Boolean)) {
      const k = `${m.kind} ${upright(m, turn)}`;
      const want = pictures.get(k);
      const got = await until(() => picture(m), (p) => p && (want ? p === want : ![...pictures].some(([o, v]) => o.startsWith(m.kind) && v === p)));
      if (!want) pictures.set(k, got);
      check(`${name}: ${m.serial} upright (${k})`, got && (!want || got === want), `${got} against ${want}`);
    }
  }
  const leds = await until(async () => (await copy.get("leds")).shown ?? {}, (l) => hubs.every((h) => h.mods.filter((m) => LED[m.kind]).every((m) => l[`${m.kind}:${m.serial}`])));
  for (const h of hubs) {
    for (const m of h.mods.filter((x) => LED[x.kind])) check(`${name}: lights of ${m.serial}`, JSON.stringify(leds[`${m.kind}:${m.serial}`]?.map((l) => l.color)) === JSON.stringify(LED[m.kind]), JSON.stringify(leds[`${m.kind}:${m.serial}`]));
    // each hub runs its own profile: the first one's, or the copy it got of what stood on it
    const state = await copy.state();
    const wears = many ? state.hubs.find((x) => x.id === idOf(h))?.active : "hubs";
    if (many) check(`${name}: ${h.base} has a profile of its own`, h.base === "B1" ? wears === "hubs" : state.profiles.find((p) => p.id === wears)?.hub === idOf(h), `${wears}`);
    for (const m of h.mods) {
      for (const i of new Set([0, COUNT[m.kind] - 1])) {
        const n = m.first + i, want = `${wears} ${control(m.kind, m.own + i)}`;
        const ran = await copy.uses(m.kind, n, m.kind === "keys" ? "press" : m.kind === "faders" ? "slide" : "turn");
        check(`${name}: ${m.serial}'s control ${i} runs ${want}`, ran.length > 0 && ran.every((r) => r === want), JSON.stringify(ran));
      }
    }
  }
  const api = await copy.get("modules");
  check(`${name}: the API tells the hubs only when there are several`, many ? api.hubs?.filter((h) => h.attached).length === hubs.length : !api.hubs, JSON.stringify(api.hubs));
}

async function devices() {
  const copy = new Copy("devices", 9511), pictures = new Map();
  await copy.fresh();
  await copy.start(spec([hub(1, FULL)]));
  try {
    for (const turn of [270, 0, 90, 180]) await deviceSetup(copy, `one hub at ${turn}`, [hub(1, FULL, { turn })], pictures);
    for (const [name, mods] of Object.entries({ "with two keys modules": ["keys@2-3", "keys@3-3", "dial@1-3-4"], "with keys alone": ["keys@4-4"] })) await deviceSetup(copy, `one hub ${name}`, [hub(1, mods, { turn: 0 })], pictures);
    check("one hub leaves no trace", !JSON.parse(fs.readFileSync(path.join(copy.dir, "settings.json"), "utf8")).hubs && !/h-/.test(fs.readFileSync(path.join(copy.dir, "module-numbers.json"), "utf8")));
    for (const a of [0, 90, 180, 270]) for (const b of [0, 90, 180, 270]) await deviceSetup(copy, `two hubs at ${a} and ${b}`, [hub(1, FULL, { turn: a }), hub(2, FULL, { turn: b })], pictures);
    await deviceSetup(copy, "by their sensors", [hub(1, FULL, { turn: 0 }), hub(3, FULL), hub(4, FULL, { lies: "vertical" })], pictures);
    const sets = {
      "keys only": ["keys@2-3"], "no keys": ["dial@1-3-4", "knobs@1-4-3", "faders@2-3"], "no dial": ["keys@3-3", "knobs@1-4-3"], "nothing but the base": [],
      "two keys modules": ["keys@2-3", "keys@3-3"], "two dials and two knobs": ["dial@1-3-4", "dial@1-1-3", "knobs@1-4-3", "knobs@1-3-3"],
      "modules over the edge": ["keys@1-1-1", "faders@2-3", "dial@1-4-1"],
    };
    let n = 5;
    for (const [name, mods] of Object.entries(sets)) await deviceSetup(copy, `hub 2 with ${name}`, [hub(1, FULL, { turn: 270 }), hub(n++, mods, { turn: 90 })], pictures);
    await deviceSetup(copy, "a base whose sensor does not answer", [hub(1, FULL, { turn: 270 }), hub(n++, FULL, { lies: "none" })], pictures);
    await deviceSetup(copy, "a base behind a base", [hub(1, ["keys@3-3", "knobs@1-4-3"], { turn: 0 }), hub(n++, FULL, { c: "c1", top: "6.2.1", turn: 180 })], pictures);
    await deviceSetup(copy, "eight hubs", Array.from({ length: 8 }, (_, i) => hub(i ? 20 + i : 1, i % 3 ? ["keys@2-3", "dial@1-3-4"] : FULL, { turn: (i % 4) * 90 })), pictures);
    check("four pictures of the keys and four of the dial, all different", pictures.size === 8 && new Set(pictures.values()).size === 8, JSON.stringify([...pictures]));
  } finally {
    await copy.stop();
  }
  check("devices: nothing came up on the owner's screen", ...screenClean(copy.dir));
}

async function changes() {
  const copy = new Copy("changes", 9512);
  await copy.fresh();
  const [one, two] = [hub(1, FULL), hub(2, FULL)];
  const id = {}, given = {};
  /** The deck as it should be: which hubs are there, every number as first given, names and turns kept. */
  const holds = async (name, hubs, more = {}) => {
    const s = await copy.snapshot();
    const there = (s.hubs ?? []).filter((h) => h.attached && !h.refused).map((h) => h.id).sort();
    if (s.hubs) check(`${name}: the hubs that are there`, JSON.stringify(there) === JSON.stringify(hubs.filter((h) => !h.noBase).map((h) => id[h.base]).sort()), JSON.stringify(s.hubs.map((h) => [h.id, h.attached, h.refused])));
    for (const h of hubs) {
      for (const m of h.mods) {
        const got = s.modules.find((x) => x.id === `${m.kind}:${m.serial}`);
        const first = (given[`${m.kind}:${m.serial}`] ??= got?.first);
        check(`${name}: ${m.serial} on ${h.base}, numbers from ${first}`, got && got.first === first && got.slot === m.slot && (!s.hubs || got.hub === id[h.base]), JSON.stringify(got));
      }
    }
    check(`${name}: nothing else is there`, s.modules.length === hubs.reduce((n, h) => n + h.mods.length + (h.noBase ? 0 : 1), 0), JSON.stringify(s.modules.map((m) => m.id)));
    for (const [base, [called, turn]] of Object.entries(more)) {
      const h = s.hubs.find((x) => x.id === id[base]);
      check(`${name}: ${base} is called ${called} and turned ${turn}`, h && h.name === called && h.turn === turn, JSON.stringify(h));
    }
  };
  const learn = async () => (await copy.snapshot()).modules.filter((m) => m.kind === "base" && m.hub).forEach((m) => (id[m.serial] = m.hub));
  await copy.start(spec([one]));
  try {
    await holds("one hub", [one]);
    // hub 2 comes: the base first, then a module at a time
    for (let i = 0; i <= two.mods.length; i++) (await copy.plug([one, { ...two, mods: two.mods.slice(0, i) }]), await learn());
    await holds("hub 2 comes, base first", [one, two]);
    check("hub 1 is the first", (await copy.hubs())[0].id === id.B1);
    // it came without a module, so nothing stood on it: a ready profile. The walk's own from here on
    check("hub 2 got a ready profile", /^Hub 2$/.test((await copy.state()).profiles.find((p) => p.hub === id.B2)?.name ?? ""));
    await copy.invoke("profile_save", { profile: { ...profile(), id: "hub2", name: "Two", hub: id.B2 } });
    await copy.invoke("profile_activate", { id: "hub2" });
    await copy.invoke("hub_rename", { hub: id.B2, name: "  Stream " });
    await copy.invoke("base_turn_set", { turn: 90, hub: id.B2 });
    const kept = { B2: ["Stream", 90], B1: [null, 270] };
    await holds("named and turned", [one, two], kept);
    // the base goes first, its modules after it
    await copy.plug([one, { ...two, noBase: true }]);
    await holds("hub 2's base off", [one, { ...two, noBase: true }], kept);
    await copy.plug([one]);
    await holds("hub 2 off", [one], kept);
    // and comes back elsewhere, its modules before it
    const moved = { ...two, c: "c7", top: "3" };
    await copy.plug([one, { ...two, noBase: true, mods: two.mods.slice(0, 2) }]);
    await holds("its modules before their base", [one, { ...two, noBase: true, mods: two.mods.slice(0, 2) }], kept);
    await copy.plug([one, moved]);
    await holds("hub 2 in another port", [one, moved], kept);
    await copy.plug([moved]);
    await holds("hub 1 away", [moved], kept);
    check("hub 1 away: hub 2's keys run their own", (await copy.uses("keys", given["keys:K20"], "press")).every((r) => r === "hub2 keys.0"));
    await copy.plug([one, moved]);
    await holds("hub 1 back", [one, moved], kept);
    // the two keys modules change places: each keeps its numbers on the deck and is the first keys module of its new hub
    const swapped = [{ ...one, mods: [two.mods[0], ...one.mods.slice(1)] }, { ...moved, mods: [one.mods[0], ...two.mods.slice(1)] }];
    await copy.plug(swapped);
    await holds("keys changed places", swapped, kept);
    const own = (await copy.get("modules")).hubs.map((h) => h.modules.filter((m) => m.kind === "keys").map((m) => m.own));
    check("each is its new hub's first", JSON.stringify(own) === "[[0],[0]]", JSON.stringify(own));
    await copy.plug([one, moved]);
    await holds("and back", [one, moved], kept);
    const crossed = [{ ...one, c: "c7", top: "3" }, { ...two, c: "c1" }];
    await copy.plug(crossed);
    await holds("the hubs changed ports", crossed, kept);
    await copy.plug([one, two]);
    await holds("both home again", [one, two], kept);
    // a key held while its hub is pulled off comes up once
    const held = given["keys:K20"] + 3;
    await copy.post("test/input", { kind: "keys", index: held, gesture: "down" });
    await until(() => copy.get("test/ran"), (r) => r.ran.length > 0);
    await copy.plug([one]);
    const up = [];
    await until(async () => (up.push(...(await copy.get("test/ran")).ran), up), (r) => r.length > 0);
    await copy.uses("dial", 0, "turn");
    check("a held key of a hub pulled off comes up", up.length === 1 && up[0].profile === "hub2" && up[0].control === "keys.3" && up[0].event === "Press(false)", JSON.stringify(up));
    await copy.plug([one, two]);
    // one held on hub 1 does not when hub 2 goes
    await copy.get("test/ran");
    await copy.post("test/input", { kind: "keys", index: 2, gesture: "down" });
    await until(() => copy.get("test/ran"), (r) => r.ran.length > 0);
    await copy.plug([one]);
    const stays = await copy.uses("dial", 0, "turn");
    check("a key held on hub 1 stays down", stays.length === 1 && stays[0] === "hubs dial", JSON.stringify(stays));
    const late = await copy.uses("keys", 2, "up");
    check("and comes up when it is let go", late.length === 1 && late[0] === "hubs keys.2", JSON.stringify(late));
    const three = hub(3, ["keys@2-3", "faders@3-3"]);
    await copy.plug([one, two, three]);
    await learn();
    await holds("a third hub", [one, two, three], kept);
    // the next start
    await copy.stop();
    await copy.start(spec([one, two, three]));
    await holds("after a restart", [one, two, three], kept);
    await copy.stop();
    await copy.start(spec([two]));
    // (how a hub that is away was lying is known only from its sensor, so not after a restart)
    await holds("after a restart with hub 2 alone", [two], { B2: kept.B2 });
    const s = JSON.parse(fs.readFileSync(path.join(copy.dir, "settings.json"), "utf8"));
    check("settings.json has the three", s.hubs.length === 3 && s.hubs[1].name === "Stream" && s.hubs.every((h) => /^h-[0-9a-f]{8}$/.test(h.id)), JSON.stringify(s.hubs));
    // eight run, the ninth stays with its own firmware until there is room and it is plugged in again
    const eight = [one, two, three, ...[4, 5, 6, 7, 8].map((n) => hub(n, ["keys@2-3"]))], nine = hub(9, ["keys@2-3", "dial@1-3-4"]);
    await copy.plug(eight);
    await learn();
    await holds("eight hubs", eight, kept);
    await copy.plug([...eight, nine]);
    let hubs = await copy.hubs();
    check("the ninth is not used", hubs.length === 9 && hubs[8].refused && hubs[8].attached && hubs.filter((h) => h.refused).length === 1, JSON.stringify(hubs.map((h) => h.refused)));
    await holds("the eight go on", eight, kept);
    await copy.plug(eight.slice(0, 7));
    await copy.plug([...eight.slice(0, 7), nine]);
    await learn();
    await holds("room for the ninth", [...eight.slice(0, 7), nine], kept);
  } finally {
    await copy.stop();
  }
  const log = fs.readFileSync(path.join(copy.dir, "logs", "hubdeck.log"), "utf8");
  check("changes: no panic and no error in the log", !/panicked|\]\[ERROR\]\[(?!wgpu_hal)/.test(log), (log.match(/.*(panicked|\]\[ERROR\]\[(?!wgpu_hal)).*/) ?? [""])[0]);
  check("changes: nothing came up on the owner's screen", ...screenClean(copy.dir));
}

/** What the page draws, measured: each hub's small drawing and the large one against the slot table and the hub's turn. */
const drawn = (win) =>
  win.evaluate(() => {
    const box = (e) => { const r = e.getBoundingClientRect(); return { l: r.left, t: r.top, r: r.right, b: r.bottom, x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }; };
    // where the base's grid point (col, row) of an svg without its turn lands on the screen
    const frame = (svg) => { const m = svg.getScreenCTM(), v = svg.viewBox.baseVal, at = (x, y) => ({ x: m.a * x + m.e, y: m.d * y + m.f }); return { cell: m.a * 100, middle: at(200, 300), l: at(v.x, 0).x, t: at(0, v.y).y, r: at(v.x + v.width, 0).x, b: at(0, v.y + v.height).y }; };
    const strip = document.querySelector(".hubs"), stage = document.querySelector(".dk-front"), bar = document.querySelector(".stage-bar"); // (Look has no bar)
    return {
      // without its scroll bar, which lay over the names of nine
      strip: strip && { ...box(strip), b: strip.getBoundingClientRect().top + strip.clientHeight, scrolls: strip.scrollWidth > strip.clientWidth + 1 },
      hubs: [...document.querySelectorAll(".hub")].map((h) => ({ ...box(h), name: h.innerText.trim(), off: h.classList.contains("is-off"), large: h.getAttribute("aria-pressed") === "true", frame: frame(h.querySelector("svg")), mods: [...h.querySelectorAll("[data-kind]")].map((m) => ({ kind: m.dataset.kind, ...box(m.querySelector(".hub-module")) })) })),
      stage: stage && { ...box(stage), frame: frame(stage), mods: [...stage.querySelectorAll(".dk-slot")].map((m) => ({ kind: m.querySelector("[data-kind]")?.dataset.kind, ...box([...m.querySelectorAll("image")].filter((i) => /^\/device\/(keys|dial|knobs|faders|rollers)-/.test(i.getAttribute("href")))[0]) })) },
      page: { w: innerWidth, h: innerHeight, wide: document.documentElement.scrollWidth },
      bar: bar && box(bar),
    };
  });

/** Every module of `h` in `mods` where the table puts it, turned with its hub, and whole inside the drawing. */
function wrong(h, turn, { frame: f }, mods) {
  const out = [], [cos, sin] = [Math.round(Math.cos((turn * Math.PI) / 180)), Math.round(Math.sin((turn * Math.PI) / 180))], left = [...mods];
  for (const m of h.mods) {
    const p = table[`${m.kind}@${m.slot}`], turned = p.rotation % 180 !== 0, [w, hh] = { keys: [4, 3], faders: [4, 2], knobs: [2, 2], rollers: [4, 1], dial: [2, 2] }[m.kind], [cols, rows] = turned ? [hh, w] : [w, hh];
    const [dx, dy] = [p.col + cols / 2 - 2, p.row + rows / 2 - 3];
    const [x, y] = [f.middle.x + (dx * cos - dy * sin) * f.cell, f.middle.y + (dx * sin + dy * cos) * f.cell];
    const i = left.findIndex((g) => g.kind === m.kind && Math.hypot(g.x - x, g.y - y) < 1 + f.cell / 50);
    if (i < 0) out.push(`${m.kind}@${m.slot} not at ${x.toFixed(1)},${y.toFixed(1)} but ${JSON.stringify(left.filter((g) => g.kind === m.kind).map((g) => [g.x.toFixed(1), g.y.toFixed(1)]))}`);
    else {
      const [g] = left.splice(i, 1);
      if (g.l < f.l - 0.5 || g.r > f.r + 0.5 || g.t < f.t - 0.5 || g.b > f.b + 0.5) out.push(`${m.kind}@${m.slot} is cut`);
    }
  }
  return [...out, ...left.map((g) => `one ${g.kind} too many`)];
}

async function windows() {
  const copy = new Copy("window", 9513);
  await copy.fresh();
  await copy.start(spec([hub(1, FULL)]));
  let { win } = copy;
  const SIZES = [[960, 640], [1280, 820], [1440, 900]];
  const ids = async (hubs) => { const s = await copy.snapshot(); return hubs.map((h) => s.modules.find((m) => m.id === `base:${h.base}`)?.hub ?? s.modules.find((m) => m.id === `${h.mods[0]?.kind}:${h.mods[0]?.serial}`)?.hub); };
  const shot = (name) => win.screenshot({ path: path.join(shots, `${name}.png`) });
  const pick = (n) => win.locator(".hub").nth(n).click();
  const large = async () => (await drawn(win)).hubs.findIndex((h) => h.large);
  /** One setup in every size, dark and light: small and large as they should be, one hub after the other shown large. */
  const look = async (name, hubs, { sizes = SIZES, themes = ["dark"] } = {}) => {
    await copy.plug(hubs);
    const idOf = await ids(hubs);
    if (hubs.length > 1) for (const [i, h] of hubs.entries()) await copy.invoke("base_turn_set", { turn: h.turn ?? null, hub: idOf[i] });
    const known = (await copy.hubs()).map((h) => h.id);
    const at = (i) => known.indexOf(idOf[i]);
    const turnOf = (h) => h.turn ?? { horizontal: 270, vertical: 180, none: 0 }[h.lies];
    for (const theme of themes) {
      await win.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
      for (const [w, h] of sizes) {
        await win.setViewportSize({ width: w, height: h });
        const d = await until(() => drawn(win), (d) => d.page.w === w && d.hubs.length === known.length && hubs.every((x, i) => !wrong(x, turnOf(x), d.hubs[at(i)], d.hubs[at(i)].mods).length));
        const where = `${name}, ${theme} ${w}x${h}`;
        check(`${where}: ${known.length} small hubs in a row`, d.hubs.length === known.length && !!d.strip, String(d.hubs.length));
        for (const [i, x] of hubs.entries()) {
          const bad = wrong(x, turnOf(x), d.hubs[at(i)], d.hubs[at(i)].mods);
          check(`${where}: ${x.base} small, as it stands`, !bad.length && !d.hubs[at(i)].off, bad.join("; "));
        }
        const over = d.hubs.some((a, i) => i && (a.l < d.hubs[i - 1].r || Math.abs(a.t - d.hubs[i - 1].t) > 1)) || d.hubs.some((a) => a.t < d.strip.t - 1 || a.b > d.strip.b + 1);
        check(`${where}: none over another, none cut`, !over && d.strip.b <= d.bar.t + 1 && d.page.wide <= w, JSON.stringify(d.strip));
        if (known.length <= 8) check(`${where}: all of them seen without scrolling`, !d.strip.scrolls && d.hubs.at(-1).r <= d.strip.r, `${d.hubs.at(-1).r} of ${d.strip.r}`);
      }
      await win.setViewportSize({ width: 1280, height: 820 });
      for (const [i, x] of hubs.entries()) {
        if (i > 2) break;
        await pick(at(i));
        const bad = await until(async () => { const d = await drawn(win); return d.stage ? wrong(x, turnOf(x), d.stage, d.stage.mods) : ["no drawing"]; }, (b) => !b.length);
        check(`${name}, ${theme}: ${x.base} large, as it stands`, !bad.length && (await large()) === at(i), bad.join("; "));
      }
    }
  };
  try {
    check("one hub: no row of hubs", (await win.locator(".hubs").count()) === 0);
    await sleep(600);
    await shot("window-1-hub");
    const two = [hub(1, FULL), hub(2, FULL, { lies: "vertical" })];
    await look("two hubs", two, { themes: ["dark", "light"] });
    await win.evaluate(() => (document.documentElement.dataset.theme = "dark"));
    await pick(0);
    await sleep(600);
    await shot("window-2-hubs");

    // a touch shows its hub and selects the control; not while a field is being typed in
    const s = await copy.snapshot(), first = (id) => s.modules.find((m) => m.id === id).first;
    const mirrored = async (serial) => (await until(() => copy.get("deck/keys"), (k) => k.module === `keys:${serial}`)).module === `keys:${serial}`;
    await copy.post("test/input", { kind: "keys", index: first("keys:K20") + 4, gesture: "press" });
    check("a key pressed on hub 2 shows hub 2", (await until(large, (n) => n === 1)) === 1);
    // by its number in its own hub's profile
    check("and selects it", /Key 5\b/.test(await until(() => win.locator(".inspector").innerText(), (t) => /Key 5\b/.test(t))));
    check("the live picture of the keys is hub 2's", await mirrored("K20"));
    const field = win.locator(".inspector input[type=text], .inspector input:not([type])").first();
    await field.click();
    await copy.post("test/input", { kind: "keys", index: 2, gesture: "press" });
    await copy.uses("dial", 0, "turn");
    await sleep(400);
    check("a touch on hub 1 leaves the window while a field is typed in", (await large()) === 1 && /Key 5\b/.test(await win.locator(".inspector").innerText()));
    await win.evaluate(() => document.activeElement.blur());
    await copy.post("test/input", { kind: "keys", index: 2, gesture: "press" });
    check("and shows hub 1 after it", (await until(large, (n) => n === 0)) === 0);
    check("the live picture is hub 1's again", await mirrored("K10"));
    await pick(1);
    check("a click shows hub 2 with nothing selected", (await large()) === 1 && (await win.locator(".dk-ctl.is-selected").count()) === 0);
    // Look is about the hub that is picked, and picks another in the same row
    await win.locator(".sh-rail [data-place=look]").click();
    check("Look shows hub 2", (await large()) === 1 && (await mirrored("K20")));
    await win.locator(".sh-parts [data-part=lights]").click();
    const part = win.locator("[data-hub-part=lights] button");
    check("its lights are as Hub 1's", (await part.nth(0).getAttribute("aria-checked")) === "true" && /Hub 1/.test(await part.nth(0).innerText()));
    await win.locator("#lights-style [data-style=off]").click();
    check("until one is changed there: its own", (await until(() => part.nth(1).getAttribute("aria-checked"), (c) => c === "true")) === "true");
    await sleep(600);
    await shot("window-look-hub-2");
    await pick(0);
    check("on hub 1 there is nothing to choose, and its lights are what they were", (await until(() => part.count(), (n) => n === 0)) === 0 && (await win.locator("#lights-style [data-style=color]").getAttribute("aria-checked")) === "true");
    await pick(1);
    await part.nth(0).click();
    check("as Hub 1 again", (await until(() => win.locator("#lights-style [data-style=color]").getAttribute("aria-checked"), (c) => c === "true")) === "true");
    await win.locator(".sh-rail [data-place=deck]").click();
    check("and the deck shows hub 2 still", (await until(large, (n) => n === 1)) === 1 && (await mirrored("K20")));

    // a name by double click, kept; Escape and an empty one
    const rename = async (n, text, key) => { await win.locator(".hub").nth(n).dblclick(); const f = win.locator(".hub input"); await f.fill(text); await f.press(key); await win.locator(".hub input").waitFor({ state: "detached" }); };
    const names = async () => (await copy.hubs()).map((h) => h.name);
    await rename(1, "Streaming desk", "Enter");
    check("a double click names it", (await until(names, (n) => n[1]))[1] === "Streaming desk");
    await rename(1, "Not this", "Escape");
    check("Escape leaves the name", (await names())[1] === "Streaming desk");
    await rename(0, "  ", "Enter");
    check("no name is Hub 1", (await names())[0] === null && /^Hub 1/.test((await drawn(win)).hubs[0].name));
    // every kind of set, each hub its own way round
    const sets = {
      "keys alone, and none": [["keys@2-3"], ["dial@1-3-4", "knobs@1-4-3", "faders@2-3"]],
      "no dial, and nothing but the base": [["keys@3-3", "knobs@1-4-3"], []],
      "two keys modules, two dials and two knobs": [["keys@2-3", "keys@3-3"], ["dial@1-3-4", "dial@1-1-3", "knobs@1-4-3", "knobs@1-3-3"]],
    };
    let n = 0;
    for (const [name, [a, b]] of Object.entries(sets)) for (const [ta, tb] of [[0, 90], [180, 270]]) await look(name, [hub(1, a, { turn: ta }), hub(2, b, { turn: tb })], { sizes: [SIZES[n++ % 3]] });
    // over the edge, up to three cells: at every turn, beside each other
    const over = Object.keys(table).filter((k) => /@/.test(k)).map((k) => { const [kind] = k.split("@"), p = table[k], [w, h] = { keys: [4, 3], faders: [4, 2], knobs: [2, 2], rollers: [4, 1], dial: [2, 2] }[kind], [c, r] = p.rotation % 180 ? [h, w] : [w, h]; return [k, Math.max(-p.col, -p.row, p.col + c - 4, p.row + r - 6)]; }).filter(([, d]) => d > 0).sort((a, b) => b[1] - a[1]).map(([k]) => k);
    for (const turn of [0, 90, 180, 270]) await look(`over the edge at ${turn}`, [over[0], over[1], over[Math.floor(over.length / 2)], over.at(-1)].map((k, i) => hub(i + 1, [k], { turn })), { sizes: [SIZES[(turn / 90) % 3]] });
    await look("a base that does not answer", [hub(1, FULL, { turn: 270 }), hub(2, FULL, { lies: "none" }), hub(3, ["keys@2-3"], { noBase: true })]);
    const eight = Array.from({ length: 8 }, (_, i) => hub(i + 1, i % 3 ? ["keys@2-3", "dial@1-3-4"] : FULL, { turn: ((i + 3) % 4) * 90 }));
    await look("eight hubs", eight, { themes: ["light", "dark"] });
    await sleep(600);
    await shot("window-8-hubs");
    await win.setViewportSize({ width: 960, height: 640 });
    await sleep(600);
    await shot("window-8-hubs-smallest");
    await copy.plug([...eight, hub(9, ["keys@2-3", "dial@1-3-4"])]);
    const nine = await until(() => drawn(win), (d) => d.hubs.length === 9);
    check("the ninth says it is not used, and cannot be picked", nine.hubs[8]?.off && nine.hubs[8].name === "Not used" && (await win.locator(".hub").nth(8).getAttribute("title")).includes("up to 8 hubs"), JSON.stringify(nine.hubs[8]));
    await win.locator(".hub").nth(8).click({ force: true });
    check("a click on it opens its menu and shows no other hub", (await win.locator(".hub-menu").count()) === 1 && (await win.locator(".hub-menu .menu-row").count()) === 1 && (await large()) !== 8);
    await win.keyboard.press("Escape");
    await win.locator(".hub-menu").waitFor({ state: "detached" });
    check("nine are reached by scrolling, none cut by the bar", nine.strip.scrolls && nine.hubs.every((h) => h.b <= nine.strip.b + 1) && (await win.locator(".hub").nth(8).isVisible()));
    await shot("window-9-hubs-smallest");

    // the shelf of what is not attached: the dial is on hub 1
    await copy.stop();
    fs.writeFileSync(path.join(copy.dir, "placements.json"), JSON.stringify({ version: 1, placements: { "dial@1-3-4": { col: 2, row: 4, rotation: 0 }, "faders@2-3": { col: 0, row: 0, rotation: 0 } } }));
    await copy.start(spec([hub(1, FULL), hub(2, ["keys@2-3"])]));
    win = copy.win;
    await pick(1);
    const shelf = await until(() => win.locator(".dk-shelf-item").evaluateAll((e) => e.map((x) => x.className)), (x) => x.length > 0);
    check("hub 2 is offered the faders nobody has, not the dial of hub 1", shelf.length === 1 && /is-faders/.test(shelf[0]), JSON.stringify(shelf));
    // the turn of the hub shown (last: "Done" keeps every place of it as the user's own)
    const lay = (await copy.hubs()).map((h) => h.turn);
    await win.getByRole("button", { name: "Edit layout" }).click();
    await win.locator(".turn-picker button").filter({ hasText: "180°" }).first().click();
    const turns = await until(async () => (await copy.hubs()).map((h) => h.turn), (t) => t[1] === 180);
    check("Edit layout turns the hub shown and no other", lay[1] !== 180 && JSON.stringify(turns) === JSON.stringify(lay.map((t, i) => (i === 1 ? 180 : t))), `${lay} -> ${turns}`);
    await shot("window-2-hubs-layout");
    await win.getByRole("button", { name: "Done" }).first().click();
    // hub 2 off: the window goes back to hub 1, and hub 2 stays in the row, grey
    await copy.plug([hub(1, FULL)]);
    const gone = await until(() => drawn(win), (d) => d.hubs[1]?.off);
    check("hub 2 pulled off: hub 1 large, hub 2 grey under its name", gone.hubs[0].large && gone.hubs[1].off && gone.hubs[1].name === "Streaming desk", JSON.stringify(gone.hubs.slice(0, 2).map((h) => [h.name, h.off, h.large])));
    // forgotten from its menu, after a question
    const count = (await copy.state()).profiles.length, known = (await copy.hubs()).length; // (the eight of before are remembered)
    await pick(1);
    await win.locator(".hub-menu .menu-row.danger").click();
    const ask = win.locator(".confirm");
    check("a question comes first", /Forget Streaming desk\?/.test(await ask.innerText()) && known > 1 && (await copy.hubs()).length === known);
    await shot("window-forget");
    await ask.getByRole("button", { name: "Forget" }).click();
    check("then it alone is forgotten", (await until(() => copy.hubs(), (h) => h.length === known - 1)).length === known - 1 && !(await copy.hubs()).some((h) => h.name === "Streaming desk"));
    check("its profiles stay", (await copy.state()).profiles.length === count);
    for (let left = known - 1; left > 1; left--) {
      await until(() => win.locator(".hub").count(), (n) => n === left); // the row says it a moment after the engine
      await pick(1);
      await win.locator(".hub-menu .menu-row.danger").click();
      await ask.getByRole("button", { name: "Forget" }).click();
      await until(async () => ((await copy.state()).hubs ? (await copy.hubs()).length : 1), (n) => n === left - 1);
    }
    check("one hub again: no row", (await until(() => win.locator(".hubs").count(), (n) => n === 0)) === 0 && !(await copy.state()).hubs);
  } finally {
    await copy.stop();
  }
  check("window: nothing came up on the owner's screen", ...screenClean(copy.dir));
}

/** Each hub's own profiles: the first ones made once, pages and programs a hub at a time, its lights, the old way and back. */
async function profiles() {
  const copy = new Copy("profiles", 9514);
  await copy.fresh();
  const key = (label, more = {}) => ({ action: "obs.mute", params: { mode: "pushToTalk", input: "Mic" }, look: { label }, ...more });
  const file = (p) => path.join(copy.dir, "profiles", `${p}.json`);
  const mine = {
    desk: { id: "desk", name: "Desk", apps: [], pages: [{ id: "tools", name: "Tools" }], controls: { "keys.0": key("a"), "keys.1": { action: "core.page", params: { page: "tools" } }, "keys.15": key("b"), "keys.16": { action: "core.page", params: { page: "tools" } }, "tools/keys.2": key("c"), "tools/keys.17": key("d"), "dial.1": key("e") } },
    ps: { id: "ps", name: "Photoshop", apps: ["Photoshop.exe"], controls: { "keys.2": key("f"), "keys.18": key("g") } },
    obs: { id: "obs", name: "OBS", apps: ["obs64.exe"], controls: { "keys.3": key("h") } },
  };
  fs.rmSync(file("hubs"));
  const settingsFile = path.join(copy.dir, "settings.json"), settings = () => JSON.parse(fs.readFileSync(settingsFile, "utf8"));
  const put = () => (Object.values(mine).forEach((p) => fs.writeFileSync(file(p.id), JSON.stringify(p, null, 2))), fs.writeFileSync(settingsFile, JSON.stringify({ ...settings(), active: "desk", fallback: "desk", pinned: false, autoSwitch: true })));
  put();
  const [one, two] = [hub(1, ["keys@2-3", "dial@1-3-4"]), hub(2, ["keys@2-3", "dial@1-3-4"])];
  const bytes = () => Object.keys(mine).map((p) => sha(fs.readFileSync(file(p)))).join();
  const names = async () => (await copy.state()).profiles.map((p) => p.name).sort().join(", ");
  const shows = async () => { const s = await copy.state(); return s.hubs.map((h) => [s.profiles.find((p) => p.id === h.active)?.name, h.page]); };
  const front = (exe) => copy.post("test/foreground", { exe, title: "" });
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  await copy.start(spec([hub(1, ["keys@2-3", "keys@3-3", "dial@1-3-4"])]));
  try {
    await copy.uses("keys", 15, "press");
    check("two keys modules on one hub: nothing is copied", (await names()) === "Desk, OBS, Photoshop" && !settings().hubs);
    await copy.stop();
    // somebody with two hubs since 1.0
    fs.rmSync(path.join(copy.dir, "module-numbers.json"), { force: true });
    const before = bytes();
    await copy.start(spec([one, two]));
    const made = "Desk, Desk · Hub 2, OBS, Photoshop, Photoshop · Hub 2";
    check("a second hub: a copy of each profile that had something on it", (await until(names, (n) => n === made)) === made, await names());
    check("the profiles themselves are as they were", bytes() === before);
    check("a backup was made first", fs.readdirSync(path.join(copy.dir, "backups")).some((b) => /second hub/.test(b)));
    const s = await copy.snapshot(), id = Object.fromEntries(s.modules.filter((m) => m.kind === "base").map((m) => [m.serial, m.hub])), firsts = Object.fromEntries(s.modules.map((m) => [m.id, m.first]));
    const k2 = firsts["keys:K20"], copyOf = async (name) => (await copy.state()).profiles.find((p) => p.name === name).id;
    const desk2 = await copyOf("Desk · Hub 2");
    check("hub 2's keys do what they did", same(await copy.uses("keys", k2, "press"), [`${desk2} keys.0`, `${desk2} keys.0`]));
    await copy.stop();
    await copy.start(spec([one, two]));
    check("after a restart none is made twice", (await names()) === made, await names());
    await copy.stop();
    const { hubs: _, ...older } = settings();
    fs.writeFileSync(settingsFile, JSON.stringify(older));
    await copy.start(spec([one, two]));
    await until(copy.hubs, (h) => h.length === 2);
    check("nor after a version that threw the list of hubs away", (await until(names, (n) => n === made)) === made, await names());

    // pages: each hub's its own
    await copy.post("test/input", { kind: "keys", index: k2 + 1, gesture: "press" });
    check("a page key on hub 2 turns hub 2's page", same(await until(shows, (x) => x[1][1] === "tools"), [["Desk", null], ["Desk · Hub 2", "tools"]]), JSON.stringify(await shows()));
    check("and its keys are that page's", same(await copy.uses("keys", k2 + 2, "press"), [`${desk2} tools/keys.2`, `${desk2} tools/keys.2`]));
    await copy.post("test/input", { kind: "keys", index: 1, gesture: "press" });
    check("hub 1 turns its own", same(await until(shows, (x) => x[0][1] === "tools"), [["Desk", "tools"], ["Desk · Hub 2", "tools"]]));

    // programs: every hub that has a profile for it
    await front("Photoshop.exe");
    check("a program both have one for", same(await until(shows, (x) => x[1][0] === "Photoshop · Hub 2"), [["Photoshop", null], ["Photoshop · Hub 2", null]]), JSON.stringify(await shows()));
    await front("obs64.exe");
    check("one only hub 1 has: hub 2 goes back to its own", same(await until(shows, (x) => x[0][0] === "OBS"), [["OBS", null], ["Desk · Hub 2", null]]), JSON.stringify(await shows()));
    await front("notepad.exe");
    check("one none has", same(await until(shows, (x) => x[0][0] === "Desk"), [["Desk", null], ["Desk · Hub 2", null]]));
    // picked by hand on hub 2: its home, not hub 1's
    await copy.invoke("profile_activate", { id: await copyOf("Photoshop · Hub 2") });
    await front("explorer.exe");
    await front("notepad.exe");
    check("a profile picked for hub 2 stays there", same(await until(shows, (x) => x[1][0] === "Photoshop · Hub 2"), [["Desk", null], ["Photoshop · Hub 2", null]]), JSON.stringify(await shows()));

    // the first hub's profile on it, and back
    await copy.invoke("hub_same", { hub: id.B2, same: true });
    check("the same profile as hub 1: its keys go on from hub 1's", same(await until(() => copy.uses("keys", k2, "press"), (r) => r[0] === `desk keys.${k2}`), [`desk keys.${k2}`, `desk keys.${k2}`]) && same(await shows(), [["Desk", null], ["Desk", null]]));
    await copy.invoke("hub_same", { hub: id.B2, same: false });
    check("and its own again", (await until(shows, (x) => x[1][0] === "Photoshop · Hub 2"))[1][0] === "Photoshop · Hub 2");

    // its own lights: the edge of one hub, the other's as it was
    const edge = async () => { const l = (await copy.get("leds")).shown; return ["B1", "B2"].map((b) => l[`base:${b}`]?.[0]?.color); };
    const was = await until(edge, (e) => e.every(Boolean));
    check("both edges alike", was[0] === was[1], JSON.stringify(was));
    const lights = await copy.invoke("lights_get", { hub: id.B2 });
    await copy.invoke("lights_set", { hub: id.B2, lights: { ...lights, color: "#00ff00" } });
    const green = await until(edge, (e) => e[1] !== was[1]);
    check("hub 2's lights are its own", green[0] === was[0] && green[1] !== was[1] && same((await copy.state()).hubs.map((h) => h.own), [[], ["lights"]]), JSON.stringify(green));
    await copy.invoke("hub_style", { hub: id.B2, part: "lights", own: false });
    check("and as hub 1's again", same(await until(edge, (e) => e[1] === was[1]), was));

    // a copy of a whole profile for the other hub, and what an assistant makes for one
    await copy.invoke("profile_copy", { id: "obs", hub: id.B2 });
    check("a profile copied to hub 2 is on it", (await until(shows, (x) => x[1][0] === "OBS"))[1][0] === "OBS" && (await copy.uses("keys", k2 + 3, "press"))[0]?.endsWith(" keys.3"));
    const asked = await copy.post("profiles", { name: "Asked", hub: id.B2, controls: { "keys.4": key("x") } });
    check("the API makes one for a hub", asked.profile?.hub === id.B2 && (await copy.post("profiles", { name: "No", hub: "h-0" })).error?.includes("no hub"));
    check("and for the first when none is named", (await copy.post("profiles", { name: "Plain", controls: {} })).profile?.hub === undefined);
    // hub 1 away, and back: both as they were
    const all = await shows();
    await copy.plug([two]);
    check("hub 1 away: hub 2 goes on", same(await shows(), all) && (await copy.uses("keys", k2 + 3, "press"))[0]?.endsWith(" keys.3"));
    await copy.plug([one, two]);
    check("and hub 1 back with its own", same(await shows(), all));
  } finally {
    await copy.stop();
  }
  const log = fs.readFileSync(path.join(copy.dir, "logs", "hubdeck.log"), "utf8");
  check("profiles: no panic and no error in the log", !/panicked|\]\[ERROR\]\[(?!wgpu_hal)/.test(log), (log.match(/.*(panicked|\]\[ERROR\]\[(?!wgpu_hal)).*/) ?? [""])[0]);
  check("profiles: nothing came up on the owner's screen", ...screenClean(copy.dir));
}

/** One, two and three hubs with a moving scene on keys and dial: that each moves by itself, and what it costs. Drawn for real, sent nowhere. */
async function scenes() {
  const copy = new Copy("scenes", 9515);
  await copy.fresh();
  const kinds = ["clockwork", "koi", "synthwave"], hubs = [1, 2, 3].map((n) => hub(n, FULL)), log = () => fs.readFileSync(path.join(copy.dir, "logs", "hubdeck.log"), "utf8");
  const scene = (p, kind) => ({ ...p, effects: { layers: [{ kind }] } });
  await copy.start(spec([hubs[0]]));
  const table = [];
  /** 22 s of standing still but for the scenes: each hub's pictures a second and how busy the engine's thread was. */
  const measure = async (n) => {
    await sleep(22000);
    const busy = Number(log().match(/engine busy (\d+) %/g)?.at(-1)?.match(/\d+/)[0]), draw = log().match(/drawn \(([\d.]+) ms to draw/g)?.at(-1)?.match(/[\d.]+/)[0];
    const rates = n > 1 ? (await copy.get("test/rates")).hubs : [{ keys: Number(log().match(/of ([\d.]+) drawn/g)?.at(-1)?.match(/[\d.]+/)[0]) }];
    table.push(`${n} hub(s): engine busy ${busy} %, keys ${draw} ms a picture; ${rates.map((r) => `${r.keys?.toFixed(1)}/${r.dial?.toFixed(1) ?? "-"}${r.pace && r.pace < 24 ? ` held to ${r.pace}` : ""}`).join(", ")}`);
    return { busy, rates };
  };
  const dials = async () => Object.fromEntries((await copy.get("test/dials")).dials.map((d) => [d.module, sha(d.jpeg)]));
  try {
    await copy.invoke("profile_save", { profile: scene(profile(), kinds[0]) });
    const alone = await measure(1);
    check("one hub: its scene at 24 a second", alone.rates[0].keys >= 22, JSON.stringify(alone));
    await copy.plug(hubs.slice(0, 2));
    const ids = async () => (await copy.hubs()).map((h) => h.id);
    const give = async (n) => {
      const id = (await until(ids, (x) => x.length > n))[n], state = await until(copy.state, (s) => s.hubs?.[n]?.active);
      const own = await copy.invoke("profile_get", { id: state.hubs[n].active });
      await copy.invoke("profile_save", { profile: scene(own, kinds[n]) });
      return id;
    };
    const second = await give(1);
    const a = await dials(), moved = await until(dials, (d) => ["dial:D11", "dial:D21"].every((m) => d[m] && d[m] !== a[m]));
    check("both hubs' dials move, each with its own scene", ["dial:D11", "dial:D21"].every((m) => moved[m] !== a[m]) && moved["dial:D11"] !== moved["dial:D21"]);
    // the keys: the window takes those of the hub it shows
    const keys = async () => { const k = await copy.get("deck/keys"); return [k.module, sha(k.jpeg)]; };
    for (const [n, id] of (await ids()).entries()) {
      await copy.invoke("hub_shown", { hub: id });
      const first = await until(keys, (k) => k[0] === `keys:K${n + 1}0`), then = await until(keys, (k) => k[0] === first[0] && k[1] !== first[1]);
      check(`hub ${n + 1}'s keys move`, first[0] === `keys:K${n + 1}0` && then[1] !== first[1]);
    }
    await copy.post("test/input", { kind: "keys", index: (await copy.snapshot()).modules.find((m) => m.id === "keys:K20").first, gesture: "press" });
    const pair = await measure(2);
    check("two hubs: the one used last at 24 a second", pair.rates[1].keys >= 22, JSON.stringify(pair));
    // a screensaver tried in Look is on the hub the window shows, and a press on the other one does its job
    await copy.invoke("hub_shown", { hub: second });
    await copy.invoke("saver_try", { effect: "rain" });
    await until(() => copy.invoke("saver_shown"), Boolean);
    check("a press on the hub without the screensaver runs", (await copy.uses("keys", 2, "press"))[0] === "hubs keys.2");
    check("and ends it", (await until(() => copy.invoke("saver_shown"), (s) => !s)) === null);
    await copy.plug(hubs);
    await give(2);
    await copy.post("test/input", { kind: "keys", index: 1, gesture: "press" });
    const three = await measure(3);
    check("three hubs: the one used last at 24 a second", three.rates[0].keys >= 22, JSON.stringify(three));
    check("the engine's thread keeps up", three.busy < 95, String(three.busy));
    await copy.win.setViewportSize({ width: 1280, height: 820 });
    await copy.win.screenshot({ path: path.join(shots, "scenes-3-hubs.png") });
    // one pulled off while its scene moves: the others go on, and one hub alone is as before
    await copy.plug(hubs.slice(0, 2));
    await copy.plug(hubs.slice(0, 1));
    const last = await measure(3);
    check("the others off: hub 1 as at the start", last.rates[0].keys >= 22 && last.rates[1].keys === 0 && last.rates[2].keys === 0 && last.busy <= alone.busy + 8, JSON.stringify(last));
  } finally {
    await copy.stop();
  }
  console.log(table.join("\n"));
  check("scenes: no panic and no error in the log", !/panicked|\]\[ERROR\]\[(?!wgpu_hal)/.test(log()), (log().match(/.*(panicked|\]\[ERROR\]\[(?!wgpu_hal)).*/) ?? [""])[0]);
  check("scenes: nothing came up on the owner's screen", ...screenClean(copy.dir));
}

const PARTS = { devices, changes, window: windows, profiles, scenes };
fs.mkdirSync(shots, { recursive: true });
for (const p of parts) {
  const [at, before] = [Date.now(), results.length];
  if (!PARTS[p]) (console.log(`no part ${p}`), process.exit(2));
  await PARTS[p]().catch((e) => check(`${p} ran to its end`, false, `${e.message.slice(0, 300)} ${e.stack.split("\n").filter((l) => /hubs\.mjs/.test(l)).join(" ")}`));
  const mine = results.slice(before);
  console.log(`${p}: ${mine.filter(Boolean).length}/${mine.length} in ${Math.round((Date.now() - at) / 1000)} s`);
}
const passed = results.filter(Boolean).length;
console.log(`${passed}/${results.length}${passed === results.length ? "" : " FAILED"}`);
process.exit(passed === results.length ? 0 : 1);
