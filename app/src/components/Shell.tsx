// The window's frame (owner, 2026-12-21: a new layout of the whole window, built around someone who uses HubDeck every day): the
// places in a rail on the left, the profiles folded into one button, one search over everything, all looks in one place.
import { ControlsPanel, MotionPanel } from "./MotionPanel";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { LiveState, ModuleInfo } from "../deck";
import { HubContext, type HubLook, HubPart } from "./HubPart";
import { paceText, useFurtherHub } from "./HubStrip";
import { api, type EngineView } from "../engine";
import { t, useLanguage, type Key } from "../i18n";
import { refreshNudge, useNudge } from "./Assistant";
import { Finder, type FindGo } from "./Finder";
import { Feedback } from "./Feedback";
import { useAppVersion, useUpdateAvailable } from "../update";
import { Icon, type IconName } from "./Icon";
import { LookScenes, SceneTools } from "./LookScenes";
import { NewProfile } from "./NewProfile";
import { PluginsTab } from "./PluginsTab";
import { appIcon, appName, Connections, DeckTextSettings, EdgeSettings, LightsSettings, Logo, PanelHead, PluginsList, ProfileKeys, ProfilesList, RunSetting, SaverPanel, ScopeTag, ScreensSettings, useApps, useDismiss } from "./Panels";

export type Place = "deck" | "look" | "assistant" | "services" | "settings";
export type LookPart = "scenes" | "lights" | "saver" | "motion" | "controls" | "text";
export type ServicesTab = "connections" | "plugins" | "installed";

const PLACES: Record<Place, [Key, IconName]> = {
  deck: ["place.deck", "layout-grid"],
  look: ["place.look", "palette"],
  assistant: ["place.assistant", "sparkles"],
  services: ["place.services", "plug"],
  settings: ["topbar.settings", "settings"],
};
export const LOOK_PARTS: [LookPart, Key, IconName][] = [
  ["scenes", "effects.title", "sparkles"],
  ["lights", "settings.lightsScreens", "sun"],
  ["saver", "saver.title", "moon"],
  ["motion", "motion.title", "layers"],
  ["controls", "controls.title", "sliders-horizontal"],
  ["text", "settings.text", "type"],
];
export const SERVICES_TABS: [ServicesTab, Key][] = [
  ["connections", "settings.connections"],
  ["plugins", "services.catalog"],
  ["installed", "services.installed"],
];

/** HubDeck's own suggestion waits in the assistant: a dot on its place until it was looked at. */
const NUDGES = "hubdeck.nudgeSeen";
const nudgesSeen = (): string[] => {
  try {
    return JSON.parse(localStorage.getItem(NUDGES) ?? "[]") as string[];
  } catch {
    return []; // lost storage only brings a dot back
  }
};
function useNudgeDot(looking: boolean): boolean {
  const nudge = useNudge();
  const [, seenNow] = useState(0);
  useEffect(() => {
    refreshNudge();
    const timer = window.setInterval(refreshNudge, 15 * 60 * 1000);
    return () => window.clearInterval(timer);
  }, []);
  useEffect(() => {
    if (!looking || !nudge || nudgesSeen().includes(nudge.subject)) return;
    try {
      localStorage.setItem(NUDGES, JSON.stringify([...nudgesSeen(), nudge.subject].slice(-50)));
    } catch {
      // as above
    }
    seenNow((n) => n + 1);
  }, [looking, nudge]);
  return !!nudge && !looking && !nudgesSeen().includes(nudge.subject);
}

function VersionButton({ onUpdate }: { onUpdate: () => void }) {
  const version = useAppVersion();
  const [newer] = useUpdateAvailable();
  if (newer)
    return (
      <button className="sh-version is-new" title={t("updates.available", { version: newer.version })} onClick={onUpdate}>
        {t("version.newer", { version: newer.version })}
      </button>
    );
  return version ? (
    <button className="sh-version" title={t("version.help", { version })} aria-label={t("version.help", { version })} onClick={() => window.dispatchEvent(new CustomEvent("hubdeck:whats-new"))}>
      {version}
    </button>
  ) : null;
}

