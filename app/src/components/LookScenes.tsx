import { useEffect, useRef, useState } from "react";
import { api, baseKind, canRun, controlId, DIAL_SCENES, DISCORD, editProfile, fxName, inSeasonFirst, layersOf, outOfSeason, presetLights, PRESETS_HIDDEN, presetThumb, SAVER_FROM_LOOK, SEASON_ICON, seasonDates, seasonOf, SKINS, THEMES, type DeckEffects, type EngineView, type FxKind, type FxLayer, type Look, type MyLook, type Profile, type Skin } from "../engine";
import { getLanguage, t, useLanguage, type Key } from "../i18n";
import { LIGHTS, loadTrials, themeName, themeOf, type Trial } from "../looks";
import { Icon } from "./Icon";
import { NoneThumb, Thumb } from "./Thumb";
import { FX_ORDER, FxOptions, PanelHead, ScopeTag, skinned } from "./Panels";

const sorted = (layers: FxLayer[]) => [...layers].sort((x, y) => FX_ORDER.indexOf(baseKind(x.kind)) - FX_ORDER.indexOf(baseKind(y.kind)));
const shortName = (id: string) => themeName(id).replace(/^[^:]+:\s*/, "");

type Part = "edge" | "controls";
const partOn = (fx: DeckEffects | undefined, part: Part) => !!fx?.lights && (!fx.lightsTo || fx.lightsTo.includes(part));
/** The scene's colours on the edge, on the knobs and faders, on both or on nothing. */
const withLights = (fx: DeckEffects, edge: boolean, controls: boolean): DeckEffects => ({
  ...fx,
  lights: edge || controls ? presetLights(fx.theme ?? null) : undefined,
  lightsTo: edge && controls ? undefined : edge ? ["edge"] : controls ? ["controls"] : undefined,
});
const orNone = (fx: DeckEffects): DeckEffects | undefined => (fx.layers?.length ? fx : undefined);

/** The profile with this scene on it (null: none), as a press on its tile puts it. `saver`: what the profile's screensaver was before a scene became it. */
export function wearScene(p: Profile, id: string | null, saver?: Profile["saver"]): Profile {
  const th = themeOf(id);
  const layers = th ? th.layers.map((l) => ({ ...l })) : [];
  // the light on the icons belongs to the keys: it stays across scenes unless the scene brings its own
  const keep = layers.some((l) => LIGHTS.includes(l.kind)) ? [] : layersOf(p.effects).filter((l) => l.on !== false && LIGHTS.includes(l.kind));
  // the first scene brings its colours and is the screensaver; what was switched off then stays off for the next one
  const first = !p.effects?.theme;
  // so does the choice to keep scenes to the keys
  const next = withLights({ layers: sorted([...layers, ...keep]), theme: id ?? undefined, dial: p.effects?.dial }, first || partOn(p.effects, "edge"), first || partOn(p.effects, "controls"));
  const was = p.saver?.effect === SAVER_FROM_LOOK;
  return { ...p, effects: orNone(next), saver: id && (first || was) ? { effect: SAVER_FROM_LOOK, afterMinutes: p.saver?.afterMinutes } : was ? saver : p.saver };
}

/**
 * The scenes beside the deck (owner, 2026-12-21, the new window: everything about looks in one place). A press puts the
 * scene on this profile at once, as the screensavers do; Undo takes the last change back. What goes with it is under the
 * scene worn now: its colours on the lights, itself as the screensaver (owner's "1 a", 2026-10-30), then the keys' own style.
 */
