// The server in the real runtime (workerd through Miniflare) with a local D1: node --test "test/*.test.mjs"
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { withoutPrivate } from "../src/report.js";

// Miniflare comes with wrangler
const require = createRequire(createRequire(import.meta.url).resolve("wrangler/package.json"));
const { Miniflare, convertV4MiniflareOptions } = require("miniflare");
const at = (p) => fileURLToPath(new URL(`../${p}`, import.meta.url));
const KEY = "TEST_ONLY_dashboard_key_0123456789abcdef";
const A = "11111111-1111-4111-8111-111111111111", B = "22222222-2222-4222-8222-222222222222";
let mf, db;

const call = async (method, path, body, headers = {}) => {
  const r = await mf.dispatchFetch(`http://local${path}`, { method, headers, body: body === undefined ? undefined : typeof body === "string" ? body : JSON.stringify(body) });
  const text = await r.text();
  return { status: r.status, text, json: r.headers.get("content-type")?.includes("json") ? JSON.parse(text) : null };
};
const stats = (q = "") => call("GET", `/v1/stats${q}`, undefined, { authorization: `Bearer ${KEY}` });
const report = (install, more = {}) => ({
  schema: 1, install, version: "0.2.8", os: "windows", osVersion: "11", arch: "x86_64", language: "en", days: 7, modules: { base: 1, keys: 1, dial: 1 }, profiles: 4,
  presets: ["neon-circuit"], layers: ["circuit"], savers: [], shown: { "neon-circuit": { minutes: 600, picked: 1 }, none: { minutes: 60, picked: 0 } }, saverMinutes: { fire: 30 }, features: ["autoProfiles"], actions: { "core.launch": { set: 5, used: 12, failed: 1 } }, errors: { "engine/spotify.rs:412": 3 }, crashes: 0, ...more,
});

before(async () => {
  mf = new Miniflare(convertV4MiniflareOptions({
    modules: [
      { type: "ESModule", path: at("src/index.js"), contents: readFileSync(at("src/index.js"), "utf8") },
      { type: "ESModule", path: at("src/report.js"), contents: readFileSync(at("src/report.js"), "utf8") },
      { type: "ESModule", path: at("src/stats.js"), contents: readFileSync(at("src/stats.js"), "utf8") },
      { type: "Text", path: at("src/dashboard.html"), contents: readFileSync(at("src/dashboard.html"), "utf8") },
    ],
    modulesRoot: at("src"),
    compatibilityDate: "2026-08-15",
    d1Databases: ["INSIGHTS"],
    bindings: { DASHBOARD_KEY: KEY },
  }));
  db = await mf.getD1Database("INSIGHTS");
  const sql = ["0001_start", "0002_feedback", "0003_clicks"].map((f) => readFileSync(at(`migrations/${f}.sql`), "utf8")).join("\n").replace(/^--.*$/gm, "");
  for (const s of sql.split(";").map((x) => x.trim()).filter(Boolean)) await db.prepare(s).run();
});
after(() => mf?.dispose());

test("how long an action stands on the deck and which places of the window are opened", async () => {
  const D = "7d1f3b1c-0000-4000-8000-00000000000d";
  assert.equal((await call("POST", "/v1/usage", report(D, { test: true, actions: { "core.launch": { set: 1, used: 0, failed: 0, minutes: 90, dialMinutes: 5 } }, places: { look: 4, deck: 9, "Secret Anna": 3, somewhere: 2 } }))).status, 200);
  const { json } = await stats("?test");
  assert.deepEqual(json.actions, [{ name: "core.launch", installs: 1, usedBy: 0, used: 0, failed: 0, minutes: 90, dialMinutes: 5 }]);
  assert.deepEqual(json.places, [{ name: "deck", installs: 1, times: 9 }, { name: "look", installs: 1, times: 4 }]);
  assert.equal((await call("DELETE", `/v1/usage/${D}`)).status, 200);
});

test("the coffee button leads on to Ko-fi and is counted by day, robots are not", async () => {
  const go = (agent) => mf.dispatchFetch("http://local/coffee", { redirect: "manual", headers: agent ? { "user-agent": agent } : {} });
  for (const agent of ["Mozilla/5.0 (Windows NT 10.0) Firefox/140.0", "Mozilla/5.0 (Windows NT 10.0) Firefox/140.0", "Discordbot/2.0", "curl/8.0"]) {
    const r = await go(agent);
    assert.equal(r.status, 302);
    assert.equal(r.headers.get("location"), "https://ko-fi.com/przemotar");
    assert.equal(r.headers.get("set-cookie"), null);
  }
  for (const from of ["news", "somebody", "cup"]) await mf.dispatchFetch(`http://local/coffee?from=${from}`, { redirect: "manual", headers: { "user-agent": "Mozilla/5.0" } });
  const { json } = await stats();
  assert.deepEqual(json.clicks.map((c) => [c.what, c.n]).sort(), [["coffee", 3], ["coffee.cup", 1], ["coffee.news", 1]], "by the place it was pressed in, a place of nobody's is none");
  const { results } = await db.prepare("SELECT * FROM clicks").all();
  assert.deepEqual(Object.keys(results[0]), ["day", "what", "n"], "nothing about who");
  assert.equal((await call("POST", "/coffee")).status, 404);
  // without its table the way to Ko-fi stays open
  await db.prepare("ALTER TABLE clicks RENAME TO away").run();
  assert.equal((await go("Mozilla/5.0")).status, 302);
  await db.prepare("ALTER TABLE away RENAME TO clicks").run();
});

