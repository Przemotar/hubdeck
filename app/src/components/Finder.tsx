import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ControlRef, LiveState } from "../deck";
import { api, canRun, controlId, offeredActions, PRESETS_HIDDEN, themeTitle, THEMES, type EngineView } from "../engine";
import { plain, search, type Found } from "../find";
import { actionName, groupName, localizeAction, t, useLanguage, type Key } from "../i18n";
import { SERVICE_NAME, useServices, type ServiceId } from "../services";
import { ALSO_CALLED, askFor, pluginOffers, readyOf } from "../words";
import { Icon } from "./Icon";
import { controlName, useDismiss, type SettingsSection } from "./Panels";
import type { LookPart, ServicesTab } from "./Shell";

/** Where a found thing leads: the window goes there and lights it. */
export type Target =
  | { to: "look"; part: LookPart; show?: string }
  | { to: "settings"; section: SettingsSection; show?: string }
  | { to: "services"; tab: ServicesTab; show?: string }
  | { to: "control"; control: ControlRef }
  | { to: "action"; action: string; group: string }
  | { to: "profile"; id: string }
  | { to: "run"; what: "newProfile" | "profileSettings" | "layout" | "tour" | "build" | "assistant" | "news" };
export type FindGo = (target: Target) => void;
type Item = Found & { target: Target; state?: string; /** The words the place it leads to starts its own search with. */ ask?: [Parameters<typeof askFor>[0], string] };

/** What the settings are called, where they are and what else people call them (`find.<id>` in i18n.ts). */
const SETTINGS: [id: string, title: Key, icon: string, target: Target][] = [
  ["screens", "settings.brightness", "sun", { to: "look", part: "lights", show: "#screen-brightness" }],
  ["leds", "lights.brightness", "sun", { to: "look", part: "lights", show: "#lights-brightness" }],
  ["style", "lights.style", "sun", { to: "look", part: "lights", show: "#lights-style" }],
  ["react", "lights.reactTo", "sun", { to: "look", part: "lights", show: "#lights-react" }],
  ["edge", "profile.edgeTitle", "sun", { to: "look", part: "lights", show: "#look-edge" }],
  ["blank", "screens.after", "moon", { to: "look", part: "lights", show: "#blank-after" }],
  ["dialFace", "screens.dialFace", "gauge", { to: "look", part: "text", show: "#dial-face" }],
  ["iconMaterial", "screens.iconMaterial", "sparkles", { to: "look", part: "text", show: "#icon-material" }],
  ["appIcons", "screens.appIcons", "app-window", { to: "look", part: "text", show: "#app-icons" }],
  ["scenes", "effects.title", "sparkles", { to: "look", part: "scenes" }],
  ["keys", "look.keysMore", "palette", { to: "look", part: "scenes", show: "#look-keys > summary" }],
  ["saver", "saver.title", "moon", { to: "look", part: "saver" }],
  ["saverAfter", "screens.saverAfter", "moon", { to: "look", part: "saver", show: "#saver-after" }],
  ["music", "music.title", "music", { to: "look", part: "lights", show: "#lights-style" }],
  ["motion", "motion.title", "layers", { to: "look", part: "motion" }],
  ["pageMotion", "motion.page", "layers", { to: "look", part: "motion", show: "#motion-page" }],
  ["songMotion", "motion.song", "music", { to: "look", part: "motion", show: "#motion-song" }],
  ["holdTurn", "motion.hold", "volume-2", { to: "look", part: "controls", show: "#motion-hold" }],
  ["catchSound", "motion.catch", "volume-2", { to: "look", part: "controls", show: "#motion-catch" }],
  ["nextKey", "motion.next", "zap", { to: "look", part: "controls", show: "#motion-next" }],
  ["keepPlace", "motion.keep", "bookmark", { to: "look", part: "controls", show: "#motion-keep" }],
  ["moments", "moments.on", "bell", { to: "look", part: "motion", show: "#motion-moments" }],
  ["font", "screens.font", "type", { to: "look", part: "text", show: "#deck-font" }],
  ["date", "screens.date", "type", { to: "look", part: "text", show: "#deck-date" }],
  ["hours", "screens.hours", "clock", { to: "look", part: "text", show: "#deck-hours" }],
  ["connections", "settings.connections", "link", { to: "services", tab: "connections" }],
  ["plugins", "topbar.plugins", "plug", { to: "services", tab: "plugins" }],
  ["installed", "services.installed", "plug", { to: "services", tab: "installed" }],
  ["language", "topbar.language", "globe", { to: "settings", section: "general", show: "#set-language" }],
  ["theme", "settings.appearance", "palette", { to: "settings", section: "general", show: "#set-appearance" }],
  ["switching", "find.switchingTitle", "app-window", { to: "settings", section: "general", show: "#set-switching" }],
  ["startup", "startup.title", "play", { to: "settings", section: "general", show: "#set-startup" }],
  ["folder", "folder.title", "folder", { to: "settings", section: "general", show: "#set-folder" }],
  ["backups", "settings.backups", "archive", { to: "settings", section: "backups" }],
  ["updates", "updates.title", "download", { to: "settings", section: "updates" }],
  ["diagnostics", "diag.title", "gauge", { to: "settings", section: "diagnostics" }],
  ["calibrate", "topbar.calibrate", "crosshair", { to: "settings", section: "diagnostics", show: "#set-calibrate" }],
  ["insights", "insights.title", "eye", { to: "settings", section: "help", show: "#set-insights" }],
  ["help", "settings.help", "info", { to: "settings", section: "help" }],
  ["newProfile", "topbar.newDeck", "plus", { to: "run", what: "newProfile" }],
  ["profileSettings", "topbar.profileSettings", "settings", { to: "run", what: "profileSettings" }],
  ["layout", "stage.editLayout", "layout-grid", { to: "run", what: "layout" }],
  ["tour", "newDeck.tour", "play", { to: "run", what: "tour" }],
  ["build", "assistant.buildYourself", "layers", { to: "run", what: "build" }],
  ["assistant", "place.assistant", "sparkles", { to: "run", what: "assistant" }],
  ["news", "whatsNew.menu", "sparkles", { to: "run", what: "news" }],
];
/** Shown before anything is typed: what an everyday user comes to the window for. */
const FIRST = ["newProfile", "scenes", "screens", "connections", "saver", "calibrate"];

