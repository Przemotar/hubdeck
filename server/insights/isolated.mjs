// Runs wrangler with an empty Cloudflare config folder and no CLOUDFLARE_* variables, so a local run
// can never see or use the login kept on this computer. A deploy is done by hand, without this script.
//   node isolated.mjs wrangler dev --local
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const home = mkdtempSync(join(tmpdir(), "hubdeck-wrangler-"));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(CLOUDFLARE_|CF_)/i.test(k)));
Object.assign(env, { XDG_CONFIG_HOME: home, WRANGLER_SEND_METRICS: "false", CI: "1" });
const [tool, ...args] = process.argv.slice(2);
if (tool !== "wrangler") throw new Error("only wrangler");
const bin = fileURLToPath(new URL("./node_modules/wrangler/bin/wrangler.js", import.meta.url));
const { status } = spawnSync(process.execPath, [bin, ...args], { stdio: "inherit", env });
rmSync(home, { recursive: true, force: true });
process.exit(status ?? 1);