/** The places of the window, always there, on the left. */
export function Rail({ place, onGo, onUpdate }: { place: Place; onGo: (p: Place) => void; onUpdate: () => void }) {
  useLanguage();
  const dot = useNudgeDot(place === "assistant");
  const go = (to: Place) => (
    <button key={to} className={`sh-go${place === to ? " is-on" : ""}`} data-place={to} aria-current={place === to ? "page" : undefined} onClick={() => onGo(to)}>
      <Icon name={PLACES[to][1]} />
      <span>{t(PLACES[to][0])}</span>
      {to === "assistant" && dot && <i className="tab-dot" aria-label={t("nudge.ask")} />}
    </button>
  );
  return (
    <nav className="sh-rail" aria-label="HubDeck">
      <span className="sh-logo">
        <Logo />
      </span>
      {(["deck", "look", "assistant", "services"] as Place[]).map(go)}
      <span className="spacer" />
      {go("settings")}
      <VersionButton onUpdate={onUpdate} />
    </nav>
  );
}

export type ProfileMenuState = null | "list" | "new";
type ProfileProps = { view: EngineView; kinds?: string[]; menu: ProfileMenuState; onMenu: (m: ProfileMenuState) => void; onOpenProfile: () => void; onTour: () => void; onForApp: () => void; onAssistant: () => void };

/** The profile on the deck, why it is there, and every other one behind it. */
function ProfileButton({ view, kinds, menu, onMenu, onOpenProfile, onTour, onForApp, onAssistant }: ProfileProps) {
  const ref = useRef<HTMLSpanElement>(null);
  const close = useCallback(() => onMenu(null), [onMenu]);
  useDismiss(!!menu, ref, close);
  const state = view.state;
  const now = state?.profiles.find((p) => p.id === state.active);
  const apps = useApps(state?.autoApp ?? state?.foreground);
  const icon = (state?.autoApp ? appIcon(apps, state.autoApp) : undefined) ?? now?.apps.map((a) => appIcon(apps, a)).find(Boolean);
  const why = state?.autoApp ? t("profiles.withApp") : state?.pinned ? t("profiles.stays") : t("profiles.groupNow");
  return (
    <span className="pop-anchor" ref={ref}>
      <button className="sh-profile" data-guide="profiles" aria-expanded={!!menu} title={state?.autoApp ? t("topbar.autoHelp", { app: appName(state.autoApp) }) : state?.pinned ? t("topbar.autoOffHelp", { profile: now?.name ?? "" }) : undefined} onClick={() => onMenu(menu ? null : "list")}>
        <span className="library-icon">{icon ? <img src={icon} alt="" width={18} height={18} /> : <ProfileKeys keys={now?.keys} />}</span>
        <span className="sh-profile-name">
          <small>{why}</small>
          <b>{now?.name ?? "HubDeck"}</b>
        </span>
        {state?.pinned && <Icon name="pin" />}
        <Icon name="chevron-down" />
      </button>
      {menu && state && (
        <div className="popover sh-profiles" role="dialog" aria-label={t("profiles.title")}>
          {menu === "new" ? (
            <NewProfile view={view} kinds={kinds} onBack={() => onMenu("list")} onDone={close} onTour={onTour} onForApp={onForApp} onAssistant={onAssistant} />
          ) : (
            <>
              <ProfilesList view={view} onOpenProfile={() => (close(), onOpenProfile())} onNewProfile={() => onMenu("new")} onPicked={close} />
              <label className="check sh-auto">
                <input type="checkbox" checked={!state.pinned} onChange={(e) => api.pin(!e.target.checked)} />
                <span>
                  <b>{t("profiles.follow")}</b>
                  <small>{t("profiles.followHelp")}</small>
                </span>
              </label>
              <SameProfile view={view} />
            </>
          )}
        </div>
      )}
    </span>
  );
}

/** On a further hub: the first one's profile, as every second hub had in 1.0, or its own. */
function SameProfile({ view }: { view: EngineView }) {
  const { hub, first } = useFurtherHub(view);
  if (!hub) return null;
  return (
    <label className="check sh-auto" data-hub-same>
      <input type="checkbox" checked={hub.same} onChange={(e) => api.hubSame(hub.id, e.target.checked).catch((err) => console.error("hub_same", err))} />
      <span>
        <b>{t("hubs.same", { name: first })}</b>
        <small>{t("hubs.sameHelp")}</small>
      </span>
    </label>
  );
}

