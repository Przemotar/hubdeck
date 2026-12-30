import { useEffect, useRef, useState } from "react";
import type { ModuleKind } from "../deck";
import { api, type ActionDef, type Binding, type EngineView, type Gesture, newPluginIds, onNewPlugins, pluginGroup, pressable } from "../engine";
import { groupName as localizeGroup, localizeAction, t, type Key } from "../i18n";
import { needsSignIn, SERVICE_MARK, SERVICE_NAME, serviceOf, useServices, type ServiceId, type ServiceState } from "../services";
import { search } from "../find";
import { ALSO_CALLED, askedFor, askFor, onAsked, pluginOffers, readyOf } from "../words";
import { Icon } from "./Icon";
import { ACTION_MIME } from "./DeckView";
import { ideasIn, type Idea } from "../ideas";
import { getLanguage } from "../i18n";

/** One hue per action group for the icon tiles (by the English group name). */
const GROUP_HUES: Record<string, string> = {
  System: "#8b7cf6",
  Media: "#3ecf8e",
  Audio: "#38bdf8",
  OBS: "#ecc94b",
  Spotify: "#1ed760",
  Twitch: "#a970ff",
  Streamlabs: "#80f5d2",
  "Home Assistant": "#41bdf5",
  Lamps: "#ffd166",
  MIDI: "#f5a524",
  Joystick: "#f97316",
  HubDeck: "#b2a6ff",
  "Claude Code": "#d97757",
};
export const groupHue = (group: string) => GROUP_HUES[group] ?? Object.entries(GROUP_HUES).find(([g]) => localizeGroup(g) === group)?.[1] ?? "#b2a6ff";

/** What most people give each kind of control first (only the ones that exist and fit are shown). */
const FIRST_PICKS: Record<ModuleKind | "press", string[]> = {
  keys: ["core.launch", "core.hotkey", "core.mic", "core.media", "core.page", "core.clock"],
  dial: ["core.volume", "core.nowPlaying", "core.media", "core.clock", "core.brightness", "core.scroll", "core.nextPage", "core.previousPage"],
  knobs: ["core.volume", "core.brightness", "core.scroll", "core.media", "core.mic", "core.lighting", "core.nextPage", "core.previousPage"],
  faders: ["core.volume", "core.brightness", "core.deckBrightness", "core.lighting", "obs.volume", "midi.cc"],
  rollers: ["core.volume", "core.scroll", "core.media", "core.brightness", "core.seek", "core.lighting", "core.nextPage", "core.previousPage"],
  base: [],
  press: ["core.launch", "core.hotkey", "core.mic", "core.media", "core.page", "core.profile", "core.nextPage", "core.previousPage"],
};

/** What a service's actions need, said where they are picked and on the key: connected, set up, or Connect. */
export function ServiceLine({ id, state, onService }: { id: ServiceId; state: ServiceState; onService?: (id: ServiceId) => void }) {
  return (
    <div className={`svc-line is-${state}`}>
      <span className="svc-dot" />
      <span className="grow">{t(state === "on" ? "services.on" : state === "set" ? "services.set" : "services.needs", { name: SERVICE_NAME[id] })}</span>
      {onService && (
        <button type="button" className={state === "off" ? "tool small primary" : "link-btn"} onClick={() => onService(id)}>
          {t(state === "off" ? "services.connectShort" : "services.change")}
        </button>
      )}
    </div>
  );
}

/** An action's icon tile: a plugin's own picture, else the icon in its group's hue. */
export function ActionIcon({ action, view }: { action: ActionDef; view: EngineView }) {
  if (action.icon.startsWith("data:"))
    return (
      <span className="library-icon is-picture" aria-hidden="true">
        <img src={action.icon} alt="" />
      </span>
    );
  const icon = view.icons.find((i) => i.name === action.icon);
  return <span className="library-icon" aria-hidden="true" style={{ "--h": groupHue(action.group) } as React.CSSProperties} dangerouslySetInnerHTML={{ __html: icon?.svg ?? "" }} />;
}

