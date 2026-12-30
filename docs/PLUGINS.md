# Plugins and the local API

HubDeck runs plugins as separate programs and talks to them over a WebSocket on `127.0.0.1`. The
model follows the Stream Deck SDK where the concepts match (keys, dials) and adds what this deck
has (faders, the round dial screen). Any language works: a plugin is just a program that opens a
WebSocket.

## Installing a plugin

Put the plugin's folder into the plugins folder of the app data and restart HubDeck:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\dev.hubdeck.app\plugins\<plugin>\` |
| macOS | `~/Library/Application Support/dev.hubdeck.app/plugins/<plugin>/` |

Its actions then appear under "What should it do?" (the control's panel), in a group named after the plugin. A working example is in
`plugins/example-counter/` (Node 22 or later, no packages).

## manifest.json

```json
{
  "id": "com.example.counter",
  "name": "Counter",
  "version": "1.0.0",
  "command": "node plugin.js",
  "actions": [
    {
      "id": "count",
      "name": "Count presses",
      "description": "Shown under the action in the inspector.",
      "icon": "zap",
      "inputs": ["press", "turn", "slide"],
      "params": [
        { "key": "start", "label": "Start at", "type": "number", "default": 0, "min": 0, "max": 100 },
        { "key": "mode", "label": "Mode", "type": "select", "default": "a", "options": [["a", "First"], ["b", "Second"]] }
      ]
    }
  ]
}
```

- `id` and action ids: letters, digits, `.`, `-`, `_`. A binding stores `<plugin id>/<action id>`.
- `command` runs in the plugin's folder; a program in that folder wins over one on the `PATH`.
- `inputs`: `press` (keys, knob and dial pushes), `turn` (knobs, rollers, the dial), `slide` (faders).
- Param `type`: `text`, `multiline`, `number`, `select`, `app`, `target` (file or URL), `hotkey`.
  The inspector builds the form from them; the values arrive as `settings`.
- `icon`: one of the built-in icon names (see the icon picker).
- `permissions` (optional, top level): what the plugin uses, e.g. `["network", "files"]`. HubDeck
  shows it on the Plugins page so people know what they install; it does not sandbox plugins.

## Protocol

The plugin gets `HUBDECK_PORT`, `HUBDECK_PLUGIN` (its id) and `HUBDECK_TOKEN` in its environment,
connects to `ws://127.0.0.1:<port>` and first sends:

```json
{ "event": "register", "plugin": "<HUBDECK_PLUGIN>", "token": "<HUBDECK_TOKEN>" }
```

Every message is one JSON object with an `event`. A `context` is the control's id in the profile
(`keys.4`, `dial`, `knobs.1`, `<page>/keys.2`, with `:hold` or `:double` for those gestures).

From HubDeck to the plugin:

| event | fields | when |
|---|---|---|
| `willAppear` | action, context, settings | a control with this plugin's action is on screen (also right after registering) |
| `willDisappear` | action, context | it left (other profile or page) |
| `keyDown` / `keyUp` | action, context, settings | pressed / released |
| `dialRotate` | action, context, settings, ticks | turned; ticks > 0 clockwise or up |
| `slide` | action, context, settings, value | a fader moved, 0..100 |
| `state` | state | answer to `getState` |
| `error` | message | something the plugin sent was wrong |

From the plugin to HubDeck:

| event | fields | effect |
|---|---|---|
| `setTitle` | context, title | the key's label (null = back to the profile's) |
| `setImage` | context, image | the key's picture: a `data:image/png|jpeg|gif|webp|svg+xml;base64,...` URI |
| `setState` | context, state | true shows the key's "on" look (red by default, or the profile's second look) |
| `showFeedback` | value (0..1, optional), caption | shows a value ring or a caption on the dial for 1.5 s |
| `setLed` | context (`knobs.1`, `faders.0`, `base`), color (`#rrggbb`, null = back to the profile's) | lights one LED |
| `setPanelImage` | image (data URI, null = off) | one picture across all 15 keys (e.g. a game or a graph); keys still act |
| `switchProfile` | profile (id or name) | activates a profile |
| `run` | control, profile (id or name, optional); or action, params; kind (default `press`), value | does what a control of a profile does, or an action with these settings, without a press ([below](#running-an-action)) |
| `getState` | | answers with `state` (profiles, active profile, page, app in front) |
| `playGames` | on (true/false) | starts or ends game mode on the deck |
| `log` | message | written to the HubDeck log |

## Local API

Scripts and tools (a CLI, Claude Code hooks, an MCP server) use the same server. The port is in
`<app data>/api-port` and the token in `<app data>/api-token` (created on first start; keep it
private). Register with `"plugin": "api"` and that token, then send any of the plugin messages
above with `"control"` (or `"context"`) naming the control, e.g.

```json
{ "event": "setTitle", "control": "keys.0", "title": "Build OK" }
{ "event": "setState", "control": "keys.0", "state": true }
```

An API client also hears every control of the deck, whatever it is bound to:

```json
{ "event": "input", "control": "keys.3", "kind": "down" }
{ "event": "input", "control": "dial", "kind": "turn", "value": -2 }
{ "event": "input", "control": "faders.0", "kind": "slide", "value": 64 }
```

`kind` is `down`, `up`, `turn` (value = detents) or `slide` (value 0..100). The control still does
its own action too.

With several hubs on one computer (since 1.1.0) every control keeps a number of its own among all of them: the
keys of a second hub are `keys.15` on, in these events and as a plugin's `context`, and the event has the
hub's id in `hub`. In a profile each hub counts its controls from `keys.0`; `GET /api/modules` has both
numbers (`hubs[].modules[]`: `first` on the deck, `own` in the profile), and the state has what each hub shows
in `hubs`.

What the API sets stays until it is changed again or HubDeck restarts.

### Running an action

Once the user has switched on **Let other programs run your controls and actions** in Settings >
Plugins (it is off until then), a plugin or a script can do what a control does without a press,
for example from another deck:

```json
{ "event": "run", "control": "keys.3" }
{ "event": "run", "profile": "Streaming", "control": "tools/keys.2:hold" }
{ "event": "run", "action": "core.media", "params": { "command": "next" } }
{ "event": "run", "control": "dial", "kind": "turn", "value": -2 }
```

`control` (not `context`, which a plugin sends for its own control) runs the binding stored under
that id (with its page and gesture, as in the profile) in `profile` (id or name; without it, the
active profile, with several hubs the first one's). `action` runs an action as `GET /api/catalog` lists it (`core.*` or
`<plugin id>/<action id>`) with `params` as its settings. `kind` is `press` (the default: down,
then up), `down`, `up`, `turn` (value = detents) or `slide` (value 0..100), as in the `input` event;
for push to talk, send `down` and later `up`. A plugin action hears `keyDown`, `keyUp`,
`dialRotate` or `slide` as at a press.

A binding of the active profile runs as its control: the key's red corner, its toggle's side and its
timer are the key's own, and its plugin hears the control as `context`. Anything else runs on no
control, as `run.<profile id>/<control>` or `run.<action>`: a toggle there keeps a side apart from
its key's, and a timer, clock or pomodoro is refused, as is a system monitor's turn or a press set to
show its next value (they show only on their own control; its press that opens the system monitor
runs). A Stream Deck plugin's action run by `action` is pressed as a key if it can sit on one
(`run.<action>/keys.0`) and turned as a knob (`run.<action>/knobs.0`): two places, as on a Stream
Deck. What a Stream Deck plugin sets for a place on no control (a title, a picture, a state, what a
knob shows on the dial) is not drawn, as for a control that is not on screen, and a two-state action
there stays in its first state. Page actions turn the pages of the active profile.

A run is not a touch: it wakes no screen, ends no screensaver, counts no press, and API clients do
not hear it as `input`. A message HubDeck cannot run is answered with `error`; what the action then
does, or why it failed, shows in HubDeck as for a press.

While the switch is off, every `run` is answered with `error` (over HTTP `403`) that names it, and
nothing runs; switching it on or off takes effect at once. The state (`getState`, `GET /api/state`)
tells which: `apiRun` is `true` or `false`, and a HubDeck whose state has no `apiRun` has no `run`.

### Over HTTP

The same messages work as plain HTTP requests, handy for scripts and hooks. The port is in
`<app data>/api-http-port`; send the token as `Authorization: Bearer <token>`. The path names the
event and the body holds its fields:

```sh
TOKEN=$(cat "$APPDATA/dev.hubdeck.app/api-token")
PORT=$(cat "$APPDATA/dev.hubdeck.app/api-http-port")
curl -X POST "http://127.0.0.1:$PORT/api/setTitle" -H "Authorization: Bearer $TOKEN" \
     -d '{"control": "keys.0", "title": "Build OK"}'
curl -X POST "http://127.0.0.1:$PORT/api/run" -H "Authorization: Bearer $TOKEN" \
     -d '{"action": "core.media", "params": {"command": "next"}}'
curl "http://127.0.0.1:$PORT/api/state" -H "Authorization: Bearer $TOKEN"
```

`POST` answers `202` once HubDeck has the message; `POST /api/run` checks it first and answers
`200`, or `400` (a wrong message), `403` (`run` is switched off) or `404` (no such profile, binding
or action) with `{"error": ...}`.
`GET /api/state` answers with the state (profiles, active profile, page, app in front, game mode).
