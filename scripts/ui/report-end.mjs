// A problem written in Feedback arrives with the newest lines of the log and the modules that went away. A server of the walk's own
// takes the message; nothing leaves this computer.   node scripts/ui/report-end.mjs [hubdeck.exe]
import http from "node:http";
import path from "node:path";
import { copy, testBuild } from "./hidden-copy.mjs";

const got = [];
const server = http.createServer((q, a) => {
  let body = "";
  q.on("data", (d) => (body += d)).on("end", () => (/feedback/.test(q.url) && got.push(JSON.parse(body)), a.setHeader("content-type", "application/json"), a.end("{}")));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const c = await copy(path.resolve(process.argv[2] ?? testBuild), `report-end-${process.pid}`, 9500 + (process.pid % 90), { env: { HUBDECK_INSIGHTS_URL: `http://127.0.0.1:${server.address().port}` }, settings: { language: "en" } });
try {
  const line = (s, level, what) => `[2026-12-31][12:38:${String(s).padStart(2, "0")}][${level}][${what}`;
  const old = Array.from({ length: 30 }, (_, i) => line(i, "WARN", `hubdeck_lib::engine::plugins] plugin com.example.number-${i}.a-long-name-of-a-plugin-${"x".repeat(60)} stopped (exit code: 0), it never connected`));
  const report = ["HubDeck 1.1.2, Windows 11", "Modules: base 02.00.04.00, keys 02.00.01.00", ...old, line(40, "INFO", "mh_device::hub] disconnected base ...3100 (HID error: gone)"), line(41, "WARN", "hubdeck_lib::engine] THE LAST ONE")].join("\n");
  // a test copy reads the log of the installed program, so the window gets this report in its place
  await c.page.addInitScript((report) => {
    const real = window.fetch;
    window.fetch = (url, init) => (/ipc.*diagnostics_brief$/.test(decodeURIComponent(String(url?.url ?? url))) ? Promise.resolve(new Response(JSON.stringify(report), { headers: { "Tauri-Response": "ok", "Content-Type": "application/json" } })) : real(url, init));
  }, report);
  await c.page.evaluate(() => (localStorage.setItem("hubdeck.whatsNewSeen", "99.0"), localStorage.setItem("hubdeck.language", "en"), 0));
  await c.page.reload();
  await c.page.waitForSelector(".deck-area");
  await c.page.locator(".help-menu button").nth(1).click();
  await c.page.locator(".fb-pop textarea").fill("The deck restarts when I change the page.");
  await c.page.waitForFunction(() => document.querySelector(".fb-pop pre")?.textContent?.length > 100);
  await c.page.locator(".fb-pop button.primary").click();
  for (let i = 0; i < 40 && !got.length; i++) await new Promise((r) => setTimeout(r, 250));
  const text = got[0]?.text ?? "";
  if (!text) console.log("the form says:", await c.page.locator(".fb-pop").innerText().catch(() => "closed"), await c.page.evaluate(() => document.activeElement?.className));
  check("the message arrives, the words first", text.startsWith("The deck restarts when I change the page.\n---\nHubDeck "), `${text.length} letters`);
  check("with the last line of the log, whole", text.includes("THE LAST ONE"), text.slice(-90));
  check("with the module that went away and what the deck is", text.includes("disconnected base ...3100") && text.includes("Modules: base 02.00.04.00"));
  check("the oldest lines give way, whole ones", !text.includes("number-0.") && text.split("\n").slice(4).every((l) => l.startsWith("[")));
  check("within what the server takes", text.length <= 4000);
  check("no errors in the window", !c.errors.length, c.errors.join(" | "));
} finally {
  await c.end();
  server.close();
}
process.exit(bad ? 1 : 0);
