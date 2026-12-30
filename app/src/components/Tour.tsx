// The first minutes (owner, 2026-12-23: "touch it, then decide", in place of the
// tour of 2026-10-13): the deck is made at once from what is on this computer and shown on the hardware, no question at the door. Up
// to five things of it are touched, and each stays, gets another job or goes. The end says that the deck is saved and shows the one
// place to come back to. Nothing of the user's changes until then; Exit puts everything back.
import { useEffect, useMemo, useRef, useState } from "react";

import type { ControlRef, LiveState } from "../deck";
import { api, canRun, effectsOfPreset, finaleScenes, presetThumb, THEMES, themeTitle, type EngineView, type TourStep, type TourView } from "../engine";
import { getLanguage, t, useLanguage, type Key } from "../i18n";
import type { Placement } from "../layout";
import { DeckView } from "./DeckView";
import { Demo } from "./Demo";
import { Icon } from "./Icon";
import { NoneThumb, Thumb } from "./Thumb";

/** The control of a step, on the modules attached now. */
function refOf(live: LiveState, control: string | null | undefined): ControlRef | null {
  if (!control) return null;
  const [kind, index] = control === "dial" ? ["dial", "0"] : control.split(".");
  const m = live.deck.modules.find((x) => x.kind === kind);
  return m ? ({ module: m.id, kind: m.kind, index: Number(index) } as ControlRef) : null;
}
const same = (a: ControlRef | null, b: ControlRef | null) => !!a && !!b && a.kind === b.kind && a.index === b.index;

/** What the round screen can show at rest; the numbers are the engine's (`DIAL_FACES` in tour.rs). */
const RESTS: [number, Key, string][] = [
  [0, "tour.rest.song", "music"],
  [1, "tour.rest.clock", "clock"],
  [2, "tour.rest.volume", "volume-2"],
];

const SELF = ["call", "download", "song"];
const SHOWS: Record<string, string> = { "sound.knobs": "sound", "sound.dial": "dialsound", mic: "mic", apps: "apps" };
const shows = (s: TourStep) => SHOWS[s.id] ?? SHOWS[`${s.id}.${s.on}`];

/** The words of a step: they differ by the module it is on, else by the step alone. */
const words = (s: TourStep, part: string): Key => (s.on ? `tour.${s.id}.${s.on}.${part}` : `tour.${s.id}.${part}`) as Key;

/** `deskCheck`: the first start (owner's pick 1a, 2026-10-14) begins with the deck drawing and "Does this look like your desk?"; Fix it
 * goes to Edit layout (`onArrange`) and the page comes back here after it. Every way out marks the first start done. */
