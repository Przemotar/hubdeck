import { api, type DialStyle, editScreens, type IconMaterial, type Screens, setPreviewSalt } from "../../engine";
import { useEffect, useState } from "react";
import { getLanguage, t, useLanguage } from "../../i18n";
import { askInWindow, open } from "../../confirm";
import { HubsAll } from "../HubPart";
import { Icon } from "../Icon";

/** What HubDeck's own icons are made of (owner, 2026-12-21: enamel, with a choice in the app),
 * each choice shown in itself. */
function IconMaterials({ value, pick }: { value: IconMaterial; pick: (m: IconMaterial) => void }) {
  const [made, setMade] = useState<[IconMaterial, string[]][]>([]);
  useEffect(() => {
    api.iconMaterials().then(setMade, () => {});
  }, []);
  return (
    <div className="field" id="icon-material">
      <span className="label" id="icon-material-label">
        {t("screens.iconMaterial")}
      </span>
      <div className="mat-list" role="radiogroup" aria-labelledby="icon-material-label">
        {made.map(([m, icons]) => (
          <button key={m} type="button" role="radio" aria-checked={value === m} className={value === m ? "mat is-on" : "mat"} onClick={() => pick(m)}>
            <span className="mat-icons">
              {icons.map((src, i) => (
                <img key={i} src={src} alt="" />
              ))}
            </span>
            {t(`screens.iconMaterial.${m}`)}
          </button>
        ))}
      </div>
      <p className="help">{t("screens.iconMaterialHelp")}</p>
    </div>
  );
}

/** The dial while something is turned or chosen (owner, 2026-12-23: steel, the plain one to choose), each choice shown in itself. */
function DialStyles({ value, pick }: { value: DialStyle; pick: (f: DialStyle) => void }) {
  const [made, setMade] = useState<[DialStyle, string][]>([]);
  useEffect(() => {
    api.dialStyles().then(setMade, () => {});
  }, []);
  return (
    <div className="field" id="dial-face">
      <span className="label" id="dial-face-label">
        {t("screens.dialFace")}
      </span>
      <div className="mat-list" role="radiogroup" aria-labelledby="dial-face-label">
        {made.map(([f, src]) => (
          <button key={f} type="button" role="radio" aria-checked={value === f} className={value === f ? "mat is-on" : "mat"} onClick={() => pick(f)}>
            <img className="dial-face" src={src} alt="" />
            {t(`screens.dialFace.${f}`)}
          </button>
        ))}
      </div>
      <p className="help">{t("screens.dialFaceHelp")}</p>
    </div>
  );
}

/** Brightness of the key panel and the dial, and when they turn off. */
export function ScreensSettings() {
  useLanguage();
  const [s, setS] = useState<Screens | null>(null);
  useEffect(() => {
    api.screens().then(setS, () => {});
  }, []);
  if (!s) return null;
  const save = (change: Partial<Screens>) => {
    const next = { ...s, ...change };
    setS(next);
    setPreviewSalt(`${next.appIcons ?? ""}|${next.deckFont ?? ""}|${next.iconMaterial ?? ""}`);
    editScreens((now) => ({ ...now, ...change })).catch(() => {});
  };
  return (
    <section className="sec">
      <h3 className="sec-title">{t("settings.screens")}</h3>
      <div className="field">
        <div className="row between">
          <label htmlFor="screen-brightness" className="label">
            {t("settings.brightness")}
          </label>
          <span className="mono value">{s.brightness}%</span>
        </div>
        <input id="screen-brightness" className="range" type="range" min={5} max={100} step={5} value={s.brightness} style={{ "--fill": `${((s.brightness - 5) / 95) * 100}%` } as React.CSSProperties} onChange={(e) => save({ brightness: Number(e.target.value) })} />
      </div>
      <label className="check">
        <input type="checkbox" checked={s.blankWhenLocked} onChange={(e) => save({ blankWhenLocked: e.target.checked })} />
        {t("screens.locked")}
      </label>
      <div className="field">
        <label htmlFor="blank-after" className="label">
          {t("screens.after")}
        </label>
        <select id="blank-after" className="input" value={s.blankAfterMinutes} onChange={(e) => save({ blankAfterMinutes: Number(e.target.value) })}>
          {[0, 5, 10, 15, 30, 60].map((m) => (
            <option key={m} value={m}>
              {m === 0 ? t("screens.never") : t("screens.minutes", { count: m })}
            </option>
          ))}
        </select>
      </div>
      <p className="help">{t("screens.help")}</p>
      <HubsAll />
    </section>
  );
}

