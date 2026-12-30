import { type ReactNode, useEffect, useState } from "react";
import { api, type EngineView, type Motion } from "../engine";
import { IS_MAC, t, type Key, useLanguage } from "../i18n";
import { Demo } from "./Demo";
import { DEMOS } from "./demoScenes";
import { Icon } from "./Icon";

/** Where some of it is set: a part of Look, or the services. */
export type CanPlace = "text" | "saver" | "motion" | "services";

/**
 * What HubDeck can do, one list for whoever asks "what else?" (owner's design, 2026-12-23: a few things at the start, one more when it is
 * of use, the rest here). Each is a switch, a ready key to try, or the place it is set in; `since`: new in that version.
 */
interface Can {
  id: string;
  group: "self" | "hands" | "work" | "eye" | "services";
  name: Key;
  why: Key;
  icon: string;
  since?: string;
  /** Not on a Mac yet (`docs/ROADMAP.md`): not offered there. */
  notMac?: true;
  /** It happens by itself: a switch for the whole deck. */
  on?: (m: Motion) => boolean;
  set?: (m: Motion, on: boolean) => Motion;
  /** A ready key (`readyThings` in Change.tsx), by its action. */
  key?: string;
  go?: CanPlace;
}

const moment = (k: "shot" | "call" | "download" | "timer" | "claude") => ({ on: (m: Motion) => m.moments.on && m.moments[k], set: (m: Motion, on: boolean): Motion => ({ ...m, moments: { ...m.moments, on: m.moments.on || on, [k]: on } }) });
const plain = (k: "catch" | "next" | "hold" | "keep" | "song" | "page") => ({ on: (m: Motion) => m[k], set: (m: Motion, on: boolean): Motion => ({ ...m, [k]: on }) });

const ALL: Can[] = [
  { id: "shot", group: "self", name: "moments.shot", why: "can.shot", icon: "image", since: "1.0", notMac: true, ...moment("shot") },
  { id: "call", group: "self", name: "moments.call", why: "can.call", icon: "mic", since: "1.0", ...moment("call") },
  { id: "download", group: "self", name: "moments.download", why: "can.download", icon: "download", since: "1.0", ...moment("download") },
  { id: "next", group: "self", name: "motion.next", why: "motion.nextLine", icon: "sparkles", since: "1.0", ...plain("next") },
  { id: "catch", group: "self", name: "motion.catch", why: "motion.catchLine", icon: "volume-2", since: "1.0", ...plain("catch") },
  { id: "song", group: "self", name: "motion.song", why: "motion.songLine", icon: "music", since: "1.0", ...plain("song") },
  { id: "hold", group: "hands", name: "motion.hold", why: "motion.holdLine", icon: "hand", since: "1.0", ...plain("hold") },
  { id: "keep", group: "hands", name: "motion.keep", why: "motion.keepLine", icon: "bookmark", since: "1.1", ...plain("keep") },
  { id: "cutout", group: "hands", name: "can.cutout", why: "can.cutoutWhy", icon: "crop", since: "1.0", key: "core.cutout" },
  { id: "windows", group: "work", name: "can.windows", why: "can.windowsWhy", icon: "app-window", since: "1.0", key: "core.windows" },
  { id: "desk", group: "work", name: "can.desk", why: "can.deskWhy", icon: "monitor", since: "1.0", key: "core.desk" },
  { id: "away", group: "work", name: "can.away", why: "can.awayWhy", icon: "eye-off", since: "1.0", key: "core.away" },
  { id: "page", group: "eye", name: "motion.page", why: "motion.pageLine", icon: "layers", since: "1.0", ...plain("page") },
  { id: "icons", group: "eye", name: "screens.iconMaterial", why: "can.iconsWhy", icon: "palette", since: "1.0", go: "text" },
  { id: "saver", group: "eye", name: "can.saver", why: "can.saverWhy", icon: "moon", go: "saver" },
  // for who works with it: off until switched on here (the owner, 2026-12-23: an extra for who wants it)
  { id: "claude", group: "services", name: "moments.claude", why: "can.claude", icon: "bot", since: "1.0", ...moment("claude") },
  { id: "services", group: "services", name: "can.services", why: "can.servicesWhy", icon: "cable", go: "services" },
];
export const CANS = ALL.filter((c) => !(IS_MAC && c.notMac));
const GROUPS: [Can["group"], Key][] = [["self", "can.group.self"], ["hands", "can.group.hands"], ["work", "can.group.work"], ["eye", "can.group.eye"], ["services", "can.group.services"]];

