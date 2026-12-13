import { iconPacks } from "./iconpacks";
import { KeyStudio } from "./components/KeyStudio";
import { ConfirmHost } from "./components/ConfirmHost";
import { startTransition, useCallback, useEffect, useMemo, useRef, useState } from "react";
import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-sans/600.css";
import "@fontsource/ibm-plex-mono/400.css";
import "./styles.css";
import "./theme";
import { hubName, hubsOf, hubView, useDeck, type ControlRef, type ModuleInfo } from "./deck";
import type { LeftTab } from "./components/Panels";
import { api, moveOldHubIds, oldHubMoves, PICKED_EVENT, saverEnd, splitHub, triedPresets, useEngine, useSaverShown, type ProfileSummary } from "./engine";
import { askInWindow, told } from "./confirm";
import { DeckView } from "./components/DeckView";
import { Inspector } from "./components/Inspector";
import type { SettingsSection } from "./components/Panels";
import { PluginsTab } from "./components/PluginsTab";
import { DeckLook } from "./components/DeckLook";
import { WhatsNew } from "./components/WhatsNew";
import { ArrangePanel, Banner, ControlMenu, BaseTurnPicker, EdgePanel, HubBar, SaverPanel, MusicPanel, ShareArrangement, ForAppPanel, GalleryPanel, GamesPanel, LeftPanel, PageBar, PluginFileSheet, ProfilePanel, SettingsPanel, Sheet, TopBar } from "./components/Panels";
import { listen } from "@tauri-apps/api/event";
import { Builder } from "./components/Builder";
import { Tour } from "./components/Tour";
import { Guide, guideSeen } from "./components/Guide";
import { askAssistant, useSetUp } from "./components/Assistant";
import { Icon } from "./components/Icon";
import { CalibrationPanel } from "./components/Calibration";
import { detachedKinds, placeModules, placementKey, usePlacements } from "./layout";
import { clearIdentify, identifyModule } from "./identify";
import { useEditing } from "./editing";
import { BUILT_IN_LANGUAGES, setLanguage, storedLanguageFile, t, useLanguage, type Key } from "./i18n";
import { demoParam } from "./demo/params";

