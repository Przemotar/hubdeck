import type { Target } from "./components/Finder";
import type { Key } from "./i18n";

export type Os = "windows" | "mac" | "linux";
export type By = { kind: "asked" | "found" | "code" | "voted"; names?: string[] };
export type Way = { to: "changes" } | { to: "try" } | { to: "firstKey" } | { to: "open"; what: "search" | "change" | "can" } | { to: "action"; action: string } | Exclude<Target, { to: "action" }>;
export interface NewThing {
  id: string;
  version: string;
  weight: "big" | "ordinary" | "small";
  go?: Way;
  windowsOnly?: true;
  by?: By;
}
type Rest = Pick<NewThing, "windowsOnly" | "by">;
const of = (version: string) => ({
  big: (id: string, go: Way, rest: Rest = {}): NewThing => ({ id, version, weight: "big", go, ...rest }),
  ordinary: (id: string, go: Way, rest: Rest = {}): NewThing => ({ id, version, weight: "ordinary", go, ...rest }),
  small: (id: string, rest: Rest = {}): NewThing => ({ id, version, weight: "small", ...rest }),
});
const [v112, v111, v110, v101, v100, v029, v028] = ["1.1.2", "1.1.1", "1.1.0", "1.0.1", "1.0.0", "0.2.9", "0.2.8"].map(of);
const asked = (...names: string[]): Rest => ({ by: { kind: "asked", names: names.length ? names : undefined } });
const found = (...names: string[]): Rest => ({ by: { kind: "found", names } });

export const NEW_THINGS: NewThing[] = [
  v112.small("coverBytes", { by: { kind: "found" } }),
  v112.small("macAccess"),
  v112.small("linuxTurn", found("Kengetsu")),
  v112.small("reportEnd"),

  ...["write", "errors", "news", "drawings", "firstStart", "consent", "version", "card", "builder", "coffee", "plainDial"].map((id) => v111.small(id)),

  v110.big("hubs", { to: "changes" }, asked()),
  v110.big("lamp", { to: "action", action: "core.lamp" }),
  v110.big("twitch", { to: "services", tab: "connections", show: "#svc-twitch" }),
  v110.ordinary("keep", { to: "look", part: "controls", show: "#motion-keep" }),
  v110.ordinary("clip", { to: "action", action: "core.clip" }),
  v110.ordinary("camera", { to: "action", action: "core.camera" }, { windowsOnly: true }),
  v110.ordinary("two", { to: "firstKey" }, asked("heakasr")),
  v110.ordinary("pages", { to: "action", action: "core.nextPage" }, { by: { kind: "code", names: ["redaws00"] } }),
  v110.small("opening"),
  v110.small("teardown"),
  v110.small("startDial", { by: { kind: "voted" } }),
  v110.small("notices"),
  v110.small("cover", asked("Wesley")),
  v110.small("voicemod", found("Helium.exe")),
  v110.small("counter"),
  v110.small("search"),
  v110.small("obs"),
  v110.small("linux", asked("Kengetsu")),
  v110.small("faults"),

  v101.small("picture", asked("Pixie", "Theros", "CaptainBrazuca")),
  v101.small("gif", found("CaptainBrazuca")),
  v101.small("click"),

  v100.big("window", { to: "open", what: "search" }),
  v100.big("scenes", { to: "try" }),
  v100.big("assistant", { to: "run", what: "assistant" }),
  v100.big("change", { to: "open", what: "change" }),
  v100.big("self", { to: "open", what: "can" }),
  v100.big("dial", { to: "look", part: "text", show: "#dial-face" }),
  v100.ordinary("live", { to: "action", action: "core.cutout" }, { windowsOnly: true }),
  v100.ordinary("icons", { to: "look", part: "text", show: "#icon-material" }),
  v100.ordinary("start", { to: "run", what: "tour" }),
  ...["smooth", "can", "mochi", "slide", "catch", "next", "hold", "windows"].map((id) => v100.small(id)),
  v100.small("desks", { windowsOnly: true }),
  v100.small("away"),
  v100.small("copied", { windowsOnly: true }),
  ...["sessions", "home", "plugins", "mac"].map((id) => v100.small(id)),

  v029.small("driver"),
  v029.small("appVolume", found("wesburch")),
  v029.small("sleep", found("sotomskir")),
  v029.small("desktop"),
  v029.small("others", asked("CatJak")),
  v029.small("linuxVolume", found("sniperdev")),
  v029.small("names"),

  ...["report", "crash", "brew", "uninstall"].map((id) => v028.small(id)),
];
export const TRY_SCENES = ["japan-sakura-up", "christmas-gingerbread", "calm-aquarium", "japan-tokyo-rain", "neon-circuit", "winter-aurora", "calm-lava-lamp", "clockwork"];