export function Tour({
  live,
  view,
  saved,
  onPlace,
  onClose,
  deskCheck = false,
  onArrange,
}: {
  live: LiveState;
  view: EngineView;
  saved: Record<string, Placement>;
  onPlace: (key: string, p: Placement | null) => void;
  onClose: () => void;
  deskCheck?: boolean;
  onArrange?: () => void;
}) {
  useLanguage();
  const [phase, setPhase] = useState<"desk" | "making" | "hello" | "steps" | "end">(deskCheck ? "desk" : "making");
  const [tour, setTour] = useState<TourView | null>(null);
  const [at, setAt] = useState(0);
  // how far somebody new came: opened again from Help it is not a first start
  const first = useRef(!view.state?.onboarded);
  useEffect(() => {
    if (first.current) api.insightsFirstStart(phase === "steps" ? `step${Math.min(5, at + 1)}` : phase);
  }, [phase, at]);
  // do: to be touched; felt: it was, keep it? ; no: something else in its place
  const [state, setState] = useState<"do" | "felt" | "no">("do");
  const [kept, setKept] = useState<Key[]>([]);
  const [apps, setApps] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const done = useRef(false);
  // who had a deck before keeps it on the list
  const [hadOne] = useState(!!view.state?.onboarded);
  const head = useRef<HTMLHeadingElement>(null);
  const found = live.deck.modules.filter((m) => m.kind !== "base");

  const make = () => {
    setPhase("making");
    setError(null);
    api.tourStart(getLanguage()).then(
      (v) => (setTour(v), setPhase("hello"), v.steps.some((x) => x.id === "look") && void dress()),
      (e) => setError(String(e)),
    );
  };
  // the first deck wears a scene from its first second (2026-12-23: somebody new saw plain black keys, and the scenes only in step 4,
  // or never with "Leave it as it is"); the plain keys are one of the picks there
  const dress = async () => {
    api.livingPicking();
    const said = await api.livingLeftOut().catch(() => []), out = Array.isArray(said) ? said : [];
    const first = scenes.find((id) => THEMES.some((th) => th.id === id && canRun(th, out)));
    if (first) wear(first);
  };
  const begun = useRef(false);
  useEffect(() => {
    if (phase === "making" && !begun.current && found.length > 0) {
      begun.current = true;
      make();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [phase, found.length]);
  useEffect(
    () => () => {
      // leaving the page any other way than the end puts everything back
      if (!done.current) api.tourExit().catch(() => {});
    },
    [],
  );

  const step = phase === "steps" ? tour?.steps[at] : undefined;
  const ref = refOf(live, step?.control);
  const waits = !!step?.control && state === "do";

  // the new question is where the reader goes on
  useEffect(() => head.current?.focus(), [phase, at, state]);

  // the control blinks on the hardware until it is touched
  useEffect(() => {
    if (!waits) return;
    api.tourHighlight(step!.control).catch(() => {});
    return () => void api.tourHighlight(null).catch(() => {});
  }, [waits, step?.control]);

  // HubDeck's own sound, so a turn is heard when nothing else plays
  useEffect(() => {
    if (step?.id !== "sound") return;
    api.tourSound(true).catch(() => {});
    return () => void api.tourSound(false).catch(() => {});
  }, [step?.id]);

  // the program's keys come up when its key is pressed, and go with the step
  useEffect(() => {
    if (step?.id !== "apps") return;
    api.tourStage("ask").catch(() => {});
    return () => void api.tourStage("off").catch(() => {});
  }, [step?.id]);

  // muted for the try alone: its red edge would hide what comes next
  useEffect(() => {
    if (step?.id !== "mic") return;
    return () => void api.tourStage("mic").catch(() => {});
  }, [step?.id]);

  const touch = live.lastTouched;
  const before = useRef(touch);
  useEffect(() => {
    // what was touched before the step came is not its touch
    if (touch === before.current) return;
    before.current = touch;
    if (!waits || !same(touch, ref)) return;
    if (step!.id === "apps") api.tourStage("show").catch((e) => setError(String(e)));
    // the hand feels it first, then the question comes
    const id = setTimeout(() => setState("felt"), step!.id === "sound" ? 900 : 450);
    return () => clearTimeout(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [touch]);

  const set = (stop: string, keep: boolean | null, look: number | null) => {
    setTour((v) => v && { ...v, stops: v.stops.map((s) => (s.id === stop ? { ...s, keep: keep ?? s.keep, look: look ?? s.look } : s)) });
    return api.tourSet(stop, keep, look).then(setTour, (e) => setError(String(e)));
  };
  const scenes = useMemo(() => finaleScenes(), []);
  const [scene, setScene] = useState<string | null>(null);
  const wear = (id: string | null) => {
    setScene(id);
    api.tourScene(id ? effectsOfPreset(id) : null).then(setTour, (e) => setError(String(e)));
  };

  const onboarded = () => {
    if (view.state && !view.state.onboarded) api.onboardingDone().then(() => window.dispatchEvent(new Event("hubdeck:insights")), () => {});
  };
  const exit = () => {
    done.current = true;
    // the first deck of somebody new is on the desk by then: Skip leaves out the showing, never the deck (2026-12-23)
    const stays = !hadOne && (phase === "hello" || phase === "steps");
    (stays ? api.tourFinish(true, true, apps).then(() => {}) : api.tourExit()).finally(() => (onboarded(), onClose()));
  };
  const finish = (withApps = apps) => {
    setSaving(true);
    api
      .tourFinish(true, true, withApps)
      .then(() => ((done.current = true), onboarded(), setPhase("end")), (e) => setError(String(e)))
      .finally(() => setSaving(false));
  };
  const next = (tick?: Key, withApps = apps) => {
    if (tick) setKept((k) => [...k, tick]);
    if (!tour || at + 1 >= tour.steps.length) return finish(withApps);
    setAt(at + 1);
    setState("do");
  };
  const keep = () => {
    if (step!.id === "apps") setApps(true);
    next(words(step!, "tick"), apps || step!.id === "apps");
  };

  const header = phase !== "end" && (
    <header className="settings-head tour-head">
      <button className="tool ghost" onClick={exit}>
        <Icon name="chevron-left" />
        {t(hadOne ? "tour.exit" : "welcome.skip")}
      </button>
    </header>
  );

  if (phase === "desk" || (phase === "making" && found.length === 0)) {
    return (
      <div className="tour-page">
        {header}
        <div className="tour-focus tour-desk">
          <div className="tour-focus-head">
            <h3>{t(found.length === 0 ? "welcome.noneTitle" : "welcome.deskTitle")}</h3>
            <p>{found.length === 0 ? t("welcome.none") : `${t("welcome.found", { count: found.length, list: found.map((m) => t(`module.${m.kind}` as Key)).join(", ") })} ${t("welcome.desk")}`}</p>
          </div>
          {/* no deck: what is usually in the way; the page goes on by itself once a module answers */}
          {found.length === 0 && (
            <ul className="tour-desk-tips">
              <li>{t("welcome.tipCable")}</li>
              <li>{t("welcome.tipOfficial")}</li>
              {navigator.userAgent.includes("Linux") && <li>{t("welcome.tipLinux")}</li>}
            </ul>
          )}
          {found.length > 0 && (
            <>
              <div className="builder-deck tour-desk-deck">
                <DeckView live={live} selected={null} onSelect={() => {}} saved={saved} onPlace={onPlace} arranging={false} profile={view.profile} page={null} />
              </div>
              <div className="row wrap tour-desk-actions">
                <button className="tool primary" onClick={() => setPhase("making")}>
                  <Icon name="check" />
                  {t("tour.deskYes")}
                </button>
                {onArrange && (
                  <button className="tool" onClick={onArrange}>
                    <Icon name="layout-grid" />
                    {t("welcome.deskFix")}
                  </button>
                )}
              </div>
            </>
          )}
        </div>
      </div>
    );
  }

  const title = (text: string) => (
    <h3 ref={head} tabIndex={-1}>
      {text}
    </h3>
  );
  const names = { label: step?.label ?? "", others: (step?.others ?? []).join(", ") };
  let side: React.ReactNode;
  if (phase === "making") side = error ? title(t("tour.failed")) : <MakingSteps />;
  else if (phase === "hello")
    side = (
      <>
        {title(t("tour.hello"))}
        <p className="tour-text">{t("tour.helloMade")}</p>
        <p className="tour-text">{t("tour.helloAsk", { count: tour?.steps.length ?? 0 })}</p>
        <button className="tool primary tour-big" onClick={() => setPhase("steps")}>
          {t("tour.show")}
        </button>
        <button className="tool ghost" disabled={saving} onClick={() => finish()}>
          {t("tour.asIs")}
        </button>
      </>
    );
  else if (phase === "steps" && step && tour) {
    const looks = step.id === "look";
    side = (
      <>
        <div className="tour-steps" role="progressbar" aria-label={t("tour.stepOf", { n: at + 1, count: tour.steps.length })} aria-valuemin={1} aria-valuemax={tour.steps.length} aria-valuenow={at + 1}>
          {tour.steps.map((s, i) => (
            <i key={s.id} className={i <= at ? "is-on" : ""} />
          ))}
        </div>
        {looks || step.id === "rest" ? (
          <>
            {title(t(words(step, "do"), names))}
            <p className="tour-text">{t(words(step, "how"), names)}</p>
            {looks ? (
              <div className="dl-tiles tour-scenes" role="radiogroup" aria-label={t("tour.look.do")}>
                {[...scenes, null].map((id) => (
                  <button key={id ?? "none"} role="radio" aria-checked={scene === id} className={`dl-tile${id ? "" : " dl-none"}${scene === id ? " is-sel" : ""}`} onClick={() => scene !== id && wear(id)}>
                    {id ? <Thumb id={presetThumb(id)} moving /> : <NoneThumb label={t("look.none")} />}
                    <span className="dl-name">{id ? themeTitle(id) : t("tour.sceneNone")}</span>
                  </button>
                ))}
              </div>
            ) : (
              <div className="tour-choices" role="radiogroup" aria-label={t("tour.rest.do")}>
                {RESTS.map(([look, name, icon]) => {
                  const on = (tour.stops.find((s) => s.id === "dial")?.look ?? 0) === look;
                  return (
                    <button key={look} role="radio" aria-checked={on} className={`tour-choice${on ? " is-on" : ""}`} onClick={() => set("dial", null, look)}>
                      <Icon name={icon} />
                      {t(name)}
                    </button>
                  );
                })}
              </div>
            )}
            <button className="tool primary tour-big" disabled={saving} onClick={() => next(words(step, "tick"))}>
              {t("tour.keepThis")}
            </button>
          </>
        ) : state === "do" ? (
          <>
            {title(t(words(step, "do"), names))}
            {shows(step) && <Demo key={step.id} id={shows(step)!} loops={20} />}
            <p className="tour-text">{t(words(step, "how"), names)}</p>
            <button className="tool" disabled={saving} onClick={() => next()}>
              {t("tour.skipThis")}
            </button>
          </>
        ) : state === "felt" ? (
          <>
            <p className="tour-felt" role="status">
              {t((step.others?.length ? words(step, "felt") : step.on === "knobs" || step.on === "faders" ? "tour.sound.alone.felt" : words(step, "felt")) as Key, names)}
            </p>
            {title(t(words(step, "ask"), names))}
            <div className="row wrap">
              <button className="tool primary tour-big" disabled={saving} onClick={keep}>
                {t(step.id === "mic" ? "tour.mic.yes" : "tour.yes")}
              </button>
              {/* the key's other jobs, or the same keys always: nothing to choose from there */}
              <button
                className="tool"
                disabled={saving}
                onClick={() => (step.instead.length > 0 || step.id === "mic" ? setState("no") : (step.id === "sound" && void set(step.stop, false, null), next()))}
              >
                {t(step.id === "mic" ? "tour.mic.nay" : step.id === "apps" ? "tour.apps.nay" : "tour.nay")}
              </button>
            </div>
          </>
        ) : (
          <>
            {title(t("tour.instead"))}
            <div className="tour-choices">
              {step.instead.map((look) => (
                <button key={look} className="tour-choice" disabled={saving} onClick={() => void set(step.stop, null, look).then(() => next())}>
                  {t(words(step, `instead.${look}`))}
                </button>
              ))}
              {step.id === "mic" && (
                <button className="tour-choice" disabled={saving} onClick={() => void set(step.stop, false, null).then(() => next())}>
                  {t("tour.empty")}
                </button>
              )}
            </div>
          </>
        )}
        <button className="tool ghost tour-enough" disabled={saving} onClick={() => finish()}>
          {t("tour.enough")}
        </button>
      </>
    );
  } else
    side = (
      <>
        {title(t("tour.savedTitle"))}
        <p className="tour-text">{t("tour.savedBody")}</p>
        {kept.length > 0 && (
          <ul className="tour-kept">
            {kept.map((k) => (
              <li key={k}>
                <Icon name="check" />
                {t(k)}
              </li>
            ))}
          </ul>
        )}
        <h4 className="tour-self">{t("tour.self")}</h4>
        <ul className="tour-shows">
          {SELF.map((id) => (
            <li key={id}>
              <Demo id={id} loops={2} />
              {t(`show.${id}` as Key)}
            </li>
          ))}
        </ul>
        <p className="tour-text">{t("tour.savedNext")}</p>
        {hadOne && <p className="help">{t("tour.savedOld")}</p>}
        <button className="tool primary tour-big" onClick={onClose}>
          {t("tour.openChange")}
        </button>
      </>
    );

  return (
    <div className="tour-page">
      {header}
      <div className="tour-body">
        <aside className="tour-deck" aria-label={t("tour.deckNow")}>
          <div className="builder-deck">
            <DeckView live={live} selected={waits ? ref : null} onSelect={() => {}} saved={saved} onPlace={onPlace} arranging={false} profile={view.profile} page={null} />
          </div>
        </aside>
        <main className="tour-stop">
          {side}
          {error && (
            <p className="help is-error" role="alert">
              {error}
            </p>
          )}
          {error && phase === "making" && (
            <button className="tool" onClick={make}>
              {t("tour.again")}
            </button>
          )}
        </main>
      </div>
    </div>
  );
}

/** The steps of making the deck, one after another while it is made. */
function MakingSteps() {
  const steps: Key[] = ["tour.makingModules", "tour.makingApps", "tour.makingDeck"];
  const [at, setAt] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => setAt((i) => Math.min(i + 1, steps.length - 1)), 1100);
    return () => window.clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return (
    <ol className="tour-making" aria-live="polite">
      {steps.map((k, i) => (
        <li key={k} className={i < at ? "is-done" : i === at ? "is-now" : ""}>
          <Icon name={i < at ? "check" : i === at ? "refresh-cw" : "circle"} className={i === at ? "tour-spin" : undefined} />
          {t(k)}
        </li>
      ))}
    </ol>
  );
}
