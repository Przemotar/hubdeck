import { api, type EngineView, themeTitle } from "../../engine";
import { type Key, t, useLanguage } from "../../i18n";
import { useEffect, useState } from "react";
import { useProfileDraft } from "./profiles";
import { ScopeTag } from "./parts";
import { EffectFields } from "./effects";

/**
 * This profile's lights: the edge as every profile's, one colour or its own effect (owner's pick 3a, 2026-10-16). A
 * section of Look > Lights and screens, under what every profile shares.
 */
export function EdgeSettings({ view }: { view: EngineView }) {
  useLanguage();
  const profile = view.profile;
  const [message, setMessage] = useState<string | null>(null);
  // his own edge colour is the more particular setting: the preset's colours leave the edge, not the
  // controls (owner's "1 a", 2026-10-30)
  const { draft, type, commit } = useProfileDraft(profile, setMessage, (next, before) => {
    if (next.edge === before.edge || !next.effects?.lights) return next;
    const to = (next.effects.lightsTo ?? ["edge", "controls"]).filter((p) => p !== "edge");
    return { ...next, effects: { ...next.effects, lights: to.length ? next.effects.lights : undefined, lightsTo: to.length ? to : undefined } };
  });
  // the style every profile follows, named in the first choice (owner's pick 2a, 2026-10-16: a
  // profile color that did nothing under Rainbow was confusing; one choice that works at once)
  const [style, setStyle] = useState<string | null>(null);
  useEffect(() => {
    api.lights().then((l) => setStyle(l.style), () => setStyle(null));
  }, []);
  if (!profile || !draft) return null;
  // the scene's colours are on the edge: they win over the style every profile shares
  const sceneEdge = draft.effects?.lights && (!draft.effects.lightsTo || draft.effects.lightsTo.includes("edge")) ? draft.effects.theme : undefined;
  const mode = !draft.edge ? "follow" : draft.edgeEffect ? "effect" : "color";
  const styleName = style === "rainbow" ? t("lights.rainbow") : style === "color" ? t("lights.oneColor") : style === "profile" ? t("lights.profileColor") : style === "off" ? t("lights.off") : "";
  const pick = (next: "follow" | "color" | "effect") => {
    if (next === "follow") commit({ edge: undefined, edgeEffect: undefined, edgeSpeed: undefined });
    else if (next === "color") commit({ edge: draft.edge ?? draft.color ?? "#8b7cf6", edgeEffect: undefined, edgeSpeed: undefined });
    else commit({ edge: draft.edge ?? draft.color ?? "#8b7cf6", edgeEffect: draft.edgeEffect ?? "breathing", edgeSpeed: draft.edgeSpeed ?? 50 });
  };
  return (
      <section className="sec edge-panel" id="look-edge">
        <div className="row between">
          <h3 className="sec-title">{t("profile.edgeTitle")}</h3>
          <ScopeTag only={draft.name} />
        </div>
        <div className="seg full edge-modes" role="radiogroup" aria-label={t("profile.edgeTitle")}>
          {(["follow", "color", "effect"] as const).map((m) => (
            <button key={m} role="radio" aria-checked={mode === m} className={`tab${mode === m ? " is-active" : ""}`} onClick={() => pick(m)}>
              {t(`edge.mode.${m}` as Key)}
            </button>
          ))}
        </div>
        {mode === "follow" && (
          <>
            <p className="help">{sceneEdge ? t("edge.scene", { name: themeTitle(sceneEdge) }) : styleName ? t("edge.followStyle", { style: styleName }) : t("edge.followHelp")}</p>
            {style === "profile" && !sceneEdge && (
              <div className="row between">
                <span className="label">{t("profile.color")}</span>
                <label className="color">
                  <input type="color" value={draft.color ?? "#8b7cf6"} aria-label={t("profile.color")} onChange={(e) => type({ color: e.target.value })} onBlur={() => commit()} />
                </label>
              </div>
            )}
          </>
        )}
        {mode !== "follow" && draft.edge && (
          <div className="row between">
            <span className="label">{t("look.color")}</span>
            <label className="color">
              <input type="color" value={draft.edge} aria-label={t("look.color")} onChange={(e) => type({ edge: e.target.value })} onBlur={() => commit()} />
              <span className="mono">{draft.edge.toUpperCase()}</span>
            </label>
          </div>
        )}
        {mode === "effect" && <EffectFields idPrefix="edge" effect={draft.edgeEffect} speed={draft.edgeSpeed} onChange={(edgeEffect, edgeSpeed) => commit({ edgeEffect: edgeEffect ?? "breathing", edgeSpeed })} />}
        {message && <p className="help warn">{message}</p>}
      </section>
  );
}