const PART_NAME: Record<LookPart, Key> = { scenes: "effects.title", lights: "settings.lightsScreens", saver: "saver.title", motion: "motion.title", controls: "controls.title", text: "settings.text" };
const SECTION_NAME: Record<SettingsSection, Key> = { general: "settings.general", backups: "settings.backups", updates: "updates.title", diagnostics: "diag.title", help: "settings.help" };
const where = (target: Target): string =>
  target.to === "look" ? `${t("place.look")} › ${t(PART_NAME[target.part])}` : target.to === "settings" ? `${t("topbar.settings")} › ${t(SECTION_NAME[target.section])}` : target.to === "services" ? t("place.services") : "HubDeck";

/** Everything the window can show, by name. */
function useItems(live: LiveState, view: EngineView): Item[] {
  const { lang } = useLanguage();
  const services = useServices();
  return useMemo(() => {
    const out: Item[] = SETTINGS.map(([id, title, icon, target], order) => ({ id: `set:${id}`, title: t(title), where: where(target), words: t(`find.${id}` as Key), icon, order, target }));
    for (const id of Object.keys(services) as ServiceId[])
      out.push({ id: `svc:${id}`, title: SERVICE_NAME[id], where: t("place.services"), words: t("find.service"), icon: "link", order: 50, target: { to: "services", tab: "connections", show: `#svc-${id}` }, state: services[id] === "on" ? t("connections.stateConnected") : services[id] === "set" ? t("connections.stateSet") : t("connections.stateOff") });
    // what the controls of this profile's page do now
    const page = view.state?.page ?? null;
    const actions = new Map((view.catalog?.actions ?? []).map((a) => [a.id, a]));
    for (const m of live.deck.modules) {
      const count = { keys: 15, faders: 5, knobs: 3, rollers: 2, dial: 1, base: 0 }[m.kind];
      for (let i = m.first ?? 0; i < (m.first ?? 0) + count; i++) {
        const b = view.profile?.controls[controlId(m.kind, i, m.kind === "keys" ? page : null)];
        if (!b) continue;
        const c: ControlRef = { module: m.id, kind: m.kind, index: i };
        const def = actions.get(b.action);
        const does = def ? actionName(def) : "";
        const label = b.look?.label?.replace(/\s+/g, " ").trim();
        out.push({ id: `ctl:${m.id}.${i}`, title: label || does || controlName(c), where: `${controlName(c)} · ${view.profile?.name ?? ""}`, words: `${does} ${def?.name ?? ""} ${def ? groupName(def.group) : ""}`, icon: "pointer", order: 100 + i, target: { to: "control", control: c } });
      }
    }
    for (const p of view.state?.profiles ?? []) if (!p.draft) out.push({ id: `prof:${p.id}`, title: p.name, where: t("find.profile"), words: p.apps.join(" "), icon: "layers", order: 200, target: { to: "profile", id: p.id } });
    for (const a of offeredActions(view.catalog)) {
      const l = localizeAction(a);
      out.push({ id: `act:${a.id}`, title: l.name, where: `${t("find.action")} · ${l.group}`, words: `${a.name} ${a.group} ${ALSO_CALLED[a.id] ?? ""}`, icon: "zap", order: 300, target: { to: "action", action: a.id, group: l.group } });
    }
    for (const { row, def, words } of readyOf(offeredActions(view.catalog))) out.push({ id: `act:${row}`, title: def.name, where: `${t("find.action")} · ${groupName(def.group)} › ${actionName(def)}`, words, icon: "zap", order: 299, target: { to: "action", action: row, group: groupName(def.group) }, ask: ["actions", def.name] });
    for (const th of THEMES) if (!PRESETS_HIDDEN.has(th.id) && canRun(th, [])) out.push({ id: `scene:${th.id}`, title: themeTitle(th.id), where: t("find.scene"), icon: "sparkles", order: 400, target: { to: "look", part: "scenes", show: `[data-scene="${th.id}"]` } });
    return out;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lang, services, live.deck.modules, view.profile, view.state?.profiles, view.state?.page, view.catalog]);
}

