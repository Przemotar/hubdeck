# HubDeck's usage reports: the server

A Cloudflare Worker and a D1 database. HubDeck sends here only after its user said yes ("Help improve
HubDeck"), once a day since 0.3.0 (once a week from older ones); a crash report only with a click, after its text was shown.

## What is taken

| Request | What |
|---|---|
| `POST /v1/usage` | version, system, modules, names of HubDeck's own presets, layers, screensavers, options and actions, minutes each preset and screensaver was on the keys and how often it was picked, how often an action was used and failed, how long it was to be seen on the keys and the dial and how often each place of the window was opened (both since 0.3.0, after a yes to them), which of the known programs on a closed list have a place on the deck (`PROGRAMS`; any other counts as "other"), how the first deck was made (starter, assistant, by hand), places in HubDeck's code that wrote a warning (`engine/spotify.rs:412`), what failed and how since 1.1.0 (`keys.picture.os433`, `plugin.node`, `end.c0000005`), a random number of the installation |
| `GET /coffee` | the coffee button of the maker's card: on to Ko-fi, and one more in the day's count. No address, browser, version or time is kept |
| `DELETE /v1/usage/<number>` | sent when the user switches it off: everything of that installation is deleted |
| `POST /v1/crash` | the text the user saw, with version and system; no number of the installation |
| `GET /` and `GET /v1/stats` | the dashboard; its numbers open only with the key |

`src/report.js` is the whole list: a field not named there is dropped, and a value that does not look like an
identifier from HubDeck's code is dropped, so a text typed by a person cannot be stored. The app has the same rule on its
side (`app/src-tauri/src/engine/insights.rs`).

## What is kept

- One row per installation and week, by the week's Monday, no time of day: a day's report adds its counts to it, a weekly one replaces it. 13 months.
- Presses of the coffee button: a number a day, 13 months.
- Crash reports 90 days. At most 500 are taken a day.
- No addresses: an IP address is only the key of the limit of 20 requests a minute, held by Cloudflare's counter. The Worker writes no request logs.

## Running

```
pnpm install --ignore-workspace
pnpm test                      # the real runtime with a local database
echo DASHBOARD_KEY=<32 signs or more> > .dev.vars
pnpm dev                       # http://127.0.0.1:8791, never sees a Cloudflare login (isolated.mjs)
```

A test copy of HubDeck sends to it with `HUBDECK_INSIGHTS_URL=http://127.0.0.1:8791` beside `HUBDECK_AUTOMATION`; its
reports are marked `test` and counted apart.

Deploying: `wrangler d1 create hubdeck-insights`, the id into `wrangler.jsonc`, `wrangler d1 migrations apply INSIGHTS
--remote`, `wrangler secret put DASHBOARD_KEY`, `wrangler deploy`; then the address into `ENDPOINT` in `insights.rs`.
