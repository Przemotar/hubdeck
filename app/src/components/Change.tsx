import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { api, canRun, type ChangeLine, controlId, type EngineView, inSeasonFirst, newBinding, outOfSeason, type Profile, PRESETS_HIDDEN, presetThumb, THEMES } from "../engine";
import { getLanguage, localizeAction, t, useLanguage, type Key } from "../i18n";
import { ideasIn } from "../ideas";
import { withTemplate } from "../lookTemplates";
import { themeName } from "../looks";
import { Demo } from "./Demo";
import { Icon } from "./Icon";
import { InsightsCard, useInsightsAsks } from "./Insights";
import { wearScene } from "./LookScenes";
import { NoneThumb, Thumb } from "./Thumb";
import { type CanPlace, newCans, WhatCan } from "./WhatCan";

/** One way to make a change: its name on the bar and the whole profile with it. */
type Way = { name: string; profile: Profile };

/** The change on trial, over the deck: Keep, Another way or Undo, whoever made it (owner's design, 2026-12-23). */
export function ChangeBar({ view, onError }: { view: EngineView; onError: (m: string) => void }) {
  useLanguage();
  const c = view.state?.change;
  if (!c) return null;
  const run = (p: Promise<unknown>) => p.catch((e) => onError(String(e)));
  return (
    <div className="change-bar" role="status">
      <p>
        <b>{c.name}</b>
        <small>{t("change.onTrial")}</small>
      </p>
      <button className="tool primary" onClick={() => run(api.changeEnd(true))}>
        {t("change.keep")}
      </button>
      {c.of > 1 && (
        <button className="tool" onClick={() => run(api.changeOther())}>
          {t("change.other")}
        </button>
      )}
      <button className="tool" onClick={() => run(api.changeEnd(false))}>
        {t("change.undo")}
      </button>
    </div>
  );
}

// what waits to be asked, for the card and for the button over the deck that leads to it
let tipNow: string | null = null;
const tipHears = new Set<() => void>();
const setTip = (tip: string | null) => ((tipNow = tip), tipHears.forEach((f) => f()));
const lookForTip = () => void api.tipGet().then((x) => setTip(typeof x === "string" ? x : null), () => {});
export function useTip(): string | null {
  const tip = useSyncExternalStore((f) => (tipHears.add(f), () => void tipHears.delete(f)), () => tipNow);
  useEffect(() => {
    lookForTip();
    // it may have been a call or a game a moment ago
    window.addEventListener("focus", lookForTip);
    const off = listen("tips://met", lookForTip);
    return () => {
      window.removeEventListener("focus", lookForTip);
      void off.then((f) => f());
    };
  }, []);
  return tip;
}

/** Something worked by itself for the first time: should it go on? Asked once, one a day, never in a call or a game (`tips.rs`). */
function TipCard({ onError }: { onError: (m: string) => void }) {
  const tip = useTip();
  if (!tip) return null;
  const answer = (keep: boolean) => api.tipAnswer(tip, keep).then(() => setTip(null), (e) => onError(String(e)));
  return (
    <div className="ask-card" role="group" aria-labelledby="tip-title">
      <Demo id={tip} />
      <div>
        <b id="tip-title">{t(`show.${tip}` as Key)}</b>
        <p>{t(`show.${tip}.say` as Key)}</p>
      </div>
      <div className="ask-row">
        <button className="tool primary" onClick={() => answer(true)}>
          {t("tip.keep")}
        </button>
        <button className="tool" onClick={() => answer(false)}>
          {t("tip.stop")}
        </button>
      </div>
      <small>{t("tip.once")}</small>
    </div>
  );
}

/** The first sentence: what it is; the rest is told once it is on the key. */
const firstSentence = (text: string) => /^.*?[.:](?=\s|$)/.exec(text)?.[0].replace(/:$/, ".") ?? text;

/** Something ready to put on a key. `put` gives the ways it can be done on this profile. */
type Ready = { id: string; name: string; why: string; words: string; icon: string; colour?: string; ways: (p: Profile, page: string | null) => Way[] };

