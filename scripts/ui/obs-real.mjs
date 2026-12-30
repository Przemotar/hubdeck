// Every OBS action against a real OBS, unseen: a portable OBS (its zip unpacked, `portable_mode.txt` beside `bin`) started into the
// tray with two profiles and scene collections made here, no microphone and no screen in them; the stream goes to an ffmpeg that
// listens on this computer. A second connection to OBS says what really happened; HubDeck is a test copy (virtual modules, off screen).
// OBS comes to the front for a moment when it starts and ends (docs/KNOWLEDGE.md > OBS, tried for real): not while the owner is at the PC.
// In two parts that can run beside each other, each with an OBS folder of its own (`cp -al` makes the second one):
//   node scripts/ui/obs-real.mjs <obs folder> <1 | 2> [hubdeck.exe] [out-dir]
import { execFileSync, spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const obs = path.resolve(process.argv[2] ?? ""), part = Number(process.argv[3]), exe = path.resolve(process.argv[4] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe"));
const out = path.resolve(process.argv[5] ?? path.join(root, "logs", `obs-real-${part}`)), dir = path.join(os.tmpdir(), `hubdeck-obs-real-${part}`), films = path.join(dir, "films");
if (!fs.existsSync(path.join(obs, "portable_mode.txt"))) throw new Error("the folder of a portable OBS comes first");
if (part !== 1 && part !== 2) throw new Error("which part, 1 or 2?");
const WS = 4465 + part, RTMP = 19350 + part, CDP = 9520 + part, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
fs.mkdirSync(films);

// --- OBS's own files
const config = path.join(obs, "config", "obs-studio"), write = (file, text) => (fs.mkdirSync(path.dirname(path.join(config, file)), { recursive: true }), fs.writeFileSync(path.join(config, file), text));
const slash = (p) => p.replaceAll("\\", "/");
fs.rmSync(path.join(obs, "config"), { recursive: true, force: true });
write("global.ini", "[General]\nFirstRun=true\nEnableAutoUpdates=false\n");
write("user.ini", "[General]\nFirstRun=true\nLanguage=en-US\nEnableAutoUpdates=false\nConfirmOnExit=false\n\n[Basic]\nProfile=Alpha\nProfileDir=Alpha\nSceneCollection=Alpha\nSceneCollectionFile=Alpha\nConfigOnNewProfile=false\n\n[BasicWindow]\nSysTrayEnabled=true\nSysTrayWhenStarted=true\n");
write("plugin_config/obs-websocket/config.json", JSON.stringify({ alerts_enabled: false, auth_required: false, first_load: false, server_enabled: true, server_port: WS, server_password: "unused-here" }));
execFileSync("ffmpeg", ["-v", "error", "-f", "lavfi", "-i", "sine=440:duration=60", path.join(dir, "tone.wav")]);
const scene = (name) => ({ id: "scene", name, settings: { items: [], id_counter: 0 } });
for (const name of ["Alpha", "Beta"]) {
  const scenes = name === "Alpha" ? ["One", "Two"] : ["Three"];
  write(`basic/scenes/${name}.json`, JSON.stringify({ name, current_scene: scenes[0], current_program_scene: scenes[0], scene_order: scenes.map((n) => ({ name: n })), sources: scenes.map(scene) }));
  write(`basic/profiles/${name}/basic.ini`, `[General]\nName=${name}\n\n[Output]\nMode=Simple\n\n[SimpleOutput]\nFilePath=${slash(films)}\nRecRB=true\nRecRBTime=10\nRecQuality=Small\nStreamEncoder=x264\nRecEncoder=x264\nVBitrate=300\n\n[Video]\nBaseCX=640\nBaseCY=360\nOutputCX=640\nOutputCY=360\nFPSType=0\nFPSCommon=30\n`);
  write(`basic/profiles/${name}/service.json`, JSON.stringify({ type: "rtmp_custom", settings: { server: `rtmp://127.0.0.1:${RTMP}/live`, key: "k", use_auth: false } }));
}

// --- the deck
const key = (action, params, label) => ({ action, params, look: { label } });
const controls = {
  "keys.0": key("obs.scene", { scene: "Two" }, "Two"),
  "keys.1": key("obs.record", {}, "Record"),
  "keys.2": key("obs.recordPause", {}, "Pause"),
  "keys.3": key("obs.stream", {}, "Stream"),
  "keys.4": key("obs.replayBuffer", {}, "Buffer"),
  "keys.5": key("obs.replay", {}, "Replay"),
  "keys.6": key("obs.mute", { input: "Tone", mode: "toggle" }, "Mute"),
  "keys.7": key("obs.source", { source: "Colour", scene: "" }, "Source"),
  "keys.8": key("obs.studioMode", {}, "Studio"),
  "keys.9": part === 1 ? key("obs.transition", { transition: "Cut" }, "Cut") : key("core.counter", { name: "Falls" }, "Falls"),
  "keys.10": key("obs.sceneCollection", { collection: "Beta" }, "Coll"),
  "keys.11": key("obs.profile", { profile: "Beta" }, "Prof"),
  "keys.12": key("obs.filter", { source: "Colour", filter: "Tint" }, "Filter"),
  "keys.13": key("obs.screenshot", { source: "", folder: "" }, "Shot"),
  // the camera only says here that its driver is not installed
  "keys.14": part === 1 ? key("obs.virtualCam", {}, "Cam") : key("core.clip", { with: "obs" }, "Clip"),
  dial: { action: "core.live", params: { source: "obs" } },
  "knobs.0": { action: "obs.volume", params: { input: "Tone", step: 1 } },
};
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "s.json"), JSON.stringify({ id: "s", name: "OBS", apps: [], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "s", fallback: "s", obsUrl: `ws://127.0.0.1:${WS}`, motion: { page: false, song: false } }));

