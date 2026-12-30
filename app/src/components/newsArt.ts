import { getLanguage, t, type Key } from "../i18n";
import type { Os } from "../whatsNew";

const KEYS_AT = [0, 100], CAP = [51, 49.5];
const at = (i: number) => [KEYS_AT[0] + 51.5 + (i % 5) * 61.5, KEYS_AT[1] + 55.2 + Math.floor(i / 5) * 62];
const plain = (s: string) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
const w = (id: string) => plain(t(`wn.${id}` as Key));
const steps = (i: number) => `--c:${i % 5};--r:${Math.floor(i / 5)}`;
const cut = (i: number, inner: string, box: string, cls = "", style = "") => {
  const [x, y] = at(i);
  return `<g class="${cls}" style="${style}"><svg x="${x}" y="${y}" width="${CAP[0]}" height="${CAP[1]}" viewBox="${box}" preserveAspectRatio="none">${inner}</svg></g>`;
};
const ROW = { everyday: 0, draw: 1, music: 2, stream: 3 };
const FIFTEEN = Array.from({ length: 15 }, (_, i) => i);
const faces = (row: keyof typeof ROW, cls = "", without?: number) =>
  FIFTEEN.filter((i) => i !== without).map((i) => cut(i, '<image href="/whatsnew/faces.webp" width="1440" height="384"/>', `${i * 96 + 1} ${ROW[row] * 96 + 2} 94 91`, cls, steps(i))).join("");
const scene = (name: string) => FIFTEEN.map((i) => cut(i, `<image href="/looks/${name}.webp" width="240" height="138"/>`, `${(i % 5) * 50} ${Math.floor(i / 5) * 49.4} 39.6 37.6`)).join("");
const tile = (i: number, color: string, svg: string, cls = "") => cut(i, `<rect width="51" height="49.5" fill="${color}"/>${svg}`, "0 0 51 49.5", cls);
const ICON = {
  check: "M5 13l4 4L19 7",
  film: "M4 5h16v14H4zM8 5v14M16 5v14M4 12h16",
  sun: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.4 1.4M17.6 17.6L19 19M5 19l1.4-1.4M17.6 6.4L19 5",
  note: "M6 3h9l4 4v14H6zM9 11h7M9 15h7",
};
const icon = (n: keyof typeof ICON, x: number, y: number, s: number, c = "#fff", line = 2.2) =>
  `<svg x="${x}" y="${y}" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="${c}" stroke-width="${line}" stroke-linecap="round" stroke-linejoin="round"><path d="${ICON[n]}"/></svg>`;