/** The font of the text on the keys and the dial, any font on this computer (Discussions #3, owner's
 * pick 2a, 2026-10-18: a section of its own, as Stream Deck's Style tab), with a few labels in it. */
export function DeckTextSettings() {
  useLanguage();
  const [s, setS] = useState<Screens | null>(null);
  const [fonts, setFonts] = useState<string[]>([]);
  useEffect(() => {
    api.screens().then(setS, () => {});
    api.deckFonts().then(setFonts, () => {});
  }, []);
  if (!s) return null;
  const save = (change: Partial<Screens>) => {
    const next = { ...s, ...change };
    setS(next);
    setPreviewSalt(`${next.appIcons ?? ""}|${next.deckFont ?? ""}|${next.iconMaterial ?? ""}`);
    editScreens((now) => ({ ...now, ...change })).catch(() => {});
  };
  const family = s.deckFont ? `"${s.deckFont}", "Outfit", sans-serif` : `"Outfit", "IBM Plex Sans", sans-serif`;
  return (
    <section className="sec">
      <IconMaterials value={s.iconMaterial ?? "enamel"} pick={(iconMaterial) => save({ iconMaterial })} />
      <DialStyles value={s.dialFace ?? "plain"} pick={(dialFace) => save({ dialFace })} />
      <div className="field">
        <label htmlFor="app-icons" className="label">
          {t("screens.appIcons")}
        </label>
        <select id="app-icons" className="input" value={s.appIcons ?? "icon"} onChange={(e) => save({ appIcons: e.target.value as Screens["appIcons"] })}>
          <option value="icon">{t("screens.appIconsIcon")}</option>
          <option value="fill">{t("screens.appIconsFill")}</option>
          <option value="fillLabel">{t("screens.appIconsFillLabel")}</option>
        </select>
        <p className="help">{t("screens.appIconsHelp")}</p>
      </div>
      <div className="field">
        <label htmlFor="deck-font" className="label">
          {t("screens.font")}
        </label>
        <select id="deck-font" className="input" value={s.deckFont ?? ""} onChange={(e) => save({ deckFont: e.target.value })}>
          <option value="">{t("screens.fontOwn")}</option>
          {fonts
            .filter((f) => f !== "Outfit")
            .map((f) => (
              <option key={f} value={f} style={{ fontFamily: `"${f}"` }}>
                {f}
              </option>
            ))}
        </select>
        <p className="help">{t("screens.fontHelp")}</p>
      </div>
      {/* how labels read in it, Japanese too */}
      <div className="font-sample" aria-label={t("screens.fontSample")} style={{ fontFamily: family }}>
        <b>Next track 42</b>
        <span>Żółw · ミュート · 配信開始</span>
      </div>
      <div className="field">
        <label htmlFor="deck-date" className="label">
          {t("screens.date")}
        </label>
        <select id="deck-date" className="input" value={s.dateOrder ?? ""} onChange={(e) => save({ dateOrder: e.target.value as Screens["dateOrder"] })}>
          <option value="">{t("screens.asComputer")}</option>
          <option value="dmy">{t("screens.dateDmy")}</option>
          <option value="mdy">{t("screens.dateMdy")}</option>
        </select>
      </div>
      <div className="field">
        <label htmlFor="deck-hours" className="label">
          {t("screens.hours")}
        </label>
        <select id="deck-hours" className="input" value={s.clockHours ?? ""} onChange={(e) => save({ clockHours: e.target.value as Screens["clockHours"] })}>
          <option value="">{t("screens.asComputer")}</option>
          <option value="24">{t("screens.hours24")}</option>
          <option value="12">{t("screens.hours12")}</option>
        </select>
        <p className="help">{t("screens.whenHelp")}</p>
        <HubsAll />
      </div>
    </section>
  );
}

