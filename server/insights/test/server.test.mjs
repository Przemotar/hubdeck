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
  const sql = readFileSync(at("migrations/0001_start.sql"), "utf8").replace(/^--.*$/gm, "");
  for (const s of sql.split(";").map((x) => x.trim()).filter(Boolean)) await db.prepare(s).run();
});
after(() => mf?.dispose());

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
  assert.deepEqual(json.actions, [{ name: "core.launch", installs: 2, usedBy: 2, used: 32, failed: 1 }]);
  assert.deepEqual(json.errors, [{ name: "engine/spotify.rs:412", version: "0.2.8", installs: 2, times: 6 }]);
  assert.equal(json.weeks.length, 1);
});

test("texts of a person never get in", async () => {
  const C = "33333333-3333-4333-8333-333333333333", secret = "My Secret Project";
  const bad = report(C, {
    presets: [secret, "C:\\Users\\anna", "ok-one"], layers: [{ a: secret }], shown: { [secret]: { minutes: 5 }, "ok-one": { minutes: secret, picked: -1 } }, saverMinutes: { "C:\\anna": 3 }, features: ["anna@example.com"], language: secret, osVersion: secret, name: secret,
    modules: { [secret]: 1, keys: 1 }, actions: { [secret]: { set: 1 }, "core.text": { set: 1, text: secret } }, errors: { [secret]: 1, "/home/anna/x.rs:3": 1 },
  });
  assert.equal((await call("POST", "/v1/usage", bad)).status, 200);
  const row = (await db.prepare("SELECT * FROM reports WHERE install = ?").bind(C).first());
  assert.doesNotMatch(JSON.stringify(row), /Secret|anna|example/i);
  assert.deepEqual(JSON.parse(row.body).presets, ["ok-one"]);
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