const wide = (s: string) => [...s].reduce((n, c) => n + (c.charCodeAt(0) > 0x2e80 ? 1 : 0.6), 0);
const text = (s: string, x: number, y: number, size: number, room: number, more = "") => `<text x="${x}" y="${y}" font-size="${Math.min(size, room / wide(s)).toFixed(1)}" ${more}>${s}</text>`;
const KNOB = [[547.5, 63.4], [452.5, 63.4], [500, 137.2]];
const knob = (i: number, color: string, cls: string) => {
  const [x, y] = KNOB[i];
  return `<circle cx="${x}" cy="${y}" r="26" fill="none" stroke="${color}" stroke-width="6.5" opacity=".95"/><circle cx="${x}" cy="${y}" r="30" fill="none" stroke="${color}" stroke-width="9" opacity=".22"/><g class="${cls}"><circle cx="${x}" cy="${y}" r="20" fill="none"/><path d="M${x} ${y - 17}v7" stroke="#fff" stroke-width="2.6" stroke-linecap="round"/></g>`;
};
let made = 0;
interface Drawn {
  keys: string;
  over?: string;
  dial: string;
  knobs?: string[];
  turn?: number;
  rim: string[];
}
function deck({ keys, over = "", dial, knobs = ["#8ecbff", "#ff9db3", "#c3a6ff"], turn, rim }: Drawn): string {
  const id = `wn-rim${++made}`;
  return `<linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1">${rim.map((c, i) => `<stop offset="${i / (rim.length - 1)}" stop-color="${c}"/>`).join("")}</linearGradient>
<g class="n-rim" fill="none" stroke="url(#${id})">${[[46, 0.035], [32, 0.05], [20, 0.08], [11, 0.16], [5, 0.95]].map(([line, o]) => `<rect x="-9" y="-9" width="618" height="418" rx="30" stroke-width="${line}" opacity="${o}"/>`).join("")}</g>
<rect x="-6" y="-6" width="612" height="412" rx="27" fill="#0b0b0f"/><rect x="40" y="150" width="320" height="190" fill="#050506"/>${keys}<circle cx="500" cy="300" r="52" fill="#050506"/>${dial}
<image href="/device/rollers-0.webp" width="400" height="100"/><image href="/device/keys-0.webp" y="100" width="400" height="300"/><image href="/device/knobs-0.webp" x="400" width="200" height="200"/><image href="/device/dial-0.webp" x="400" y="200" width="200" height="200"/>${knobs.map((c, i) => knob(i, c, i === turn ? "n-turn" : "")).join("")}${over}`;
}
const face = (main: string, under: string, tone: string, size = 34) =>
  `<circle cx="500" cy="300" r="50" fill="${tone}" opacity=".18"/><circle cx="500" cy="300" r="46" fill="none" stroke="${tone}" stroke-width="3"/><g text-anchor="middle" class="n-o">${text(main, 500, under ? 307 : 312, size, 86, 'fill="#fff" font-weight="600"')}${under ? text(under, 500, 324, 10.5, 66, `fill="${tone}" font-weight="600"`) : ""}</g>`;
const arc = (tone: string, label: string) =>
  `<circle cx="500" cy="300" r="44" fill="none" stroke="#25252e" stroke-width="5"/><circle class="n-arc" cx="500" cy="300" r="44" pathLength="100" fill="none" stroke="${tone}" stroke-width="5" stroke-linecap="round"/><g text-anchor="middle" class="n-o">${text(label, 500, 305, 17, 74, 'fill="#fff" font-weight="600"')}</g>`;
const round = (i: number, cls: string, color: string, line: number, out = 0, rx = 9) => {
  const [x, y] = at(i);
  return `<rect class="${cls}" x="${x - out}" y="${y - out}" width="${51 + 2 * out}" height="${49.5 + 2 * out}" rx="${rx}" pathLength="100" fill="none" stroke="${color}" stroke-width="${line}"/>`;
};
const press = (i: number) => round(i, "n-tap", "#fff", 3);
const win = (title: string, body: string) => `<div class="n-win"><header><i></i><i></i><i></i><span>${title}</span></header>${body}</div>`;
const three = (a: string, b: string, c: string) => `<g class="n-v1">${a}</g><g class="n-v2">${b}</g><g class="n-v3">${c}</g>`;
const inKey = (label: string, y: number, size: number) => text(label, 25.5, y, size, 46, 'fill="#fff" font-weight="600" text-anchor="middle"');
const mark = (cls = "") => `<g class="${cls}"><circle cx="500" cy="300" r="82" fill="none"/><rect x="498.4" y="219" width="3.2" height="9" rx="1.6" fill="#fff"/></g>`;

