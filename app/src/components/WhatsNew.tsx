import { type KeyboardEvent as Press, type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, coverDeck, offeredActions, type EngineView } from "../engine";
import { getLanguage, localizeAction, t, useLanguage, type Key } from "../i18n";
import { useAppVersion } from "../update";
import { buyCoffee } from "../coffee";
import { allChanges, DAYS, fromPeople, lineOf, missedThings, newestLine, newGo, newName, newWhy, opensByItself, shortOf, TRY_SCENES, versionsOf, type NewThing, type Version } from "../whatsNew";
import { sceneWays } from "./Change";
import type { FindGo } from "./Finder";
import { Icon } from "./Icon";
import { PICTURES, SCENES, sceneHtml } from "./newsArt";
import { knowCans } from "./WhatCan";

const SEEN = "hubdeck.whatsNewSeen";
const OS = navigator.userAgent.includes("Windows") ? "windows" : navigator.userAgent.includes("Mac") ? "mac" : "linux";
const SCENE_MS = 7500;
const FADE_MS = 800;
const OPEN_ORDINARY = 3;
const seen = () => {
  try {
    return localStorage.getItem(SEEN);
  } catch {
    return null;
  }
};
const markSeen = (version: string) => {
  try {
    localStorage.setItem(SEEN, version);
  } catch {
    // a window without storage shows it again next time, nothing worse
  }
};
const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const tone = (x: NewThing) => ({ "--tone": SCENES[x.id].tone }) as React.CSSProperties;

function Act({ id, was }: { id: string; was: boolean }) {
  const { lang } = useLanguage();
  const art = useMemo(() => ({ __html: sceneHtml(id, OS) }), [id, lang]);
  const s = SCENES[id];
  return <div className={`n-act${was ? " is-was" : ""}${s.flood ? " is-flood" : ""}${s.near ? " is-near" : ""}`} style={{ "--tone": s.tone } as React.CSSProperties} aria-hidden="true" dangerouslySetInnerHTML={art} />;
}

function Stage({ id }: { id: string }) {
  const [acts, setActs] = useState([{ id, n: 0 }]);
  if (acts[acts.length - 1].id !== id) setActs([acts[acts.length - 1], { id, n: acts[acts.length - 1].n + 1 }]);
  useEffect(() => {
    const timer = window.setTimeout(() => setActs((a) => a.slice(-1)), FADE_MS);
    return () => window.clearTimeout(timer);
  }, [id]);
  return acts.map((a, i) => <Act key={a.n} id={a.id} was={i < acts.length - 1} />);
}

const withName = (x: NewThing) => `${t(newName(x.id))}${x.by?.names ? ` (${x.by.names.join(", ")})` : ""}`;

function Yours({ of }: { of: NewThing[] }) {
  const count = fromPeople(of);
  if (!count) return null;
  return <small className="wn-yours">{t(of.some((x) => x.by && (x.by.kind === "voted" || x.by.kind === "code")) ? "new.yours" : "new.yoursFixes", { count })}</small>;
}

function Chapter({ version, of, alone, now, onPick }: { version: string; of: NewThing[]; alone: boolean; now: NewThing; onPick: (x: NewThing) => void }) {
  const big = of.filter((x) => x.weight === "big"), ordinary = of.filter((x) => x.weight === "ordinary"), small = of.filter((x) => x.weight === "small");
  const folded = Math.max(0, ordinary.length - OPEN_ORDINARY) + small.length;
  const row = (x: NewThing) => (
    <button key={x.id} className={x.weight === "big" ? "wn-big" : "wn-mid"} data-new={x.id} style={tone(x)} aria-current={x === now} onClick={() => onPick(x)}>
      {x.weight === "big" && <em style={{ background: PICTURES[x.id] }} />}
      <span>{t(newName(x.id))}</span>
      <i />
    </button>
  );
  return (
    <section className={big.length ? "" : "is-minor"}>
      {!alone && (
        <h2>
          <b>{shortOf(version)}</b>
          <span>{t(`new.v.${version}` as Key)}</span>
          {DAYS[version] && <small>{day(DAYS[version])}</small>}
          <Yours of={of} />
        </h2>
      )}
      {big.map(row)}
      {ordinary.length > 0 && <h3>{t("new.also")}</h3>}
      {ordinary.slice(0, OPEN_ORDINARY).map(row)}
      {folded > 0 && (
        <details>
          <summary className={ordinary.indexOf(now) >= OPEN_ORDINARY ? "is-now" : ""}>{t(big.length || ordinary.length ? "new.more" : "new.changes", { count: folded })}</summary>
          {ordinary.slice(OPEN_ORDINARY).map(row)}
          {small.map((x) => (
            <p key={x.id}>{withName(x)}</p>
          ))}
        </details>
      )}
    </section>
  );
}

