// HubDeck's usage reports (README.md says what is taken, kept and for how long).
import { addDay, cleanCrash, cleanFeedback, cleanReport, isInstall } from "./report.js";
import { stats } from "./stats.js";
import page from "./dashboard.html";

const MAX_BODY = 64 * 1024;
const CRASHES_A_DAY = 500;
const MESSAGES_A_DAY = 300;
const REPORT_DAYS = 396;
const CRASH_DAYS = 90;
const MESSAGE_DAYS = 365;

const json = (status, value) => new Response(JSON.stringify(value), { status, headers: { "content-type": "application/json", "cache-control": "no-store" } });
const day = (back = 0) => new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10);

/** The Monday of a day's week: reports are kept by week, not by the time they came. */
export function weekOf(isoDay) {
  const d = new Date(`${isoDay}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() - ((d.getUTCDay() + 6) % 7));
  return d.toISOString().slice(0, 10);
}

/** The body as JSON; undefined when it is too long or not JSON. Read in parts: a length in the
 *  headers may be missing or wrong. */
async function read(request) {
  const reader = request.body?.getReader();
  if (!reader) return undefined;
  const parts = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.byteLength;
    if (size > MAX_BODY) {
      await reader.cancel();
      return undefined;
    }
    parts.push(value);
  }
  try {
    return JSON.parse(await new Blob(parts).text());
  } catch {
    return undefined;
  }
}

async function allowed(request, env) {
  const given = (request.headers.get("authorization") ?? "").replace(/^Bearer /, "");
  if (!env.DASHBOARD_KEY || env.DASHBOARD_KEY.length < 32) return false;
  const hash = (s) => crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
  const [a, b] = (await Promise.all([hash(given), hash(env.DASHBOARD_KEY)])).map((x) => new Uint8Array(x));
  return a.reduce((d, x, i) => d | (x ^ b[i]), 0) === 0;
}

const COFFEE = "https://ko-fi.com/przemotar";
const CLICKS_A_DAY = 5000;

/** The coffee button of HubDeck's card: on to Ko-fi, whatever happens here, and one more for the day. Nothing of the
 *  request is kept: no address, no browser, no time. A program that calls itself a robot is not counted. */
const FROM = ["cup", "card", "sent", "news"];

async function coffee(request, env, counted) {
  const from = new URL(request.url).searchParams.get("from");
  const what = FROM.includes(from) ? `coffee.${from}` : "coffee";
  if (counted && !/bot|crawl|spider|preview|curl|wget|python/i.test(request.headers.get("user-agent") ?? "bot")) {
    try {
      await env.INSIGHTS.prepare("INSERT INTO clicks (day, what, n) VALUES (?1, ?3, 1) ON CONFLICT (day, what) DO UPDATE SET n = n + 1 WHERE n < ?2").bind(day(), CLICKS_A_DAY, what).run();
    } catch (e) {
      console.error(e?.message);
    }
  }
  return new Response(null, { status: 302, headers: { location: COFFEE, "cache-control": "no-store", "referrer-policy": "no-referrer", "x-robots-tag": "noindex" } });
}

async function handle(request, env) {
  const { pathname } = new URL(request.url);
  const route = `${request.method} ${pathname}`;
  const within = !env.LIMIT || (await env.LIMIT.limit({ key: request.headers.get("cf-connecting-ip") ?? "local" })).success;
  if (route === "GET /coffee") return coffee(request, env, within);
  if (!within) return json(429, { error: "too many requests" });
  if (route === "GET /") {
    return new Response(page, {
      headers: {
        "content-type": "text/html; charset=utf-8",
        "content-security-policy": "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        "x-robots-tag": "noindex",
        "referrer-policy": "no-referrer",
      },
    });
  }
  if (route === "GET /v1/stats") {
    if (!(await allowed(request, env))) return json(401, { error: "wrong key" });
    return json(200, await stats(env.INSIGHTS, weekOf(day(21)), weekOf(day(26 * 7)), new URL(request.url).searchParams.has("test")));
  }
  if (route === "POST /v1/usage") {
    const clean = cleanReport(await read(request));
    if (!clean) return json(400, { error: "not a report" });
    const { install } = clean, week = weekOf(day());
    const before = clean.body.daily && (await env.INSIGHTS.prepare("SELECT body FROM reports WHERE install = ? AND week = ?").bind(install, week).first());
    const body = before ? addDay(JSON.parse(before.body), clean.body) : clean.body;
    await env.INSIGHTS.prepare("INSERT OR REPLACE INTO reports (install, week, version, os, body) VALUES (?, ?, ?, ?, ?)").bind(install, week, body.version, body.os, JSON.stringify(body)).run();
    return json(200, { ok: true });
  }
  if (request.method === "DELETE" && pathname.startsWith("/v1/usage/")) {
    const install = pathname.slice("/v1/usage/".length);
    if (!isInstall(install)) return json(400, { error: "not an installation" });
    await env.INSIGHTS.prepare("DELETE FROM reports WHERE install = ?").bind(install).run();
    return json(200, { ok: true });
  }
  if (route === "POST /v1/feedback") {
    const f = cleanFeedback(await read(request));
    if (!f) return json(400, { error: "not a message" });
    const { n } = await env.INSIGHTS.prepare("SELECT count(*) n FROM feedback WHERE day = ?").bind(day()).first();
    if (n >= MESSAGES_A_DAY) return json(429, { error: "full for today" });
    await env.INSIGHTS.prepare("INSERT INTO feedback (day, version, os, kind, text, contact) VALUES (?, ?, ?, ?, ?, ?)").bind(day(), f.version, f.os, f.kind, f.text, f.contact).run();
    return json(200, { ok: true });
  }
  // the maker's phone asks for what came after the last message it has
  if (route === "GET /v1/feedback") {
    if (!(await allowed(request, env))) return json(401, { error: "wrong key" });
    const after = Number.parseInt(new URL(request.url).searchParams.get("after") ?? "0", 10) || 0;
    const { results } = await env.INSIGHTS.prepare("SELECT id, day, version, os, kind, text, contact FROM feedback WHERE id > ? ORDER BY id LIMIT 50").bind(after).all();
    return json(200, { messages: results });
  }
  if (route === "POST /v1/crash") {
    const crash = cleanCrash(await read(request));
    if (!crash) return json(400, { error: "not a crash report" });
    const { n } = await env.INSIGHTS.prepare("SELECT count(*) n FROM crashes WHERE day = ?").bind(day()).first();
    if (n >= CRASHES_A_DAY) return json(429, { error: "full for today" });
    await env.INSIGHTS.prepare("INSERT INTO crashes (day, version, os, place, body) VALUES (?, ?, ?, ?, ?)").bind(day(), crash.version, crash.os, crash.place, JSON.stringify(crash)).run();
    return json(200, { ok: true });
  }
  return json(404, { error: "nothing here" });
}

export default {
  async fetch(request, env) {
    try {
      return await handle(request, env);
    } catch (e) {
      console.error(e?.message);
      return json(500, { error: "failed" });
    }
  },
  async scheduled(_event, env) {
    await env.INSIGHTS.batch([env.INSIGHTS.prepare("DELETE FROM reports WHERE week < ?").bind(day(REPORT_DAYS)), env.INSIGHTS.prepare("DELETE FROM crashes WHERE day < ?").bind(day(CRASH_DAYS)), env.INSIGHTS.prepare("DELETE FROM clicks WHERE day < ?").bind(day(REPORT_DAYS)), env.INSIGHTS.prepare("DELETE FROM feedback WHERE day < ?").bind(day(MESSAGE_DAYS))]);
  },
};
