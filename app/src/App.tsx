import { iconPacks } from "./iconpacks";
import { KeyStudio } from "./components/KeyStudio";
import { ConfirmHost } from "./components/ConfirmHost";
import { startTransition, useCallback, useEffect, useMemo, useRef, useState } from "react";
import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-sans/600.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/outfit/500.css";
import "@fontsource/outfit/600.css";
import "@fontsource/outfit/700.css";
import "./styles.css";
import "./theme";
import { ofHub, useDeck, type ControlRef } from "./deck";
import { api, saverEnd, showHub, triedPresets, useEngine, useSaverShown } from "./engine";
import { DeckView } from "./components/DeckView";
import { hubName, HubStrip } from "./components/HubStrip";
import { askForChange, ChangeBar, useTip } from "./components/Change";
import { useInsightsAsks } from "./components/Insights";
import { Inspector } from "./components/Inspector";
import type { SettingsSection } from "./components/Panels";
import { DeckLook } from "./components/DeckLook";
import { Bar, LookPlace, Rail, ServicesPlace, type LookPart, type Place, type ProfileMenuState, type ServicesTab } from "./components/Shell";
import type { FindGo } from "./components/Finder";
import { reveal } from "./reveal";
import type { ServiceId } from "./services";
import { Letter } from "./components/Letter";
import { WhatsNew } from "./components/WhatsNew";
import { ArrangePanel, Banner, ControlMenu, BaseTurnPicker, ShareArrangement, ForAppPanel, GalleryPanel, PageBar, PluginFileSheet, ProfilePanel, ServiceSheet, SettingsPanel, Sheet } from "./components/Panels";
import { listen } from "@tauri-apps/api/event";
import { Builder } from "./components/Builder";
import { Tour } from "./components/Tour";
import { askAssistant, AssistantPanel } from "./components/Assistant";
import { Icon } from "./components/Icon";
import { CalibrationPanel } from "./components/Calibration";
import { detachedKinds, placeModules, placementKey, usePlacements } from "./layout";
import { clearIdentify, identifyModule } from "./identify";
import { useEditing } from "./editing";
import { BUILT_IN_LANGUAGES, setLanguage, storedLanguageFile, t, useLanguage, type Key } from "./i18n";
import { demoParam } from "./demo/params";

// `?demo&panel=profile|settings|connections|plugins|installed|assistant|calibrate` opens a place or a panel at start, `&look=scenes|lights|...`
// a part of Look (screenshots)
const DEMO_PANEL = demoParam("panel");
// `&select=keys.6` (or `dial`, `knobs.1`...) selects that control at start
const DEMO_SELECT = demoParam("select");

