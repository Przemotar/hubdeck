import { api, type EngineView, type GameSummary, type LocalPlugin, type PluginInfo } from "../../engine";
import { localizeError, localizeGame, t, useLanguage } from "../../i18n";
import { useEffect, useState } from "react";
import { ExternalLink, REPO } from "./settings";
import { open } from "../../confirm";
import { Icon } from "../Icon";
import { askUninstall } from "./profiles";
import { PanelHead, Sheet } from "./parts";

/** The games the deck can play, with the best scores. */
export function GamesPanel({ view, onClose }: { view: EngineView; onClose: () => void }) {
  useLanguage();
  const [games, setGames] = useState<GameSummary[]>([]);
  const playing = !!view.state?.playing;
  useEffect(() => {
    api.games().then(setGames, () => {});
  }, [playing]);
  return (
    <aside className="inspector">
      <div className="row">
        <h2 className="grow">{t("games.title")}</h2>
        <button className="tool" onClick={onClose}>
          {t("profile.close")}
        </button>
      </div>
      <p className="muted small">{t("games.help")}</p>
      <button className={`tool${playing ? "" : " is-active"}`} onClick={() => api.playGames(!playing)}>
        {playing ? t("games.stop") : t("games.play")}
      </button>
      <ul className="plugin-list">
        {games.map((g) => {
          const icon = view.icons.find((i) => i.name === g.icon);
          return (
            <li key={g.id} className="plugin-item">
              <div className="row">
                {icon && <img className="game-icon" src={`data:image/svg+xml;utf8,${encodeURIComponent(icon.svg.replace(/currentColor/g, "#c4b5fd"))}`} alt="" />}
                <strong className="grow">{localizeGame(g.id, "name", g.name)}</strong>
                <span className="muted small">{g.best !== null ? t("games.best", { score: g.best }) : t("games.noBest")}</span>
              </div>
              <div className="muted small">{localizeGame(g.id, "about", g.about)}</div>
            </li>
          );
        })}
      </ul>
      <WheelChoices />
      <p className="muted small">{t("games.key")}</p>
    </aside>
  );
}

/** The wheel's fields, one per line. */
function WheelChoices() {
  useLanguage();
  const [text, setText] = useState("");
  useEffect(() => {
    api.wheel().then((c) => setText(c.join("\n")), () => {});
  }, []);
  return (
    <div className="field">
      <label htmlFor="wheel-choices" className="label">
        {t("games.wheel")}
      </label>
      <textarea
        id="wheel-choices"
        className="input"
        rows={4}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => api.setWheel(text.split("\n")).then((c) => setText(c.join("\n")), () => {})}
      />
      <div className="muted small">{t("games.wheelHelp")}</div>
    </div>
  );
}

/** Installed plugins and where to put new ones. */
/** Installed plugins (Settings > Plugins). */
/** A plugin's own colour and letter, where it has no picture. */
export function PluginLetter({ name }: { name: string }) {
  const hue = [...name].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);
  return (
    <span className="catalog-icon plugin-letter" style={{ "--hue": hue } as React.CSSProperties} aria-hidden="true">
      {name.trim()[0]?.toUpperCase()}
    </span>
  );
}