let bad = 0;
const started = [], check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more !== "" ? `: ${more}` : ""}`));
const start = (file, args, opts = {}) => { const p = spawn(file, args, { stdio: "ignore", windowsHide: true, ...opts }); started.push(p); return p; };
const kill = (p) => spawnSync("taskkill", ["/F", "/T", "/PID", String(p.pid)]);
const stop = () => started.forEach((p) => p.exitCode === null && kill(p));
setTimeout(() => (console.log("FAIL  the walk took over 3 min"), stop(), process.exit(1)), 180000);
const until = async (f, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) { const v = await Promise.resolve(f()).catch(() => false); if (v) return v; } return false; };

/** The walk's own connection to OBS. */
const connect = () => new Promise((yes, no) => {
  const ws = new WebSocket(`ws://127.0.0.1:${WS}`), waits = new Map(), events = [];
  let n = 0;
  ws.onerror = () => no(new Error("OBS does not answer"));
  ws.onmessage = ({ data }) => {
    const { op, d } = JSON.parse(data);
    if (op === 0) ws.send(JSON.stringify({ op: 1, d: { rpcVersion: 1, eventSubscriptions: 2047 } }));
    if (op === 2) yes({ events, call: (requestType, requestData = {}) => new Promise((done, fail) => (waits.set(String(++n), [done, fail, requestType]), ws.send(JSON.stringify({ op: 6, d: { requestType, requestId: String(n), requestData } })))) });
    if (op === 5) events.push([d.eventType, d.eventData]);
    if (op === 7) { const [done, fail, what] = waits.get(d.requestId); d.requestStatus.result ? done(d.responseData ?? {}) : fail(new Error(`${what}: ${d.requestStatus.code} ${d.requestStatus.comment ?? ""}`)); }
  };
});
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const press = (index) => api("POST", "test/input", { kind: "keys", index, gesture: "press" });
const turn = (value) => api("POST", "test/input", { kind: "knobs", index: 0, gesture: "turn", value });
const picture = async () => (await api("GET", "deck/keys")).jpeg;
/** The keys once they stand still; first they get time to begin, which on a busy computer takes a while. */
const still = async () => { await sleep(500); let was = await picture(); for (let i = 0; i < 40; i++) { await sleep(160); const now = await picture(); if (now === was) return now; was = now; } return was; };
const save = async (name) => fs.writeFileSync(path.join(out, `${name}.jpg`), Buffer.from(await still(), "base64"));
const log = () => fs.readdirSync(path.join(dir, "logs")).filter((f) => f.endsWith(".log")).map((f) => read(path.join("logs", f))).join("\n");
const troubles = () => log().split("\n").filter((l) => l.includes("OBS: ")).map((l) => l.replace(/^.*OBS: /, "")), files = (ext) => fs.readdirSync(films).filter((f) => f.endsWith(ext));