export const lineOf = (version: string) => version.split(".").slice(0, 2).join(".");
export const shortOf = (version: string) => version.replace(/\.0$/, "");
const numberOf = (version: string) => [0, 1, 2].reduce((n, i) => n * 1000 + (Number(version.split(".")[i]) || 0), 0);

function seenUpTo(mark: string | null): number {
  if (!mark) return 0;
  const line = mark === "1.1" ? "1.0" : mark;
  return line.split(".").length > 2 ? numberOf(line) : numberOf(`${line}.999`);
}

const here = (version: string, os: Os) => NEW_THINGS.filter((x) => numberOf(x.version) <= numberOf(version) && (!x.windowsOnly || os === "windows"));
export const missedThings = (version: string, mark: string | null, os: Os = "windows") => here(version, os).filter((x) => numberOf(x.version) > seenUpTo(mark));
export const newestLine = (version: string, os: Os = "windows") => here(version, os).filter((x, _, all) => lineOf(x.version) === lineOf(all[0].version));
export const opensByItself = (things: NewThing[]) => things.some((x) => x.weight !== "small");
export const versionsOf = (things: NewThing[]) => [...new Set(things.map((x) => x.version))];
export const fromPeople = (things: NewThing[]) => things.filter((x) => x.by).length;

export const newName = (id: string) => `new.${id}` as Key;
export const newWhy = (id: string, os: Os = "windows") => (id === "keep" && os !== "windows" ? "new.keep.why.elsewhere" : `new.${id}.why`) as Key;
export const newGo = (id: string) => `new.${id}.go` as Key;

export const DAYS: Record<string, string> = { "1.1.2": "2027-01-01", "1.1.1": "2026-12-31", "1.1.0": "2026-12-30", "1.0.1": "2026-12-26", "1.0.0": "2026-12-25", "0.2.9": "2026-12-21", "0.2.8": "2026-12-17", "0.2.7": "2026-12-17", "0.2.6": "2026-12-16", "0.2.5": "2026-12-03", "0.2.4": "2026-11-09", "0.2.3": "2026-11-02", "0.2.2": "2026-11-02", "0.2.1": "2026-11-01", "0.2.0": "2026-10-31", "0.1.12": "2026-10-25", "0.1.11": "2026-10-23", "0.1.10": "2026-10-22", "0.1.9": "2026-10-20", "0.1.8": "2026-10-20", "0.1.7": "2026-10-19", "0.1.6": "2026-10-19", "0.1.5": "2026-10-19", "0.1.4": "2026-10-18", "0.1.3": "2026-10-17", "0.1.2": "2026-10-16", "0.1.1": "2026-10-16", "0.1.0": "2026-10-16" };

export interface Version {
  version: string;
  day?: string;
  /** Its part of the changelog, in lines: a heading, a paragraph or a point (`deep`: under another one). */
  lines: { kind: "head" | "text" | "point"; text: string; deep?: boolean }[];
}
/** The changelog's Markdown (headings, points, bold, code) as versions. */
export function versions(markdown: string): Version[] {
  return markdown.replace(/\r/g, "").split(/^## /m).slice(1).map((part) => {
    const [first, ...rest] = part.split("\n"), version = first.trim().split(" ")[0], lines: Version["lines"] = [];
    let open = false;
    for (const l of rest) {
      const point = /^( *)- (.*)/.exec(l);
      if (/^#+ /.test(l)) (lines.push({ kind: "head", text: l.replace(/^#+ /, "") }), (open = false));
      else if (point) (lines.push({ kind: "point", text: point[2], deep: point[1].length > 0 }), (open = true));
      else if (!l.trim()) open = false;
      else if (open) lines[lines.length - 1].text += ` ${l.trim()}`;
      else (lines.push({ kind: "text", text: l.trim() }), (open = true));
    }
    return { version, day: DAYS[version], lines };
  });
}
/** Every version's changes in this language, newest first; what was never translated stays in English. */
export async function allChanges(language: string): Promise<Version[]> {
  const english = versions((await import("../../CHANGELOG.md?raw")).default);
  if (language !== "pl") return english;
  const polish = new Map(versions((await import("./changelog.pl.md?raw")).default).map((v) => [v.version, v]));
  return english.map((v) => polish.get(v.version) ?? v);
}
