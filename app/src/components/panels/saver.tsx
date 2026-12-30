import { useEffect, useRef, useState } from "react";
import { api, canRun, editScreens, type EngineView, type FxKind, knownScreens, layersOf, outOfSeason, PRESETS_HIDDEN, presetThumb, type Profile, SAVER_FROM_LOOK, saverOf, saverPicture, saverPreset, type Screens, THEMES, themeTitle } from "../../engine";
import { HubPart } from "../HubPart";
import { Icon } from "../Icon";
import { type Key, localizeError, t, useLanguage } from "../../i18n";
import { PanelHead } from "./parts";
import { pickImage } from "../Inspector";
import { Thumb } from "../Thumb";

/** The screensaver's panel (owner, 2026-10-26: a panel of its own to set a profile's screensaver,
 * with its delay; his "1a": one shared saver and delay, a profile may have its own),
 * in the inspector's place. */
/** Presets that make no screensaver: the spectrum follows what plays, and nothing plays while you are away. */
const SAVER_NOT_PRESETS = ["music-spectrum", "music-spectrum-up"];
/** What the deck shows while nobody is at it: the scene of the profile, another one, the user's picture, nothing. */
const WAYS = ["same", "other", "picture", "none"] as const;
type Way = (typeof WAYS)[number];

/** The user's own screensaver picture on its tile; a plus until one is picked. */
function SaverPictureThumb({ name }: { name: string | null }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setSrc(null);
    if (name) api.imageThumb(name).then((s) => live && setSrc(s), () => {});
    return () => {
      live = false;
    };
  }, [name]);
  return <span className="dl-thumb saver-own">{src ? <img src={src} alt="" /> : <Icon name={name ? "image" : "plus"} />}</span>;
}