/** A key that turns something on and off: OBS does it, the key says so, both ways, and when it is done in OBS itself. */
async function both(name, index, isOn, inObs) {
  const off = await still();
  await press(index);
  check(`${name}: on`, await until(isOn), troubles().at(-1) ?? "");
  await until(async () => (await picture()) !== off);
  const on = await still();
  check(`${name}: the key says it is on`, on !== off);
  await press(index);
  check(`${name}: off`, await until(async () => !(await isOn())));
  check(`${name}: the key is as it was`, (await still()) === off);
  if (!inObs) return;
  await inObs(true);
  await until(isOn);
  check(`${name}: turned on in OBS, the key follows`, await until(async () => (await picture()) === on));
  await inObs(false);
  await until(async () => !(await isOn()));
  check(`${name}: and off`, await until(async () => (await picture()) === off));
}

try {
  if (part === 2) start("ffmpeg", ["-v", "error", "-listen", "1", "-i", `rtmp://127.0.0.1:${RTMP}/live/k`, "-f", "null", "-"]);
  start(path.join(obs, "bin", "64bit", "obs64.exe"), ["--portable", "--multi", "--minimize-to-tray", "--disable-updater", "--disable-shutdown-check", "--disable-missing-files-check"], { cwd: path.join(obs, "bin", "64bit") });
  const o = await until(connect, 40000);
  if (!o) throw new Error("OBS did not open its socket");
  const say = async (kind, field, data) => (await o.call(kind, data))[field];
  const opened = Date.now();
  await until(() => o.call("GetSceneList"), 20000); // 207 to everything until it is up
  console.log(`      its socket answers, OBS itself is not ready for ${Date.now() - opened} ms more`);
  check("a real OBS answers", true, `${(await o.call("GetVersion")).obsVersion}, obs-websocket ${(await o.call("GetVersion")).obsWebSocketVersion}`);
  const inputs = (await o.call("GetInputList")).inputs.map((i) => i.inputName);
  check("no microphone, no screen in it", inputs.length === 0, inputs.join(", "));
  await o.call("CreateInput", { sceneName: "One", inputName: "Colour", inputKind: "color_source_v3", inputSettings: { color: 0xffcc6600, width: 640, height: 360 } });
  await o.call("CreateInput", { sceneName: "One", inputName: "Tone", inputKind: "ffmpeg_source", inputSettings: { local_file: slash(path.join(dir, "tone.wav")), looping: true } });
  await o.call("CreateSourceFilter", { sourceName: "Colour", filterName: "Tint", filterKind: "color_filter_v2", filterSettings: { saturation: -1 } });
  const item = await say("GetSceneItemId", "sceneItemId", { sceneName: "One", sourceName: "Colour" });

  start(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(CDP), HUBDECK_OWN_OBS: "1" } });
  await until(async () => (await api("GET", "state"))?.active === "s" || (await api("GET", "controls")).profile === "OBS", 40000);
  check("HubDeck connects", await until(() => log().includes("OBS connected"), 15000));
  await sleep(2500);
  await save("0-first");

  if (part === 1) {
    const before = await still(), live = () => say("GetCurrentProgramScene", "currentProgramSceneName"), off = await still();
    await press(0);
    check("scene: Two is live", await until(async () => (await live()) === "Two"));
    check("scene: the key says so", await until(async () => (await picture()) !== off));
    await o.call("SetCurrentProgramScene", { sceneName: "One" });
    check("scene: changed in OBS, the key follows", await until(async () => (await picture()) === off));

    const muted = () => say("GetInputMute", "inputMuted", { inputName: "Tone" });
    await both("mute", 6, muted, (on) => o.call("SetInputMute", { inputName: "Tone", inputMuted: on }));

    const db = () => say("GetInputVolume", "inputVolumeDb", { inputName: "Tone" });
    await turn(-1);
    check("volume: one notch is 1 dB", await until(async () => Math.abs((await db()) + 1) < 0.05), (await db()).toFixed(2));
    for (let i = 0; i < 12; i++) (await turn(-1), await sleep(12));
    check("volume: twelve quick notches are 12 dB", await until(async () => Math.abs((await db()) + 13) < 0.05), (await db()).toFixed(2));
    await sleep(700); // not one more after them
    check("volume: and no more", Math.abs((await db()) + 13) < 0.05, (await db()).toFixed(2));
    await o.call("SetInputVolume", { inputName: "Tone", inputVolumeDb: -30 });
    await sleep(200);
    await turn(1);
    check("volume: moved in OBS, the next notch goes on from there", await until(async () => Math.abs((await db()) + 29) < 0.05), (await db()).toFixed(2));

    const shown = () => say("GetSceneItemEnabled", "sceneItemEnabled", { sceneName: "One", sceneItemId: item });
    await press(7);
    check("source: hidden", await until(async () => !(await shown())));
    const hidden = await still();
    await press(7);
    check("source: shown again", await until(shown));
    const visible = await still();
    check("source: the key tells one from the other", hidden !== visible);
    check("source: and it told it before the first press", visible === off);
    await o.call("SetSceneItemEnabled", { sceneName: "One", sceneItemId: item, sceneItemEnabled: false });
    check("source: hidden in OBS, the key follows", await until(async () => (await picture()) === hidden));
    await o.call("SetSceneItemEnabled", { sceneName: "One", sceneItemId: item, sceneItemEnabled: true });
    await sleep(300);

    const tinted = () => say("GetSourceFilter", "filterEnabled", { sourceName: "Colour", filterName: "Tint" });
    const withTint = await still();
    await press(12);
    check("filter: off", await until(async () => !(await tinted())));
    const plain = await still();
    await press(12);
    check("filter: on again", await until(tinted));
    check("filter: the key tells one from the other", plain !== (await still()));
    check("filter: and it told it before the first press", (await still()) === withTint);

    await both("studio mode", 8, () => say("GetStudioModeEnabled", "studioModeEnabled"), (on) => o.call("SetStudioModeEnabled", { studioModeEnabled: on }));
    await o.call("SetStudioModeEnabled", { studioModeEnabled: true });
    await o.call("SetCurrentPreviewScene", { sceneName: "Two" });
    await press(9);
    check("transition: the preview went live", await until(async () => (await live()) === "Two"));
    check("transition: with the one named", (await say("GetCurrentSceneTransition", "transitionName")) === "Cut");
    await o.call("SetStudioModeEnabled", { studioModeEnabled: false });
    await o.call("SetCurrentProgramScene", { sceneName: "One" });
    await sleep(400);

    await press(11);
    check("profile: Beta", await until(async () => (await o.call("GetProfileList")).currentProfileName === "Beta"));
    await save("3-profile");
    await o.call("SetCurrentProfile", { profileName: "Alpha" });

    // another collection has other scenes and sources: what HubDeck knows by name must follow
    await press(10);
    check("collection: Beta", await until(async () => (await o.call("GetSceneCollectionList")).currentSceneCollectionName === "Beta"));
    await sleep(1500);
    const other = await still();
    fs.writeFileSync(path.join(out, "4-collection.jpg"), Buffer.from(other, "base64"));
    await press(10); // it is there already: nothing changes
    await o.call("CreateInput", { sceneName: "Three", inputName: "Colour", inputKind: "color_source_v3", inputSettings: {} });
    await sleep(1200);
    check("collection: a source that came later is known", (await still()) !== other);
    await o.call("SetCurrentSceneCollection", { sceneCollectionName: "Alpha" });
    await sleep(2500);
    check("collection: back in the first, every key is as it was", (await still()) === before);
    await o.call("SetInputVolume", { inputName: "Tone", inputVolumeDb: -10 });
    await turn(1);
    await press(14);
    await sleep(1500);
    console.log(`      virtual camera (its driver is not installed here): active ${await say("GetVirtualCamStatus", "outputActive").catch((e) => e.message)}; HubDeck: ${troubles().at(-1) ?? "says nothing"}`);
    check("collection: the knob goes on from the level there", await until(async () => Math.abs((await db()) + 9) < 0.05), (await db()).toFixed(2));
  } else {
    // no clock and nothing that moves is on this deck: what shows its own change has to draw itself
    const zero = await still();
    await press(9);
    check("a counter counts on a deck where nothing moves", await until(async () => (await picture()) !== zero) && (await still()) !== zero);
    const recording = () => say("GetRecordStatus", "outputActive");
    await press(2);
    await sleep(500);
    console.log(`      pause without a recording: ${troubles().at(-1) ?? "says nothing"}`);
    await both("record", 1, recording);
    await press(1);
    await until(recording);
    await sleep(1500);
    await both("pause", 2, () => say("GetRecordStatus", "outputPaused"));
    await save("1-recording");
    await press(1);
    await until(async () => !(await recording()));
    check("record: films are there", await until(() => files(".mkv").concat(files(".mp4")).filter((f) => fs.statSync(path.join(films, f)).size > 0).length >= 2), fs.readdirSync(films).join(", "));

    await press(5);
    await sleep(600);
    check("replay with the buffer off says so", /replay|SaveReplayBuffer/i.test(troubles().at(-1) ?? ""), troubles().at(-1));
    await sleep(6000); // the red corner of that trouble goes
    await both("replay buffer", 4, () => say("GetReplayBufferStatus", "outputActive"));
    await press(4);
    await until(() => say("GetReplayBufferStatus", "outputActive"));
    await sleep(4000);
    await press(5);
    check("replay: saved", await until(() => fs.readdirSync(films).find((f) => f.startsWith("Replay") && fs.statSync(path.join(films, f)).size > 0), 8000));
    const replays = () => fs.readdirSync(films).filter((f) => f.startsWith("Replay")).length, had = replays();
    await sleep(1200);
    await press(14);
    check("clip: the file is there (what the key says: 6-clip.jpg)", await until(() => replays() > had, 9000), `${had} replays, then ${replays()}`);
    await sleep(2500);
    await save("6-clip");
    await press(4);
    await until(async () => !(await say("GetReplayBufferStatus", "outputActive")));
    await sleep(9000); // the key says it for 8 s
    await press(14);
    check("clip: with the buffer off it says why", await until(() => troubles().concat(log()).join().includes("replay buffer is off")), "");
    await save("7-no-clip");
    await sleep(9000);

    const before = await still(), dial = async () => (await api("GET", "deck/dial")).jpeg, offAir = await dial();
    await press(3);
    check("stream: live, to this computer alone", await until(() => say("GetStreamStatus", "outputActive"), 10000), troubles().at(-1) ?? "");
    await sleep(1500);
    await save("2-live");
    check("dropped frames: the dial shows them while it streams", await until(async () => (await dial()) !== offAir, 12000));
    fs.writeFileSync(path.join(out, "8-dropped.jpg"), Buffer.from(await dial(), "base64"));
    check("stream: the key says so", (await still()) !== before);
    await press(3);
    check("stream: over", await until(async () => !(await say("GetStreamStatus", "outputActive")), 15000));
    check("stream: the key is as it was", (await still()) === before);

    await press(13);
    check("screenshot: a picture beside the films", await until(() => files(".png").find((f) => fs.statSync(path.join(films, f)).size > 0)), files(".png").join(", "));


    // OBS gone in the middle of a recording (a crash): nothing of HubDeck may go on saying that it records
    const quiet = await still();
    await press(1);
    await until(recording);
    await sleep(600);
    kill(started[1]);
    await sleep(1500);
    check("OBS killed while it recorded: the key no longer says so", (await still()) === quiet);
  }
  await save("5-last");
  console.log(`      every trouble HubDeck named: ${JSON.stringify(troubles())}`);
  check("nothing came up on the owner's screen", ...screenClean(dir));
} catch (e) {
  check("the walk went through", false, e.stack);
} finally {
  stop();
}
console.log(bad ? `${bad} failed` : "all passed");
process.exit(bad ? 1 : 0);