/**
 * "What should it do?": the one place an action is chosen (owner's pick 1a, 2026-10-16, variant A
 * of docs/FLOWS.md): a search, the first picks for this kind of control, what this deck already
 * does elsewhere, then every group. Only actions that fit the control are offered.
 */
export function ActionChooser({
  view,
  kind,
  gesture,
  fitting,
  current,
  others,
  ideas,
  onPick,
  onCopy,
  onClear,
  onCancel,
  onOpenPlugins,
  browse,
  onIdea,
  focusGroup,
  onService,
}: {
  /** Sign in to a service its actions need, over the window. */
  onService?: (id: ServiceId) => void;
  /** Open this group and show it first, with a hint to drag (a plugin's "Use it"). */
  focusGroup?: string | null;
  /** A key's ideas from other deck owners were picked (shown on keys only). */
  onIdea?: (idea: Idea) => void;
  view: EngineView;
  kind: ModuleKind;
  /** Nothing is selected: every action, to drag onto a control (owner's pick 1a, 2026-10-16). */
  browse?: boolean;
  gesture: Gesture;
  /** The actions that fit this control and gesture, translated. */
  fitting: ActionDef[];
  current?: string;
  /** What other controls of this deck do (copied as they are). */
  others: Binding[];
  /** HubDeck's ideas for this control (drawn by the caller), shown under the first picks. */
  ideas?: React.ReactNode;
  onPick: (def: ActionDef) => void;
  onCopy: (b: Binding) => void;
  onClear?: () => void;
  onCancel?: () => void;
  onOpenPlugins?: () => void;
}) {
  const services = useServices();
  const [query, setQuery] = useState(() => askedFor("actions"));
  useEffect(() => onAsked("actions", setQuery), []);
  const [open, setOpen] = useState<string[]>(focusGroup ? [focusGroup] : []);
  const focusRef = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!focusGroup) return;
    setOpen((o) => (o.includes(focusGroup) ? o : [focusGroup, ...o]));
    setQuery(askedFor("actions"));
    window.setTimeout(() => focusRef.current?.scrollIntoView({ block: "start", behavior: "smooth" }), 50);
  }, [focusGroup]);
  // plugins installed in this session marked New; where they are, at the bottom
  const [fresh, setFresh] = useState<string[]>(() => newPluginIds().map((id) => pluginGroup(view.catalog?.actions ?? [], id)).filter((g): g is string => !!g));
  useEffect(() => onNewPlugins(() => setFresh(newPluginIds().map((id) => pluginGroup(view.catalog?.actions ?? [], id)).filter((g): g is string => !!g))), [view.catalog]);
  useEffect(() => setFresh(newPluginIds().map((id) => pluginGroup(view.catalog?.actions ?? [], id)).filter((g): g is string => !!g)), [view.catalog]);
  // browsing: a click cannot give an action to nothing, so the hint says to drag it (lit 2 s)
  const [nudged, setNudged] = useState(false);
  const choose = (a: ActionDef) => {
    if (!browse) return onPick(a);
    setNudged(true);
    window.setTimeout(() => setNudged(false), 2000);
  };
  const q = query.trim().toLowerCase();
  const raw = new Map((view.catalog?.actions ?? []).map((a) => [a.id, a]));
  // the translated texts and the English ones, and what people call the same thing elsewhere (`words.ts`): the best first,
  // then what only its description has
  const called = (a: ActionDef) => `${raw.get(a.id)?.name ?? ""} ${raw.get(a.id)?.group ?? ""} ${ALSO_CALLED[a.id] ?? ""}`;
  const find = (): { row: string; def: ActionDef }[] => {
    const all = [
      ...readyOf(fitting).filter((r) => !r.press || gesture !== "tap" || pressable(kind)).map((r) => ({ ...r, id: r.row, title: r.def.name, where: r.def.group, icon: "", order: 0 })),
      ...fitting.map((def, i) => ({ row: def.id, def, id: def.id, title: def.name, where: def.group, words: called(def), icon: "", order: 1 + i })),
    ];
    const best = search(all, query, 40);
    return [...best, ...all.filter((x) => !best.includes(x) && x.row === x.def.id && x.def.description.toLowerCase().includes(q))];
  };
  const firsts = (browse ? [] : FIRST_PICKS[gesture === "tap" ? kind : "press"] ?? []).map((id) => fitting.find((a) => a.id === id)).filter((a): a is ActionDef => !!a);
  const all = [...new Set(fitting.map((a) => a.group))];
  // built-in groups first, plugins below them, a new one too (owner's 1b, 2026-10-18); Use it opens it there and scrolls to it
  const groups = all;
  // a plugin's group: its own picture (Stream Deck's CategoryIcon), else its first action's
  const groupPicture = (g: string, items: ActionDef[]) => view.catalog?.groupIcons?.[g] ?? (items[0]?.icon.startsWith("data:") ? items[0].icon : null);
  const nameOf = (b: Binding) => {
    const def = raw.get(b.action);
    return b.look.label || (def ? localizeAction(def).name : b.action);
  };
  // every action can also be dragged onto any control of the drawing, as in other decks' apps
  // (owner's pick 2a, 2026-10-16)
  const drag = (a: ActionDef, row = a.id) => ({
    draggable: true,
    onDragStart: (e: React.DragEvent) => {
      e.dataTransfer.setData(ACTION_MIME, row);
      e.dataTransfer.effectAllowed = "copy";
    },
  });
  const row = (a: ActionDef, id = a.id) => (
    <button key={id} type="button" data-action-row={id} {...drag(a, id)} className={`library-item chooser-item${current === id ? " is-current" : ""}`} title={a.description} onClick={() => choose(a)}>
      <ActionIcon action={a} view={view} />
      <span className="nm">{a.name}</span>
      {current === id ? <span className="tail">✓</span> : needsSignIn(a.id, services) && <span className="tail">{t("services.signIn")}</span>}
    </button>
  );
  const found = q ? find() : [];
  // nothing of HubDeck's own: the plugin that was tried and works, else a look among all of them
  const offer = q.length > 2 && !found.length ? search(pluginOffers(view.catalog?.actions ?? []), query, 1)[0] : undefined;
  const toPlugins = (words: string) => (api.insightsStep("search.plugin"), askFor("plugins", words), onOpenPlugins?.());
  return (
    <div className="chooser" data-guide="chooser">
      <div className="chooser-head">
        <span className="label">{browse ? t("chooser.browseTitle") : t("chooser.title")}</span>
        {onCancel && (
          <button type="button" className="link-btn" onClick={onCancel}>
            {t("chooser.cancel")}
          </button>
        )}
      </div>
      {browse && <p className={`help chooser-browse${nudged ? " is-nudged" : ""}`}>{t("chooser.browseHint")}</p>}
      <div className="search">
        <Icon name="search" />
        <input id="action-search" className="input" placeholder={t("chooser.search", { count: fitting.length })} aria-label={t("library.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      {q ? (
        <div className="chooser-list">
          {found.map((x) => row(x.def, x.row))}
          {found.length === 0 && <p className="help">{t("chooser.noMatch", { query: query.trim() })}</p>}
          {found.length === 0 && onOpenPlugins && q.length > 2 && (
            <button type="button" className="library-item chooser-item" onClick={() => toPlugins(offer?.plugin.name ?? query.trim())}>
              <span className="library-icon" aria-hidden="true">
                <Icon name="plug" />
              </span>
              <span className="nm">{offer ? offer.title : t("find.lookPlugins", { query: query.trim() })}</span>
              {offer && <span className="tail">{t("find.plugin")}</span>}
            </button>
          )}
        </div>
      ) : (
        <>
          {firsts.length > 0 && (
            <>
              <span className="sub-label">{t(gesture === "tap" ? (`chooser.for.${kind}` as Key) : "chooser.for.press")}</span>
              <div className="chooser-firsts">
                {firsts.map((a) => (
                  <button key={a.id} type="button" {...drag(a)} className={`chooser-tile${current === a.id ? " is-current" : ""}`} title={a.description} onClick={() => choose(a)}>
                    <ActionIcon action={a} view={view} />
                    <span className="nm">{a.name}</span>
                  </button>
                ))}
              </div>
            </>
          )}
          {ideas}
          {onIdea && kind === "keys" && gesture === "tap" && !browse && (
            <>
              <span className="sub-label">{t("chooser.fromOthers")}</span>
              <div className="chips-row">
                {ideasIn(getLanguage()).map((idea) => (
                  <button key={idea.id} type="button" className="chip" title={idea.why} onClick={() => onIdea(idea)}>
                    {idea.binding.look.label}
                    {idea.hold && <span className="chip-note">{t("chooser.onHold")}</span>}
                  </button>
                ))}
              </div>
            </>
          )}
          {others.length > 0 && (
            <>
              <span className="sub-label">{t("chooser.onDeck")}</span>
              <div className="chips-row">
                {others.map((b, i) => (
                  <button key={`${b.action}${i}`} type="button" className="chip" title={t("chooser.copy")} onClick={() => onCopy(b)}>
                    {nameOf(b)}
                  </button>
                ))}
              </div>
            </>
          )}
          <span className="sub-label">
            {t("chooser.all")}
            <span className="n">{fitting.length}</span>
          </span>
          <div className="chooser-groups">
            {groups.map((g) => {
              const items = fitting.filter((a) => a.group === g);
              const isOpen = open.includes(g);
              const service = serviceOf(items[0]?.id ?? "");
              const ready = service && services[service];
              return (
                <section key={g} className={`chooser-group${g === focusGroup ? " is-focus" : ""}`} ref={g === focusGroup ? focusRef : undefined}>
                  <button type="button" className="chooser-group-head" aria-expanded={isOpen} onClick={() => setOpen((o) => (isOpen ? o.filter((x) => x !== g) : [...o, g]))}>
                    {groupPicture(g, items) ? (
                      <span className="library-icon is-picture" aria-hidden="true">
                        <img src={groupPicture(g, items)!} alt="" />
                      </span>
                    ) : service ? (
                      <span className="library-icon" aria-hidden="true" style={{ "--h": SERVICE_MARK[service][1] } as React.CSSProperties}>
                        <Icon name={SERVICE_MARK[service][0]} />
                      </span>
                    ) : (
                      <span className="library-icon" aria-hidden="true" style={{ "--h": groupHue(g) } as React.CSSProperties} dangerouslySetInnerHTML={{ __html: view.icons.find((i) => i.name === items[0]?.icon)?.svg ?? "" }} />
                    )}
                    <span className="nm">{g}</span>
                    {fresh.includes(g) && <span className="pill is-new">{t("chooser.new")}</span>}
                    {ready && ready !== "off" && <span className="svc-dot" title={t(ready === "on" ? "connections.stateConnected" : "connections.stateSet")} />}
                    {ready === "off" && !isOpen && <span className="svc-off">{t(needsSignIn(items[0].id, services) ? "services.signIn" : "services.off")}</span>}
                    <span className="n">{items.length}</span>
                    <Icon name={isOpen ? "chevron-down" : "chevron-right"} />
                  </button>
                  {/* an arrow toward the deck, nudging a few times: where the actions go (owner, 2026-10-18) */}
                  {isOpen && g === focusGroup && (
                    <p className="help chooser-focus-hint">
                      <span className="focus-arrow" aria-hidden="true">
                        <Icon name="chevron-left" />
                      </span>
                      {t("chooser.focusHint")}
                    </p>
                  )}
                  {isOpen && service && ready && <ServiceLine id={service} state={ready} onService={onService} />}
                  {isOpen && <div className="chooser-list">{items.map((a) => row(a))}</div>}
                </section>
              );
            })}
          </div>
        </>
      )}
      <div className="row wrap chooser-foot">
        {onClear && (
          <button type="button" className="link-btn" onClick={onClear}>
            {t("chooser.clear")}
          </button>
        )}
        {onOpenPlugins && (
          <button type="button" className="link-btn" onClick={onOpenPlugins}>
            <Icon name="plug" />
            {t("library.morePlugins")}
          </button>
        )}
      </div>
    </div>
  );
}
