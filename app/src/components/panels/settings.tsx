import { type LiveState } from "../../deck";
import { api, type EngineView, type LightSettings } from "../../engine";
import { SETTINGS_SECTIONS, type SettingsSection } from "./profile";
import { BUILT_IN_LANGUAGES, type Key, languageTemplate, localizeError, t, useLanguage } from "../../i18n";
import { Icon } from "../Icon";
import { Backups, ProfilesFolder } from "./screens";
import { DiagnosticsSettings } from "../Diagnostics";
import { InsightsSettings } from "../Insights";
import { useEffect, useState } from "react";
import { askInWindow } from "../../confirm";
import { MusicTuning } from "./effects";
import { setTheme, type Theme, useTheme } from "../../theme";
import { osName, type UpdateInfo, updates, useAppVersion } from "../../update";
import { openLetter } from "../Letter";
import { share } from "../../share";
import { Logo } from "./profiles";

/** Settings as a page of its own over the whole window (owner, 2026-10-13: a panel in the right
 *  column covered the key editor): sections on the left, one section's content on the right. */
export function SettingsPanel({ live, view, section, onSection, onCalibrate, onTour, onBuild }: { live: LiveState; view: EngineView; section: SettingsSection; onSection: (s: SettingsSection) => void; onCalibrate: () => void; onTour?: () => void; onBuild?: () => void }) {
  useLanguage();
  return (
    <div className="settings-page">
      <header className="settings-head">
        <h2>{t("settings.title")}</h2>
      </header>
      <div className="settings-body">
        <nav className="settings-nav" aria-label={t("settings.title")}>
          {SETTINGS_SECTIONS.map((x) => (
            <button key={x.id} className={`settings-nav-item${x.id === section ? " is-active" : ""}`} aria-current={x.id === section ? "page" : undefined} onClick={() => onSection(x.id)}>
              <Icon name={x.icon} />
              {t(x.label)}
            </button>
          ))}
        </nav>
        <div className="settings-content sectioned" key={section}>
          {section === "general" && (
            <>
              <LanguageSettings />
              <Appearance />
              <SwitchingSettings view={view} />
              <StartupSettings />
              <ProfilesFolder />
            </>
          )}
          {section === "backups" && <Backups />}
          {section === "updates" && <UpdatesSettings />}
          {section === "diagnostics" && (
            <>
              <DiagnosticsSettings live={live} />
              {live.deck.modules.some((m) => m.kind === "keys") && (
                <section className="sec" id="set-calibrate">
                  <h3 className="sec-title">{t("topbar.calibrate")}</h3>
                  <p className="help">{t("settings.calibrateHelp")}</p>
                  <button className="tool align-start" onClick={onCalibrate}>
                    <Icon name="crosshair" />
                    {t("topbar.calibrate")}
                  </button>
                </section>
              )}
            </>
          )}
          {section === "help" && (
            <>
              {(onTour || onBuild) && (
                <section id="set-start" className="sec">
                  <h3 className="sec-title">{t("help.startTitle")}</h3>
                  <p className="help">{t("help.startHelp")}</p>
                  <div className="btn-grid">
                    {onTour && (
                      <button className="tool" onClick={onTour}>
                        <Icon name="play" />
                        {t("assistant.showMe")}
                      </button>
                    )}
                    {onBuild && (
                      <button className="tool" onClick={onBuild}>
                        <Icon name="layers" />
                        {t("assistant.buildYourself")}
                      </button>
                    )}
                  </div>
                </section>
              )}
              <HelpFeedback />
              <InsightsSettings />
              <About />
            </>
          )}
        </div>
      </div>
    </div>
  );
}

/** Starting with the system: the same switch as the tray's (issue #10: only the tray had it). */
function StartupSettings() {
  useLanguage();
  const [on, setOn] = useState<boolean | null>(null);
  const [error, setError] = useState("");
  const [noDock, setNoDock] = useState(false);
  useEffect(() => {
    api.autostart().then(setOn, () => {});
    api.dockHidden().then(setNoDock, () => {});
  }, []);
  if (on === null) return null;
  const mac = navigator.userAgent.includes("Mac");
  return (
    <section id="set-startup" className="sec">
      <h3 className="sec-title">{t("startup.title")}</h3>
      <label className="check">
        <input
          type="checkbox"
          checked={on}
          onChange={(e) => {
            setError("");
            api.autostartSet(e.target.checked).then(setOn, (err) => setError(String(err)));
          }}
        />
        {t(mac ? "startup.mac" : "startup.windows")}
      </label>
      <p className="help">{error || t("startup.help")}</p>
      {mac && (
        <>
          <label className="check">
            <input type="checkbox" checked={noDock} onChange={(e) => (setNoDock(e.target.checked), api.dockHide(e.target.checked).catch((err) => setError(String(err))))} />
            {t("startup.noDock")}
          </label>
          <p className="help">{t("startup.noDockHelp")}</p>
        </>
      )}
    </section>
  );
}