/** Where a new key goes on this page: the free ones first, then the last two, where the least is lost. */
function places(p: Profile, page: string | null, count: number): string[] {
  const ids = Array.from({ length: count }, (_, i) => controlId("keys", i, page));
  return [...ids.filter((id) => !p.controls[id]), ...ids.slice(-2).reverse()].slice(0, 3);
}

/** The ready things: what other deck owners use most (`ideas.ts`) and what this deck can do that they rarely know. */
function readyThings(view: EngineView, keys: number): Ready[] {
  const at = (name: string, binding: Profile["controls"][string], hold = false) => (p: Profile, page: string | null) =>
    places(p, page, keys).map((id) => ({
      name: t("change.newKey", { name }),
      profile: { ...p, controls: { ...p.controls, [hold ? `${id}:hold` : id]: p.keyStyle ? { ...binding, look: withTemplate(binding.look, p.keyStyle) } : binding } },
    }));
  const mine = ["core.timer", "core.cutout", "core.windows", "core.desk", "core.away", "core.game", "core.media"].flatMap((id): Ready[] => {
    const def = view.catalog?.actions.find((a) => a.id === id);
    if (!def) return [];
    const said = localizeAction(def), b = newBinding(def);
    return [{ id, name: said.name, why: firstSentence(said.description), words: `${def.name} ${def.description}`, icon: def.icon, colour: b.look.iconColor, ways: at(b.look.label ?? said.name, b) }];
  });
  // what is put on a hold belongs to a key that has a press already
  const ideas = ideasIn(getLanguage())
    .filter((i) => !i.hold)
    .map((i): Ready => {
      const base = view.catalog?.actions.find((a) => a.id === i.binding.action);
      const look = { ...(base ? newBinding(base).look : {}), ...i.binding.look };
      return { id: i.id, name: look.label ?? i.id, why: firstSentence(i.why), words: i.id, icon: look.icon ?? "circle-dot", colour: look.iconColor, ways: at(look.label ?? i.id, { ...i.binding, look }) };
    });
  return [...ideas.slice(0, 2), ...mine, ...ideas.slice(2)];
}

/** The scenes of `ids` on this profile, in that order. */
export const sceneWays = (p: Profile, ids: string[]): Way[] => ids.map((id) => ({ name: themeName(id), profile: wearScene(p, id) }));

/** The page of the panel somebody asked for from elsewhere ("What's new"), until the panel is there. */
let asked: "start" | "can" | null = null;
export const askForChange = (place: "start" | "can") => ((asked = place), window.dispatchEvent(new Event("hubdeck:change-page")));

/** The last call for the whole list that was answered: the panel comes back on its first page after a control was chosen. */
let answered = 0;

const TILES: ["look" | "things" | "app" | "can", Key, Key, string][] = [
  ["look", "change.look", "change.lookSub", "palette"],
  ["things", "change.things", "change.thingsSub", "layers"],
  ["app", "change.app", "change.appSub", "app-window"],
  ["can", "can.title", "can.sub", "sparkles"],
];

/**
 * "What would you like to change?" beside the deck whenever no control is chosen: the one place to come back to (owner's design,
 * 2026-12-23). Everything picked here goes on the deck on trial first.
 */