export function LookScenes({ view, onUndo, onElements }: { view: EngineView; onUndo: () => void; onElements?: () => void }) {
  useLanguage();
  const profile = view.profile;
  const page = view.state?.page ?? null;
  const [mine, setMine] = useState<MyLook[]>([]);
  const [trials, setTrials] = useState<Trial[]>([]);
  const [leftOut, setLeftOut] = useState<FxKind[]>([]);
  const [gpu, setGpu] = useState(true);
  const [naming, setNaming] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  // the screensaver the profile had before a scene became it: back when that is switched off
  const before = useRef<{ id: string; saver: Profile["saver"] } | null>(null);
  useEffect(() => {
    api.looksList().then((l) => setMine(Array.isArray(l) ? l : [])).catch(() => {});
    void loadTrials().then(setTrials);
    api.livingGpu().then(setGpu).catch(() => {});
    api.livingPicking();
    api.livingLeftOut().then((l) => setLeftOut(Array.isArray(l) ? l : [])).catch(() => {});
  }, []);
  if (!profile) return null;
  const fx = profile.effects;
  const theme = fx?.theme ?? null;
  const on = layersOf(fx).filter((l) => l.on !== false);
  const saverIsScene = profile.saver?.effect === SAVER_FROM_LOOK;
  if (before.current?.id !== profile.id) before.current = { id: profile.id, saver: saverIsScene ? undefined : profile.saver };
  else if (!saverIsScene) before.current.saver = profile.saver;

  const change = (next: (p: Profile) => Profile) => {
    setMessage(null);
    editProfile(profile.id, next).catch((e) => setMessage(String(e)));
  };
  const effects = (next: (fx: DeckEffects) => DeckEffects) => change((p) => ({ ...p, effects: orNone(next(p.effects ?? {})) }));
  const asSaver = (p: Profile, yes: boolean): Profile["saver"] => (yes ? { effect: SAVER_FROM_LOOK, afterMinutes: p.saver?.afterMinutes } : p.saver?.effect === SAVER_FROM_LOOK ? before.current?.saver : p.saver);

  const pick = (id: string | null) => change((p) => wearScene(p, id, before.current?.saver));
  const pickMine = (m: MyLook) => {
    change((p) => ({ ...p, effects: orNone(withLights({ ...m.effects, theme: m.base || undefined, dial: p.effects?.dial }, !p.effects?.theme || partOn(p.effects, "edge"), !p.effects?.theme || partOn(p.effects, "controls"))) }));
    if (m.skin !== undefined) wear((m.skin || undefined) as Skin | undefined);
  };

  // `yes` is read before the profile is: by then React has put the box back
  const switchLights = (part: Part, yes: boolean) => effects((f) => withLights(f, part === "edge" ? yes : partOn(f, "edge"), part === "controls" ? yes : partOn(f, "controls")));
  // the value is taken at the press: the profile is changed a moment later, when the box already shows the old one again
  const switchDial = (yes: boolean) => effects((f) => ({ ...f, dial: yes ? undefined : false }));
  const switchSaver = (yes: boolean) => change((p) => ({ ...p, saver: asSaver(p, yes) }));

  // the key style of the page shown, worn by the keys themselves
  const count = Math.max(15, ...Object.keys(profile.controls).map((id) => Number(/(?:^|\/)keys\.(\d+)/.exec(id)?.[1] ?? 0) + 1));
  const ids = Array.from({ length: count }, (_, i) => controlId("keys", i, page)).filter((id) => profile.controls[id]);
  const looks = ids.map((id) => profile.controls[id].look ?? {});
  const skin = looks.length && looks.every((l) => l.skin === looks[0].skin) ? (looks[0].skin ?? null) : null;
  const dress = (to: string[], next: (look: Look) => Look) =>
    change((p) => ({ ...p, controls: { ...p.controls, ...Object.fromEntries(to.filter((id) => p.controls[id]).map((id) => [id, { ...p.controls[id], look: next(p.controls[id].look ?? {}) }])) } }));
  const wear = (s: Skin | undefined) => ids.length && dress(ids, (look) => skinned(look, s));

  const light = on.find((l) => LIGHTS.includes(l.kind));
  const shine = (kind: FxKind | null) => effects((f) => ({ ...f, layers: sorted([...layersOf(f).filter((l) => !LIGHTS.includes(l.kind)), ...(kind ? [{ kind }] : [])]) }));

  // knobs and faders with a colour of their own keep it over the scene (owner's "2 a", 2026-10-30)
  const ownLeds = Object.entries(profile.controls).filter(([id, b]) => /^(knobs|faders)\.\d+$/.test(id) && b.look?.led);
  const colours = presetLights(theme);
  const offered = [...THEMES.filter((th) => (!PRESETS_HIDDEN.has(th.id) && canRun(th, leftOut)) || theme === th.id), ...trials];
  const seasonal = offered.filter((th) => outOfSeason(th.id));

  const tile = (id: string) => {
    const season = seasonOf(id);
    const sel = theme === id;
    return (
      <button key={id} role="radio" aria-checked={sel} data-scene={id} className={`dl-tile${sel ? " is-sel" : ""}`} onClick={() => !sel && pick(id)} title={season ? `${themeName(id)} · ${t("dl.season", { dates: seasonDates(season, getLanguage()) })}` : themeName(id)}>
        <Thumb id={presetThumb(id)} moving={sel} />
        {season && (
          <span className="dl-season-mark" aria-hidden="true">
            <Icon name={SEASON_ICON[season]} />
          </span>
        )}
        <span className="dl-name">{shortName(id)}</span>
      </button>
    );
  };
  const choice = (key: string, label: string, sel: boolean, thumb: string | null, set: () => void) => (
    <button key={key} role="radio" aria-checked={sel} className={`dl-tile dl-el${sel ? " is-on" : ""}`} onClick={() => !sel && set()}>
      {thumb ? <Thumb id={thumb} /> : <span className="dl-thumb" />}
      <span className="dl-name">{label}</span>
    </button>
  );
  const save = () => {
    const name = naming?.trim();
    if (!name) return;
    const next: MyLook[] = [{ name, icon: "star", base: theme ?? "", effects: fx ?? { layers: [] }, skin: skin ?? "" }, ...mine.filter((m) => m.name !== name)];
    setMine(next);
    setNaming(null);
    api.looksSave(next).then(() => setMessage(t("look.saved", { name })), (e) => setMessage(String(e)));
  };

  return (
    <aside className="inspector sectioned look-scenes">
      <PanelHead title={t("effects.title")} scope={<ScopeTag only={profile.name} />} />
      <section className="sec">
        <div className="ls-now">
          {theme ? <Thumb id={presetThumb(theme)} moving /> : <NoneThumb label="" />}
          <div className="grow">
            <b>{theme ? shortName(theme) : on.length ? t("look.own") : t("look.none")}</b>
            <span className="row wrap">
              <button className="link-btn" onClick={onUndo}>
                {t("look.undo")}
              </button>
              {on.length > 0 && (
                <button className="link-btn" onClick={() => setNaming(naming === null ? t("look.myName", { name: theme ? shortName(theme) : t("look.own") }) : null)}>
                  {t("look.save")}
                </button>
              )}
              {onElements && (
                <button className="link-btn" onClick={onElements}>
                  elements (dev)
                </button>
              )}
            </span>
          </div>
        </div>
        {naming !== null && (
          <form
            className="row"
            onSubmit={(e) => {
              e.preventDefault();
              save();
            }}
          >
            <input className="input grow" autoFocus maxLength={40} aria-label={t("dl.name")} value={naming} onFocus={(e) => e.target.select()} onChange={(e) => setNaming(e.target.value)} />
            <button className="tool primary" type="submit" disabled={!naming.trim()}>
              {t(mine.some((m) => m.name === naming.trim()) ? "look.replace" : "connections.save")}
            </button>
          </form>
        )}
        {!gpu && <p className="help warn">{t("effects.noGpu")}</p>}
        {message && <p className="help">{message}</p>}
        {theme && colours && (
          <>
            {(["edge", "controls"] as const).map((part) => (
              <label className="check" key={part}>
                <input type="checkbox" checked={partOn(fx, part)} onChange={(e) => switchLights(part, e.target.checked)} />
                <span className="grow">{t(part === "edge" ? "look.sceneEdge" : "look.sceneControls")}</span>
                {part === "edge" && (
                  <span className="dl-also-sw" aria-hidden="true">
                    {colours.map((c) => (
                      <i key={c} style={{ background: c }} />
                    ))}
                  </span>
                )}
              </label>
            ))}
            {partOn(fx, "controls") && ownLeds.length > 0 && (
              <p className="help">
                {t("look.ownLeds", { count: ownLeds.length })}{" "}
                <button className="link-btn" onClick={() => dress(ownLeds.map(([id]) => id), (look) => ({ ...look, led: undefined, ledEffect: undefined, ledSpeed: undefined }))}>
                  {t("look.allBackToPreset")}
                </button>
              </p>
            )}
          </>
        )}
        {on.some((l) => DIAL_SCENES.includes(baseKind(l.kind))) && (
          <label className="check">
            <input type="checkbox" checked={fx?.dial !== false} onChange={(e) => switchDial(e.target.checked)} />
            {t("look.sceneDial")}
          </label>
        )}
        {theme && (
          <label className="check">
            <input type="checkbox" checked={saverIsScene} onChange={(e) => switchSaver(e.target.checked)} />
            {t("look.sceneSaver")}
          </label>
        )}
        <details className="more-opts" id="look-keys">
          <summary>{t("look.keysMore")}</summary>
          <span className="label">{t("look.keys.style")}</span>
          <div className="dl-tiles saver-tiles" role="radiogroup" aria-label={t("look.keys.style")}>
            {choice("none", t("look.skinNone"), !skin, null, () => wear(undefined))}
            {SKINS.map((s) => choice(s, t(`skin.${s}` as Key), skin === s, `S-${s}`, () => wear(s)))}
          </div>
          <span className="label">{t("look.keys.light")}</span>
          <div className="dl-tiles saver-tiles" role="radiogroup" aria-label={t("look.keys.light")}>
            {choice("none", t("look.lightNone"), !light, null, () => shine(null))}
            {LIGHTS.map((k) => choice(k, fxName(k), light?.kind === k, `L-${k}`, () => shine(k)))}
          </div>
          {light && <FxOptions layer={light} onChange={(l) => effects((f) => ({ ...f, layers: layersOf(f).map((x) => (x.kind === l.kind ? l : x)) }))} />}
          <p className="help">{t("look.keys.help")}</p>
        </details>
      </section>
      <section className="sec">
        {mine.length > 0 && (
          <>
            <h3 className="sec-title">{t("look.mine")}</h3>
            <div className="dl-tiles saver-tiles">
              {mine.map((m) => (
                <button key={m.name} className="dl-tile" onClick={() => pickMine(m)}>
                  <Thumb id={presetThumb(m.base)} />
                  <span className="dl-name">{m.name}</span>
                </button>
              ))}
            </div>
          </>
        )}
        <h3 className="sec-title">{t("look.scenes")}</h3>
        <div className="dl-tiles saver-tiles" role="radiogroup" aria-label={t("look.scenes")}>
          <button role="radio" aria-checked={!theme && !on.length} className={`dl-tile dl-none${!theme && !on.length ? " is-sel" : ""}`} onClick={() => on.length > 0 && pick(null)}>
            <NoneThumb label="" />
            <span className="dl-name">{t("look.none")}</span>
          </button>
          {inSeasonFirst(offered.filter((th) => !outOfSeason(th.id))).map((th) => tile(th.id))}
        </div>
        {/* a seasonal scene out of its season: folded, still there to pick (owner, 2026-11-27) */}
        {seasonal.length > 0 && (
          <details className="dl-season" open={!!theme && outOfSeason(theme)}>
            <summary className="dl-sub">{t("dl.outOfSeason", { n: seasonal.length })}</summary>
            <div className="dl-tiles saver-tiles">{seasonal.map((th) => tile(th.id))}</div>
          </details>
        )}
        <p className="help">
          {t("look.discord")}{" "}
          <button type="button" className="link-btn" onClick={() => api.openLink(DISCORD).catch(() => {})}>
            {t("look.discordLink")}
          </button>
        </p>
      </section>
    </aside>
  );
}