// `?demo&panel=profile|settings|plugins|calibrate` opens a side panel at start (screenshots)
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
  // every hub's modules; the window shows, edits and arranges one hub at a time (multi-hub)
  const all = useDeck();
  const hubs = hubsOf(all.deck.modules);
  const [hubPicked, setHub] = useState(1);
  const hub = hubs.includes(hubPicked) ? hubPicked : hubs[0];
  const live = useMemo(() => hubView(all, hub), [all, hub]);
  // hub 1: the tour, the builder and the living deck are its (their controls have no hub in front)
  const main = useMemo(() => hubView(all, 1), [all]);
  // the profile and page the hub in view shows (a profile bound to some hubs shows on those only)
  const engine = useEngine(hub);
  const view = useMemo(() => ({ ...engine, hubs, hubLabel: (h: number) => hubName(all.deck, h) ?? String(h) }), [engine.state, engine.profile, engine.catalog, engine.icons, engine.error, engine.hub, hubs.join(), all.deck.hubs]);
  // a profile bound to other hubs was picked in the window: show the first hub it is on
  useEffect(() => {
    const picked = (e: Event) => {
      const bound = view.state?.profiles.find((p) => p.id === (e as CustomEvent<string>).detail)?.hubs ?? [];
      const on = bound.filter((h) => hubs.includes(h));
      if (on.length && !on.includes(hub)) (setHub(on[0]), setSelected(null));
    };
    window.addEventListener(PICKED_EVENT, picked);
    return () => window.removeEventListener(PICKED_EVENT, picked);
  }, [view.state?.profiles, hubs.join(), hub]);
  useOldHubIds(all.deck.modules, view.state?.profiles, view.hubLabel);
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
  const [gamesOpen, setGamesOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(DEMO_PANEL === "settings" || DEMO_PANEL === "plugins");
  // the full key editor, on one key (owner's "2 a", 2026-10-25)
  const [studio, setStudio] = useState<string | null>(null);
  const [settingsSection, setSettingsSection] = useState<SettingsSection>(DEMO_PANEL === "plugins" ? "plugins" : "general");
  const [pluginsOpen, setPluginsOpen] = useState(DEMO_PANEL === "catalog");
  // "Use it" in the Plugins tab: the deck, with the library open at that plugin's actions
  const [focusPlugin, setFocusPlugin] = useState<{ id: string; at: number } | null>(null);
  const [galleryOpen, setGalleryOpen] = useState(DEMO_PANEL === "gallery");
  const [newRequest, setNewRequest] = useState(0);
  // Get started is open when the app opens (owner, 2026-10-14); once set up, Profiles is
  // (docs/FLOWS.md difference 3), unless the user picked a tab already
  const [leftTab, setLeftTab] = useState<LeftTab>(DEMO_PANEL === "profiles" ? "profiles" : "assistant");
  const setUp = useSetUp(view);
  const tabPicked = useRef(false);
  useEffect(() => {
    if (setUp && !tabPicked.current && !DEMO_PANEL) setLeftTab("profiles");
  }, [setUp]);
  const [forAppOpen, setForAppOpen] = useState(DEMO_PANEL === "forapp");
  // "Edge" under the drawing: this profile's lights (owner's pick 3a, 2026-10-16)
  const [edgeOpen, setEdgeOpen] = useState(false);
  const [livingOpen, setLivingOpen] = useState(false);
  // "Screensaver" under the deck, beside the living deck (owner, 2026-10-26)
  const [saverOpen, setSaverOpen] = useState(false);
  // "Music" under the deck, beside the screensaver (owner's "3 a", 2026-10-30)
  const [musicOpen, setMusicOpen] = useState(false);
  useEffect(() => {
    const open = () => (setSettingsOpen(false), setLivingOpen(false), setSaverOpen(false), setSelected(null), setMusicOpen(true));
    window.addEventListener("hubdeck:open-music", open);
    return () => window.removeEventListener("hubdeck:open-music", open);
  }, []);
  useEffect(() => {
    const open = () => (setSettingsOpen(false), setLivingOpen(false), setSelected(null), setSaverOpen(true));
    window.addEventListener("hubdeck:open-saver", open);
    return () => window.removeEventListener("hubdeck:open-saver", open);
  }, []);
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
  const { dropAction, moveKey, openControl, copy, paste, pasteLook, clear, isSet, canPaste, opensPage } = useEditing(view, selected, notify);
  // a ready-made profile tried and left without Add (Back, or another profile picked) is thrown away
  const tried = useRef<string | null>(null);
  useEffect(() => {
    const now = view.state?.trying ?? null;
    const was = tried.current;
    tried.current = now;
    if (was && was !== now && triedPresets.has(was)) {
      triedPresets.delete(was);
      if (view.state?.profiles.some((p) => p.id === was && p.draft)) api.settleDraft(was, false).catch(() => {});
    }
  }, [view.state?.trying, view.state?.profiles]);
  // a control's right-click menu (owner's 1a, 2026-10-20)
  const [ctlMenu, setCtlMenu] = useState<{ c: ControlRef; x: number; y: number } | null>(null);
  // a control picked in the window is to be edited: whatever covers the inspector goes away
  const showInspector = () => {
    setLivingOpen(false);
    setSaverOpen(false);
    setProfileOpen(false);
    setSettingsOpen(false);
    setGamesOpen(false);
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
  const kinds = [...new Set([...all.deck.modules.filter((m) => m.kind !== "base").map((m) => m.kind), ...detachedKinds(all.deck.modules, saved)])];

  // "Build my deck step by step" (layout A): a page of its own
  const [builderOpen, setBuilderOpen] = useState(DEMO_PANEL === "builder");
  // the tour (show, then ask, then build): a page of its own
  const [tourOpen, setTourOpen] = useState(DEMO_PANEL === "tour");
  // the first start goes straight into the tour, from its desk check (owner's pick 1a,
  // 2026-10-14); Edit layout from there comes back to it when done
  // where things are, after "Use as my home deck" (owner's pick 2a): once, over the main window
  const [guideOpen, setGuideOpen] = useState(DEMO_PANEL === "guide");
  const startGuide = () => {
    if (guideSeen()) return;
    // a key is picked so the inspector shows its editor with "What should it do?"
    const keys = main.deck.modules.find((m) => m.kind === "keys");
    if (keys) (setHub(1), setSelected({ module: keys.id, kind: keys.kind, index: 0 } as ControlRef));
    showInspector();
    setGuideOpen(true);
  };
  // plugin files opened with HubDeck (a double click, Open with) or dropped on the window: one at a
  // time, each asked about before it installs
  const [pluginFiles, setPluginFiles] = useState<string[]>(DEMO_PANEL === "pluginfile" ? ["C:\Users\you\Downloads\com.fredemmott.audiooutputswitch.streamDeckPlugin"] : []);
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
  const setupPending = !!view.state && !view.state.onboarded;
  const tourShown = (tourOpen || setupPending) && !arranging && !builderOpen;
  // leaving arrange mode confirms every module as it is shown, touched or not
  const toggleArrange = () => {
    if (arranging) {
      // every hub's, not only the one shown: another may have been arranged before a switch
      for (const h of hubs) {
        for (const p of placeModules(hubView(all, h).deck.modules, saved)) {
          const key = placementKey(p.module);
          if (key && p.source !== "user") save(key, { col: p.col, row: p.row, rotation: p.rotation });
        }
      }
    }
    setArranging(!arranging);
  };

  // while arranging, mark every control on the hardware (numbers, arrow, LED colors);
  // when arranging ends the engine draws the profile again
  const moduleIds = live.deck.modules.map((m) => m.id).join(",");
  useEffect(() => {
    if (!arranging) {
      // LEDs back to the default effect; keys and dial are redrawn by the engine
      all.deck.modules.filter((m) => m.kind === "knobs" || m.kind === "faders").forEach((m) => clearIdentify(m).catch(() => {}));
      if ("__TAURI_INTERNALS__" in window) api.redraw().catch(() => {});
      return;
    }
    live.deck.modules.forEach((m) => identifyModule(m).catch((e) => console.error("identify", m.id, e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [arranging, moduleIds]);

  // touching a control on the hardware selects it, so you can find a key by pressing it
  useEffect(() => {
    if (live.lastTouched) {
      const touched = live.lastTouched;
      // after the deck's drawing: the control's panel is heavy and the first move of a fader
      // waited for it (2026-10-15)
      startTransition(() => {
        // a control of another hub: the window shows that hub
        setHub(touched.hub ?? 1);
        setSelected(touched);
        setProfileOpen(false);
      });
    }
  }, [live.lastTouched]);

  // "Show" on the made-by-itself banner: the profile list was often open already, so the click
  // looked dead (owner, 2026-10-22); bring the first new profile into view and light it once
  const showProfiles = (ids: string[]) => {
    setLeftTab("profiles");
    window.setTimeout(() => {
      const row = ids.map((id) => document.querySelector<HTMLElement>(`.prow[data-profile="${CSS.escape(id)}"]`)).find(Boolean);
      if (!row) return;
      row.scrollIntoView({ block: "center", behavior: "smooth" });
      row.classList.remove("is-shown");
      void row.offsetWidth; // restart the glow on a second click
      row.classList.add("is-shown");
    }, 50);
  };

  return (
    <div className="app">
      <TopBar
        kinds={kinds}
        newRequest={newRequest}
        live={all}
        view={view}
        onOpenProfile={() => (setProfileOpen((o) => !o), setSettingsOpen(false), setGalleryOpen(false))}
        onOpenGallery={() => (setGalleryOpen(true), setSettingsOpen(false), setProfileOpen(false))}
        onOpenForApp={() => (setForAppOpen(true), setGalleryOpen(false), setSettingsOpen(false), setProfileOpen(false))}
        onOpenAssistant={() => setLeftTab("assistant")}
        onOpenTour={() => (setTourOpen(true), setSettingsOpen(false), setGalleryOpen(false), setForAppOpen(false), setProfileOpen(false))}
        onOpenSettings={() => (setSettingsOpen((o) => !o), setPluginsOpen(false), setGamesOpen(false), setGalleryOpen(false), setForAppOpen(false))}
        onOpenPlugins={() => (setPluginsOpen((o) => !o), setSettingsOpen(false), setGamesOpen(false), setGalleryOpen(false), setForAppOpen(false))}
        onOpenGames={() => (setGamesOpen((o) => !o), setSettingsOpen(false))}
      />
      <Banner
        live={all}
        view={view}
        onOpenProfiles={showProfiles}
        onOpenConnections={() => (setSettingsSection("connections"), setSettingsOpen(true))}
      />
      {tourShown ? (
        <main className="workspace">
          <Tour
            live={main}
            view={view}
            saved={saved}
            onPlace={save}
            deskCheck={setupPending}
            onArrange={toggleArrange}
            onClose={(home) => (setTourOpen(false), home && startGuide())}
            onBuild={() => (setTourOpen(false), setBuilderOpen(true))}
            onAsk={(message) => (setTourOpen(false), setLeftTab("assistant"), askAssistant(message))}
          />
        </main>
      ) : builderOpen ? (
        <main className="workspace">
          <Builder live={main} view={view} saved={saved} onPlace={save} onClose={() => setBuilderOpen(false)} />
        </main>
      ) : pluginsOpen ? (
        <main className="workspace">
          <PluginsTab onClose={() => setPluginsOpen(false)} onInstalled={() => {}} onUse={(id) => (setPluginsOpen(false), setSelected(null), setFocusPlugin({ id, at: Date.now() }))} />
        </main>
      ) : studio ? (
        <main className="workspace">
          <KeyStudio view={view} control={studio} onClose={() => setStudio(null)} />
        </main>
      ) : livingOpen && !calibrating && !arranging ? (
        // the Deck look view over the whole window (owner, 2026-10-28)
        <main className="workspace">
          <DeckLook
            view={view}
            keysModule={[...main.deck.modules].filter((m) => m.kind === "keys").sort((a, b) => (a.first ?? 0) - (b.first ?? 0))[0]?.id}
            keysCount={Math.max(15, ...main.deck.modules.filter((m) => m.kind === "keys").map((m) => (m.first ?? 0) + 15))}
            keysTurn={(placeModules(main.deck.modules, saved).find((p) => p.module.kind === "keys")?.rotation ?? 0) + main.deck.turn}
            onClose={() => setLivingOpen(false)}
          />
        </main>
      ) : settingsOpen && !calibrating ? (
        <main className="workspace">
          <SettingsPanel live={all} view={view} section={settingsSection} onSection={setSettingsSection} onClose={() => setSettingsOpen(false)} onCalibrate={() => (setCalibrating(true), setSettingsOpen(false))} onTour={() => (setTourOpen(true), setSettingsOpen(false))} onBuild={() => (setBuilderOpen(true), setSettingsOpen(false))} onBrowsePlugins={() => (setPluginsOpen(true), setSettingsOpen(false))} />
        </main>
      ) : (
      <main className={`workspace${arranging ? " is-arranging" : ""}`}>
        <LeftPanel view={view} tab={leftTab} onTab={(tab) => ((tabPicked.current = true), setLeftTab(tab))} onBuild={() => setBuilderOpen(true)} onTour={() => (setTourOpen(true), setSettingsOpen(false))} onNewProfile={() => setNewRequest((n) => n + 1)} onOpenProfile={() => (setProfileOpen(true), setSettingsOpen(false), setGalleryOpen(false), setForAppOpen(false))} />
        <section className="center">
          <div className="stage-bar">
            {/* more than one hub: the one shown, edited and arranged */}
            {hubs.length > 1 && <HubBar deck={all.deck} hubs={hubs} hub={hub} onHub={(h) => (setHub(h), setSelected(null))} />}
            {!arranging && live.deck.modules.some((m) => m.kind === "keys") && <PageBar view={view} />}
            <span className="spacer" />
            {/* a draft the assistant or the user put on the deck for a try: say so, and the way back */}
            {view.state?.trying && (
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
            {live.deck.modules.length > 0 && (
              <button className={`chip layout-chip${arranging ? " is-active" : ""}`} onClick={toggleArrange} title={t("stage.editLayoutHelp")}>
                <Icon name={arranging ? "check" : "layout-grid"} />
                {arranging ? t("stage.doneLayout") : t("stage.editLayout")}
              </button>
            )}
          </div>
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
            noShelf={hub > 1}
            onEdge={() => setEdgeOpen(true)}
            onLiving={() => (setSelected(null), setSaverOpen(false), setMusicOpen(false), setLivingOpen(true))}
            onSaver={() => (setSelected(null), setLivingOpen(false), setMusicOpen(false), setSaverOpen(true))}
            onMusic={() => (setSelected(null), setLivingOpen(false), setSaverOpen(false), setMusicOpen(true))}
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
          {arranging && <BaseTurnPicker live={live} hub={hub} />}
          {arranging && <ShareArrangement live={live} saved={saved} />}
          </div>
          {/* while arranging the panel on the right says what to check */}
          {!arranging && <p className="hintbar">{t("app.hint")}</p>}
          {toast && (
            <div className="toast" role="status">
              {toast}
            </div>
          )}
        </section>
        {calibrating ? (
          <CalibrationPanel onClose={() => setCalibrating(false)} />
        ) : arranging ? (
          <ArrangePanel onDone={toggleArrange} live={live} saved={saved} onPlace={save} />
        ) : saverOpen ? (
          <SaverPanel view={view} onClose={() => setSaverOpen(false)} />
        ) : musicOpen ? (
          <MusicPanel onClose={() => setMusicOpen(false)} />
        ) : (
          <Inspector live={live} selected={selected} view={view} fresh={!!fresh && fresh === view.state?.active} onDismissFresh={() => setFresh(null)} onOpenPlugins={() => (setPluginsOpen(true), setSettingsOpen(false), setGamesOpen(false), setGalleryOpen(false), setForAppOpen(false))} focusPlugin={focusPlugin} onOpenStudio={setStudio} />
        )}
      </main>
      )}
      {/* panels open over the window, so a touch on a control still shows its editor (docs/FLOWS.md, difference 4) */}
      {!tourShown && !arranging && !calibrating && (forAppOpen || galleryOpen || gamesOpen || profileOpen || edgeOpen) && (
        <Sheet onClose={() => (setForAppOpen(false), setGalleryOpen(false), setGamesOpen(false), setProfileOpen(false), setEdgeOpen(false))}>
          {edgeOpen ? (
            <EdgePanel view={view} onClose={() => setEdgeOpen(false)} onAll={() => (setEdgeOpen(false), setSettingsSection("lights"), setSettingsOpen(true))} />
          ) : forAppOpen ? (
            <ForAppPanel view={view} kinds={kinds} onClose={() => setForAppOpen(false)} onMade={(id) => (setForAppOpen(false), setFresh(id), setSelected(null))} />
          ) : galleryOpen ? (
            <GalleryPanel live={all} saved={saved} onClose={() => setGalleryOpen(false)} />
          ) : gamesOpen ? (
            <GamesPanel view={view} onClose={() => setGamesOpen(false)} />
          ) : (
            <ProfilePanel view={view} onClose={() => setProfileOpen(false)} />
          )}
        </Sheet>
      )}
      {guideOpen && !tourShown && <Guide onClose={() => setGuideOpen(false)} />}
      {!tourShown && <WhatsNew onboarded={view.state?.onboarded} onOpenLook={() => (setSelected(null), setSaverOpen(false), setMusicOpen(false), setSettingsOpen(false), setLivingOpen(true))} />}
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

/** Profiles already asked about moving hub B's controls from before multi-hub (`useOldHubIds`). */
const OLD_IDS_ASKED = "hubdeck.oldHubIdsAsked";

/** Before multi-hub, hub B's controls were hub 1's next numbers (`keys.15` ..); now they are its own
 * (`h2/keys.0` ..), and profiles still hold them under the old ids, shown nowhere (issue #7). Each
 * profile that does is asked about once: yes makes a backup (once), then moves them (`oldHubMoves`:
 * never over a control the new id has, never while hub 1 really has a second module of the kind). */
function useOldHubIds(modules: ModuleInfo[], profiles: ProfileSummary[] | undefined, label: (hub: number) => string) {
  const busy = useRef(false);
  const latest = useRef(modules);
  latest.current = modules;
  const olds = modules
    .filter((m) => m.wasFirst != null)
    .map((m) => `${m.id}@${m.wasFirst}`)
    .join();
  const ids = (profiles ?? []).filter((p) => !p.draft).map((p) => p.id);
  useEffect(() => {
    if (!olds || !ids.length || busy.current) return;
    busy.current = true;
    (async () => {
      const asked = (): string[] => JSON.parse(localStorage.getItem(OLD_IDS_ASKED) ?? "[]");
      const done = (id: string) => localStorage.setItem(OLD_IDS_ASKED, JSON.stringify([...asked().filter((a) => a !== id), id].slice(-200)));
      let backedUp = false;
      for (const id of ids) {
        if (asked().includes(id)) continue;
        const p = await api.profile(id).catch(() => null);
        const moves = p ? oldHubMoves(p, latest.current) : {};
        const pairs = Object.entries(moves);
        if (!p || !pairs.length) continue;
        const hubs = [...new Set(pairs.map(([, to]) => splitHub(to)[0]))].map(label).join(", ");
        const yes = await askInWindow({
          title: t("hubs.oldIds", { name: p.name, hubs }),
          body: t("hubs.oldIdsBody", { count: pairs.length }),
          details: pairs.slice(0, 6).map(([from, to]) => `${from} → ${to}`).concat(pairs.length > 6 ? ["…"] : []),
          ok: t("hubs.oldIdsOk"),
          cancel: t("hubs.oldIdsNo"),
        });
        if (yes) {
          if (!backedUp) await api.backupNow("before hub move");
          backedUp = true;
          // read again: it may have changed while the question was open
          const now = await api.profile(id);
          await api.saveProfile(moveOldHubIds(now, oldHubMoves(now, latest.current)));
        }
        done(id);
      }
    })()
      .catch((e) => told(t("hubs.oldIdsFailed"), String(e)))
      .finally(() => (busy.current = false));
  }, [olds, ids.join()]);
}