export function ChangePanel({ view, keys, actions, actionsAt, onForApp, kinds, onGoTo, onAsk }: { view: EngineView; keys: number; actions: ReactNode; actionsAt?: number; onForApp?: () => void; kinds: string[]; onGoTo?: (p: CanPlace) => void; onAsk?: (text: string) => void }) {
  useLanguage();
  const [claude, setClaude] = useState(false);
  useEffect(() => {
    api.assistantInfo(getLanguage()).then((i) => setClaude(!!i?.cli && i.loggedIn), () => {});
  }, []);
  const [place, setPlace] = useState<"start" | "look" | "things" | "all" | "can">(actionsAt && actionsAt !== answered ? "all" : (asked ?? "start"));
  useEffect(() => {
    const turn = () => asked && (setPlace(asked), (asked = null));
    turn();
    window.addEventListener("hubdeck:change-page", turn);
    return () => window.removeEventListener("hubdeck:change-page", turn);
  }, []);
  const [query, setQuery] = useState("");
  const [lines, setLines] = useState<ChangeLine[]>([]);
  const [error, setError] = useState<string | null>(null);
  const asks = useInsightsAsks();
  const [consent, setConsent] = useState(asks);
  useEffect(() => {
    if (asks) setConsent(true);
  }, [asks]);
  const [leftOut, setLeftOut] = useState<Parameters<typeof canRun>[1]>([]);
  const top = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (actionsAt && actionsAt !== answered) setPlace("all");
    answered = actionsAt ?? 0;
  }, [actionsAt]);
  const load = () => api.changes().then((l) => setLines(Array.isArray(l) ? l : []), () => {});
  useEffect(() => {
    void load();
  }, [view.state?.change?.name, view.profile?.id]);
  useEffect(() => {
    api.livingLeftOut().then((l) => setLeftOut(Array.isArray(l) ? l : []), () => {});
  }, []);
  useEffect(() => {
    if (place === "look") api.livingPicking();
  }, [place]);
  // while something is on trial the deck shows its copy: a next change starts from the user's own profile
  const own = async (): Promise<Profile | null> => {
    const target = view.state?.change?.target;
    return target ? api.profile(target) : view.profile;
  };
  const attempt = async (make: (p: Profile) => Way[]) => {
    setError(null);
    try {
      const p = await own();
      if (p) await api.changeTry(p.id, make(p));
    } catch (e) {
      setError(String(e));
    }
  };
  const go = (to: typeof place) => (setPlace(to), setQuery(""), requestAnimationFrame(() => top.current?.focus()));
  const things = readyThings(view, keys);
  const page = view.state?.page ?? null;
  const row = (r: Ready) => (
    <li key={r.id} className="change-row">
      {/* the deck's own icon, in the colour the key will have */}
      <span className="library-icon" aria-hidden="true" style={{ "--h": r.colour } as React.CSSProperties} dangerouslySetInnerHTML={{ __html: view.icons.find((i) => i.name === r.icon)?.svg ?? "" }} />
      <span className="grow row-text">
        <span>{r.name}</span>
        <small>{r.why}</small>
      </span>
      <button className="tool small" onClick={() => attempt((p) => r.ways(p, page))}>
        {t("change.try")}
      </button>
    </li>
  );
  const scenes = inSeasonFirst(THEMES.filter((th) => !PRESETS_HIDDEN.has(th.id) && !outOfSeason(th.id) && canRun(th, leftOut)));
  // the scene asked for first, then the next ones on the list, then none
  const scene = (id: string | null) =>
    attempt((p) => {
      const all: (string | null)[] = scenes.map((s) => s.id), i = all.indexOf(id);
      return [...(i < 0 ? [id, ...all] : [...all.slice(i), ...all.slice(0, i), null])].slice(0, 8).map((x) => ({ name: x ? themeName(x) : t("change.noScene"), profile: wearScene(p, x) }));
    });
  const words = query.toLowerCase().split(/\s+/).filter((w) => w.length > 1);
  // endings differ in Polish ("spokojniej", "spokojny"): the start of a word is enough
  const hits = (text: string) => words.filter((w) => text.toLowerCase().includes(w.slice(0, 5))).length;
  const found = !words.length ? null : things.map((r) => [hits(`${r.name} ${r.why} ${r.words}`), r] as const).filter(([n]) => n).sort((a, b) => b[0] - a[0]).slice(0, 5).map(([, r]) => r);
  const wantsLook = !!words.length && hits(t("change.lookWords")) > 0;
  const head = (title: string) => (
    <>
      <button className="link-btn change-back" onClick={() => go("start")}>
        <Icon name="arrow-left" />
        {t("change.title")}
      </button>
      <h2 ref={top} tabIndex={-1}>
        {title}
      </h2>
    </>
  );
  return (
    <aside className="inspector sectioned change-panel" aria-label={t("change.title")}>
      <div className="sec">
        {place === "look" ? (
          <>
            {head(t("change.look"))}
            <p className="help">{t("change.lookHelp")}</p>
            <div className="dl-tiles saver-tiles">
              <button className="dl-tile" onClick={() => scene(null)}>
                <NoneThumb label={t("change.noScene")} />
              </button>
              {scenes.map((s) => (
                <button key={s.id} className={`dl-tile${view.profile?.effects?.theme === s.id ? " is-sel" : ""}`} data-scene={s.id} onClick={() => scene(s.id)}>
                  <Thumb id={presetThumb(s.id)} />
                  {themeName(s.id)}
                </button>
              ))}
            </div>
          </>
        ) : place === "things" ? (
          <>
            {head(t("change.things"))}
            <p className="help">{t("change.thingsHelp")}</p>
            <ul className="rows">{things.map(row)}</ul>
            <button className="tool wide" onClick={() => go("all")}>
              {t("change.allActions")}
            </button>
          </>
        ) : place === "can" ? (
          <>
            {head(t("can.title"))}
            <WhatCan
              view={view}
              kinds={kinds}
              onGoTo={onGoTo}
              tryKey={(action) => {
                const r = things.find((x) => x.id === action);
                return r ? (
                  <button className="tool small" onClick={() => attempt((p) => r.ways(p, page))}>
                    {t("change.try")}
                  </button>
                ) : null;
              }}
            />
          </>
        ) : place === "all" ? (
          <>
            {head(t("change.allActions"))}
            {actions}
          </>
        ) : (
          <>
            {consent ? <InsightsCard /> : <TipCard onError={setError} />}
            <h2 ref={top} tabIndex={-1}>
              {t("change.title")}
            </h2>
            <input id="change-q" className="input" type="search" value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => e.key === "Enter" && claude && query.trim() && onAsk?.(query.trim())} placeholder={t(claude ? "change.placeholderClaude" : "change.placeholder")} aria-label={t("change.title")} />
            {found && (
              <ul className="rows" id="change-found">
                {wantsLook && (
                  <li className="change-row">
                    <span className="library-icon" aria-hidden="true">
                      <Icon name="palette" />
                    </span>
                    <span className="grow row-text">
                      <span>{t("change.look")}</span>
                      <small>{t("change.lookSub")}</small>
                    </span>
                    <button className="tool small" onClick={() => go("look")}>
                      {t("change.see")}
                    </button>
                  </li>
                )}
                {found.map(row)}
                {!found.length && !wantsLook && !claude && <li className="help">{t("change.nothing", { query })}</li>}
                {claude && onAsk && (
                  <li className="change-row">
                    <span className="library-icon" aria-hidden="true">
                      <Icon name="sparkles" />
                    </span>
                    <span className="grow row-text">
                      <span>{t("change.askClaude")}</span>
                      <small>{t("change.askClaudeWhy")}</small>
                    </span>
                    <button className="tool small" onClick={() => onAsk(query.trim())}>
                      {t("change.askSend")}
                    </button>
                  </li>
                )}
              </ul>
            )}
            <div className="change-tiles">
              {TILES.map(([id, name, sub, icon]) => (
                <button key={id} className="change-tile" data-go={id} onClick={() => (id === "app" ? onForApp?.() : go(id))}>
                  <Icon name={icon} />
                  <b>{t(name)}</b>
                  <small>{id === "can" && newCans() > 0 ? t("can.subNew", { count: newCans() }) : t(sub)}</small>
                </button>
              ))}
            </div>
            {lines.length > 0 && (
              <>
                <h3 className="sec-title">{t("change.last")}</h3>
                <ul className="rows">
                  {lines.slice(0, 5).map((l) => (
                    <li key={l.id} className="change-row">
                      <span className="grow">{l.name}</span>
                      <button className="tool small" onClick={() => api.changeBack(l.id).then(load, (e) => setError(String(e)))}>
                        {t("change.back")}
                      </button>
                    </li>
                  ))}
                </ul>
              </>
            )}
            <p className="help">{t("change.oneKey")}</p>
          </>
        )}
        {error && (
          <p className="help is-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </aside>
  );
}
