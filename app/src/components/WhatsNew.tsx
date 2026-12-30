import { type KeyboardEvent as Press, type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { api, coverDeck, type EngineView } from "../engine";
import { getLanguage, t, useLanguage } from "../i18n";
import { useAppVersion } from "../update";
import { allChanges, NEW_THINGS, newName, newWhy, type NewThing, type Version } from "../whatsNew";
import { sceneWays } from "./Change";
import type { FindGo } from "./Finder";
import { Icon } from "./Icon";
import { knowCans } from "./WhatCan";

const LINES = ["1.0"];
const SEEN = "hubdeck.whatsNewSeen";
const lineOf = (version: string) => version.split(".").slice(0, 2).join(".");
const seen = () => {
  try {
    return localStorage.getItem(SEEN);
  } catch {
    return null;
  }
};
const markSeen = (line: string) => {
  try {
    localStorage.setItem(SEEN, line);
  } catch {
    // a window without storage shows it again next time, nothing worse
  }
};
const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

// a film is read once, whole: the window's own address does not serve it in parts, which a Mac asks for
const films = new Map<string, Promise<string>>();
const film = (url: string) => {
  if (!films.has(url)) films.set(url, fetch(url).then((r) => (r.ok ? r.blob() : Promise.reject(new Error(url)))).then((b) => URL.createObjectURL(new Blob([b], { type: "video/mp4" }))));
  return films.get(url)!;
};
/** The films were made with Polish and with English keys. */
const fileOf = (x: NewThing) => `/whatsnew/${x.film}${x.plain ? "" : `-${getLanguage() === "pl" ? "pl" : "en"}`}`;
const poster = (x: NewThing) => (x.plain ? `/whatsnew/${x.id === "scenes" ? "village" : "reef"}.webp` : `${fileOf(x)}.webp`);

/**
 * Every film, on the page from the start and standing on its first picture: a pick shows at once. (The owner, 2026-12-23: switching was
 * very slow: a film was read only after the click, and faded in twice.) `onEnd`: it was seen, a short one twice.
 */
function Films({ list, at, onLong, onEnd }: { list: NewThing[]; at: number; onLong: (ms: number) => void; onEnd: () => void }) {
  const [src, setSrc] = useState<Record<string, string>>({});
  const box = useRef<HTMLDivElement>(null);
  const plays = useRef(0);
  useEffect(() => {
    if (calm()) return;
    let here = true;
    void (async () => {
      // the one shown first, the others behind it one by one
      for (const x of [...list.slice(at), ...list.slice(0, at)]) {
        const u = await film(`${fileOf(x)}.mp4`).catch(() => null);
        if (!here) return;
        if (u) setSrc((all) => ({ ...all, [x.id]: u }));
      }
    })();
    return () => void (here = false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const id = list[at].id, url = src[id];
  const long = (v: HTMLVideoElement) => (v.duration < 5 ? 2 : 1) * v.duration * 1000;
  useEffect(() => {
    const v = box.current?.querySelector<HTMLVideoElement>(`[data-film="${id}"] video`);
    if (!v) return;
    plays.current = 0;
    if (v.duration) onLong(long(v));
    v.play().catch(() => {});
    return () => {
      v.pause();
      v.currentTime = 0;
    };
  }, [id, url, onLong]);
  return (
    <div className="wn-view" ref={box}>
      {list.map((x) => (
        <div key={x.id} data-film={x.id} className={`wn-shot${x.id === id ? " is-on" : ""}`}>
          <img src={poster(x)} alt="" />
          {src[x.id] && (
            <video
              src={src[x.id]}
              muted
              playsInline
              preload="auto"
              aria-hidden="true"
              onLoadedMetadata={(e) => x.id === id && onLong(long(e.currentTarget))}
              onEnded={(e) => {
                const v = e.currentTarget;
                if (++plays.current * v.duration >= 5) onEnd();
                v.currentTime = 0;
                v.play().catch(() => {});
              }}
            />
          )}
          {x.id === "smooth" && (
            <div className="wn-number" aria-hidden="true">
              <strong>24</strong>
              {t("new.smooth.unit")}
            </div>
          )}
        </div>
      ))}
    </div>
  );
}

/** Markdown inside a line: bold and code; a link shows its words. */
const inline = (text: string): ReactNode[] =>
  text.replace(/\[([^\]]+)\]\([^)]*\)/g, "$1").split(/(\*\*.+?\*\*|`[^`]+`|\*[^*]+\*)/).map((s, i) => (s.startsWith("**") ? <b key={i}>{s.slice(2, -2)}</b> : s.startsWith("`") ? <code key={i}>{s.slice(1, -1)}</code> : /^\*.+\*$/.test(s) ? <i key={i}>{s.slice(1, -1)}</i> : s));

const day = (d: string, month: "long" | "short") => new Date(`${d}T12:00`).toLocaleDateString(getLanguage(), { day: "numeric", month, year: "numeric" });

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
            {x.day && <time dateTime={x.day}>{day(x.day, "short")}</time>}
          </button>
        ))}
      </nav>
      <div className="wn-pages" ref={page} tabIndex={0} onScroll={read}>
        {all.map((x) => (
          <article key={x.version}>
            <h2>
              {x.version}
              {x.day && <time dateTime={x.day}>{day(x.day, "long")}</time>}
            </h2>
            <Lines of={x.lines} />
          </article>
        ))}
      </div>
    </div>
  );
}

