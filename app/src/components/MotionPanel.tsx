import { useEffect, useState } from "react";
import { api, type Motion } from "../engine";
import { IS_MAC, t, useLanguage, type Key } from "../i18n";
import { HubPart } from "./HubPart";
import { Icon } from "./Icon";
import { PanelHead, ScopeTag } from "./Panels";

/** What an option does, moving, so it need not be read (the great review, 2026-12-22): a deck of 5 by 3 keys and its dial,
 * drawn in styles.css (`.mini`). Still for who asked the system for less motion. */
type MiniKind = "cards" | "wave" | "into" | "song" | "moment" | "hold" | "catch" | "next" | "keep";
function Mini({ kind, off }: { kind: MiniKind; off?: boolean }) {
  return (
    <svg className={`mini is-${kind}${off ? " is-off" : ""}`} viewBox="0 0 84 52" aria-hidden="true">
      <rect className="mini-body" x="0.5" y="0.5" width="83" height="51" rx="8" />
      {Array.from({ length: 15 }, (_, i) => (
        <rect key={i} className="mini-key" x={6 + (i % 5) * 9.6} y={11 + Math.floor(i / 5) * 10.6} width="8" height="8.6" rx="1.8" style={{ "--c": i % 5, "--r": Math.floor(i / 5), "--n": (i % 5) + Math.floor(i / 5) } as React.CSSProperties} />
      ))}
      {kind === "song" && (
        <g className="mini-cover">
          <clipPath id="mini-keys">
            {Array.from({ length: 15 }, (_, i) => (
              <rect key={i} x={6 + (i % 5) * 9.6} y={11 + Math.floor(i / 5) * 10.6} width="8" height="8.6" rx="1.8" />
            ))}
          </clipPath>
          <g clipPath="url(#mini-keys)">
            <rect x="6" y="11" width="47" height="30" fill="#e0457b" />
            <circle cx="36" cy="24" r="11" fill="#ffb14a" />
            <path d="M6 41 22 25 33 36 42 29 54 41Z" fill="#5a2a8c" />
          </g>
        </g>
      )}
      <circle className="mini-knob k1" cx="63" cy="13" r="4" />
      <circle className="mini-knob k2" cx="74.5" cy="13" r="4" />
      <circle className="mini-dial" cx="68.8" cy="32.5" r="10.5" />
      {(kind === "hold" || kind === "catch") && <circle className="mini-arc" cx={kind === "hold" ? 68.8 : 63} cy={kind === "hold" ? 32.5 : 13} r={kind === "hold" ? 8.2 : 6.2} pathLength="100" />}
      {kind === "moment" && (
        <g className="mini-note">
          <circle cx="68.8" cy="32.5" r="10.5" />
          <path d="M68.8 27v6.6M68.8 37.2v.1" />
        </g>
      )}
    </svg>
  );
}

/** One thing to switch on or off: its picture, its name, one sentence. What more there is to say opens under it. */
function Option({ id, mini, title, text, on, onChange, more, children }: { id: string; mini: MiniKind; title: string; text: string; on: boolean; onChange: (on: boolean) => void; more?: React.ReactNode; children?: React.ReactNode }) {
  return (
    <section className="sec mo-sec">
      <label className="mo-head">
        <Mini kind={mini} off={!on} />
        <span className="mo-text">
          <b>{title}</b>
          <small>{text}</small>
        </span>
        <span className="check">
          <input id={id} type="checkbox" checked={on} aria-label={title} onChange={(e) => onChange(e.target.checked)} />
        </span>
      </label>
      {on && children}
      {more && (
        <details className="more-opts">
          <summary>{t("motion.more")}</summary>
          <div className="mo-more">{more}</div>
        </details>
      )}
    </section>
  );
}

function useMotion(): [Motion | null, (m: Motion) => void, (change: Partial<Motion>) => void] {
  const [m, setM] = useState<Motion | null>(null);
  useEffect(() => {
    api.motion().then(setM, () => {});
  }, []);
  const save = (change: Partial<Motion>) => {
    if (!m) return;
    const next = { ...m, ...change };
    setM(next);
    api.setMotion(next).catch(() => {});
  };
  return [m, setM, save];
}

