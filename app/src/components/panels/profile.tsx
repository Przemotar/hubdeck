import { api, type EngineView, type Metric, METRICS } from "../../engine";
import { type Key, localizeError, t, useLanguage } from "../../i18n";
import { useEffect, useState } from "react";
import { AppLinks, controlLabel, movedNote, useApps, useProfileDraft } from "./profiles";
import { PanelHead } from "./parts";
import { pickImage } from "../Inspector";
import { Icon } from "../Icon";
import { useOtherHubs } from "../HubStrip";
import { confirmed, open, save } from "../../confirm";
import { keepImported } from "./banner";

export function ProfilePanel({ view, onClose }: { view: EngineView; onClose: () => void }) {
  useLanguage();
  const profile = view.profile;
  const state = view.state;
  const [message, setMessage] = useState<string | null>(null);
  const { draft, type, commit } = useProfileDraft(profile, setMessage);
  const [apps, setApps] = useState("");
  const known = useApps(view.state?.foreground);
  const [issues, setIssues] = useState<{ control: string; message: string }[]>([]);
  useEffect(() => {
    if (profile?.id) api.checkProfile(profile.id).then(setIssues, () => setIssues([]));
  }, [profile?.id, profile]);
  useEffect(() => {
    setApps(profile?.apps.join(", ") ?? "");
  }, [profile?.id]);
  if (!profile || !draft || !state) return null;
  const isFallback = state.fallback === profile.id;
  return (
    <aside className="inspector sectioned side-panel">
      <PanelHead title={draft.name || profile.name} crumb={t("topbar.profileSettings")} icon="layers" onClose={onClose} />
      <section className="sec">
        <div className="field">
          <label htmlFor="profile-name" className="label">
            {t("profile.name")}
          </label>
          <input id="profile-name" className="input" value={draft.name} onChange={(e) => type({ name: e.target.value })} onBlur={() => commit()} />
        </div>
        <AppLinks
          apps={known}
          value={draft.apps}
          foreground={state.foreground}
          onChange={(next) => {
            setApps(next.join(", "));
            commit({ apps: next });
          }}
        />
        <details className="field">
          <summary className="label">{t("profile.appsAdvanced")}</summary>
          <input
            id="profile-apps"
            className="input mono"
            placeholder="obs64.exe, chrome.exe: YouTube"
            value={apps}
            onChange={(e) => {
              setApps(e.target.value);
              type({ apps: e.target.value.split(",").map((a) => a.trim()).filter(Boolean) });
            }}
            onBlur={() => commit()}
          />
          <p className="help">{t("profile.appsHelp")}</p>
        </details>
      </section>
      <section className="sec">
        <h3 className="sec-title">{t("profile.switching")}</h3>
        {/* only what belongs to this profile; the switches for every profile are in Settings > Profiles */}
        <label className="check">
          <input type="checkbox" checked={isFallback} disabled={isFallback} onChange={() => api.settings({ fallback: profile.id })} />
          {t("profile.fallback")}
        </label>
        <p className="help">{t("profile.switchingWhere")}</p>
      </section>
      <section className="sec">
        <h3 className="sec-title">{t("profile.panel")}</h3>
        <select
          id="panel-content"
          aria-label={t("profile.panel")}
          className="input"
          value={draft.panel?.kind ?? "keys"}
          onChange={async (e) => {
            const kind = e.target.value;
            if (kind === "keys") return commit({ panel: undefined });
            if (kind === "clock") return commit({ panel: { kind: "clock" } });
            if (kind === "graph") return commit({ panel: { kind: "graph", metric: "cpu" } });
            const image = await pickImage().catch((err) => (setMessage(String(err)), null));
            if (image) commit({ panel: { kind: "picture", image } });
          }}
        >
          <option value="keys">{t("profile.panelKeys")}</option>
          <option value="picture">{t("profile.panelPicture")}</option>
          <option value="clock">{t("profile.panelClock")}</option>
          <option value="graph">{t("profile.panelGraph")}</option>
        </select>
        {draft.panel?.kind === "graph" && (
          <select className="input" aria-label={t("profile.panelGraph")} value={draft.panel.metric} onChange={(e) => commit({ panel: { kind: "graph", metric: e.target.value as Metric } })}>
            {METRICS.map((m) => (
              <option key={m} value={m}>
                {t(`metric.${m}`)}
              </option>
            ))}
          </select>
        )}
        {draft.panel?.kind === "picture" && (
          <button className="tool align-start" onClick={() => pickImage().then((image) => image && commit({ panel: { kind: "picture", image } }), (err) => setMessage(String(err)))}>
            <Icon name="image" />
            {t("look.changePicture")}
          </button>
        )}
        <p className="help">{t("profile.panelHelp")}</p>
      </section>
      {issues.length > 0 && (
        <section className="sec">
          <h3 className="sec-title">{t("profile.checkTitle")}</h3>
          {issues.map((i) => (
            <p key={`${i.control}${i.message}`} className="help">
              <span aria-hidden="true" style={{ display: "inline-block", width: 8, height: 8, borderRadius: 4, background: "#f5c518", marginRight: 6 }} />
              <b>{controlLabel(i.control, draft.pages)}</b> {localizeError(i.message)}
            </p>
          ))}
          <p className="help">{t("profile.checkHelp")}</p>
        </section>
      )}
      <section className="sec">
        <h3 className="sec-title">{t("profile.manage")}</h3>
        <div className="btn-grid">
          <button className="tool" title={t("suggest.fillHelp")} onClick={() => api.profileFill(profile.id, view.state?.page ?? null)}>
            <Icon name="sparkles" />
            {t("suggest.fill")}
          </button>
          <button className="tool" onClick={() => api.createProfile(t("profile.copyName", { name: profile.name }), profile.id).then((p) => api.activate(p.id))}>
            <Icon name="copy" />
            {t("profile.duplicate")}
          </button>
          <button
            className="tool"
            onClick={async () => {
              const path = await save({
                defaultPath: `${profile.name}.hubdeck`,
                filters: [
                  { name: t("profile.fileTypePackage"), extensions: ["hubdeck"] },
                  { name: t("profile.fileTypeJson"), extensions: ["json"] },
                ],
              });
              if (path) api.exportProfile(profile.id, path).then(() => setMessage(t("profile.savedTo", { path })), (e) => setMessage(String(e)));
            }}
          >
            <Icon name="download" />
            {t("profile.export")}
          </button>
          <button
            className="tool"
            onClick={async () => {
              const path = await open({ multiple: false, filters: [{ name: t("profile.fileType"), extensions: ["hubdeck", "json", "mhz"] }] });
              if (typeof path === "string")
                api.importProfile(path).then(
                  async (p) => (await keepImported(p)) && (setMessage(movedNote(p.moved, p.pages) || null), api.activate(p.id)),
                  (e) => setMessage(String(e)),
                );
            }}
          >
            <Icon name="upload" />
            {t("profile.import")}
          </button>
          <button
            className="tool"
            title={t("profile.adaptHelp")}
            onClick={() =>
              api.adaptProfile(profile.id).then(
                (moved) => setMessage(movedNote(moved, profile.pages) || t("profile.adaptNothing")),
                (e) => setMessage(String(e)),
              )
            }
          >
            <Icon name="layout-grid" />
            {t("profile.adapt")}
          </button>
          {/* another hub gets a copy of its own: a profile is for one */}
          {view.state?.hubs && <CopyToHub view={view} id={profile.id} onError={setMessage} />}
          <button
            className="tool danger"
            disabled={state.profiles.length <= 1}
            onClick={() => {
              void confirmed(t("profile.confirmDelete", { name: profile.name }), undefined, t("profile.deleteKept")).then((yes) => yes && api.deleteProfile(profile.id).catch((e) => setMessage(String(e))));
            }}
          >
            <Icon name="trash" />
            {t("profile.delete")}
          </button>
        </div>
        {message && <p className="help">{message}</p>}
      </section>
    </aside>
  );
}

function CopyToHub({ view, id, onError }: { view: EngineView; id: string; onError: (message: string) => void }) {
  return useOtherHubs(view).map((h) => (
    <button key={h.id} className="tool" data-copy-to={h.id} onClick={() => api.copyProfile(id, h.id).catch((e) => onError(String(e)))}>
      <Icon name="copy" />
      {t("hubs.copyTo", { name: h.name })}
    </button>
  ));
}

/** Settings of the whole app: language, look, screens, profiles folder, backups, connections, updates, help, about. */
export type SettingsSection = "general" | "backups" | "updates" | "diagnostics" | "help";
/** Looks are in Look, connections and plugins in Services (owner, 2026-12-21, the new window). */
export const SETTINGS_SECTIONS: { id: SettingsSection; icon: string; label: Key }[] = [
  { id: "general", icon: "settings", label: "settings.general" },
  { id: "backups", icon: "archive", label: "settings.backups" },
  { id: "updates", icon: "download", label: "updates.title" },
  // check one module (owner, 2026-11-02, after a faders user's light stuck red)
  { id: "diagnostics", icon: "gauge", label: "diag.title" },
  { id: "help", icon: "info", label: "settings.help" },
];