test("what comes up and what is done with it, and how far the first start went", async () => {
  const E = "7d1f3b1c-0000-4000-8000-00000000000e";
  const day = (steps, more) => call("POST", "/v1/usage", report(E, { test: true, daily: true, places: {}, steps, ...more }));
  assert.equal((await day({ "card.seen": 1, "dial.call.used": 3, "hub.picked": 2, "twitch.done": 1, "search.my secret": 9, "Anna.seen": 1, card: 4 }, { firstStart: "step2" })).status, 200);
  assert.equal((await day({ "card.seen": 1, "card.coffee": 1 }, { firstStart: "step2; drop" })).status, 200);
  const { json } = await stats("?test");
  assert.deepEqual(Object.fromEntries(json.steps.map((p) => [p.name, p.times])), { "card.coffee": 1, "card.seen": 2, "dial.call.used": 3, "hub.picked": 2, "twitch.done": 1 });
  assert.deepEqual(json.firstStarts, [], "a value that is not one of ours is dropped");
  assert.equal((await day({}, { firstStart: "step2" })).status, 200);
  assert.deepEqual((await stats("?test")).json.firstStarts, [{ name: "step2", installs: 1 }]);
  assert.equal((await call("DELETE", `/v1/usage/${E}`)).status, 200);
});

test("a week's reports: the newest one counts, each installation once", async () => {
  assert.equal((await call("POST", "/v1/usage", report(A))).status, 200);
  assert.equal((await call("POST", "/v1/usage", report(A, { presets: ["winter-aurora"], shown: { "winter-aurora": { minutes: 1200, picked: 2 } }, actions: { "core.launch": { set: 5, used: 20, failed: 0 } } }))).status, 200);
  assert.equal((await call("POST", "/v1/usage", report(B, { os: "linux" }))).status, 200);
  const { json } = await stats();
  assert.equal(json.installs, 2);
  assert.deepEqual(json.worn.map((p) => p.name).sort(), ["neon-circuit", "winter-aurora"]);
  assert.deepEqual(json.presets, [
    { name: "winter-aurora", installs: 1, shownBy: 1, minutes: 1200, picked: 2 },
    { name: "neon-circuit", installs: 1, shownBy: 1, minutes: 600, picked: 1 },
    { name: "none", installs: 1, shownBy: 1, minutes: 60, picked: 0 },
  ]);
  assert.deepEqual(json.saverMinutes, [{ name: "fire", installs: 2, minutes: 60 }]);
  assert.deepEqual(json.actions, [{ name: "core.launch", installs: 2, usedBy: 2, used: 32, failed: 1, minutes: 0, dialMinutes: 0 }]);
  assert.deepEqual(json.places, [], "reports of older versions hold none");
  assert.deepEqual(json.errors, [{ name: "engine/spotify.rs:412", version: "0.2.8", installs: 2, times: 6 }]);
  assert.equal(json.weeks.length, 1);
});

test("texts of a person never get in", async () => {
  const C = "33333333-3333-4333-8333-333333333333", secret = "My Secret Project";
  const bad = report(C, {
    presets: [secret, "C:\\Users\\anna", "ok-one"], layers: [{ a: secret }], shown: { [secret]: { minutes: 5 }, "ok-one": { minutes: secret, picked: -1 } }, saverMinutes: { "C:\\anna": 3 }, features: ["anna@example.com"], language: secret, osVersion: secret, name: secret,
    modules: { [secret]: 1, keys: 1 }, actions: { [secret]: { set: 1 }, "core.text": { set: 1, text: secret } }, errors: { [secret]: 1, "/home/anna/x.rs:3": 1 },
    faults: { [secret]: 1, "keys.picture.os433": 1900, "keys.picture.C:/anna": 1, "plugin.net.anna.x": 1, "end.c0000005.start": 1 },
  });
  assert.equal((await call("POST", "/v1/usage", bad)).status, 200);
  const row = (await db.prepare("SELECT * FROM reports WHERE install = ?").bind(C).first());
  assert.doesNotMatch(JSON.stringify(row), /Secret|anna|example/i);
  assert.deepEqual(JSON.parse(row.body).presets, ["ok-one"]);
  assert.deepEqual(JSON.parse(row.body).faults, { "keys.picture.os433": 1900, "end.c0000005.start": 1 });
  assert.deepEqual(Object.keys(row).sort(), ["body", "install", "os", "version", "week"], "no time, no address");
});