export function PluginsList({ onBrowse }: { onBrowse?: () => void }) {
  useLanguage();
  const [plugins, setPlugins] = useState<PluginInfo[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  useEffect(() => {
    const load = () => api.plugins().then(setPlugins, () => {});
    load();
    const timer = window.setInterval(load, 2000);
    return () => window.clearInterval(timer);
  }, []);
  return (
    <>
      <section className="sec">
        <h3 className="sec-title">
          {t("plugins.installed")} <span className="n">{plugins.length}</span>
        </h3>
        {plugins.length === 0 ? (
          <div className="empty compact">
            <span className="eic">
              <Icon name="plug" />
            </span>
            <b>{t("plugins.none")}</b>
            <span>{t("plugins.noneHelp")}</span>
          </div>
        ) : (
          <ul className="cards">
            {plugins.map((p) => (
              <li key={p.id} className="card plugin-row">
                <PluginLetter name={p.name} />
                <div className="grow plugin-row-text">
                  <strong title={p.id}>
                    {p.name} <span className="help">{p.version}</span>
                  </strong>
                  <span className="help">
                    {[t("plugins.actions", { count: p.actions }), p.cpu !== null && `CPU ${p.cpu.toFixed(1)}%`, p.memoryMb !== null && `${p.memoryMb} MB`, !p.connected && localizeError(p.status), p.restarts > 0 && t("plugins.restarts", { count: p.restarts }), p.permissions.length > 0 && `${t("plugins.uses")} ${p.permissions.join(", ")}`]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </div>
                {/* a plugin that eats the CPU says so (PAIN-POINTS SD11) */}
                {p.cpu !== null && p.cpu > 20 && <span className="pill is-warn">{t("plugins.busy")}</span>}
                <span className={`pill${p.connected ? " is-ok" : " is-err"}`}>{p.connected ? t("plugins.running") : t("plugins.stopped")}</span>
                {p.layout && (
                  <button className="tool small" title={t("plugins.layoutHelp")} onClick={() => api.sdLayoutMake(p.id).then(() => setMessage(t("plugins.layoutMade", { name: p.name })), (e) => setMessage(localizeError(String(e))))}>
                    <Icon name="layers" />
                    {t("plugins.layout")}
                  </button>
                )}
                {p.held || !p.connected ? (
                  <button className="tool small" onClick={() => api.pluginStart(p.id).then(() => api.plugins().then(setPlugins), (e) => setMessage(String(e)))}>
                    <Icon name="play" />
                    {t("plugins.start")}
                  </button>
                ) : (
                  <button className="tool small" onClick={() => api.pluginStop(p.id).then(() => api.plugins().then(setPlugins), (e) => setMessage(String(e)))}>
                    <Icon name="pause" />
                    {t("plugins.stop")}
                  </button>
                )}
                <button
                  className="icon-btn danger"
                  title={t("plugins.uninstall")}
                  aria-label={t("plugins.uninstall")}
                  onClick={async () => {
                    await askUninstall(p).catch((e) => setMessage(localizeError(String(e))));
                    api.plugins().then(setPlugins, () => {});
                  }}
                >
                  <Icon name="trash" />
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section className="sec">
        <h3 className="sec-title">{t("plugins.addTitle")}</h3>
        <div className="row wrap">
          <button
            className="tool align-start"
            onClick={async () => {
              const path = await open({ multiple: false, filters: [{ name: t("plugins.sdFile"), extensions: ["streamDeckPlugin", "zip"] }] });
              if (typeof path !== "string") return;
              setMessage(t("plugins.installing"));
              api.sdInstall(path).then(
                (id) => (setMessage(t("plugins.installed1", { id })), api.plugins().then(setPlugins)),
                (e) => setMessage(localizeError(String(e))),
              );
            }}
          >
            <Icon name="download" />
            {t("plugins.installSd")}
          </button>
          <button className="tool align-start" onClick={() => api.openPluginsFolder().catch((e) => setMessage(String(e)))}>
            <Icon name="folder-open" />
            {t("plugins.openFolder")}
          </button>
        </div>
        <details className="more-opts">
          <summary>{t("plugins.aboutTitle")}</summary>
          <p className="help">{t("plugins.sdHelp")}</p>
          <p className="help">
            {t("plugins.help")} <ExternalLink href={`${REPO}/blob/main/docs/PLUGINS.md`}>{t("plugins.howTo")}</ExternalLink>
          </p>
        </details>
        {message && <p className="help">{message}</p>}
      </section>
      <SdFromStreamDeck installed={new Set(plugins.map((p) => p.id))} onInstalled={() => api.plugins().then(setPlugins, () => {})} />
      {onBrowse && (
        <section className="sec">
          <h3 className="sec-title">{t("plugins.catalog")}</h3>
          <p className="help">{t("plugins.browseHelp")}</p>
          <button className="tool align-start" onClick={onBrowse}>
            <Icon name="search" />
            {t("plugins.browse")}
          </button>
        </section>
      )}
    </>
  );
}

/** Plugins and other programs may run controls and actions without a press (`run`,
 * docs/PLUGINS.md); off until the user switches it on. */
export function RunSetting({ view }: { view: EngineView }) {
  useLanguage();
  const state = view.state;
  if (!state) return null;
  return (
    <section className="sec">
      <h3 className="sec-title">{t("settings.advanced")}</h3>
      <label className="check">
        <input type="checkbox" checked={state.apiRun ?? false} onChange={(e) => api.apiRunSet(e.target.checked)} />
        {t("plugins.run")}
      </label>
      <p className="help">{t("plugins.runHelp")}</p>
    </section>
  );
}

/** The plugins Elgato's Stream Deck app installed on this computer, each used here with one click
 * (a copy; files Elgato encrypted for its app say so). Nothing shows without the Stream Deck app. */
function SdFromStreamDeck({ installed, onInstalled }: { installed: Set<string>; onInstalled: () => void }) {
  useLanguage();
  const [list, setList] = useState<LocalPlugin[]>([]);
  const [state, setState] = useState<Record<string, "installing" | string>>({});
  useEffect(() => {
    api.sdStreamDeck().then(setList, () => {});
  }, []);
  if (list.length === 0) return null;
  // Elgato's encrypted ones cannot run here: one line says how many, so none seems lost (owner's
  // 5a, 2026-10-18)
  const locked = (p: LocalPlugin) => !!p.problem && /encrypted/i.test(p.problem) && !installed.has(p.id);
  const lockedCount = list.filter(locked).length;
  const use = (p: LocalPlugin) => {
    setState((s) => ({ ...s, [p.id]: "installing" }));
    api.sdImport(p.id).then(
      () => (setState((s) => ({ ...s, [p.id]: "" })), onInstalled()),
      (e) => setState((s) => ({ ...s, [p.id]: localizeError(String(e)) })),
    );
  };
  return (
    <section className="sec">
      <h3 className="sec-title">{t("plugins.fromSd")}</h3>
      <p className="help">{t("plugins.fromSdHelp")}</p>
      <ul className="cards">
        {list.filter((p) => !locked(p)).map((p) => {
          const s = state[p.id];
          return (
            <li key={p.id} className="card catalog-item">
              {p.icon ? <img className="catalog-icon" src={p.icon} alt="" /> : <span className="catalog-icon" />}
              <div className="grow">
                <div className="row">
                  <strong className="grow">{p.name}</strong>
                  {installed.has(p.id) ? (
                    <span className="pill is-ok">{t("plugins.isInstalled")}</span>
                  ) : p.problem ? (
                    <span className="pill">{t("plugins.cannotRun")}</span>
                  ) : (
                    <button className="tool small" disabled={s === "installing"} onClick={() => use(p)}>
                      <Icon name="download" />
                      {s === "installing" ? t("plugins.installing") : t("plugins.use")}
                    </button>
                  )}
                </div>
                {p.problem && !installed.has(p.id) && <div className="help">{localizeError(p.problem)}</div>}
                <div className="meta">
                  {p.author && <span>{t("plugins.byAuthor", { author: p.author })}</span>}
                  {p.version && <span>{t("plugins.version", { version: p.version })}</span>}
                </div>
                {s && s !== "installing" && <div className="help catalog-err">{s}</div>}
              </div>
            </li>
          );
        })}
      </ul>
      {lockedCount > 0 && <p className="help">{t("plugins.locked", { count: lockedCount })}</p>}
    </section>
  );
}

/** A plugin file to install: opened with HubDeck (a double click) or dropped on the window. Says
 * what is in it and asks first, as a plugin is a program that runs on this computer. */
export function PluginFileSheet({ path, onClose }: { path: string; onClose: () => void }) {
  useLanguage();
  const [plugin, setPlugin] = useState<LocalPlugin | null>(null);
  const [state, setState] = useState<"idle" | "installing" | "done" | string>("idle");
  useEffect(() => {
    setPlugin(null);
    setState("idle");
    api.sdPeek(path).then(setPlugin, (e) => setPlugin({ id: "", name: path, author: "", version: "", problem: String(e) }));
  }, [path]);
  const file = path.split(/[\\/]/).pop() ?? path;
  const install = () => {
    setState("installing");
    api.sdInstall(path).then(
      (id) => setState(t("plugins.installed1", { id: plugin?.name || id })),
      (e) => setState(localizeError(String(e))),
    );
  };
  const done = state !== "idle" && state !== "installing";
  return (
    <Sheet onClose={onClose}>
      <aside className="inspector sectioned plugin-file">
        <PanelHead title={t("plugins.fileTitle")} icon="plug" onClose={onClose} />
        <section className="sec">
          {!plugin ? (
            <p className="help">{t("plugins.fileReading")}</p>
          ) : (
            <>
              <div className="card catalog-item">
                {plugin.icon ? <img className="catalog-icon" src={plugin.icon} alt="" /> : <span className="catalog-icon"><Icon name="plug" /></span>}
                <div className="grow">
                  <strong>{plugin.name}</strong>
                  <div className="meta">
                    {plugin.author && <span>{t("plugins.byAuthor", { author: plugin.author })}</span>}
                    {plugin.version && <span>{t("plugins.version", { version: plugin.version })}</span>}
                  </div>
                  <div className="help">{t("plugins.fileFrom", { file })}</div>
                </div>
              </div>
              {plugin.problem ? (
                <p className="help catalog-err">
                  {t("plugins.cannotRun")}: {localizeError(plugin.problem)}
                </p>
              ) : done ? (
                <p className="help">{state}</p>
              ) : (
                <p className="help">{t("plugins.fileTrust")}</p>
              )}
              <div className="row">
                <span className="grow" />
                {plugin.problem || done ? (
                  <button className="tool primary" onClick={onClose}>
                    {t("profile.close")}
                  </button>
                ) : (
                  <>
                    <button className="tool" onClick={onClose}>
                      {t("chooser.cancel")}
                    </button>
                    <button className="tool primary" disabled={state === "installing"} onClick={install}>
                      <Icon name="download" />
                      {state === "installing" ? t("plugins.installing") : t("plugins.install")}
                    </button>
                  </>
                )}
              </div>
            </>
          )}
        </section>
      </aside>
    </Sheet>
  );
}