/** What HubDeck has nothing of its own for: the plugin that was tried and works, else a way to look among all of them. A key,
 * a profile or a setting that has the word is no answer to it: with a key named Discord the plugin is still worth a line. */
function withPlugins(found: Item[], offers: ReturnType<typeof pluginOffers>, query: string): Item[] {
  if (found.some((x) => /^(act|svc):/.test(x.id))) return found;
  const target: Target = { to: "services", tab: "plugins" };
  const known = search(offers, query, 1).map((o): Item => ({ ...o, where: t("find.plugin"), target, ask: ["plugins", o.plugin.name] }));
  const named = found.filter((x) => plain(x.title).includes(plain(query.trim())));
  if (known.length || found.length) return [...named, ...known, ...found.filter((x) => !named.includes(x))];
  return query.trim().length > 2 ? [{ id: "plug:look", title: t("find.lookPlugins", { query: query.trim() }), where: t("topbar.plugins"), icon: "plug", order: 0, target, ask: ["plugins", query.trim()] }] : [];
}

/** One search over the whole window, in the middle of the bar and under Ctrl+K (an outside look at the window, 2026-12-21:
 * three searches each looked for something else, and none for a setting). */
export function Finder({ live, view, go }: { live: LiveState; view: EngineView; go: FindGo }) {
  useLanguage();
  const items = useItems(live, view);
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const close = useCallback(() => (setOpen(false), setQuery(""), setAt(0)), []);
  useDismiss(open, box, close);
  const mac = /Mac/i.test(navigator.platform || navigator.userAgent);
  useEffect(() => {
    const show = () => (input.current?.focus(), input.current?.select(), setOpen(true));
    const key = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "k") return;
      e.preventDefault();
      show();
    };
    window.addEventListener("keydown", key);
    window.addEventListener("hubdeck:open-search", show);
    return () => (window.removeEventListener("keydown", key), window.removeEventListener("hubdeck:open-search", show));
  }, []);
  const offers = useMemo(() => pluginOffers(view.catalog?.actions ?? []), [view.catalog]);
  const found = query.trim() ? withPlugins(search(items, query), offers, query) : FIRST.map((id) => items.find((x) => x.id === `set:${id}`)).filter((x): x is Item => !!x);
  // a word that finds nothing, once it stands for a while: only that it was so, never the word
  const nothing = open && query.trim().length > 2 && !found.some((x) => !x.id.startsWith("plug:"));
  useEffect(() => {
    if (!nothing) return;
    const id = window.setTimeout(() => api.insightsStep("search.none"), 1500);
    return () => window.clearTimeout(id);
  }, [nothing]);
  const pick = (x: Item | undefined) => {
    if (!x) return;
    if (query.trim()) api.insightsStep(x.id.startsWith("plug:") ? "search.plugin" : "search.picked");
    if (x.ask) askFor(...x.ask);
    close();
    input.current?.blur();
    go(x.target);
  };
  return (
    <div className={`finder${open ? " is-open" : ""}`} ref={box}>
      <div className="search">
        <Icon name="search" />
        <input
          id="find"
          ref={input}
          className="input"
          role="combobox"
          aria-expanded={open}
          aria-controls="find-list"
          aria-activedescendant={open && found[at] ? `find-${at}` : undefined}
          autoComplete="off"
          placeholder={t("find.placeholder")}
          aria-label={t("find.placeholder")}
          value={query}
          onFocus={() => setOpen(true)}
          onChange={(e) => (setQuery(e.target.value), setAt(0), setOpen(true))}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              const next = (at + (e.key === "ArrowDown" ? 1 : found.length - 1)) % Math.max(1, found.length);
              setAt(next);
              document.getElementById(`find-${next}`)?.scrollIntoView({ block: "nearest" });
            } else if (e.key === "Enter") {
              e.preventDefault();
              pick(found[at]);
            } else if (e.key === "Escape") {
              e.stopPropagation();
              close();
              input.current?.blur();
            }
          }}
        />
        <kbd>{mac ? "⌘K" : "Ctrl K"}</kbd>
      </div>
      {open && (
        <div className="popover find-pop">
          <div id="find-list" role="listbox" aria-label={t("find.placeholder")}>
            {found.map((x, i) => (
              <button key={x.id} id={`find-${i}`} role="option" aria-selected={i === at} tabIndex={-1} className={`find-row${i === at ? " is-at" : ""}`} onPointerMove={() => setAt(i)} onClick={() => pick(x)}>
                <Icon name={x.icon} />
                <span className="grow">
                  <b>{x.title}</b>
                  <small>{x.where}</small>
                </span>
                {x.state && <span className="pill">{x.state}</span>}
              </button>
            ))}
            {(!found.length || found[0].id === "plug:look") && <p className="help">{t("find.none", { query: query.trim() })}</p>}
          </div>
        </div>
      )}
    </div>
  );
}