/** Where the profiles are kept: the app's own folder, or a shared one (OneDrive, Dropbox...). */
export function ProfilesFolder() {
  useLanguage();
  const [dir, setDir] = useState<[string, boolean] | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const load = () => api.profilesDir().then(setDir, () => {});
  useEffect(() => {
    load();
  }, []);
  if (!dir) return null;
  const change = (next: string | null) =>
    api.setProfilesDir(next).then(
      () => (setMessage(t("folder.changed")), load()),
      (e) => setMessage(String(e)),
    );
  return (
    <section id="set-folder" className="sec">
      <h3 className="sec-title">{t("folder.title")}</h3>
      <div className="pathbox" title={dir[0]}>
        <Icon name="folder" />
        <span className="mono">{dir[0]}</span>
      </div>
      <div className="row wrap">
        <button
          className="tool"
          onClick={async () => {
            const picked = await open({ directory: true, multiple: false });
            if (typeof picked === "string") change(picked);
          }}
        >
          <Icon name="folder-open" />
          {t("folder.choose")}
        </button>
        {dir[1] && (
          <button className="tool ghost" onClick={() => change(null)}>
            {t("folder.default")}
          </button>
        )}
      </div>
      <p className="help">{message ?? t("folder.help")}</p>
    </section>
  );
}

/** A backup's time as one says it: "11 October, 09:12". */
function friendly(when: string): string {
  const d = new Date(when.replace(" ", "T"));
  if (Number.isNaN(d.getTime())) return when;
  const year = d.getFullYear() === new Date().getFullYear() ? {} : ({ year: "numeric" } as const);
  return d.toLocaleString(getLanguage() === "en" ? "en-GB" : getLanguage(), { day: "numeric", month: "long", ...year, hour: "2-digit", minute: "2-digit" });
}

/** Copies of all profiles and settings: made daily and before risky changes; restore any. */
export function Backups() {
  useLanguage();
  const [list, setList] = useState<{ id: string; when: string; reason: string; profiles: number }[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const [all, setAll] = useState(false);
  const load = () => api.backups().then(setList, () => {});
  useEffect(() => {
    load();
  }, []);
  const reasons: Record<string, string> = { daily: t("backups.daily"), "before import": t("backups.beforeImport"), "before delete": t("backups.beforeDelete"), "before restore": t("backups.beforeRestore"), "before a second hub's profiles": t("backups.beforeHub"), "by hand": t("backups.byHand") };
  return (
    <section id="set-backups" className="sec">
      <div className="sec-head">
        <h3 className="sec-title">{t("settings.backups")}</h3>
        <button className="tool ghost small" onClick={() => api.backupNow().then(() => (setMessage(t("backups.made")), load()), (e) => setMessage(String(e)))}>
          <Icon name="archive" />
          {t("backups.now")}
        </button>
      </div>
      <p className="help">{t("backups.help")}</p>
      {list.length > 0 && (
        <ul className="rows">
          {(all ? list : list.slice(0, 5)).map((b) => (
            <li key={b.id} className="row-item">
              <span className="row-ic">
                <Icon name="archive" />
              </span>
              <span className="grow row-text">
                <span title={b.when}>{friendly(b.when)}</span>
                <small>
                  {reasons[b.reason] ?? b.reason} · {t("backups.profiles", { count: b.profiles })}
                </small>
              </span>
              <button
                className="tool small"
                onClick={async () => {
                  if (await askInWindow({ title: t("backups.confirm", { when: b.when }), ok: t("confirm.putBack") }))
                    api.restoreBackup(b.id).then(
                      () => (setMessage(t("backups.restored")), load()),
                      (e) => setMessage(String(e)),
                    );
                }}
              >
                {t("backups.restore")}
              </button>
            </li>
          ))}
        </ul>
      )}
      {list.length > 5 && (
        <button className="tool ghost small align-start" onClick={() => setAll((a) => !a)}>
          {all ? t("backups.fewer") : t("backups.all", { count: list.length })}
        </button>
      )}
      {message && <p className="help">{message}</p>}
    </section>
  );
}