/** Under the deck in Look: the icons hidden for a look at the scene alone, and how fast the deck really draws. */
export function SceneTools({ effects }: { effects?: DeckEffects }) {
  useLanguage();
  const [bare, setBare] = useState(false);
  const [fps, setFps] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => api.deckRate().then((r) => setFps(r?.fps ?? 0), () => {}), 1000);
    return () => window.clearInterval(timer);
  }, []);
  useEffect(() => {
    if (!bare) return;
    // the engine lets a try go after 30 s, so it is renewed
    const send = () => void api.effectsTry(effects ?? { layers: [] }, true).catch(() => {});
    send();
    const timer = window.setInterval(send, 10000);
    return () => (window.clearInterval(timer), void api.effectsTry(null).catch(() => {}));
  }, [bare, JSON.stringify(effects)]);
  return (
    <div className="scene-tools">
      <button className="chip" aria-pressed={bare} onClick={() => setBare((b) => !b)}>
        <Icon name={bare ? "eye-off" : "eye"} />
        {t(bare ? "look.icons.off" : "look.icons.on")}
      </button>
      <span className="help">{t("look.tryPress")}</span>
      {fps > 0 && <span className="help mono">{t("look.fps", { fps: Math.min(24, Math.round(fps)) })}</span>}
    </div>
  );
}
