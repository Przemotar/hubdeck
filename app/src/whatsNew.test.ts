import { describe, expect, it } from "vitest";
import tauri from "../src-tauri/tauri.conf.json";
import { PICTURES, SCENES, sceneHtml } from "./components/newsArt";
import { BUILT_IN_LANGUAGES, getLanguage, setLanguage, t, type Key } from "./i18n";
import { DAYS, fromPeople, lineOf, missedThings, NEW_THINGS, newestLine, newGo, newName, newWhy, opensByItself, versions, versionsOf } from "./whatsNew";
import changelog from "../../CHANGELOG.md?raw";

const POINTS: Record<string, [string, ...string[]][]> = {
  "1.1.2": [["Covers that left the keys blank", "coverBytes"], ["On a Mac with macOS 27.3", "macAccess"], ["Linux: turning the volume", "linuxTurn"], ["A problem you report", "reportEnd"]],
  "1.1.1": [["“What's new”", "news"], ["Write to me", "write"], ["A feature shows", "drawings"], ["The question about the daily report", "consent"], ["When a key does not work", "errors"], ["The first start shows", "firstStart"], ["The version you have", "version"], ["If your graphics driver ends", "card"], ["Build my deck step by step", "builder"], ["A coffee cup", "coffee"], ["The plain dial is now", "plainDial"]],
  "1.1.0": [["More than one hub", "hubs"], ["Lamps on a knob", "lamp"], ["Twitch", "twitch"], ["Save a clip", "clip"], ["Your camera on knobs", "camera"], ["Hold an empty key", "keep"], ["A key now says", "opening"], ["One key can show two things", "two"], ["A new scene: Teardown", "teardown"], ["Turn through your pages", "pages"], ["The plain dial is the start", "startDial"], ["What the dial tells you", "notices"], ["A new song's cover", "cover"], ["Voicemod's", "voicemod"], ["Small things for your keys", "counter"], ["Search knows more", "search"], ["OBS keys tell the truth", "obs"], ["Linux: a .deb", "linux"], ["Privacy", "faults"]],
  "1.0.1": [["Your own picture or GIF", "picture"], ["A GIF on a second dial", "gif"], ["Click the dial", "click"]],
  "1.0.0": [["One search finds everything", "window"], ["A new start", "start"], ["What else can it do?", "can"], ["Every scene is new", "scenes"], ["Every icon is new", "icons"], ["The dial is new", "dial"], ["Mochi", "mochi"], ["Pages slide", "slide"], ["Change something", "change"], ["The assistant is new", "assistant"], ["Moving scenes run at 24", "smooth"], ["Much of the engine", "smooth"], ["The dial shows what matters", "self"], ["When a program starts to play", "catch"], ["The key you usually press next", "next"], ["Hold a key and turn", "hold"], ["A piece of your screen", "live"], ["Open windows", "windows", "desks"], ["Arrange windows", "desks"], ["Someone is here", "away"], ["The last things you copied", "copied", "sessions"], ["Home Assistant keys", "home"], ["More Stream Deck plugins", "plugins"], ["On a Mac", "mac"]],
  "0.2.9": [["HubDeck no longer ends", "driver"], ["The volume of one app", "appVolume"], ["A Mac should take", "sleep"], ["Connect Claude Desktop", "desktop"], ["Other programs and plugins", "others"], ["Linux", "linuxVolume"], ["Reports for a bug", "names"]],
  "0.2.8": [["Help improve HubDeck", "report"], ["A crash report", "crash"], ["Homebrew", "brew"], ["The uninstaller", "uninstall"]],
};
const bare = (s: string) => s.replace(/[*`]/g, "").replace(/"([^"]*)"/g, "“$1”");
const log = new Map(versions(changelog).map((v) => [v.version, v.lines.filter((l) => l.kind === "point").map((l) => bare(l.text))]));
const PERSON = /\((?=[^)]*(?:asked|voted|found by|on Discord|by @|[A-Za-z]\w+, #\d))[^)]*\)/;
const shown = versionsOf(NEW_THINGS);
const missed = (version: string, mark: string | null) => versionsOf(missedThings(version, mark));

async function inEachLanguage(check: (language: string) => void) {
  const was = getLanguage();
  for (const [language, pack] of [["en"], ["pl"], ["ja", await BUILT_IN_LANGUAGES.ja.load()]] as const) {
    setLanguage(language, pack);
    check(language);
  }
  setLanguage(was);
}

describe("what's new", () => {
  it("holds the version that goes out, or its window stays shut after the update", () => {
    for (const version of [tauri.version, versions(changelog)[0].version]) expect(shown, version).toContain(version);
  });
  it("has a thing for every point of the changelog, and a point for every thing", () => {
    for (const version of shown) {
      const things = NEW_THINGS.filter((x) => x.version === version).map((x) => x.id), told = new Set<string>();
      for (const point of log.get(version)!) {
        const row = POINTS[version].filter(([start]) => point.startsWith(start));
        expect(row, `${version}, a change with no thing in the window: ${point.slice(0, 90)}`).toHaveLength(1);
        row[0].slice(1).forEach((id) => (expect(things, version).toContain(id), told.add(id)));
      }
      expect([...told].sort(), version).toEqual([...things].sort());
      expect(POINTS[version], version).toHaveLength(log.get(version)!.length);
    }
  });
  it("names people as the changelog of that version does, and counts them from it", () => {
    for (const version of shown) {
      const things = NEW_THINGS.filter((x) => x.version === version);
      for (const x of things.filter((q) => q.by)) {
        const point = log.get(version)!.find((p) => POINTS[version].some(([start, ...ids]) => ids.includes(x.id) && p.startsWith(start)))!;
        expect(point, x.id).toMatch(PERSON);
        for (const name of x.by!.names ?? []) expect(point, x.id).toContain(name);
      }
      expect(fromPeople(things), version).toBe(log.get(version)!.filter((p) => PERSON.test(p)).length);
    }
    expect(shown.map((v) => fromPeople(NEW_THINGS.filter((x) => x.version === v)))).toEqual([2, 0, 7, 2, 0, 4, 0]);
  });
  it("knows the day of every version but the one still being made", () => {
    expect([...log.keys()].slice(1).filter((v) => !DAYS[v])).toEqual([]);
  });
  it("shows 1.1 to everybody who comes to 1.1.1, as 1.1.0 never opened its window", () => {
    expect(missed("1.1.1", "1.1")).toEqual(["1.1.1", "1.1.0"]);
    expect(missed("1.1.1", "1.0")).toEqual(["1.1.1", "1.1.0"]);
    expect(missed("1.1.0", "1.0")).toEqual(["1.1.0"]);
    expect(missed("1.1.2", null)).toEqual(shown);
    expect(missed("1.1.2", "1.0")).toEqual(["1.1.2", "1.1.1", "1.1.0"]);
    expect(missed("1.1.1", "1.1.1")).toEqual([]);
    expect(missed("1.1.1", "99.0")).toEqual([]);
    expect(missed("1.0.1", null)[0]).toBe("1.0.1");
  });
  it("opens by itself only when there is something to play, and from the menu always has something", () => {
    expect(opensByItself(missedThings("1.1.1", "1.1"))).toBe(true);
    expect(opensByItself(missedThings("1.1.2", "1.1.1"))).toBe(false);
    expect(opensByItself(missedThings("1.1.2", "1.0"))).toBe(true);
    expect(opensByItself(NEW_THINGS.filter((x) => x.version === "1.1.1"))).toBe(false);
    for (const version of ["1.0.1", "1.1.1", "1.1.2", "1.2.0"]) expect(opensByItself(newestLine(version)), version).toBe(true);
    expect(new Set(newestLine("1.1.1").map((x) => lineOf(x.version)))).toEqual(new Set(["1.1"]));
  });
  it("shows nothing where it does not work", () => {
    for (const os of ["mac", "linux"] as const) expect(missedThings("1.1.1", null, os).map((x) => x.id)).not.toEqual(expect.arrayContaining(["camera"]));
    expect(missedThings("1.1.1", null, "mac").some((x) => ["camera", "live", "desks", "copied"].includes(x.id))).toBe(false);
  });
  it("has each word and each scene in every language", async () => {
    expect(new Set(NEW_THINGS.map((x) => x.id)).size).toBe(NEW_THINGS.length);
    await inEachLanguage((language) => {
      const said = (key: Key) => expect(t(key), `${language} ${key}`).not.toBe(key);
      shown.forEach((v) => said(`new.v.${v}` as Key));
      for (const x of NEW_THINGS) {
        said(newName(x.id));
        if (x.weight === "small") continue;
        for (const os of ["windows", "mac", "linux"] as const) (said(newWhy(x.id, os)), expect(sceneHtml(x.id, os), x.id).not.toMatch(/undefined|NaN|wn\.[a-z]/));
        said(newGo(x.id));
        expect(x.go && SCENES[x.id].tone && (x.weight !== "big" || PICTURES[x.id]), x.id).toBeTruthy();
      }
    });
  });
});