test("what is not a report is refused", async () => {
  for (const b of ["", "nonsense", "[]", "null", { ...report(A), schema: 2 }, report("anna"), report(A, { version: "x" }), report(A, { os: "dos" }), JSON.stringify({ ...report(A), pad: "x".repeat(70_000) })]) {
    assert.equal((await call("POST", "/v1/usage", b)).status, 400, JSON.stringify(b).slice(0, 60));
  }
});

test("switching off takes the reports away", async () => {
  assert.equal((await call("DELETE", `/v1/usage/${B}`)).status, 200);
  assert.equal((await db.prepare("SELECT count(*) n FROM reports WHERE install = ?").bind(B).first()).n, 0);
  assert.equal((await db.prepare("SELECT count(*) n FROM reports WHERE install = ?").bind(A).first()).n, 1);
  assert.equal((await call("DELETE", "/v1/usage/%25")).status, 400);
});

test("test copies are counted apart", async () => {
  await call("POST", "/v1/usage", report("44444444-4444-4444-8444-444444444444", { test: true, presets: ["only-test"] }));
  assert.ok(!(await stats()).json.worn.some((p) => p.name === "only-test"));
  assert.deepEqual((await stats("?test")).json.worn.map((p) => p.name), ["only-test"]);
});

test("an account's name and serial numbers are not kept from an older HubDeck's crash report", async () => {
  const text = "autostart: on (C:\\Users\\ANNA B\\AppData\\Local\\hubdeck.exe) /Users/anna/x /home/anna/y dial:MHDD01AA221251601891: write failed";
  assert.equal(withoutPrivate(text), "autostart: on (C:\\Users\\(name)\\AppData\\Local\\hubdeck.exe) /Users/(name)/x /home/(name)/y dial:...1891: write failed");
});

test("a crash report is kept without an installation and grouped by place", async () => {
  const crash = { schema: 1, install: A, version: "0.2.8", os: "windows", place: "engine/canvas.rs:10", text: "panic <script>alert(1)</script>" };
  assert.equal((await call("POST", "/v1/crash", crash)).status, 200);
  assert.equal((await call("POST", "/v1/crash", crash)).status, 200);
  assert.equal((await call("POST", "/v1/crash", { ...crash, text: " " })).status, 400);
  const { json } = await stats();
  assert.equal(json.crashes.length, 1);
  assert.equal(json.crashes[0].times, 2);
  assert.doesNotMatch(JSON.stringify((await db.prepare("SELECT * FROM crashes").all()).results), new RegExp(A));
});

test("the numbers need the key, the page holds none", async () => {
  assert.equal((await call("GET", "/v1/stats")).status, 401);
  assert.equal((await call("GET", "/v1/stats", undefined, { authorization: "Bearer wrong" })).status, 401);
  const page = await call("GET", "/");
  assert.equal(page.status, 200);
  assert.doesNotMatch(page.text, new RegExp(KEY));
  assert.equal((await call("GET", "/other")).status, 404);
});

test("the nightly clean-up keeps its promise", async () => {
  const old = (days) => new Date(Date.now() - days * 86_400_000).toISOString().slice(0, 10);
  await db.prepare("INSERT INTO reports VALUES ('old', ?, '0.2.8', 'windows', '{}')").bind(old(420)).run();
  await db.prepare("INSERT INTO crashes (day, version, os, place, body) VALUES (?, '0.2.8', 'windows', 'old', '{}')").bind(old(91)).run();
  const worker = await mf.getWorker();
  await worker.scheduled({ cron: "23 3 * * *" });
  assert.equal((await db.prepare("SELECT count(*) n FROM reports WHERE install = 'old'").first()).n, 0);
  assert.equal((await db.prepare("SELECT count(*) n FROM crashes WHERE place = 'old'").first()).n, 0);
  assert.equal((await db.prepare("SELECT count(*) n FROM reports WHERE install = ?").bind(A).first()).n, 1);
});