export default function App() {
  const { lang } = useLanguage();
  // a language file picked last time: read it once (the window is in English until then)
  useEffect(() => {
    const code = storedLanguageFile();
    if (code && BUILT_IN_LANGUAGES[code]) BUILT_IN_LANGUAGES[code].load().then((file) => setLanguage(code, file), () => {});
    else if (code && "__TAURI_INTERNALS__" in window) api.languageFile(code).then((file) => setLanguage(code, file), () => {});
  }, []);
  // the deck shows some words itself (the dial gallery): in the window's language
  useEffect(() => {
    if ("__TAURI_INTERNALS__" in window) api.languageSet(lang).catch(() => {});
  }, [lang]);
  const all = useDeck();
  // the hub shown large, by its id; null = the first one. Look, the tour, the builder and the assistant are about it, too
  const [hub, setHub] = useState<string | null>(null);
  const live = useMemo(() => ofHub(all, hub), [all, hub]);
  const shown = live.deck.shown;
  showHub(shown);
  const view = useEngine(shown);
  const saverOn = !!useSaverShown();
  // using the window is using HubDeck: it ends a screensaver and keeps the next one from starting
  // (owner, 2026-10-30: the deck's screensaver ran on while he worked in the window, and Deck look
  // then showed it instead of the preset he tried); a touch is sent at most every 20 s while none runs
  const saverOnRef = useRef(saverOn);
  saverOnRef.current = saverOn;
  useEffect(() => {
    let last = 0;
    const touch = () => {
      const now = Date.now();
      if (saverOnRef.current || now - last > 20_000) {
        last = now;
        saverEnd();
      }
    };
    window.addEventListener("pointerdown", touch, true);
    window.addEventListener("keydown", touch, true);
    return () => (window.removeEventListener("pointerdown", touch, true), window.removeEventListener("keydown", touch, true));
  }, []);
  const [selected, setSelected] = useState<ControlRef | null>(null);
  const [arranging, setArranging] = useState(false);
  const [profileOpen, setProfileOpen] = useState(DEMO_PANEL === "profile");
  const [calibrating, setCalibrating] = useState(DEMO_PANEL === "calibrate");
  // the full key editor, on one key (owner's "2 a", 2026-10-25)
  const [studio, setStudio] = useState<string | null>(null);
  // it holds one profile's key: when the deck goes to another profile it closes (it wrote that key's look
  // into the other profile, 2026-12-17)
  useEffect(() => setStudio(null), [view.profile?.id]);
  // the places of the window (owner, 2026-12-21, the rail on the left) and where in each
  const [place, setPlace] = useState<Place>(
    demoParam("look") ? "look" : DEMO_PANEL === "settings" ? "settings" : ["connections", "plugins", "installed"].includes(DEMO_PANEL ?? "") ? "services" : DEMO_PANEL === "assistant" ? "assistant" : "deck",
  );
  const [lookPart, setLookPart] = useState<LookPart>((demoParam("look") as LookPart | null) ?? "scenes");
  const [settingsSection, setSettingsSection] = useState<SettingsSection>("general");
  const [servicesTab, setServicesTab] = useState<ServicesTab>(DEMO_PANEL === "plugins" || DEMO_PANEL === "installed" ? DEMO_PANEL : "connections");
  // one service's sign-in, opened from the key or the list that needs it
  const [service, setService] = useState<ServiceId | null>(null);
  // the action list open at a group: a plugin's after "Use it", or an action's found in the search
  const [focusActions, setFocusActions] = useState<{ plugin?: string; group?: string; at: number } | null>(null);
  const [galleryOpen, setGalleryOpen] = useState(DEMO_PANEL === "gallery");
  const [profileMenu, setProfileMenu] = useState<ProfileMenuState>(DEMO_PANEL === "profiles" ? "list" : DEMO_PANEL === "new" ? "new" : null);
  const [forAppOpen, setForAppOpen] = useState(DEMO_PANEL === "forapp");
  // the mixer of elements, where scenes are made (the dev app only, DeckLook.tsx)
  const [elements, setElements] = useState(false);
  const go = useCallback((to: Place) => {
    setPlace(to);
    api.insightsPlace(to).catch(() => {});
    setElements(false);
    setProfileMenu(null);
  }, []);
  // What's new leads to the panel beside the deck, by the page of it
  useEffect(() => {
    const parts = ([["change", "start"], ["can", "can"]] as const).map(([name, page]) => [`hubdeck:open-${name}`, () => (setSelected(null), go("deck"), askForChange(page))] as const);
    parts.forEach(([name, open]) => window.addEventListener(name, open));
    return () => parts.forEach(([name, open]) => window.removeEventListener(name, open));
  }, [go]);
  // a profile just made for an app: the inspector suggests next steps until something is picked
  const [fresh, setFresh] = useState<string | null>(DEMO_PANEL === "fresh" ? "demo-obs" : null);
  const { saved, save } = usePlacements();
  const [toast, setToast] = useState<string | null>(null);
  const toastTimer = useRef<number | undefined>(undefined);
  const notify = useCallback((text: string, ms = 2500) => {
    setToast(text);
    window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), ms);
  }, []);
  const { dropAction, moveKey, openControl, copy, paste, pasteLook, clear, isSet, canPaste, opensPage, undo } = useEditing(view, selected, notify);
  // a ready-made profile tried and left without Add (Back, or another profile picked) is thrown away
  const tried = useRef<string | null>(null);
  useEffect(() => {
    // (of all hubs: another one picked in the window ends no try)
    const now = view.whole?.trying ?? null;
    const was = tried.current;
    tried.current = now;
    if (was && was !== now && triedPresets.has(was)) {
      triedPresets.delete(was);
      if (view.whole?.profiles.some((p) => p.id === was && p.draft)) api.settleDraft(was, false).catch(() => {});
    }
  }, [view.whole?.trying, view.whole?.profiles]);
  // a control's right-click menu (owner's 1a, 2026-10-20)
  const [ctlMenu, setCtlMenu] = useState<{ c: ControlRef; x: number; y: number } | null>(null);
  // a control picked in the window is to be edited: whatever covers the inspector goes away
  const showInspector = () => {
    setProfileOpen(false);
    setGalleryOpen(false);
    setForAppOpen(false);
  };
  useEffect(() => {
    if (!DEMO_SELECT || selected) return;
    const [kind, index] = DEMO_SELECT.split(".");
    const m = live.deck.modules.find((x) => x.kind === kind);
    if (m) setSelected({ module: m.id, kind: m.kind, index: Number(index ?? 0) } as ControlRef);
  }, [live.deck.modules, selected]);
  // module kinds the user has (attached and owned), so presets come adapted to them
  // (of several hubs those of the one shown)
  const kinds = [...new Set([...live.deck.modules.filter((m) => m.kind !== "base").map((m) => m.kind), ...detachedKinds(live.deck.modules, saved, live.deck.elsewhere)])];

  // "Build my deck step by step" (layout A): a page of its own
  const [builderOpen, setBuilderOpen] = useState(DEMO_PANEL === "builder");
  // the tour (show, then ask, then build): a page of its own
  const [tourOpen, setTourOpen] = useState(DEMO_PANEL === "tour");
  // the first start goes straight into the tour, from its desk check (owner's pick 1a,
  // 2026-10-14); Edit layout from there comes back to it when done
  // plugin files opened with HubDeck (a double click, Open with) or dropped on the window: one at a
  // time, each asked about before it installs
  const [pluginFiles, setPluginFiles] = useState<string[]>(DEMO_PANEL === "pluginfile" ? ["C:\\Users\\you\\Downloads\\com.fredemmott.audiooutputswitch.streamDeckPlugin"] : []);
  const [dropping, setDropping] = useState(false);
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    // a Stream Deck icon pack (double click, Open with, dropped) goes in at once: pictures only
    const isPack = (p: string) => /\.streamdeckiconpack$/i.test(p);
    const addPacks = (files: string[]) => {
      for (const f of files.filter(isPack)) iconPacks.install(f).then((p) => notify(t("icons.packAdded", { name: p.name }), 6000), (e) => notify(String(e)));
    };
    const add = (all: string[]) => {
      addPacks(all);
      const files = all.filter((f) => !isPack(f));
      if (files.length > 0) setPluginFiles((now) => [...now, ...files.filter((f) => !now.includes(f))]);
    };
    const take = () => api.sdOpened().then(add, () => {});
    take();
    const none = () => () => {};
    const offOpened = listen("engine://plugin-file", take).catch(none);
    const isPlugin = (p: string) => /\.(streamdeckplugin|streamdeckiconpack|zip)$/i.test(p);
    // a plugin file dropped on the window, through the window's own drag and drop: the system's
    // (Tauri's dragDropEnabled) stops actions being dragged onto keys on Windows (owner found it,
    // 2026-10-18), so the file's bytes go to the engine, which keeps them in a temp file
    const files = (e: DragEvent) => e.dataTransfer?.types.includes("Files") ?? false;
    let depth = 0;
    const enter = (e: DragEvent) => {
      if (!files(e)) return;
      depth++;
      setDropping(true);
    };
    const over = (e: DragEvent) => {
      if (files(e)) e.preventDefault();
    };
    const leave = (e: DragEvent) => {
      if (files(e) && --depth <= 0) (depth = 0), setDropping(false);
    };
    const drop = (e: DragEvent) => {
      if (!files(e)) return;
      e.preventDefault();
      depth = 0;
      setDropping(false);
      for (const f of [...(e.dataTransfer?.files ?? [])].filter((f) => isPlugin(f.name))) {
        f.arrayBuffer().then((b) => api.sdDropFile(f.name, new Uint8Array(b))).then((path) => add([path]), () => {});
      }
    };
    window.addEventListener("dragenter", enter);
    window.addEventListener("dragover", over);
    window.addEventListener("dragleave", leave);
    window.addEventListener("drop", drop);
    const offDrop = Promise.resolve(() => {
      window.removeEventListener("dragenter", enter);
      window.removeEventListener("dragover", over);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("drop", drop);
    });
    return () => {
      offOpened.then((f) => f());
      offDrop.then((f) => f());
    };
  }, []);
  const tip = useTip();
  const asks = useInsightsAsks();
  const setupPending = !!view.state && !view.state.onboarded;
  // the first start stays on its page until it is left: the deck is saved (and the first start over) before its last words
  useEffect(() => {
    if (setupPending) setTourOpen(true);
  }, [setupPending]);
  const tourShown = (tourOpen || setupPending) && !arranging && !builderOpen;
  // leaving arrange mode confirms every module as it is shown, touched or not
  const toggleArrange = () => {
    if (arranging) {
      for (const p of placeModules(live.deck.modules, saved)) {
        const key = placementKey(p.module);
        if (key && p.source !== "user") save(key, { col: p.col, row: p.row, rotation: p.rotation });
      }
    }
    setArranging(!arranging);
  };

  // while arranging, mark every control on the hardware (numbers, arrow, LED colors);
  // when arranging ends the engine draws the profile again
  const moduleIds = all.deck.modules.map((m) => m.id).join(",");
  useEffect(() => {
    if (!arranging) {
      // LEDs back to the default effect; keys and dial are redrawn by the engine
      all.deck.modules.filter((m) => m.kind === "knobs" || m.kind === "faders").forEach((m) => clearIdentify(m).catch(() => {}));
      if ("__TAURI_INTERNALS__" in window) api.redraw().catch(() => {});
      return;
    }
    all.deck.modules.forEach((m) => identifyModule(m).catch((e) => console.error("identify", m.id, e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [arranging, moduleIds]);

  const hubOf = (c: ControlRef) => all.deck.modules.find((m) => m.id === c.module)?.hub ?? null;
  // touching a control on the hardware selects it, so you can find a key by pressing it
  useEffect(() => {
    if (live.lastTouched) {
      const touched = live.lastTouched;
      const on = hubOf(touched);
      // another hub touched: the window goes to it, but not away from a field being typed in
      // nor out of the tour or the builder, which are about one hub
      if (on && on !== shown && (tourShown || builderOpen)) return;
      if (on && on !== shown && document.activeElement?.matches("input:not([type=checkbox], [type=radio], [type=range], [type=color]), textarea")) return;
      // after the deck's drawing: the control's panel is heavy and the first move of a fader
      // waited for it (2026-10-15)
      startTransition(() => {
        if (on) setHub(on);
        setSelected(touched);
        setProfileOpen(false);
      });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [live.lastTouched]);

  // "Show" on the made-by-itself banner: the list opens and the first new profile is lit (owner, 2026-10-22:
  // the click looked dead when the list was open already)
  const showProfiles = (ids: string[]) => {
    setProfileMenu("list");
    void reveal(ids.map((id) => `.prow[data-profile="${CSS.escape(id)}"]`).join(", "));
  };

  // Escape on the deck: back to the action list, unless something over it or a field takes the key
  useEffect(() => {
    // the key's full editor has its own Escape: letting go of the key here drew it anew in the middle of the event, and its
    // listener was taken off before its turn (the editor stayed open)
    if (studio || (place !== "deck" && place !== "assistant")) return;
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || document.querySelector(".popover, .sheet, .sheet-backdrop, .confirm, .wn")) return;
      if ((e.target as HTMLElement | null)?.closest?.("input, select, textarea")) return (e.target as HTMLElement).blur();
      setSelected(null);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [place, studio]);

  /** Where a found thing leads: there, lit. */
  const find: FindGo = (x) => {
    setStudio(null);
    if (x.to === "look") return setLookPart(x.part), go("look"), void (x.show && reveal(x.show));
    if (x.to === "settings") return setSettingsSection(x.section), go("settings"), void (x.show && reveal(x.show));
    if (x.to === "services") return setServicesTab(x.tab), go("services"), void (x.show && reveal(x.show).then((ok) => ok && document.querySelector<HTMLDetailsElement>(`details${x.show}`)?.setAttribute("open", "")));
    if (x.to === "profile") return void api.activate(x.id), go("deck");
    if (x.to === "control") return go("deck"), setHub(hubOf(x.control)), setSelected(x.control), showInspector();
    if (x.to === "action") return go("deck"), setSelected(null), showInspector(), setFocusActions({ group: x.group, at: Date.now() }), void reveal(`[data-action-row="${CSS.escape(x.action)}"]`);
    if (x.what === "newProfile") return setProfileMenu("new");
    if (x.what === "profileSettings") return setProfileOpen(true);
    if (x.what === "layout") return go("deck"), void (arranging || toggleArrange());
    if (x.what === "tour") return setTourOpen(true);
    if (x.what === "build") return setBuilderOpen(true);
    if (x.what === "news") return void window.dispatchEvent(new CustomEvent("hubdeck:whats-new"));
    go(x.what);
  };
  const plain = tourShown || builderOpen;
  useEffect(() => {
    if (shown) api.hubShown(shown);
  }, [shown]);
  const hubAt = all.deck.hubs?.findIndex((h) => h.id === shown) ?? -1;
  const hubState = view.whole?.hubs?.[hubAt];
  const showControl = (id: string) => {
    const [page, own] = id.includes("/") ? id.split("/") : [null, id];
    const [kind, n] = own.split(":")[0].split("."), index = Number(n ?? 0);
    const m = [...live.deck.modules].filter((x) => x.kind === kind && (x.first ?? 0) <= index).sort((a, b) => (b.first ?? 0) - (a.first ?? 0))[0];
    if (!m) return;
    go("deck");
    if (page !== (view.state?.page ?? null)) api.setPage(page).catch(() => {});
    setSelected({ module: m.id, kind: m.kind, index } as ControlRef);
  };
  const pickHub = (id: string) => (setHub(id), setSelected(null));
  const strip = all.deck.hubs && <HubStrip deck={all.deck} states={view.whole?.hubs} saved={saved} shown={shown} onPick={pickHub} />;
  const openTour = () => (setTourOpen(true), setGalleryOpen(false), setForAppOpen(false), setProfileOpen(false));
  const openPlugins = () => (setServicesTab("plugins"), go("services"));
  return (
    <div className={`app${plain ? "" : " has-rail"}`}>
      {!plain && <Rail place={place} onGo={(to) => (setStudio(null), go(to))} onUpdate={() => (setSettingsSection("updates"), go("settings"), void reveal("#set-updates"))} />}
      <Bar
        live={live}
        modules={all.deck.modules}
        view={view}
        plain={plain}
        kinds={kinds}
        menu={profileMenu}
        onMenu={setProfileMenu}
        onFind={find}
        onOpenProfile={() => (setProfileOpen(true), setGalleryOpen(false))}
        onTour={openTour}
        onForApp={() => (setForAppOpen(true), setGalleryOpen(false), setProfileOpen(false))}
        onAssistant={() => go("assistant")}
      />
      <Banner
        live={live}
        view={view}
        onOpenProfiles={showProfiles}
        onShow={showControl}
        onOpenConnections={() => (setServicesTab("connections"), go("services"), void reveal("#svc-apps"))}
      />
      {tourShown ? (
        <main className="workspace">
          <Tour
            live={live}
            view={view}
            saved={saved}
            onPlace={save}
            deskCheck={setupPending}
            onArrange={toggleArrange}
            // "Change something" stands beside the deck when nothing is chosen
            onClose={() => (setTourOpen(false), setSelected(null), go("deck"), showInspector())}
          />
        </main>
      ) : builderOpen ? (
        <main className="workspace">
          <Builder live={live} view={view} saved={saved} onPlace={save} onClose={() => setBuilderOpen(false)} />
        </main>
      ) : studio ? (
        <main className="workspace">
          <KeyStudio view={view} control={studio} onClose={() => setStudio(null)} />
        </main>
      ) : elements && place === "look" ? (
        <main className="workspace">
          <DeckLook
            view={view}
            keysModule={[...live.deck.modules].filter((m) => m.kind === "keys").sort((a, b) => (a.first ?? 0) - (b.first ?? 0))[0]?.id}
            keysCount={Math.max(15, ...live.deck.modules.filter((m) => m.kind === "keys").map((m) => (m.first ?? 0) + 15))}
            keysTurn={(placeModules(live.deck.modules, saved).find((p) => p.module.kind === "keys")?.rotation ?? 0) + live.deck.turn}
            onClose={() => setElements(false)}
          />
        </main>
      ) : place === "look" && !calibrating && !arranging ? (
        <LookPlace
          part={lookPart}
          onPart={setLookPart}
          view={view}
          strip={strip}
          hub={hubAt > 0 && hubState ? { id: hubState.id, first: hubName(all.deck.hubs![0], 0), own: hubState.own } : null}
          slowed={hubState?.slowed}
          onUndo={undo}
          onElements={import.meta.env.DEV ? () => setElements(true) : undefined}
          deck={
            // a press on a key here is a press for the scene: its answer shows on the deck and in the drawing
            <DeckView live={live} selected={null} onSelect={(c) => c.kind === "keys" && api.effectsPress(c.index % 15).catch(() => {})} onEdge={() => (setLookPart("lights"), void reveal("#look-edge"))} saved={saved} onPlace={save} arranging={false} profile={view.profile} page={view.state?.page ?? null} />
          }
        />
      ) : place === "services" && !calibrating && !arranging ? (
        <ServicesPlace tab={servicesTab} onTab={setServicesTab} view={view} onUse={(id) => (go("deck"), setSelected(null), setFocusActions({ plugin: id, at: Date.now() }))} />
      ) : place === "settings" && !calibrating && !arranging ? (
        <main className="workspace">
          <SettingsPanel live={all} view={view} section={settingsSection} onSection={setSettingsSection} onCalibrate={() => setCalibrating(true)} onTour={openTour} onBuild={() => setBuilderOpen(true)} />
        </main>
      ) : (
      <main className={`workspace${arranging ? " is-arranging" : ""}`}>
        {place === "assistant" && !arranging && !calibrating && (
          <aside className="library" aria-label={t("assistant.title")}>
            <AssistantPanel view={view} onTour={openTour} onBuild={() => setBuilderOpen(true)} />
          </aside>
        )}
        <section className="center">
          {strip}
          <div className="stage-bar">
            {!arranging && live.deck.modules.some((m) => m.kind === "keys") && <PageBar view={view} />}
            <span className="spacer" />
            {/* a draft the assistant or the user put on the deck for a try: say so, and the way back */}
            {view.state?.trying && !view.state.change && (
              <span className="chip is-trying" role="status">
                <Icon name="play" />
                {view.state.comparing
                  ? t("assistant.comparingBar", { n: view.state.comparing[0], count: view.state.comparing[1] })
                  : t("assistant.tryingBar", { name: view.state.profiles.find((p) => p.id === view.state?.trying)?.name ?? "" })}
                {triedPresets.has(view.state.trying) && (
                  <button className="link-btn" onClick={() => {
                      // out of the tried set first: the end of the try must not throw it away
                      const id = view.state!.trying!;
                      triedPresets.delete(id);
                      api.settleDraft(id, true).catch((e) => notify(String(e)));
                    }}>
                    {t("stage.addProfile")}
                  </button>
                )}
                <button className="link-btn" onClick={() => api.tryProfile(null)}>
                  {t("assistant.back")}
                </button>
              </span>
            )}
            {/* the deck shows its screensaver; the window shows the keys, says so, and can end it */}
            {saverOn && (
              <span className="chip" role="status">
                <Icon name="sparkles" />
                {t("stage.saverOn")}
                <button className="link-btn" onClick={() => saverEnd()}>
                  {t("stage.saverEnd")}
                </button>
              </span>
            )}
            {!arranging && !calibrating && (selected || view.state?.change) && (
              <button className="chip change-chip" onClick={() => setSelected(null)}>
                <Icon name="sparkles" />
                {t("change.open")}
                {(tip || asks) && <i className="chip-dot" role="img" aria-label={t("tip.waits")} />}
              </button>
            )}
            {live.deck.modules.length > 0 && (
              <button className={`chip layout-chip${arranging ? " is-active" : ""}`} onClick={toggleArrange} title={t("stage.editLayoutHelp")}>
                <Icon name={arranging ? "check" : "layout-grid"} />
                {arranging ? t("stage.doneLayout") : t("stage.editLayout")}
              </button>
            )}
          </div>
          <ChangeBar view={view} onError={notify} />
          <div className="deck-area">
          <DeckView
            live={live}
            selected={selected}
            onSelect={(c) => {
              setSelected(c);
              showInspector();
              // a click on the deck in the window is a touch: the screensaver ends
              if (saverOn) saverEnd();
            }}
            saved={saved}
            onPlace={save}
            arranging={arranging}
            onEdge={() => (setLookPart("lights"), go("look"), void reveal("#look-edge"))}
            onDeselect={() => setSelected(null)}
            profile={view.profile}
            page={view.state?.page ?? null}
            onDropAction={(c, action) => {
              setSelected(c);
              showInspector();
              dropAction(c, action);
            }}
            onMoveKey={(from, to) => {
              moveKey(from, to);
              setSelected(to);
            }}
            onOpenControl={openControl}
            onControlMenu={(c, x, y) => setCtlMenu({ c, x, y })}
          />
          {ctlMenu && (
            <ControlMenu
              title={`${t(`control.${ctlMenu.c.kind}` as Key)}${ctlMenu.c.kind === "dial" && ctlMenu.c.index === 0 ? "" : ` ${ctlMenu.c.index + 1}`}`}
              x={ctlMenu.x}
              y={ctlMenu.y}
              isSet={isSet(ctlMenu.c)}
              canPaste={canPaste()}
              opensPage={opensPage(ctlMenu.c)}
              onCopy={() => copy(ctlMenu.c)}
              onPaste={() => paste(ctlMenu.c)}
              onPasteLook={() => pasteLook(ctlMenu.c)}
              onClear={() => clear(ctlMenu.c)}
              onOpenPage={() => openControl(ctlMenu.c)}
              onClose={() => setCtlMenu(null)}
            />
          )}
          {arranging && <BaseTurnPicker live={live} />}
          {arranging && <ShareArrangement live={live} saved={saved} />}
          </div>
          {toast && (
            <div className="toast" role="status">
              {toast}
            </div>
          )}
        </section>
        {calibrating ? (
          <CalibrationPanel onClose={() => setCalibrating(false)} turn={(placeModules(live.deck.modules, saved).find((p) => p.module.kind === "keys")?.rotation ?? 0) + live.deck.turn} />
        ) : arranging ? (
          <ArrangePanel onDone={toggleArrange} live={live} saved={saved} onPlace={save} />
        ) : (
          <Inspector
            live={live}
            selected={selected}
            view={view}
            fresh={!!fresh && fresh === view.state?.active}
            onDismissFresh={() => setFresh(null)}
            onOpenPlugins={openPlugins}
            focusActions={focusActions}
            onOpenStudio={setStudio}
            onBack={() => setSelected(null)}
            onService={setService}
            onForApp={() => (setForAppOpen(true), setGalleryOpen(false), setProfileOpen(false))}
            onAsk={(text) => (go("assistant"), askAssistant(text))}
            onGoTo={(p) => (p === "services" ? go("services") : (setLookPart(p), go("look")))}
            onMoments={() => find({ to: "look", part: "motion", show: "#motion-moments" })}
          />
        )}
      </main>
      )}
      {/* panels open over the window, so a touch on a control still shows its editor (docs/FLOWS.md, difference 4) */}
      {!tourShown && !arranging && !calibrating && (forAppOpen || galleryOpen || profileOpen) && (
        <Sheet onClose={() => (setForAppOpen(false), setGalleryOpen(false), setProfileOpen(false))}>
          {forAppOpen ? (
            <ForAppPanel view={view} kinds={kinds} onClose={() => setForAppOpen(false)} onMade={(id) => (setForAppOpen(false), setFresh(id), setSelected(null), go("deck"))} />
          ) : galleryOpen ? (
            <GalleryPanel live={live} saved={saved} onClose={() => setGalleryOpen(false)} />
          ) : (
            <ProfilePanel view={view} onClose={() => setProfileOpen(false)} />
          )}
        </Sheet>
      )}
      {service && <ServiceSheet id={service} onClose={() => setService(null)} />}
      <WhatsNew view={view} hold={tourShown} onFind={find} onDeck={() => (setSelected(null), go("deck"))} onFirstKey={() => (go("deck"), showControl("keys.0"))} />
      <Letter hold={tourShown || !view.state?.onboarded || !!view.state?.inCall || !!view.state?.playing} />
      <ConfirmHost />
      {pluginFiles.length > 0 && <PluginFileSheet key={pluginFiles[0]} path={pluginFiles[0]} onClose={() => setPluginFiles((now) => now.slice(1))} />}
      {dropping && (
        <div className="drop-overlay" aria-hidden="true">
          <Icon name="plug" />
          {t("plugins.dropHere")}
        </div>
      )}
    </div>
  );
}