const sign = (color: string, svg: string) => `url("data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 42 42" fill="none" stroke-linecap="round" stroke-linejoin="round">${svg}</svg>`)}") 0 0/100% 100%,${color}`;
export const PICTURES: Record<string, string> = {
  hubs: "linear-gradient(transparent,rgba(0,0,0,.2)),url(/looks/neon-synthwave.jpg) 50% 40%/210%",
  lamp: sign("#ffc567", '<path d="M17 27c0-3-4-4.5-4-9.500a8 8 0 0 1 16 0c0 5-4 6.5-4 9.500z" fill="#2a1a05"/><path d="M18 31h6" stroke="#2a1a05" stroke-width="2.6"/>'),
  twitch: sign("linear-gradient(135deg,#a970ff,#5a2bd6)", '<path d="M10.200 11.500h21.600v15H21l-5.400 5.400v-5.400h-5.400z" fill="#fff"/><path d="M18.300 15.600v6M24.400 15.600v6" stroke="#6a3dff" stroke-width="2.700" stroke-linecap="butt"/>'),
  scenes: "url(/looks/japan-sakura-up.jpg) 50% 50%/210%",
  window: sign("#6f5fe0", '<rect x="10" y="12" width="22" height="18" rx="3" stroke="#fff" stroke-width="2.4"/><path d="M10 18h22M17 18v12" stroke="#fff" stroke-width="2.4"/>'),
  change: sign("#3a3a48", '<path d="M9 21s4.5-7.5 12-7.500S33 21 33 21s-4.5 7.5-12 7.500S9 21 9 21z" stroke="#fff" stroke-width="2.4"/><circle cx="21" cy="21" r="3.6" fill="#fff"/>'),
  assistant: sign("#f08a5b", '<path d="M12 13h18a2.5 2.5 0 0 1 2.5 2.500v9a2.5 2.5 0 0 1-2.5 2.500H20l-6 5v-5h-2a2.5 2.5 0 0 1-2.5-2.500v-9A2.5 2.5 0 0 1 12 13z" fill="#fff"/>'),
  self: "radial-gradient(circle,#0b1a12 0 38%,#4be37f 39% 48%,#12241a 49%)",
  dial: sign("#1b1b22", '<circle cx="21" cy="21" r="12.5" fill="#33333d" stroke="#c9cddd" stroke-width="2.6"/><path d="M21 12v6" stroke="#fff" stroke-width="2.8"/>'),
};

export interface Scene {
  tone: string;
  focus?: [number, number, number];
  flood?: true;
  near?: true;
  deck?: (os: Os) => string;
  front?: (os: Os) => string;
  screen?: () => string;
}
const shot = (name: string, cls = "") => `<img class="${cls}" src="/whatsnew/${name}-${["pl", "ja"].includes(getLanguage()) ? getLanguage() : "en"}.webp" alt="">`;
const lines = '<p></p><p></p><p class="n-short"></p>';