test("a message from the author's card: kept as written, read only with the key, from where the reader stopped", async () => {
  const say = (more) => call("POST", "/v1/feedback", { schema: 1, version: "0.3.0", os: "windows", osVersion: "11", arch: "x86_64", ...more });
  assert.equal((await say({ kind: "missing", text: "  Zażółć\ngęślą <b>jaźń</b> \u202e ", contact: "ala@example.com" })).status, 200);
  assert.equal((await say({ kind: "made up", text: "x".repeat(9000) })).status, 200);
  assert.equal((await say({ kind: "like", text: "   " })).status, 400, "nothing written");
  assert.equal((await call("POST", "/v1/feedback", { text: "no version" })).status, 400);
  const get = (q, key = KEY) => call("GET", `/v1/feedback${q}`, undefined, { authorization: `Bearer ${key}` });
  assert.equal((await get("", "wrong")).status, 401);
  const { messages } = (await get("")).json;
  assert.equal(messages.length, 2);
  assert.deepEqual({ ...messages[0], day: "" }, { id: 1, day: "", version: "0.3.0", os: "windows 11", kind: "missing", text: "Zażółć\ngęślą <b>jaźń</b>", contact: "ala@example.com" });
  assert.equal(messages[1].kind, "");
  assert.equal(messages[1].text.length, 4000);
  assert.deepEqual((await get("?after=1")).json.messages.map((m) => m.id), [2]);
});

test("messages stop at the day's limit and go after a year", async () => {
  const today = new Date().toISOString().slice(0, 10);
  const add = (d) => db.prepare("INSERT INTO feedback (day, version, os, kind, text, contact) VALUES (?, '0.3.0', 'linux', '', 'x', '')").bind(d);
  await db.batch([add("2020-01-01"), ...Array.from({ length: 300 }, () => add(today))]);
  assert.equal((await call("POST", "/v1/feedback", { schema: 1, version: "0.3.0", os: "linux", text: "one more" })).status, 429);
  const worker = await mf.getWorker();
  await worker.scheduled({ cron: "23 3 * * *" });
  assert.equal((await db.prepare("SELECT count(*) n FROM feedback WHERE day = '2020-01-01'").first()).n, 0);
});

test("a day's reports add up in their week, the setup is the newest one's", async () => {
  const E = "7d1f3b1c-0000-4000-8000-00000000000e", day = (more) => report(E, { test: true, daily: true, days: 1, places: { deck: 2 }, faults: { "dial.leds.timeout": 2 }, start: "assistant", programs: { spotify: 2, other: 5, "Secret Anna": 1, anna: 1 }, ...more });
  await db.prepare("DELETE FROM reports WHERE json_extract(body, '$.test') = 1").run();
  assert.equal((await call("POST", "/v1/usage", day())).status, 200);
  assert.equal((await call("POST", "/v1/usage", day({ modules: { base: 1 }, programs: { chrome: 1 }, actions: { "core.volume": { set: 1, used: 3, failed: 0 } } }))).status, 200);
  const { json } = await stats("?test");
  const of = (list, name) => json[list].find((x) => x.name === name);
  assert.equal(json.installs, 1);
  assert.deepEqual([of("actions", "core.launch").used, of("actions", "core.volume").used, of("places", "deck").times, of("presets", "neon-circuit").minutes], [12, 3, 4, 1200]);
  assert.deepEqual([json.programs, json.starts, json.modules.map((m) => m.name)], [[{ name: "chrome", installs: 1 }], [{ name: "assistant", installs: 1 }], ["base"]]);
  assert.deepEqual(json.faults, [{ name: "dial.leds.timeout", version: "0.2.8", installs: 1, times: 4, most: 4 }]);
  const { body } = await db.prepare("SELECT body FROM reports WHERE install = ?").bind(E).first(), kept = JSON.parse(body);
  assert.deepEqual([kept.days, kept.reports, kept.errors["engine/spotify.rs:412"], kept.actions["core.launch"].set], [2, 2, 6, 0]);
  // an older HubDeck's weekly report still takes the week's place
  assert.equal((await call("POST", "/v1/usage", report(E, { test: true }))).status, 200);
  assert.equal(JSON.parse((await db.prepare("SELECT body FROM reports WHERE install = ?").bind(E).first()).body).actions["core.launch"].used, 12);
  assert.equal((await call("DELETE", `/v1/usage/${E}`)).status, 200);
});

test("a program's name passes only when it is on the list", async () => {
  const F = "7d1f3b1c-0000-4000-8000-00000000000f";
  await call("POST", "/v1/usage", report(F, { test: true, daily: true, programs: { spotify: 2, other: 5, anna: 1, "C:\\Users\\Anna\\x.exe": 1 }, start: "Anna" }));
  const kept = JSON.parse((await db.prepare("SELECT body FROM reports WHERE install = ?").bind(F).first()).body);
  assert.deepEqual([kept.programs, kept.start], [{ spotify: 2, other: 5 }, undefined]);
  await call("DELETE", `/v1/usage/${F}`);
});