/** How the deck switches profiles, for every profile. */
function SwitchingSettings({ view }: { view: EngineView }) {
  useLanguage();
  const state = view.state;
  if (!state) return null;
  return (
    <section id="set-switching" className="sec">
      <h3 className="sec-title">{t("settings.profiles")}</h3>
      <label className="check">
        <input type="checkbox" checked={state.autoSwitch} onChange={(e) => api.settings({ autoSwitch: e.target.checked })} />
        {t("switching.main")}
      </label>
      {/* one switch on top, the rest folded (owner's pick 10a) */}
      <details className="more-opts">
        <summary>{t("switching.more")}</summary>
        <label className="check">
          <input type="checkbox" checked={state.autoProfiles ?? true} onChange={(e) => api.autoSet(e.target.checked)} />
          {t("auto.setting")}
        </label>
        <label className="check" title={t("call.settingHelp")}>
          <input type="checkbox" checked={state.callSwitch ?? true} onChange={(e) => api.callSwitchSet(e.target.checked)} />
          {t("call.setting")}
        </label>
        <p className="help">{t("profile.homeHelp")}</p>
      </details>
      <p className="help">{t("switching.example")}</p>
    </section>
  );
}

/** System, dark or light. */
export function LightsSettings() {
  useLanguage();
  const [l, setL] = useState<LightSettings | null>(null);
  useEffect(() => {
    api.lights().then(setL, () => {});
  }, []);
  if (!l) return null;
  const save = (next: LightSettings) => {
    setL(next);
    api.setLights(next).catch(() => {});
  };
  const reactions: [keyof LightSettings["react"] & ("mic" | "live" | "agents" | "timer" | "call"), Key][] = [
    ["call", "lights.reactCall"],
    ["mic", "lights.reactMic"],
    ["live", "lights.reactLive"],
    ["agents", "lights.reactAgents"],
    ["timer", "lights.reactTimer"],
  ];
  return (
    <section className="sec">
      <h3 className="sec-title">{t("lights.title")}</h3>
      <div id="lights-style" className="li-styles" role="radiogroup" aria-label={t("lights.style")}>
        {(
          [
            ["rainbow", "lights.styleRainbow"],
            ["color", "lights.styleColor"],
            ["profile", "lights.styleProfile"],
            ["music", "lights.styleMusic"],
            ["off", "lights.styleOff"],
          ] as const
        ).map(([style, name]) => (
          <button key={style} type="button" role="radio" data-style={style} aria-checked={l.style === style} className={`li-style${l.style === style ? " is-active" : ""}`} onClick={() => save({ ...l, style })}>
            <span className={`li-edge is-${style}`} style={{ "--one": l.color } as React.CSSProperties} />
            {t(name)}
          </button>
        ))}
      </div>
      {l.style === "color" && (
        <div className="row between">
          <span className="label">{t("look.color")}</span>
          <label className="color">
            <input type="color" value={l.color} aria-label={t("look.color")} onChange={(e) => setL({ ...l, color: e.target.value })} onBlur={() => save(l)} />
          </label>
        </div>
      )}
      {l.style === "music" && <MusicTuning l={l} setL={setL} save={save} />}
      <div className="field">
        <div className="row between">
          <label htmlFor="lights-brightness" className="label">
            {t("lights.brightness")}
          </label>
          <span className="mono value">{l.brightness}%</span>
        </div>
        <input
          id="lights-brightness"
          className="range"
          type="range"
          min={0}
          max={100}
          step={5}
          value={l.brightness}
          style={{ "--fill": `${l.brightness}%` } as React.CSSProperties}
          onChange={(e) => setL({ ...l, brightness: Number(e.target.value) })}
          onPointerUp={() => save(l)}
          onKeyUp={() => save(l)}
        />
      </div>
      <details className="more-opts" id="lights-react">
        <summary>{t("lights.reactTo")}</summary>
      {reactions.map(([key, label]) => (
        <div className="row between" key={key}>
          <label className="check">
            <input type="checkbox" checked={l.react[key].on} onChange={(e) => save({ ...l, react: { ...l.react, [key]: { ...l.react[key], on: e.target.checked } } })} />
            {t(label)}
          </label>
          <label className="color">
            <input
              type="color"
              value={l.react[key].color}
              aria-label={t("look.color")}
              onChange={(e) => setL({ ...l, react: { ...l.react, [key]: { ...l.react[key], color: e.target.value } } })}
              onBlur={() => save(l)}
            />
          </label>
        </div>
      ))}
      <label className="check">
        <input type="checkbox" checked={l.react.levels} onChange={(e) => save({ ...l, react: { ...l.react, levels: e.target.checked } })} />
        {t("lights.reactLevels")}
      </label>
      </details>
      {l.style === "rainbow" && (
        <details className="more-opts">
          <summary>{t("inspector.moreOptions")}</summary>
        <label className="check" title={t("lights.hubRainbowHelp")}>
          <input type="checkbox" checked={l.hubRainbow ?? true} onChange={(e) => save({ ...l, hubRainbow: e.target.checked })} />
          {t("lights.hubRainbow")}
        </label>
        </details>
      )}
      <p className="help">{t("lights.help")}</p>
    </section>
  );
}