/**
 * "What's new" once after an update (owner, 2026-10-30, his "2 a"), in the owner's own shape for 1.0 (2026-12-23): a short list of the biggest
 * things and one large preview that goes through them by itself, each with a way to have it on the deck; the details open the whole
 * list of changes. Not after a first install (the first minutes show the deck), once per release line ("1.0"), again from Help and feedback.
 */
export function WhatsNew({ view, hold, onFind, onDeck }: {
  view: EngineView;
  /** The tour or the guide is on screen: it waits. It must be there all the same, to see a first install: without it every new
   * user got "What's new" over the guide right after the tour (2026-12-17). */
  hold?: boolean;
  onFind: FindGo;
  onDeck: () => void;
}) {
  useLanguage();
  const onboarded = view.state?.onboarded;
  const version = useAppVersion();
  const [open, setOpen] = useState(false);
  // opened from Help and feedback: the newest release's, whatever this version is
  const [asked, setAsked] = useState(false);
  const [details, setDetails] = useState(false);
  const [at, setAt] = useState(0);
  // something is on trial on the deck: the window steps aside until that is settled
  const [away, setAway] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const line = asked ? LINES[0] : version ? lineOf(version) : null;
  const known = !!line && LINES.includes(line);
  useEffect(() => {
    if (!line || onboarded === undefined) return;
    // a first install: the tour shows the deck; this release counts as seen, and nothing is "new since the last version"
    if (!onboarded) return void (markSeen(line), knowCans());
    if (known && seen() !== line) setOpen(true);
  }, [line, onboarded, known]);
  useEffect(() => {
    const show = () => (setAsked(true), setDetails(false), setAt(0), setAuto(true), setOpen(true));
    window.addEventListener("hubdeck:whats-new", show);
    return () => window.removeEventListener("hubdeck:whats-new", show);
  }, []);
  const shown = open && !hold && known && !away;
  useEffect(() => {
    if (!shown) return;
    if (!details && !asked) api.insightsStep("news.seen");
    // on the way to the details and back too: the button pressed is gone then, and the keyboard with it (Escape did nothing, 2026-12-23)
    box.current?.focus({ preventScroll: true });
  }, [shown, details]);
  // Keep or Undo over the deck: back to where it was tried from
  const trial = !!view.state?.change;
  const was = useRef(false);
  useEffect(() => {
    if (was.current && !trial && away) setAway(false);
    was.current = trial;
  }, [trial, away]);

  const list = NEW_THINGS;
  const x = list[Math.min(at, list.length - 1)];
  // it goes on by itself until somebody picks: then it stays with what they picked. It waits under a hand, too
  const [auto, setAuto] = useState(true);
  const [long, setLong] = useState(0);
  const still = useRef(false);
  const onEnd = useCallback(() => {
    if (auto && !still.current) (setLong(0), setAt((n) => (n + 1) % list.length));
  }, [auto, list.length]);
  const pick = (i: number) => (api.insightsStep("news.picked"), setAuto(false), setAt(i));
  // nobody sees the drawing of the deck behind it: it does not take the window's time
  useEffect(() => {
    coverDeck(shown);
    return () => coverDeck(false);
  }, [shown]);
  const close = useCallback(() => {
    if (line) markSeen(line);
    setOpen(false);
    setAsked(false);
    setDetails(false);
    setAt(0);
    setAuto(true);
  }, [line]);
  if (!shown || !line) return null;

  const go = () => {
    close();
    if (x.go === "icons" || x.go === "dialFace") onFind({ to: "look", part: "text", show: x.go === "icons" ? "#icon-material" : "#dial-face" });
    else window.dispatchEvent(new CustomEvent(`hubdeck:open-${x.go}`));
  };
  const attempt = async () => {
    setError(null);
    api.insightsStep("news.tried");
    try {
      const target = view.state?.change?.target;
      const p = target ? await api.profile(target) : view.profile;
      if (!p) return;
      await api.changeTry(p.id, sceneWays(p, x.scenes!));
      setAway(true);
      onDeck();
    } catch (e) {
      setError(String(e));
    }
  };
  const keys = (e: Press) => {
    const n = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (e.key === "Escape") (e.stopPropagation(), details ? setDetails(false) : close());
    else if (n && !details) {
      e.preventDefault();
      const to = (list.indexOf(x) + n + list.length) % list.length;
      (pick(to), box.current?.querySelector<HTMLElement>(`[data-new="${list[to].id}"]`)?.focus());
    } else if (e.key === "Tab") {
      const f = [...box.current!.querySelectorAll<HTMLElement>("button, article")].filter((b) => b.offsetParent), a = document.activeElement;
      if (e.shiftKey ? a === f[0] || a === box.current : a === f[f.length - 1]) (e.preventDefault(), (e.shiftKey ? f[f.length - 1] : f[0])?.focus());
    }
  };
  const x_ = (
    <button className="wn-x" aria-label={t("whatsNew.close")} onClick={close}>
      <Icon name="x" />
    </button>
  );
  return (
    <div className="wn-back" onMouseDown={(e) => e.target === e.currentTarget && close()} onKeyDown={keys}>
      <div className={`wn${details ? " is-log" : ""}`} ref={box} role="dialog" aria-modal="true" aria-labelledby="wn-title" tabIndex={-1}>
        {details ? (
          <Changes back={() => setDetails(false)} close={x_} />
        ) : (
          <>
            <header className="wn-head">
              <h1 id="wn-title">{t("new.title", { version: line })}</h1>
              {x_}
            </header>
            {/* the eight as keys of a deck, together as high as the film; the ring of the one shown fills as its film goes */}
            <div className="wn-list">
              {list.map((q, i) => (
                <button key={q.id} data-new={q.id} aria-current={q === x} onClick={() => pick(i)}>
                  <span className="wn-key" aria-hidden="true">
                    <img src={`/whatsnew/key-${q.id}.webp`} alt="" />
                    {q === x && (
                      <svg viewBox="0 0 44 44">
                        <rect className="is-track" x="1" y="1" width="42" height="42" rx="12" />
                        {(!auto || long > 0) && <rect key={long} className={auto ? "is-run" : ""} x="1" y="1" width="42" height="42" rx="12" pathLength="100" style={auto ? { animationDuration: `${long}ms` } : undefined} />}
                      </svg>
                    )}
                  </span>
                  <b>{t(newName(q.id))}</b>
                </button>
              ))}
            </div>
            <Films list={list} at={list.indexOf(x)} onLong={setLong} onEnd={onEnd} />
            <div className="wn-left">
              <button className="wn-b wn-details" onClick={() => (api.insightsStep("news.details"), setDetails(true))}>
                {t("new.details")}
                <Icon name="chevron-right" />
              </button>
            </div>
            {/* every caption in one cell, so the longest sets the height and nothing moves; it waits under a hand */}
            <div className="wn-captions" onPointerEnter={() => (still.current = true)} onPointerLeave={() => (still.current = false)} onFocus={() => (still.current = true)} onBlur={() => (still.current = false)}>
              {list.map((q) => (
                <div key={q.id} className={q === x ? "is-on" : ""} aria-hidden={q !== x}>
                  <div>
                    <b>{t(newName(q.id))}</b>
                    <p>{t(newWhy(q.id))}</p>
                    {q === x && error && (
                      <p className="help is-error" role="alert">
                        {error}
                      </p>
                    )}
                  </div>
                  {(q.go || q.scenes) && (
                    <button className="wn-b is-main wn-go" onClick={() => (q.go ? go() : void attempt())}>
                      {t(q.go ? "new.see" : "new.try")}
                    </button>
                  )}
                </div>
              ))}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