export const SCENES: Record<string, Scene> = {
  hubs: {
    tone: "#a78bff",
    focus: [296, 200, 0.8],
    deck: () =>
      `<g class="n-side n-left">${deck({ keys: scene("neon-synthwave"), dial: face("21:07", w("stream"), "#ff43c8", 26), rim: ["#ff43c8", "#8b5cff"], knobs: ["#ff43c8", "#ff43c8", "#ff43c8"] })}</g><g class="n-side n-right">${deck({ keys: scene("calm-fireplace"), dial: face(w("home"), w("lights"), "#ff8a3d", 26), rim: ["#ffb347", "#ff5a1f"], knobs: ["#ff8a3d", "#ff8a3d", "#ff8a3d"] })}</g>${deck({ keys: faces("everyday"), dial: face(w("desk"), "", "#a78bff", 24), rim: ["#8b7cf6", "#5b7cff", "#a78bff"] })}`,
  },
  lamp: { tone: "#ffc66b", focus: [430, 168, 1.32], flood: true, deck: () => deck({ keys: faces("everyday"), dial: arc("#ffc66b", w("lamp")), rim: ["#ffc66b", "#ff9d42"], knobs: ["#ffc66b", "#3a3a46", "#3a3a46"], turn: 0 }) },
  keep: {
    tone: "#ff9f5a",
    focus: [187, 235, 2],
    front: (os) => (os === "windows" ? win(w("site"), `<div class="n-soup"><b>${w("dish")}</b>${lines}</div>`) : win(w("notes"), `<div class="n-page"><b>${w("notes")}</b>${lines}</div>`)),
    deck: (os) =>
      deck({
        keys: faces("everyday", "", 7) + tile(7, "#f08a3c", (os === "windows" ? '<circle cx="25.5" cy="22" r="14" fill="#fff4e4"/><circle cx="25.5" cy="22" r="9.5" fill="#ff8f2e"/><path d="M20 20q5 5 11 0" stroke="#fff" stroke-width="2" fill="none" stroke-linecap="round"/>' : icon("note", 13.5, 9, 24)) + inKey(w(os === "windows" ? "soup" : "notes"), 45, 9), "n-res"),
        dial: face(w("kept"), "", "#ff9f5a", 19),
        rim: ["#ff9f5a", "#ff6a5a"],
        over: round(7, "n-ring", "#ffd9a8", 3.6, 1, 10),
      }),
  },
  clip: {
    tone: "#4be3a0",
    focus: [187, 235, 2],
    front: () => win(w("game"), `<div class="n-game"><img src="/looks/neon-synthwave.webp" alt=""><span class="n-res"><b>${w("file")}</b>${w("fileSays")}</span></div>`),
    deck: () =>
      deck({
        keys: faces("stream", "", 7) + tile(7, "#b3323a", icon("film", 14.5, 13, 22), "n-pre") + tile(7, "#1c9a62", icon("check", 14, 7, 23, "#fff", 3) + inKey(w("saved"), 43, 8.6), "n-res"),
        dial: face("0:30", w("clip"), "#4be3a0"),
        rim: ["#4be3a0", "#22b7a0"],
        over: press(7),
      }),
  },
  twitch: {
    tone: "#b07bff",
    focus: [171, 200, 0.95],
    front: () => `<div class="n-chat">${["ola", "max", "iga", "kuba"].map((who, i) => `<p><b>${who}</b>${w(`chat${i + 1}`)}</p>`).join("")}</div>`,
    deck: () => deck({ keys: faces("stream"), dial: face("248", w("viewers"), "#b07bff"), rim: ["#a970ff", "#6a3dff", "#d08bff"], knobs: ["#a970ff", "#a970ff", "#a970ff"], over: press(6) }),
  },
  camera: {
    tone: "#63d3ff",
    focus: [440, 168, 1.32],
    front: () =>
      win(w("camera"), '<svg viewBox="0 0 240 135"><rect width="240" height="135" fill="#2a6f94"/><rect x="18" y="20" width="44" height="58" rx="3" fill="#3b8bb3"/><rect x="180" y="34" width="36" height="70" rx="3" fill="#215a79"/><g class="n-zoom"><path d="M66 135a54 44 0 0 1 108 0z" fill="#17324d"/><circle cx="120" cy="66" r="27" fill="#f3c9a5"/><path d="M92 62a28 28 0 0 1 56 0q-12-14-28-10-18 0-28 10z" fill="#5b2c12"/><circle cx="110" cy="68" r="2.6" fill="#2a1a10"/><circle cx="130" cy="68" r="2.6" fill="#2a1a10"/><path d="M111 79q9 8 18 0" stroke="#8a4b2e" stroke-width="2.6" fill="none" stroke-linecap="round"/></g></svg>'),
    deck: () => deck({ keys: faces("everyday"), dial: arc("#63d3ff", w("zoom")), rim: ["#63d3ff", "#3f7bff"], knobs: ["#63d3ff", "#3a3a46", "#3a3a46"], turn: 0 }),
  },
  two: {
    tone: "#ff8fc7",
    focus: [205, 226, 2],
    deck: () =>
      deck({
        keys: faces("everyday") + tile(6, "#1c4f7a", icon("sun", 15, 5, 21, "#ffd23d") + text("18°", 26.5, 43, 16, 46, 'fill="#fff" font-weight="600" text-anchor="middle" class="n-o"'), "n-while"),
        dial: face("18°", w("outside"), "#ff8fc7"),
        rim: ["#ff8fc7", "#b07bff"],
        over: round(6, "n-while", "#fff", 3),
      }),
  },
  pages: {
    tone: "#7f9bff",
    focus: [320, 200, 1.12],
    deck: () => deck({ keys: faces("everyday", "n-flipa") + faces("music", "n-flipb"), dial: `<g class="n-pre">${face(w("main"), "", "#7f9bff", 22)}</g><g class="n-res">${face(w("music"), "", "#5be3a0", 22)}</g>`, rim: ["#7f9bff", "#5be3a0"], over: mark("n-spin") }),
  },
  window: { tone: "#8b7cf6", screen: () => `<img src="/whatsnew/old.webp" alt="">${shot("light", "n-to1")}${shot("look", "n-to2")}<u class="n-l1"></u><u class="n-l2"></u>` },
  scenes: { tone: "#69e0c8", focus: [320, 200, 1.12], deck: () => deck({ keys: `${scene("winter-aurora")}<g class="n-swap">${scene("japan-sakura-up")}</g>`, dial: face("24", w("fps"), "#69e0c8"), rim: ["#69e0c8", "#8b7cf6"], over: press(7) }) },
  assistant: {
    tone: "#ff9a6b",
    focus: [171, 200, 0.95],
    front: () => `<div class="n-ask"><p class="n-me">${w("ask")}</p><p>${w("answer")}</p></div>`,
    deck: () =>
      deck({
        keys: faces("everyday") + three(scene("winter-aurora"), scene("calm-fireplace"), scene("neon-synthwave")),
        dial: three(face("1 / 3", "", "#69e0c8", 26), face("2 / 3", "", "#ff9a6b", 26), face("3 / 3", "", "#ff43c8", 26)),
        rim: ["#ff9a6b", "#ff5f8f"],
      }),
  },
  change: { tone: "#ff9fce", near: true, screen: () => `${shot("deck")}${shot("panel", "n-to1")}` },
  self: {
    tone: "#4be37f",
    focus: [452, 290, 1.75],
    deck: () => deck({ keys: faces("everyday"), dial: three(face(w("call"), w("mute"), "#4be37f", 21), face(w("shot"), w("paste"), "#b2a6ff", 23), face(w("downloaded"), w("open"), "#79b6ec", 21)), rim: ["#4be37f", "#79b6ec"] }),
  },
  dial: { tone: "#cfd3e6", focus: [495, 300, 2.05], deck: () => deck({ keys: scene("winter-aurora"), dial: arc("#dfe3f5", "64 %"), rim: ["#dfe3f5", "#8b7cf6"], over: mark("n-turn") }) },
  live: {
    tone: "#63d3ff",
    focus: [187, 235, 2],
    front: () => win(w("results"), `<div class="n-score"><b>2 : 1</b><span>${w("minute")}</span></div>`),
    deck: () =>
      deck({
        keys: faces("everyday") + tile(7, "#0f3b2a", text("2 : 1", 25.5, 27, 16, 46, 'fill="#fff" font-weight="700" text-anchor="middle" class="n-o"') + text(w("min"), 25.5, 41, 8.5, 46, 'fill="#8ff0c0" text-anchor="middle"'), "n-res"),
        dial: face(w("live"), "", "#63d3ff", 19),
        rim: ["#63d3ff", "#5be3a0"],
        over: round(7, "n-res", "#8ff0c0", 2.6),
      }),
  },
  icons: { tone: "#c3a6ff", focus: [187, 236, 2], deck: () => deck({ keys: faces("draw"), dial: face("4", w("materials"), "#c3a6ff"), rim: ["#5be36b", "#38c6ff", "#8b7cf6", "#ff43c8", "#ff7a59", "#ffd23d"] }) },
  start: { tone: "#8b7cf6", screen: () => shot("start") },
};

export function sceneHtml(id: string, os: Os): string {
  const s = SCENES[id];
  const main = s.screen
    ? `<div class="n-stage"><div class="n-screen"><div>${s.screen()}</div></div></div>`
    : `<div class="n-stage"><svg class="n-main" viewBox="0 0 900 500" aria-hidden="true"><g class="n-cam" style="--fx:${s.focus![0]}px;--fy:${s.focus![1]}px;--fs:${s.focus![2]}">${s.deck!(os)}</g></svg></div>`;
  return `${main}<div class="n-shade"></div>${s.front ? `<div class="n-stage n-front">${s.front(os)}</div>` : ""}`;
}