const SEEN = "hubdeck.canSeen";
const seen = (): string[] => {
  try {
    return JSON.parse(localStorage.getItem(SEEN) ?? "[]") as string[];
  } catch {
    return [];
  }
};
/** How many things on the list are new and were not looked at yet. */
export const newCans = () => CANS.filter((c) => c.since && !seen().includes(c.id)).length;
/** A first install: nothing is "new since the last version" to somebody who had none (2026-12-23). */
export const knowCans = () => {
  try {
    localStorage.setItem(SEEN, JSON.stringify(CANS.map((c) => c.id)));
  } catch {
    // a window without storage keeps its marks, nothing worse
  }
};

/** The three that fit this person best, each with its reason; never what they use already. */
function fitting(view: EngineView, kinds: string[], motion: Motion | null): [Can, Key][] {
  const controls = view.profile?.controls ?? {}, used = new Set(Object.values(controls).map((b) => b.action));
  const by = (id: string) => ALL.find((c) => c.id === id)!;
  const here = (id: string) => CANS.includes(by(id)) && (!by(id).key || !!view.catalog?.actions.some((a) => a.id === by(id).key));
  const free = kinds.includes("knobs") && [0, 1, 2].some((i) => !controls[`knobs.${i}`]);
  const all: [boolean, string, Key][] = [
    [free && !motion?.catch, "catch", "can.fit.catch"],
    [!!motion && !motion.hold && kinds.includes("dial") && (used.has("core.launch") || used.has("ha.toggle")), "hold", "can.fit.hold"],
    [!used.has("core.windows"), "windows", "can.fit.windows"],
    [!!motion && !(motion.moments.on && motion.moments.shot) && kinds.includes("dial"), "shot", "can.fit.shot"],
    [!used.has("core.desk"), "desk", "can.fit.desk"],
    [!used.has("core.away"), "away", "can.fit.away"],
    [!used.has("core.cutout"), "cutout", "can.fit.cutout"],
  ];
  return all.filter(([fits, id]) => fits && here(id)).slice(0, 3).map(([, id, why]) => [by(id), why]);
}

export function WhatCan({ view, kinds, tryKey, onGoTo }: { view: EngineView; kinds: string[]; tryKey: (action: string) => ReactNode; onGoTo?: (p: CanPlace) => void }) {
  useLanguage();
  const [motion, setMotion] = useState<Motion | null>(null);
  const [error, setError] = useState<string | null>(null);
  // what was new when the list was opened keeps its mark until it is closed
  const [before] = useState(seen);
  useEffect(() => {
    api.motion().then(setMotion, () => {});
    try {
      localStorage.setItem(SEEN, JSON.stringify(CANS.map((c) => c.id)));
    } catch {
      // private mode: the marks stay
    }
  }, []);
  const flip = (c: Can, on: boolean) => {
    if (!motion || !c.set) return;
    const next = c.set(motion, on);
    setMotion(next);
    api.setMotion(next).catch((e) => (setMotion(motion), setError(String(e))));
  };
  const row = (c: Can, why: Key) => (
    <li key={c.id} className={`change-row${DEMOS.includes(c.id) ? " has-demo" : ""}`} data-can={c.id}>
      {DEMOS.includes(c.id) && <Demo id={c.id} loops={1} />}
      <span className="library-icon" aria-hidden="true" dangerouslySetInnerHTML={{ __html: view.icons.find((i) => i.name === c.icon)?.svg ?? "" }} />
      <span className="grow row-text">
        <span>
          {t(c.name)}
          {c.since && !before.includes(c.id) && <em className="can-new">{t("can.new")}</em>}
        </span>
        <small>{t(why)}</small>
      </span>
      {c.set ? (
        <input type="checkbox" aria-label={t(c.name)} disabled={!motion} checked={!!motion && !!c.on?.(motion)} onChange={(e) => flip(c, e.target.checked)} />
      ) : c.key ? (
        tryKey(c.key)
      ) : (
        <button className="tool small" onClick={() => c.go && onGoTo?.(c.go)}>
          {t("change.see")}
        </button>
      )}
    </li>
  );
  const fit = fitting(view, kinds, motion);
  return (
    <>
      {fit.length > 0 && (
        <>
          <h3 className="sec-title">{t("can.fits")}</h3>
          <ul className="rows">{fit.map(([c, why]) => row(c, why))}</ul>
        </>
      )}
      <h3 className="sec-title">{t("can.all")}</h3>
      {GROUPS.map(([g, name]) => {
        // not every key is there on every system
        const list = CANS.filter((c) => c.group === g && (!c.key || view.catalog?.actions.some((a) => a.id === c.key)));
        return (
          <details key={g} className="can-group" name="can">
            <summary>
              {t(name)}
              <span>{list.length}</span>
              <Icon name="chevron-down" />
            </summary>
            <ul className="rows">{list.map((c) => row(c, c.why))}</ul>
          </details>
        );
      })}
      {error && (
        <p className="help is-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