/** Markdown inside a line: bold and code; a link shows its words. */
const inline = (text: string): ReactNode[] =>
  text.replace(/\[([^\]]+)\]\([^)]*\)/g, "$1").split(/(\*\*.+?\*\*|`[^`]+`|\*[^*]+\*)/).map((s, i) => (s.startsWith("**") ? <b key={i}>{s.slice(2, -2)}</b> : s.startsWith("`") ? <code key={i}>{s.slice(1, -1)}</code> : /^\*.+\*$/.test(s) ? <i key={i}>{s.slice(1, -1)}</i> : s));

const day = (d: string, month: "long" | "short" = "long", year?: "numeric") => new Date(`${d}T12:00`).toLocaleDateString(getLanguage(), { day: "numeric", month, year });

/** The lines of a version, its points in lists. */
function Lines({ of }: { of: Version["lines"] }) {
  const out: ReactNode[] = [];
  for (let i = 0; i < of.length; i++) {
    const l = of[i];
    if (l.kind !== "point") {
      out.push(l.kind === "head" ? <h3 key={i}>{inline(l.text)}</h3> : <p key={i}>{inline(l.text)}</p>);
      continue;
    }
    const from = i, points: ReactNode[] = [];
    for (; of[i]?.kind === "point"; i++) points.push(<li key={i} className={of[i].deep ? "is-deep" : ""}>{inline(of[i].text)}</li>);
    i--;
    out.push(<ul key={from}>{points}</ul>);
  }
  return <>{out}</>;
}

/** The whole list of changes: every version one under another, the names beside them follow the reader. */
function Changes({ back, close }: { back: () => void; close: ReactNode }) {
  const [all, setAll] = useState<Version[]>([]);
  const [at, setAt] = useState(0);
  const page = useRef<HTMLDivElement>(null), names = useRef<HTMLElement>(null);
  useEffect(() => {
    allChanges(getLanguage()).then(setAll, () => {});
  }, []);
  const top = (i: number) => {
    const p = page.current!, a = p.children;
    return (a[i] as HTMLElement).offsetTop - (a[0] as HTMLElement).offsetTop;
  };
  const go = (i: number) => (page.current?.scrollTo(0, top(i)), setAt(i));
  const read = () => {
    let i = 0;
    while (i + 1 < all.length && top(i + 1) <= page.current!.scrollTop + 40) i++;
    if (i === at) return;
    setAt(i);
    names.current?.children[i]?.scrollIntoView({ block: "nearest" });
  };
  return (
    <div className="wn-log">
      <header>
        <button className="wn-back-to" onClick={back}>
          <Icon name="chevron-left" />
          {t("new.back")}
        </button>
        <h1 id="wn-title">{t("whatsNew.notes")}</h1>
        {close}
      </header>
      <nav ref={names} aria-label={t("new.versions")}>
        {all.map((x, i) => (
          <button key={x.version} aria-current={i === at} onClick={() => go(i)}>
            <b>{x.version}</b>
            {x.day && <time dateTime={x.day}>{day(x.day, "short", "numeric")}</time>}
          </button>
        ))}
      </nav>
      <div className="wn-pages" ref={page} tabIndex={0} onScroll={read}>
        {all.map((x) => (
          <article key={x.version}>
            <h2>
              {x.version}
              {x.day && <time dateTime={x.day}>{day(x.day, "long", "numeric")}</time>}
            </h2>
            <Lines of={x.lines} />
          </article>
        ))}
      </div>
    </div>
  );
}

export function WhatsNew({ view, hold, onFind, onDeck, onFirstKey }: { view: EngineView; hold?: boolean; onFind: FindGo; onDeck: () => void; onFirstKey: () => void }) {
  useLanguage();
  const onboarded = view.state?.onboarded;
  const version = useAppVersion();
  const [open, setOpen] = useState(false);
  const [asked, setAsked] = useState(false);
  const [details, setDetails] = useState(false);
  const [picked, setPicked] = useState<string | null>(null);
  const [auto, setAuto] = useState(true);
  const [away, setAway] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null), list = useRef<HTMLDivElement>(null);
  const [last] = useState(seen);
  useEffect(() => {
    if (!version || onboarded === undefined) return;
    if (!onboarded) return void (markSeen(version), knowCans());
    if (opensByItself(missedThings(version, seen(), OS))) setOpen(true);
  }, [version, onboarded]);
  const fresh = useCallback(() => (setDetails(false), setPicked(null), setAuto(true), setError(null)), []);
  useEffect(() => {
    const show = () => (fresh(), setAsked(true), setOpen(true));
    window.addEventListener("hubdeck:whats-new", show);
    return () => window.removeEventListener("hubdeck:whats-new", show);
  }, [fresh]);
  const things = useMemo(() => (version ? (asked ? newestLine(version, OS) : missedThings(version, last, OS)) : []), [version, asked, last]);
  const versions = useMemo(() => versionsOf(things), [things]);
  const played = things.filter((x) => x.weight !== "small");
  const x = played.find((q) => q.id === picked) ?? played[0];
  const shown = open && !hold && !away && !!x;
  useEffect(() => {
    if (!shown) return;
    if (!details && !asked) api.insightsStep("news.seen");
    // the button pressed on the way to the list and back is gone then, and Escape with it
    box.current?.focus({ preventScroll: true });
  }, [shown, details]);
  const trial = !!view.state?.change;
  const was = useRef(false);
  useEffect(() => {
    if (was.current && !trial && away) setAway(false);
    was.current = trial;
  }, [trial, away]);

  const oneLine = new Set(versions.map(lineOf)).size === 1, alone = versions.length === 1;
  const still = useRef(false);
  const runs = shown && !details && auto;
  useEffect(() => {
    if (!runs || calm()) return;
    const turn = oneLine ? played : played.filter((q) => q.weight === "big");
    const timer = window.setInterval(() => !still.current && setPicked(turn[(turn.indexOf(x) + 1) % turn.length].id), SCENE_MS);
    return () => window.clearInterval(timer);
  }, [runs, x, oneLine, things]);
  useEffect(() => {
    const l = list.current, row = l?.querySelector<HTMLElement>('[aria-current="true"]');
    if (!shown || details || !l || !row?.offsetParent) return;
    const a = row.getBoundingClientRect(), b = l.getBoundingClientRect();
    if (a.top < b.top + 24 || a.bottom > b.bottom - 44) l.scrollTo({ top: a.top - b.top + l.scrollTop - 70, behavior: calm() ? "auto" : "smooth" });
  }, [x, shown, details]);
  useEffect(() => {
    coverDeck(shown);
    return () => coverDeck(false);
  }, [shown]);
  const close = useCallback(() => {
    if (version) markSeen(version);
    fresh();
    setOpen(false);
    setAsked(false);
  }, [version, fresh]);
  if (!shown || !version) return null;

  const pick = (q: NewThing) => (api.insightsStep("news.picked"), setAuto(false), setError(null), setPicked(q.id));
  const showAll = () => (api.insightsStep("news.details"), setDetails(true));
  const attempt = async () => {
    setError(null);
    api.insightsStep("news.tried");
    try {
      const target = view.state?.change?.target;
      const p = target ? await api.profile(target) : view.profile;
      if (!p) return;
      setPicked(x.id);
      await api.changeTry(p.id, sceneWays(p, TRY_SCENES));
      setAway(true);
      onDeck();
    } catch (e) {
      setError(String(e));
    }
  };
  const way = x.go!;
  const action = way.to === "action" ? offeredActions(view.catalog).find((a) => a.id === way.action) : undefined;
  const go = () => {
    if (way.to === "changes") return showAll();
    if (way.to === "try") return void attempt();
    api.insightsStep("news.go");
    close();
    if (way.to === "firstKey") onFirstKey();
    else if (way.to === "open") window.dispatchEvent(new CustomEvent(`hubdeck:open-${way.what}`));
    else if (way.to === "action") onFind({ to: "action", action: way.action, group: localizeAction(action!).group });
    else onFind(way);
  };
  const keys = (e: Press) => {
    const n = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (e.key === "Escape") (e.stopPropagation(), details ? setDetails(false) : close());
    else if (n && !details) {
      e.preventDefault();
      const rows = [...list.current!.querySelectorAll<HTMLElement>("[data-new]")].filter((r) => r.offsetParent);
      const to = rows[(rows.findIndex((r) => r.dataset.new === x.id) + n + rows.length) % rows.length];
      (pick(played.find((q) => q.id === to.dataset.new)!), to.focus({ preventScroll: true }));
    } else if (e.key === "Tab") {
      const f = [...box.current!.querySelectorAll<HTMLElement>("button, summary, .wn-pages")].filter((b) => b.offsetParent), a = document.activeElement;
      if (e.shiftKey ? a === f[0] || a === box.current : a === f[f.length - 1]) (e.preventDefault(), (e.shiftKey ? f[f.length - 1] : f[0])?.focus());
    }
  };
  const cross = (
    <button className="wn-x" aria-label={t("whatsNew.close")} onClick={close}>
      <Icon name="x" />
    </button>
  );
  const waits = { onPointerEnter: () => (still.current = true), onPointerLeave: () => (still.current = false), onFocus: () => (still.current = true), onBlur: () => (still.current = false) };
  return (
    <div className="wn-back" onMouseDown={(e) => e.target === e.currentTarget && close()} onKeyDown={keys}>
      <div className={`wn ${details ? "is-log" : `is-stage${calm() ? "" : " is-moving"}`}`} ref={box} role="dialog" aria-modal="true" aria-labelledby="wn-title" tabIndex={-1}>
        {details ? (
          <Changes back={() => setDetails(false)} close={cross} />
        ) : (
          <>
            <Stage id={x.id} />
            <header className="wn-head">
              <h1 id="wn-title">{oneLine ? t("new.title", { version: lineOf(versions[0]) }) : t("new.missed")}</h1>
              <small>{alone ? DAYS[versions[0]] && day(DAYS[versions[0]]) : t("new.releases", { count: versions.length })}</small>
              {alone && <Yours of={things} />}
            </header>
            {cross}
            <div className={`wn-list${alone && fromPeople(things) ? " is-lower" : ""}`} ref={list} role="group" aria-label={t("new.list")}>
              {versions.map((v) => (
                <Chapter key={v} version={v} of={things.filter((q) => q.version === v)} alone={alone} now={x} onPick={pick} />
              ))}
            </div>
            <div className="wn-cap" key={x.id} style={tone(x)} {...waits}>
              <div>
                {!alone && <span className="wn-in">{t("new.in", { version: shortOf(x.version) })}</span>}
                <h2>{t(newName(x.id))}</h2>
                <p>{t(newWhy(x.id, OS))}</p>
                {error ? (
                  <p className="wn-by is-error" role="alert">
                    {error}
                  </p>
                ) : (
                  x.by?.names && <p className="wn-by">{t(`new.by.${x.by.kind}` as Key, { name: x.by.names.join(", ") })}</p>
                )}
              </div>
              {(way.to !== "action" || action) && (
                <button className="wn-go" onClick={go}>
                  {t(newGo(x.id))}
                </button>
              )}
            </div>
            <footer className="wn-free">
              <button className="wn-details" onClick={showAll}>
                {t("whatsNew.notes")}
              </button>
              <p>
                <b>{t("coffee.free")}</b> {t("coffee.like")}
              </p>
              <button className="wn-coffee" onClick={() => buyCoffee("news")}>
                <Icon name="coffee" />
                {t("coffee.short")}
              </button>
            </footer>
          </>
        )}
      </div>
    </div>
  );
}