/** English, Polish, or a language file of the user's own (`languages/` in the data folder), and
 * the way to make one: every English text in `template.json` (Discussions #3, 2026-10-18). */
function LanguageSettings() {
  const { lang, setLanguage } = useLanguage();
  const [files, setFiles] = useState<{ code: string; name: string }[]>([]);
  const [message, setMessage] = useState("");
  const refresh = () => api.languages().then(setFiles, () => {});
  useEffect(() => {
    refresh();
    // a file added while the window is open shows when it comes back to the front
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, []);
  const pick = (code: string) => {
    setMessage("");
    if (code === "en" || code === "pl") return setLanguage(code);
    const builtIn = BUILT_IN_LANGUAGES[code];
    (builtIn ? builtIn.load() : api.languageFile(code)).then(
      (file) => setLanguage(code, file),
      (e) => setMessage(localizeError(String(e))),
    );
  };
  const makeTemplate = async () => {
    setMessage("");
    try {
      const [catalog, presets, games] = await Promise.all([api.catalog(), api.presets(), api.games().catch(() => [])]);
      const path = await api.languageTemplate(languageTemplate(catalog.actions, presets, games));
      setMessage(t("language.templateMade", { path }));
    } catch (e) {
      setMessage(localizeError(String(e)));
    }
  };
  return (
    <section id="set-language" className="sec">
      <h3 className="sec-title">{t("topbar.language")}</h3>
      <select id="language" aria-label={t("topbar.language")} className="input" value={lang} onChange={(e) => pick(e.target.value)}>
        <option value="en">English</option>
        <option value="pl">Polski</option>
        {Object.entries(BUILT_IN_LANGUAGES).map(([code, l]) => (
          <option key={code} value={code}>
            {l.name}
          </option>
        ))}
        {files.filter((f) => !BUILT_IN_LANGUAGES[f.code]).map((f) => (
          <option key={f.code} value={f.code}>
            {f.name}
          </option>
        ))}
        {/* a file picked before and gone now: the window is in English, the list says so */}
        {lang !== "en" && lang !== "pl" && !BUILT_IN_LANGUAGES[lang] && !files.some((f) => f.code === lang) && <option value={lang}>{lang}</option>}
      </select>
      <details className="more-opts" id="own-language">
        <summary>{t("language.own")}</summary>
      <p className="help">{t("language.filesHelp")}</p>
      <div className="row wrap">
        <button className="tool align-start" onClick={makeTemplate}>
          <Icon name="file-plus" />
          {t("language.makeFile")}
        </button>
        <button className="tool align-start" onClick={() => api.languagesOpenFolder().catch((e) => setMessage(String(e)))}>
          <Icon name="folder-open" />
          {t("language.openFolder")}
        </button>
      </div>
      </details>
      {message && <p className="help">{message}</p>}
    </section>
  );
}

function Appearance() {
  useLanguage();
  const theme = useTheme();
  const options: [Theme, Key][] = [
    ["system", "theme.system"],
    ["dark", "theme.dark"],
    ["light", "theme.light"],
  ];
  return (
    <section id="set-appearance" className="sec">
      <h3 className="sec-title">{t("settings.appearance")}</h3>
      <div className="seg full" role="radiogroup" aria-label={t("settings.appearance")}>
        {options.map(([value, label]) => (
          <button key={value} role="radio" aria-checked={theme === value} className={`tab${theme === value ? " is-active" : ""}`} onClick={() => setTheme(value)}>
            {t(label)}
          </button>
        ))}
      </div>
      <p className="help">{t("theme.help")}</p>
    </section>
  );
}

/** What a found update says, with the one button that installs it. */
function UpdateCard({ info }: { info: UpdateInfo }) {
  useLanguage();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  return (
    <div className="update-card">
      <div className="row">
        <span className="ph-icon small">
          <Icon name="sparkles" />
        </span>
        <div className="grow">
          <b>{t("updates.available", { version: info.version })}</b>
          {info.date && <div className="help mono">{info.date.slice(0, 10)}</div>}
        </div>
      </div>
      {info.notes && <div className="notes">{info.notes}</div>}
      <button
        className="tool primary"
        disabled={busy}
        onClick={() => {
          setBusy(true);
          setError(null);
          updates.install().catch((e) => (setError(String(e)), setBusy(false)));
        }}
      >
        <Icon name="download" />
        {busy ? t("updates.installing") : t("updates.install")}
      </button>
      {error && <p className="help">{localizeError(error)}</p>}
    </div>
  );
}

/** Look for a new version at start or now; install only on request. */
function UpdatesSettings() {
  useLanguage();
  const version = useAppVersion();
  const [cfg, setCfg] = useState<[boolean, boolean, boolean] | null>(null);
  const [result, setResult] = useState<"checking" | "latest" | UpdateInfo | { error: string } | null>(null);
  useEffect(() => {
    updates.settings().then(setCfg, () => setCfg([false, false, false]));
  }, []);
  if (!cfg) return null;
  const [enabled, atStart, notify] = cfg;
  // a build without updates: say so, no switch and button that cannot work
  if (!enabled)
    return (
      <section id="set-updates" className="sec">
        <h3 className="sec-title">{t("updates.title")}</h3>
        <p className="help">{t("updates.notSetUp")}</p>
      </section>
    );
  return (
    <section className="sec">
      <h3 className="sec-title">{t("updates.title")}</h3>
      <div className="up-now">
        <Logo />
        <div className="grow">
          <b>HubDeck {version}</b>
          <small>{result === "latest" ? t("updates.latest") : t("updates.thisVersion")}</small>
        </div>
        <button
          className="tool"
          disabled={!enabled || result === "checking"}
          onClick={() => {
            setResult("checking");
            updates.check().then(
              (info) => setResult(info ?? "latest"),
              (e) => setResult({ error: String(e) }),
            );
          }}
        >
          <Icon name="refresh-cw" />
          {result === "checking" ? t("updates.checking") : t("updates.checkNow")}
        </button>
      </div>
      {result && typeof result === "object" && "version" in result && <UpdateCard info={result} />}
      {result && typeof result === "object" && "error" in result && <p className="help">{result.error}</p>}
      <label className="check">
        <input
          type="checkbox"
          checked={atStart}
          disabled={!enabled}
          onChange={(e) => {
            setCfg([enabled, e.target.checked, notify]);
            updates.setCheckAtStart(e.target.checked).catch(() => {});
          }}
        />
        {t("updates.atStart")}
      </label>
      <label className="check">
        <input
          type="checkbox"
          checked={notify}
          disabled={!enabled || !atStart}
          onChange={(e) => {
            setCfg([enabled, atStart, e.target.checked]);
            updates.setNotify(e.target.checked).catch(() => {});
          }}
        />
        {t("updates.notify")}
      </label>
      <p className="help">{enabled ? t("updates.help") : t("updates.notSetUp")}</p>
      <GoBack />
    </section>
  );
}

/** After an update that broke something: back to the version before, signed like any update,
 *  the profiles backed up first (owner's pick, 2026-10-16; PAIN-POINTS RD1). */
function GoBack() {
  useLanguage();
  const [previous, setPrevious] = useState<UpdateInfo | null>(null);
  const [state, setState] = useState<"idle" | "going" | { error: string }>("idle");
  useEffect(() => {
    updates.previous().then(setPrevious, () => setPrevious(null));
  }, []);
  if (!previous) return null;
  return (
    <div className="field go-back">
      <span className="label">{t("updates.backTitle")}</span>
      <p className="help">{t("updates.backHelp", { version: previous.version })}</p>
      <button
        className="tool align-start"
        disabled={state === "going"}
        onClick={async () => {
          if (!(await askInWindow({ title: t("updates.backConfirm", { version: previous.version }), ok: t("confirm.goBack") }))) return;
          setState("going");
          updates.rollback(previous.version).catch((e) => setState({ error: String(e) }));
        }}
      >
        <Icon name="chevron-left" />
        {state === "going" ? t("updates.going") : t("updates.goBack", { version: previous.version })}
      </button>
      {typeof state === "object" && <p className="help">{state.error}</p>}
    </div>
  );
}

/** The shared profiles gallery (repo `hubdeck-profiles`) is not online yet: its entry stays hidden. */
export const GALLERY_ONLINE = false;

export const REPO = "https://github.com/Przemotar/hubdeck";
const CONTACT = "przemotar+hubdeck@gmail.com";

/** Opens a web or mail link in the system's browser or mail app. */
export function ExternalLink({ href, children }: { href: string; children: React.ReactNode }) {
  return (
    <a
      className="link"
      href={href}
      onClick={(e) => {
        e.preventDefault();
        api.openLink(href).catch((err) => console.error("open", href, err));
      }}
    >
      {children}
    </a>
  );
}

/** Report a problem or suggest a feature: GitHub issue forms with the version filled in. */
/** One way to get help: what it is and what happens. */
function HelpRow({ icon, name, text, onClick }: { icon: string; name: string; text: string; onClick: () => void }) {
  return (
    <button type="button" className="help-row" onClick={onClick}>
      <Icon name={icon} />
      <span className="grow">
        <b>{name}</b>
        <small>{text}</small>
      </span>
      <Icon name="chevron-right" />
    </button>
  );
}

function HelpFeedback() {
  useLanguage();
  const version = useAppVersion();
  const [saved, setSaved] = useState<string | null>(null);
  const form = (template: string, extra = "") => `${REPO}/issues/new?template=${template}${extra}`;
  const versionField = `&version=${encodeURIComponent(`HubDeck ${version ?? "?"}, ${osName()}`)}`;
  return (
    <section id="set-feedback" className="sec">
      <h3 className="sec-title">{t("help.title")}</h3>
      <div className="help-rows">
        <HelpRow icon="alert" name={t("help.report")} text={t("help.reportLine")} onClick={() => api.openLink(form("bug.yml", versionField)).catch(() => {})} />
        <HelpRow icon="download" name={t("help.saveDiagnostics")} text={t("help.diagnosticsLine")} onClick={() => share.saveDiagnostics().then(() => setSaved(t("help.diagnosticsSaved")), (e) => setSaved(String(e)))} />
        <HelpRow icon="sparkles" name={t("help.suggest")} text={t("help.suggestLine")} onClick={() => api.openLink(form("feature.yml")).catch(() => {})} />
        <HelpRow icon="pencil" name={t("letter.settings")} text={t("letter.settingsHelp")} onClick={openLetter} />
      </div>
      {saved && <p className="help">{saved}</p>}
    </section>
  );
}

/** Version, author, contact, source, licence and credits. */
function About() {
  useLanguage();
  const version = useAppVersion();
  return (
    <section id="set-about" className="sec about">
      <div className="about-head">
        <Logo />
        <div>
          <b>HubDeck</b>
          <span className="mono">{version ? `v${version}` : ""}</span>
        </div>
      </div>
      <dl className="facts">
        <dt>{t("about.madeBy")}</dt>
        <dd className="plain">Przemek Tarkowski</dd>
        <dt>{t("about.contact")}</dt>
        <dd>
          <ExternalLink href={`mailto:${CONTACT}`}>{CONTACT}</ExternalLink>
        </dd>
        <dt>{t("about.source")}</dt>
        <dd>
          <ExternalLink href={REPO}>github.com/Przemotar/hubdeck</ExternalLink>
        </dd>
        <dt>{t("about.licence")}</dt>
        <dd>MIT OR Apache-2.0</dd>
      </dl>
      <p className="help">{t("about.notAffiliated")}</p>
      <p className="help">{t("about.credits")}</p>
      <p className="help">{t("about.gameIcons")}</p>
    </section>
  );
}