export function SaverPanel({ view }: { view: EngineView }) {
  useLanguage();
  const profile = view.profile;
  const [draft, setDraft] = useState<Profile | null>(profile);
  const [shared, setShared] = useState<Screens | null>(knownScreens);
  const [message, setMessage] = useState<string | null>(null);
  const [choosing, setChoosing] = useState(false);
  const lastPicture = useRef<string | null>(null);
  useEffect(() => setDraft(profile), [profile]);
  useEffect(() => {
    api.screens().then(setShared, (e) => setMessage(String(e)));
  }, []);
  const [leftOut, setLeftOut] = useState<FxKind[]>([]);
  useEffect(() => {
    api.livingPicking();
    api.livingLeftOut().then((l) => setLeftOut(Array.isArray(l) ? l : [])).catch(() => {});
  }, []);
  if (!profile || !draft) return null;
  // the panel's place stays taken while the settings are read, so the deck does not jump
  if (!shared) return <aside className="inspector sectioned living-panel"><PanelHead title={t("saver.title")} /></aside>;
  const now = saverOf(draft, shared);
  const commitProfile = (next: Profile) => {
    setDraft(next);
    api.saveProfile(next).catch((e) => setMessage(String(e)));
  };
  // only what changed: the deck's brightness may have been turned on the deck since the panel opened
  const commitShared = (change: Partial<Screens>) => {
    setShared((s) => s && { ...s, ...change });
    editScreens((s) => ({ ...s, ...change })).catch((e) => setMessage(String(e)));
  };
  // a preset's layers go with it: the engine does not know the presets
  const layersFor = (effect: string) => {
    const id = saverPreset(effect);
    return id ? THEMES.find((th) => th.id === id)?.layers : undefined;
  };
  const nowLayers = now.own ? draft.saver?.layers : shared.saverLayers;
  // a pick goes to the profile's own screensaver, or to the one all profiles share
  const pick = (effect: string, afterMinutes = now.afterMinutes) => {
    const layers = (effect === now.effect && nowLayers) || layersFor(effect);
    if (now.own) commitProfile({ ...draft, saver: { effect, afterMinutes, layers } });
    else commitShared({ saver: effect, saverAfterMinutes: afterMinutes, saverLayers: layers });
  };
  const own = (on: boolean) => (setChoosing(false), commitProfile({ ...draft, saver: on ? { effect: now.effect, afterMinutes: now.afterMinutes, layers: nowLayers } : undefined }));
  const saverPresets = THEMES.filter((th) => !PRESETS_HIDDEN.has(th.id) && canRun(th, leftOut) && !SAVER_NOT_PRESETS.includes(th.id) && layersOf({ layers: th.layers }).length);
  const seasonal = saverPresets.filter((th) => outOfSeason(th.id)).map((th) => `preset:${th.id}`);
  // the user's own picture: the tile asks for a file; picked already, a click shows it and a button changes it
  const picture = saverPicture(now.effect);
  const ownPicture = () =>
    pickImage().then((image) => {
      if (!image) return;
      pick(`picture:${image}`);
      return api.saverTry(`picture:${image}`);
    }).catch((e) => setMessage(localizeError(String(e))));
  if (picture) lastPicture.current = picture;
  const lookTheme = draft.effects?.theme ?? null;
  const hasLook = layersOf(draft.effects).some((l) => l.on !== false);
  // what the deck shows meanwhile; "another scene" is open from the press, the setting changes with the scene picked
  const saved: Way = !now.effect ? "none" : now.effect === SAVER_FROM_LOOK ? "same" : picture ? "picture" : "other";
  const way = choosing ? "other" : saved;
  const show = (effect: string) => api.saverTry(effect, layersFor(effect)).catch((e) => setMessage(String(e)));
  const choose = (to: Way) => {
    setMessage(null);
    setChoosing(to === "other" && saved !== "other");
    if (to === "other" || to === saved) return;
    if (to === "none") pick("");
    else if (to === "same") {
      pick(SAVER_FROM_LOOK);
      if (hasLook) void show(SAVER_FROM_LOOK);
    } else if (lastPicture.current) {
      pick(`picture:${lastPicture.current}`);
      void show(`picture:${lastPicture.current}`);
    } else void ownPicture();
  };
  // a moving thumbnail as the deck shows it, as the presets have (owner, 2026-10-30)
  const tile = (id: string) => (
    <button
      key={id}
      role="radio"
      aria-checked={now.effect === id}
      className={`dl-tile${now.effect === id ? " is-sel" : ""}`}
      onClick={() => {
        setChoosing(false);
        pick(id);
        // a click shows it at once, on the deck and in the window (owner, 2026-10-27)
        void show(id);
      }}
    >
      <Thumb id={presetThumb(saverPreset(id) ?? id)} moving={now.effect === id} />
      <span className="dl-row">
        <span className="dl-name">{themeTitle(saverPreset(id) ?? id)}</span>
      </span>
    </button>
  );
  return (
    <aside className="inspector sectioned living-panel">
      <PanelHead title={t("saver.title")} />
      {/* a profile's own screensaver is the profile's, whatever its hub has */}
      {!now.own && <HubPart part="saver" />}
      <section className="sec">
        <div className="field">
          <span className="label">{t("scope.title")}</span>
          <div className="seg full scope-pick" role="radiogroup" aria-label={t("scope.title")}>
            <button role="radio" aria-checked={!now.own} className={`tab${!now.own ? " is-active" : ""}`} onClick={() => own(false)}>
              {t("scope.all")}
            </button>
            <button role="radio" aria-checked={now.own} className={`tab${now.own ? " is-active" : ""}`} onClick={() => own(true)}>
              {t("scope.only", { name: draft.name })}
            </button>
          </div>
          <p className="help">{now.own ? t("saver.ownHelp") : t("saver.sharedHelp")}</p>
        </div>
        {/* one question; the scenes are picked in Living deck, their list opens here only for another one (owner's "Ok, buduj tak", 2026-12-23) */}
        <div className="field">
          <span className="label">{t("saver.away")}</span>
          <div className="saver-ways" role="radiogroup" aria-label={t("saver.away")}>
            {WAYS.map((w) => (
              <button key={w} role="radio" data-way={w} aria-checked={way === w} title={w === "picture" ? t("saver.pictureHelp") : undefined} onClick={() => choose(w)}>
                {t(`saver.way.${w}` as Key)}
              </button>
            ))}
          </div>
          {way === "same" && hasLook && lookTheme && (
            <div className="saver-now">
              <Thumb id={presetThumb(lookTheme)} moving />
              <span className="dl-name">{themeTitle(lookTheme)}</span>
            </div>
          )}
          {way === "same" && !hasLook && <p className="help">{t("saver.sameNone", { place: t("effects.title") })}</p>}
          {way === "picture" && picture && (
            <>
              <div className="saver-now">
                <SaverPictureThumb name={picture} />
              </div>
              <button className="tool align-start" onClick={() => void ownPicture()}>
                <Icon name="image" />
                {t("look.changePicture")}
              </button>
            </>
          )}
          {way === "other" && (
            <>
              <div className="dl-tiles saver-tiles" role="radiogroup" aria-label={t("saver.way.other")}>
                {saverPresets.filter((th) => !outOfSeason(th.id)).map((th) => tile(`preset:${th.id}`))}
              </div>
              {/* seasonal scenes out of their season, folded, still there to pick (owner, 2026-11-27) */}
              {seasonal.length > 0 && (
                <details className="dl-season fx-group" open={seasonal.includes(now.effect)}>
                  <summary className="dl-sub">{t("dl.outOfSeason", { n: seasonal.length })}</summary>
                  <div className="dl-tiles saver-tiles" role="radiogroup" aria-label={t("dl.outOfSeason", { n: seasonal.length })}>
                    {seasonal.map((id) => tile(id))}
                  </div>
                </details>
              )}
            </>
          )}
        </div>
        {now.effect && (
          <>
            <div className="field">
              <label htmlFor="saver-after" className="label">
                {t("screens.saverAfter")}
              </label>
              <select id="saver-after" className="input" value={now.afterMinutes} onChange={(e) => pick(now.effect, Number(e.target.value))}>
                {[1, 2, 5, 10, 15, 30, 60].map((m) => (
                  <option key={m} value={m}>
                    {t("screens.minutes", { count: m })}
                  </option>
                ))}
              </select>
            </div>
            <button className="tool align-start" disabled={saved === "same" && !hasLook} onClick={() => api.saverTry(now.effect, nowLayers ?? layersFor(now.effect)).catch((e) => setMessage(String(e)))}>
              <Icon name="play" />
              {t("saver.try")}
            </button>
            <p className="help">{t("saver.tryHelp")}</p>
          </>
        )}
      </section>
      <section className="sec">
        <h3 className="sec-title">{t("saver.allProfiles")}</h3>
        <div className="field">
          <label htmlFor="saver-dial" className="label">
            {t("saver.dial")}
          </label>
          <select id="saver-dial" className="input" value={shared.saverDial ?? "clock"} onChange={(e) => commitShared({ saverDial: e.target.value as Screens["saverDial"] })}>
            {(["clock", "same", "off"] as const).map((d) => (
              <option key={d} value={d}>
                {t(`saver.dial.${d}` as Key)}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor="saver-lights" className="label">
            {t("saver.lights")}
          </label>
          <select id="saver-lights" className="input" value={shared.saverLights ?? "scene"} onChange={(e) => commitShared({ saverLights: e.target.value as Screens["saverLights"] })}>
            {(["scene", "same", "off"] as const).map((d) => (
              <option key={d} value={d}>
                {t(`saver.lights.${d}` as Key)}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor="saver-blank" className="label">
            {t("screens.after")}
          </label>
          <select id="saver-blank" className="input" value={shared.blankAfterMinutes} onChange={(e) => commitShared({ blankAfterMinutes: Number(e.target.value) })}>
            {[0, 5, 10, 15, 30, 60].map((m) => (
              <option key={m} value={m}>
                {m === 0 ? t("screens.never") : t("screens.minutes", { count: m })}
              </option>
            ))}
          </select>
        </div>
        <p className="help">{t("saver.help")}</p>
        {message && <p className="help warn">{message}</p>}
      </section>
    </aside>
  );
}
