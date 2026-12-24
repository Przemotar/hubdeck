// The browser-demo walks on WebKit, the engine of the Mac's window, instead of Chromium (needs
// `node node_modules/playwright-core/cli.js install webkit` once in scripts/ui):
//   node --import ./scripts/ui/on-webkit.mjs scripts/ui/flows.mjs <out-dir>
import { createRequire } from "node:module";
const pw = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
pw.chromium.launch = (o = {}) => pw.webkit.launch({ headless: o.headless ?? true });