/** What moves on the deck by itself: a change of page or profile, a new song, what matters now (owner, 2026-12-21, as he approved it). */
export function MotionPanel() {
  useLanguage();
  const [m, setM, save] = useMotion();
  const head = <PanelHead title={t("motion.title")} scope={<ScopeTag />} />;
  if (!m) return <aside className="inspector sectioned">{head}</aside>;
  return (
    <aside className="inspector sectioned">
      {head}
      <HubPart part="motion" />
      <Option id="motion-page" mini={m.kind} title={t("motion.page")} text={t("motion.pageLine")} on={m.page} onChange={(page) => save({ page })}>
        <div id="motion-kind" className="mo-kinds" role="radiogroup" aria-label={t("motion.kind")}>
          {(["cards", "wave", "into"] as const).map((k) => (
            <button key={k} type="button" role="radio" data-kind={k} aria-checked={m.kind === k} className={`mo-kind${m.kind === k ? " is-active" : ""}`} onClick={() => save({ kind: k })}>
              <Mini kind={k} />
              {t(`motion.${k}`)}
            </button>
          ))}
        </div>
        <div className="field">
          <div className="row between">
            <label htmlFor="motion-speed" className="label">
              {t("motion.speed")}
            </label>
            <span className="mono value">{(m.speed / 100).toLocaleString(undefined, { maximumFractionDigits: 1 })}×</span>
          </div>
          <input
            id="motion-speed"
            className="range"
            type="range"
            min={50}
            max={200}
            step={10}
            value={m.speed}
            style={{ "--fill": `${(m.speed - 50) / 1.5}%` } as React.CSSProperties}
            onChange={(e) => setM({ ...m, speed: Number(e.target.value) })}
            onPointerUp={() => save({})}
            onKeyUp={() => save({})}
          />
        </div>
        <label className="check">
          <input id="motion-around" type="checkbox" checked={m.around} onChange={(e) => save({ around: e.target.checked })} />
          {t("motion.around")}
        </label>
      </Option>
      <Option id="motion-song" mini="song" title={t("motion.song")} text={t("motion.songLine")} on={m.song} onChange={(song) => save({ song })}>
        <div className="field">
          <span className="label">{t("motion.seconds")}</span>
          <div id="motion-seconds" className="seg full" role="radiogroup" aria-label={t("motion.seconds")}>
            {[2, 3, 5, 8].map((n) => (
              <button key={n} type="button" role="radio" aria-checked={m.songSeconds === n} className={`tab${m.songSeconds === n ? " is-active" : ""}`} onClick={() => save({ songSeconds: n })}>
                {n} s
              </button>
            ))}
          </div>
        </div>
        <label className="check">
          <input id="motion-colours" type="checkbox" checked={m.songColours} onChange={(e) => save({ songColours: e.target.checked })} />
          {t("motion.colours")}
        </label>
        {/* on a Mac only Spotify and Apple Music are heard at all */}
        {!IS_MAC && (
          <label className="check">
            <input id="motion-any" type="checkbox" checked={m.songAny} onChange={(e) => save({ songAny: e.target.checked })} />
            {t("motion.songAny")}
          </label>
        )}
        <p className="help">{t(IS_MAC ? "motion.songOwn" : "motion.songAnyHelp")}</p>
      </Option>
      <Option id="motion-moments" mini="moment" title={t("moments.on")} text={t("moments.line")} on={m.moments.on} onChange={(on) => save({ moments: { ...m.moments, on } })} more={<p className="help">{t("moments.help")} {t("moments.claudeHelp")}</p>}>
        <div className="mo-list">
          {/* screenshots are told of by Windows only so far (`docs/ROADMAP.md`) */}
          {(["call", "shot", "claude", "download", "timer", "song"] as const).filter((k) => !(IS_MAC && k === "shot")).map((k) => (
            <label key={k} className="check">
              <input id={`moment-${k}`} type="checkbox" checked={m.moments[k]} onChange={(e) => save({ moments: { ...m.moments, [k]: e.target.checked } })} />
              {t(`moments.${k}` as Key)}
            </label>
          ))}
        </div>
      </Option>
    </aside>
  );
}

/** What the controls do beyond the actions given to them: a held key and the dial, knobs without a job, the key pressed next. */
export function ControlsPanel() {
  useLanguage();
  const [m, , save] = useMotion();
  const [forgotten, setForgotten] = useState(false);
  const head = <PanelHead title={t("controls.title")} scope={<ScopeTag />} />;
  if (!m) return <aside className="inspector sectioned">{head}</aside>;
  return (
    <aside className="inspector sectioned">
      {head}
      <Option id="motion-hold" mini="hold" title={t("motion.hold")} text={t("motion.holdLine")} on={m.hold} onChange={(hold) => save({ hold })} more={<p className="help">{t("motion.holdHelp")}</p>} />
      <Option id="motion-catch" mini="catch" title={t("motion.catch")} text={t("motion.catchLine")} on={m.catch} onChange={(on) => save({ catch: on })} more={<p className="help">{t("motion.catchHelp")}</p>} />
      <Option id="motion-keep" mini="keep" title={t("motion.keep")} text={t("motion.keepLine")} on={m.keep} onChange={(keep) => save({ keep })} more={<p className="help">{t("motion.keepHelp")}</p>} />
      <Option
        id="motion-next"
        mini="next"
        title={t("motion.next")}
        text={t("motion.nextLine")}
        on={m.next}
        onChange={(next) => save({ next })}
        more={
          <>
            <p className="help">{t("motion.nextHelp")}</p>
            <button id="motion-next-forget" type="button" className="tool align-start" onClick={() => api.nextForget().then(() => setForgotten(true), () => {})}>
              <Icon name="trash" />
              {t(forgotten ? "clips.forgotten" : "motion.nextForget")}
            </button>
          </>
        }
      />
    </aside>
  );
}