/** The bar on top: the profile, the search over everything, help and what is attached (`modules`: on every hub). */
export function Bar({ live, modules, onFind, plain, ...profile }: ProfileProps & { live: LiveState; modules: ModuleInfo[]; onFind: FindGo; plain?: boolean }) {
  useLanguage();
  const count = modules.filter((m) => m.kind !== "base").length;
  const orientation = live.deck.orientation;
  return (
    <header className="topbar sh-bar">
      <div className="sh-left">{plain ? <b className="sh-word">HubDeck</b> : <ProfileButton {...profile} />}</div>
      {plain ? <span /> : <Finder live={live} view={profile.view} go={onFind} />}
      <div className="sh-right">
        <Feedback />
        <div className="status" title={orientation ? t("topbar.baseLies", { orientation: t(`orientation.${orientation}`) }) : undefined}>
          <span className={`dot${count > 0 ? " is-on" : ""}`} />
          {t("topbar.modules", { count })}
        </div>
      </div>
    </header>
  );
}

/** Everything about how the deck looks: its parts, the deck itself, the part's settings. */
export function LookPlace({ part, onPart, deck, strip, hub, slowed, view, onUndo, onElements }: { part: LookPart; onPart: (p: LookPart) => void; deck: React.ReactNode; strip?: React.ReactNode; hub: HubLook | null; slowed?: number; view: EngineView; onUndo: () => void; onElements?: () => void }) {
  useLanguage();
  // a panel reads its settings when it is made: anew for another hub, and when a part is as the first hub's again
  const [turn, setTurn] = useState(0);
  const context = useMemo(() => ({ hub, again: () => setTurn((n) => n + 1) }), [hub?.id, hub?.first, hub?.own.join()]);
  const key = `${hub?.id ?? ""}.${turn}`;
  return (
    <HubContext.Provider value={context}>
    <main className="workspace sh-look">
      <nav className="settings-nav sh-parts" aria-label={t("place.look")}>
        {LOOK_PARTS.map(([id, name, icon]) => (
          <button key={id} data-part={id} className={`settings-nav-item${part === id ? " is-active" : ""}`} aria-current={part === id ? "page" : undefined} onClick={() => onPart(id)}>
            <Icon name={icon} />
            {t(name)}
          </button>
        ))}
      </nav>
      <section className="center">
        {strip}
        <div className="deck-area">{deck}</div>
        {slowed !== undefined && <p className="help hub-pace">{paceText(slowed)}</p>}
        {part === "scenes" && <SceneTools effects={view.profile?.effects} />}
      </section>
      {part === "scenes" ? (
        <LookScenes view={view} onUndo={onUndo} onElements={onElements} />
      ) : part === "saver" ? (
        <SaverPanel key={key} view={view} />
      ) : part === "motion" ? (
        <MotionPanel key={key} />
      ) : part === "controls" ? (
        <ControlsPanel />
      ) : (
        <aside className="inspector sectioned" key={part + key}>
          <PanelHead title={t(part === "text" ? "settings.text" : "settings.lightsScreens")} scope={<ScopeTag />} />
          <HubPart part={part === "text" ? "text" : "lights"} />
          {part === "text" ? (
            <DeckTextSettings />
          ) : (
            <>
              <LightsSettings />
              <ScreensSettings />
              <EdgeSettings view={view} />
            </>
          )}
        </aside>
      )}
    </main>
    </HubContext.Provider>
  );
}

/** Services HubDeck talks to and the plugins that add more, side by side (an outside look at the window, 2026-12-21:
 * people looked for OBS among the plugins and found nothing). */
export function ServicesPlace({ tab, onTab, view, onUse }: { tab: ServicesTab; onTab: (tab: ServicesTab) => void; view: EngineView; onUse: (pluginId: string) => void }) {
  useLanguage();
  return (
    <main className="workspace">
      <div className="settings-page sh-services">
        <header className="settings-head">
          <h2>{t("services.title")}</h2>
          <div className="seg" role="tablist" aria-label={t("services.title")}>
            {SERVICES_TABS.map(([id, name]) => (
              <button key={id} role="tab" data-tab={id} aria-selected={tab === id} className={`tab${tab === id ? " is-active" : ""}`} onClick={() => onTab(id)}>
                {t(name)}
              </button>
            ))}
          </div>
        </header>
        {tab === "plugins" ? (
          <PluginsTab onInstalled={() => {}} onUse={onUse} />
        ) : (
          <div className="settings-body">
            <div className="settings-content sectioned sh-single" key={tab}>
              {tab === "connections" ? (
                <Connections />
              ) : (
                <>
                  <PluginsList />
                  <RunSetting view={view} />
                </>
              )}
            </div>
          </div>
        )}
      </div>
    </main>
  );
}
