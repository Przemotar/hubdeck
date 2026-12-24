import { useState } from "react";
import { api, type EngineView } from "../engine";
import { t, useLanguage, type Key } from "../i18n";
import { Icon } from "./Icon";
import { PresetList } from "./Panels";

/**
 * Every way into a new profile, in one list inside the profile menu (owner, 2026-10-13: one way in; 2026-12-21: the
 * profiles folded into one button). An empty one or a copy of the profile on the deck is named here first.
 */
export function NewProfile({ view, kinds, onBack, onDone, onTour, onForApp, onAssistant }: { view: EngineView; kinds?: string[]; onBack: () => void; onDone: () => void; onTour: () => void; onForApp: () => void; onAssistant: () => void }) {
  useLanguage();
  const now = view.profile;
  const [readyOpen, setReadyOpen] = useState(false);
  const [naming, setNaming] = useState<{ name: string; from?: string } | null>(null);
  const row = (icon: string, title: Key, help: Key | null, on: () => void, extra?: { primary?: boolean; open?: boolean }) => (
    <button className={`menu-row${extra?.primary ? " is-primary" : ""}`} aria-expanded={extra?.open} onClick={on}>
      <span className={`menu-ic${extra?.primary ? "" : " is-plain"}`}>
        <Icon name={icon} />
      </span>
      <span className="menu-text">
        <b>{t(title)}</b>
        {help && <small>{t(help)}</small>}
      </span>
      {extra?.open !== undefined && <Icon name={extra.open ? "chevron-up" : "chevron-down"} />}
    </button>
  );
  const create = () => {
    const name = naming?.name.trim();
    if (!name) return;
    void api.createProfile(name, naming?.from).then((p) => api.activate(p.id));
    onDone();
  };
  return (
    <div className="pm-new">
      <div className="pm-head">
        <button className="icon-btn" onClick={() => (naming ? setNaming(null) : onBack())} aria-label={t("profiles.backToList")} title={t("profiles.backToList")}>
          <Icon name="chevron-left" />
        </button>
        <b>{t("topbar.newDeck")}</b>
      </div>
      {naming ? (
        <form
          className="pm-name"
          onSubmit={(e) => {
            e.preventDefault();
            create();
          }}
        >
          <label htmlFor="new-profile-name" className="label">
            {t("topbar.profileName")}
          </label>
          <input id="new-profile-name" className="input" autoFocus value={naming.name} onFocus={(e) => e.target.select()} onChange={(e) => setNaming({ ...naming, name: e.target.value })} />
          <button className="tool primary" type="submit" disabled={!naming.name.trim()}>
            {t("profiles.create")}
          </button>
        </form>
      ) : (
        <div className="pm-ways">
          {/* for an app first: what people open this for once they use HubDeck; the tour is Get started's and waits last */}
          {row("app-window", "forApp.menu", "forApp.menuHelp", () => (onDone(), onForApp()), { primary: !readyOpen })}
          {row("layout-grid", "newDeck.ready", "newDeck.readyHelp", () => setReadyOpen((o) => !o), { open: readyOpen })}
          {readyOpen && <PresetList kinds={kinds} onPicked={onDone} />}
          {now && row("copy", "newDeck.copy", null, () => setNaming({ name: t("profile.copyName", { name: now.name }), from: now.id }))}
          {row("file-plus", "newDeck.empty", null, () => setNaming({ name: "" }))}
          {row("sparkles", "assistant.menu", "assistant.menuHelp", () => (onDone(), onAssistant()))}
          {row("play", "newDeck.walk", "newDeck.tourHelp", () => (onDone(), onTour()))}
        </div>
      )}
    </div>
  );
}
