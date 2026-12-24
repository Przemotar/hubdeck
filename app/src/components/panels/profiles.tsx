import { type ControlRef, type ModuleKind } from "../../deck";
import { getLanguage, type Key, localizeError, localizePreset, t, useLanguage } from "../../i18n";
import { api, type AppInfo, DISCORD, editProfile, type EngineView, type InstalledItem, type Moved, type PresetSummary, type Profile, type ProfileSummary, triedPresets } from "../../engine";
import { askInWindow, confirmed, told } from "../../confirm";
import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../Icon";
import { invoke } from "@tauri-apps/api/core";
import { PanelHead } from "./parts";
import { InstalledPicker } from "../Inspector";
import { osName, useAppVersion } from "../../update";
import { share } from "../../share";
import { REPO } from "./settings";

// macOS has no listening to the music yet (engine/beat.rs: Windows only)
export const IS_MAC = typeof navigator !== "undefined" && navigator.userAgent.includes("Mac");

export const moduleName = (kind: ModuleKind) => t(`module.${kind}`);

/** "Key 2", "Dial", "Knob 1": the name of a control as the user sees it. */
export const controlName = (c: ControlRef) => (c.kind === "dial" ? t("control.dial") : `${t(`control.${c.kind}`)} ${c.index + 1}`);

/** The name of a stored control id (`dial`, `faders.1`, `controls/keys.3`), with its page. */
function controlIdName(id: string, pages: Profile["pages"] = []): string {
  const [page, rest] = id.includes("/") ? (id.split("/", 2) as [string, string]) : [null, id];
  const [kind, index] = rest.split(":")[0].split(".");
  const name = kind === "dial" ? t("control.dial") : `${t(`control.${kind as ModuleKind}`)} ${Number(index) + 1}`;
  return page ? `${name} (${pages.find((p) => p.id === page)?.name ?? page})` : name;
}

/** A control id from the engine ("keys.2", "dial:hold", "page/knobs.0") as its name; other text as is. */
export function controlLabel(id: string, pages: Profile["pages"] = []): string {
  return /^([^/]+\/)?((keys|knobs|faders|rollers)\.\d+|dial)(:|$)/.test(id) ? controlIdName(id, pages) : id;
}

/** Uninstall a plugin after asking in the window, naming the keys that use it (issue #8). Settings >
 * Plugins and the catalog's card both use it (owner's pick 1a, 2026-10-23: he looked for it on the
 * card). Resolves true when it was uninstalled; an error is thrown for the caller to show. */
export async function askUninstall(p: { id: string; name: string }): Promise<boolean> {
  const uses = await api.pluginUses(p.id).catch(() => []);
  const details = uses.map((u) => `${u.profile} · ${controlLabel(u.control, u.pages)}${u.label ? ` “${u.label}”` : ""}`);
  const yes = await askInWindow({
    title: t("plugins.uninstallTitle", { name: p.name }),
    body: uses.length ? t("plugins.uninstallBody", { count: uses.length }) : t("plugins.uninstallUnused"),
    details,
    ok: t("plugins.uninstall"),
    danger: true,
  });
  if (!yes) return false;
  await api.pluginUninstall(p.id);
  return true;
}

/** The note after an import or "Adapt to my modules": "Volume: Dial → Knob 1; ...". */
export function movedNote(moved: Moved[] | undefined, pages: Profile["pages"] = []): string {
  if (!moved?.length) return "";
  const list = moved.map((m) => `${m.label}: ${controlIdName(m.from, pages)} → ${m.to.map((c) => controlIdName(c, pages)).join(" / ")}`).join("; ");
  return t("profile.moved", { list });
}

/** The app icon (`scripts/icon/build-icon.py`, on a 64 px square): six light keys on a tile in the app's violet. */
export const Logo = () => (
  <svg className="logo" viewBox="0 0 64 64" aria-hidden="true">
    <defs>
      <linearGradient id="logo-tile" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stopColor="#8d77fb" />
        <stop offset=".5" stopColor="#6c49f0" />
        <stop offset="1" stopColor="#4f25d6" />
      </linearGradient>
    </defs>
    <rect width="64" height="64" rx="15" fill="url(#logo-tile)" />
    {[0, 1].map((r) =>
      [0, 1, 2].map((c) => (
        <g key={`${r}${c}`}>
          <rect x={6.25 + c * 18.5} y={14.75 + r * 18.5} width={14.5} height={15.31} rx={3.9} fill="#a896f5" />
          <rect x={6.25 + c * 18.5} y={14.75 + r * 18.5} width={14.5} height={14.5} rx={3.9} fill={r ? "#f3efff" : "#fdfcff"} />
        </g>
      )),
    )}
  </svg>
);

/** Ready-made profiles; picking one shows it on the deck for a try, Add on the trying bar keeps it. */
export function PresetList({ onPicked, kinds }: { onPicked?: () => void; kinds?: string[] }) {
  useLanguage();
  const [presets, setPresets] = useState<PresetSummary[]>([]);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api.presets().then(setPresets).catch((e) => setError(String(e)));
  }, []);
  const [open, setOpen] = useState<string | null>(null);
  const row = (p: PresetSummary) => (
    <button
      key={p.id}
      className="menu-row compact preset-row"
      title={p.description}
      onClick={() =>
        api
          .addPreset(p.id, kinds, true)
          .then((profile) => (triedPresets.add(profile.id), api.tryProfile(profile.id)))
          .then(() => onPicked?.(), (e) => setError(String(e)))
      }
    >
      <span className="menu-text">
        <b>{p.name}</b>
      </span>
    </button>
  );
  // the test benches are for developing HubDeck: only in a development build
  const all = presets.map(localizePreset).filter((p) => import.meta.env.DEV || !p.test);
  // one line per group, only the clicked one opens (owner's pick 1A); the description is the tooltip
  const groups = PRESET_GROUPS.map(([id, icon]) => ({ id, icon, items: all.filter((p) => (p.group ?? "tools") === id) })).filter((g) => g.items.length);
  return (
    <div className="menu-list">
      {groups.map((g) => (
        <div key={g.id} className="preset-group">
          <button className={`menu-row compact group-row${open === g.id ? " is-open" : ""}`} aria-expanded={open === g.id} onClick={() => setOpen(open === g.id ? null : g.id)}>
            <span className={`menu-ic is-plain${g.id === "test" ? " is-test" : ""}`}>
              <Icon name={g.icon} />
            </span>
            <span className="menu-text">
              <b>{t(`presets.group.${g.id}` as Key)}</b>
            </span>
            <span className="count">{g.items.length}</span>
            <Icon name={open === g.id ? "chevron-down" : "chevron-right"} />
          </button>
          {open === g.id && g.items.map(row)}
        </div>
      ))}
      {error && <p className="help">{error}</p>}
    </div>
  );
}

/** The groups of ready-made profiles in menu order, with their icons. */
const PRESET_GROUPS: [string, string][] = [
  ["start", "compass"],
  ["streaming", "radio"],
  ["photo", "palette"],
  ["video", "video"],
  ["games", "gamepad-2"],
  ["tools", "terminal"],
  ["showcase", "sparkles"],
  ["test", "crosshair"],
];


/** Closes a popover on a click outside `ref` or on Escape. */
export function useDismiss(open: boolean, ref: React.RefObject<HTMLElement | null>, close: () => void) {
  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => ref.current && !ref.current.contains(e.target as Node) && close();
    const key = (e: KeyboardEvent) => e.key === "Escape" && close();
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
    };
  }, [open, ref, close]);
}

/** Apps with their icons (open now and seen recently), read again when the app in front changes. */
export function useApps(foreground?: string): AppInfo[] {
  const [apps, setApps] = useState<AppInfo[]>([]);
  useEffect(() => {
    api.apps().then(setApps, () => {});
  }, [foreground]);
  return apps;
}

/** The exe part of a profile's app entry (`chrome.exe: YouTube` -> `chrome.exe`). */
const entryExe = (entry: string) => entry.split(":")[0].trim();

/** Icon of an app entry, if HubDeck has seen the app. */
export function appIcon(apps: AppInfo[], entry: string): string | undefined {
  const exe = entryExe(entry).toLowerCase().replace(/\.exe$/, "");
  return apps.find((a) => a.exe.toLowerCase().replace(/\.exe$/, "") === exe)?.icon ?? linkedIcons.get(entryExe(entry).toLowerCase()) ?? undefined;
}

/** Icons of programs profiles link to that were not in front lately (games): asked once each. */
const linkedIcons = new Map<string, string | null>();
const askedIcons = new Set<string>();

/** Fetch the icons of these profiles' programs that the seen apps lack; re-renders when they come. */
export function useLinkedIcons(profiles: ProfileSummary[], apps: AppInfo[]) {
  const [, setVersion] = useState(0);
  const seen = new Set(apps.map((a) => a.exe.toLowerCase()));
  const missing = [...new Set(profiles.flatMap((p) => p.apps.map((a) => entryExe(a).toLowerCase())))].filter((e) => e && !seen.has(e) && !askedIcons.has(e));
  const key = missing.join("|");
  useEffect(() => {
    if (!missing.length || !("__TAURI_INTERNALS__" in window)) return;
    missing.forEach((e) => askedIcons.add(e));
    api.appIcons(missing).then((found) => {
      for (const [exe, icon] of Object.entries(found ?? {})) linkedIcons.set(exe.toLowerCase(), icon);
      setVersion((v) => v + 1);
    }, () => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
}

/** Linked apps as chips with their real icons, and a picker of the apps open now or seen lately. */
export function AppLinks({ apps, value, onChange, foreground }: { apps: AppInfo[]; value: string[]; onChange: (apps: string[]) => void; foreground: string }) {
  useLanguage();
  const [picking, setPicking] = useState(false);
  const ref = useRef<HTMLSpanElement>(null);
  const close = useCallback(() => setPicking(false), []);
  useDismiss(picking, ref, close);
  const linked = value.map((v) => entryExe(v).toLowerCase());
  const offer = apps.filter((a) => !linked.includes(a.exe.toLowerCase()));
  return (
    <div className="field">
      <div className="label">{t("profile.apps")}</div>
      <div className="row wrap">
        {value.map((entry) => {
          const icon = appIcon(apps, entry);
          return (
            <button key={entry} className="chip" title={t("profile.unlinkApp", { app: entry })} onClick={() => onChange(value.filter((v) => v !== entry))}>
              {icon ? <img src={icon} alt="" width={16} height={16} /> : <Icon name="app-window" />}
              {appLabel(entry)}
              <Icon name="x" />
            </button>
          );
        })}
        <span className="pop-anchor" ref={ref}>
          <button className="chip" aria-expanded={picking} onClick={() => setPicking((p) => !p)}>
            <Icon name="plus" />
            {t("profile.linkApp")}
          </button>
          {picking && (
            <div className="popover" role="menu">
              {offer.length === 0 && <div className="pop-label">{t("profile.noApps")}</div>}
              {offer.some((a) => a.running) && <div className="pop-label">{t("profile.appsOpen")}</div>}
              <div className="menu-list">
                {offer.map((a, i) => (
                  <div key={a.exe} style={{ display: "contents" }}>
                    {!a.running && (i === 0 || offer[i - 1].running) && <div className="pop-label">{t("profile.appsRecent")}</div>}
                    <button role="menuitem" className="menu-row compact" onClick={() => (onChange([...value, a.exe]), setPicking(false))}>
                      <span className="menu-ic is-plain">{a.icon ? <img src={a.icon} alt="" width={20} height={20} /> : <Icon name="app-window" />}</span>
                      <span className="menu-text">
                        <b>{appLabel(a.exe)}</b>
                        {a.title && <small>{a.title}</small>}
                      </span>
                    </button>
                  </div>
                ))}
              </div>
            </div>
          )}
        </span>
        {foreground && !linked.includes(foreground.toLowerCase()) && (
          <button className="chip" onClick={() => onChange([...value, foreground])}>
            <Icon name="plus" />
            {t("profile.addApp", { app: appLabel(foreground).replace(/^./, (c) => c.toUpperCase()) })}
          </button>
        )}
      </div>
    </div>
  );
}

/** `Photoshop.exe` -> `Photoshop`, `chrome.exe: YouTube` -> `chrome: YouTube`. */
const appLabel = (entry: string) => entry.replace(/\.exe\b/i, "");

/** Shown as a tab: as stored, else profiles without apps are and app profiles are not. */

/**
 * A panel's fields of the shown profile. What is typed (`type`) shows at once and is saved by `commit`, or when
 * the panel goes away (a click beside it, Escape, a touch on the deck); only the changed fields are saved, so a
 * panel left open never puts an old copy of the profile back (2026-12-17). `fix` may correct the result.
 */
export function useProfileDraft(profile: Profile | null, onError: (e: string) => void, fix: (next: Profile, before: Profile) => Profile = (next) => next) {
  const [draft, setDraft] = useState<Profile | null>(profile);
  const typed = useRef<Partial<Profile>>({});
  const id = profile?.id;
  const save = (to: string, change: Partial<Profile>) => {
    typed.current = {};
    // a profile keeps its name when the field is left empty
    if (change.name !== undefined && !change.name.trim()) delete change.name;
    if (Object.keys(change).length) editProfile(to, (p) => fix({ ...p, ...change }, p)).catch((e) => onError(String(e)));
  };
  const latest = useRef(save);
  latest.current = save;
  useEffect(() => setDraft(profile && { ...profile, ...typed.current }), [profile]);
  useEffect(() => () => void (id && latest.current(id, { ...typed.current })), [id]);
  return {
    draft,
    type: (change: Partial<Profile>) => {
      typed.current = { ...typed.current, ...change };
      setDraft((d) => d && { ...d, ...change });
    },
    commit: (change: Partial<Profile> = {}) => {
      setDraft((d) => d && { ...d, ...change });
      if (id) save(id, { ...typed.current, ...change });
    },
  };
}

function deleteProfile(p: ProfileSummary) {
  void confirmed(t("profile.confirmDelete", { name: p.name }), undefined, t("profile.deleteKept")).then((yes) => yes && api.deleteProfile(p.id).catch((e) => told(t("error.deleteProfile"), localizeError(String(e)))));
}

/** A control's right-click menu in the drawing, as Stream Deck's ("Right-click keys to copy,
 * delete or move them"; owner's 1a, 2026-10-20): what the shortcuts do, with the shortcuts shown. */
export function ControlMenu({ title, x, y, isSet, canPaste, opensPage, onCopy, onPaste, onPasteLook, onClear, onOpenPage, onClose }: { title: string; x: number; y: number; isSet: boolean; canPaste: boolean; opensPage: boolean; onCopy: () => void; onPaste: () => void; onPasteLook: () => void; onClear: () => void; onOpenPage: () => void; onClose: () => void }) {
  useLanguage();
  const ref = useRef<HTMLDivElement>(null);
  useDismiss(true, ref, onClose);
  const left = Math.min(x, window.innerWidth - 240);
  const top = Math.min(y + 6, window.innerHeight - 200);
  const mod = /Mac/i.test(navigator.platform || navigator.userAgent) ? "⌘" : "Ctrl+";
  const row = (icon: string, text: string, keys: string | null, on: () => void, enabled: boolean, danger = false) => (
    <button role="menuitem" className={`menu-row compact${danger ? " danger" : ""}`} disabled={!enabled} onClick={() => (onClose(), on())}>
      <Icon name={icon} />
      <span className="menu-text">{text}</span>
      {keys && <kbd className="menu-kbd">{keys}</kbd>}
    </button>
  );
  return (
    <div className="popover ctx-menu" role="menu" ref={ref} style={{ position: "fixed", left, top }}>
      <div className="pop-label">{title}</div>
      <div className="menu-list">
        {opensPage && row("folder-open", t("ctl.openPage"), null, onOpenPage, true)}
        {row("copy", t("ctl.copy"), `${mod}C`, onCopy, isSet)}
        {row("file-plus", t("ctl.paste"), `${mod}V`, onPaste, canPaste)}
        {row("palette", t("ctl.pasteLook"), mod === "⌘" ? "⇧⌘V" : "Ctrl+Shift+V", onPasteLook, canPaste && isSet)}
        {row("trash", t("ctl.clear"), "Delete", onClear, isSet, true)}
      </div>
    </div>
  );
}

/** Every profile, in the menu of the profile button: the one on the deck first, search, a new one, switch, rename,
 * duplicate, delete. */
/** A key's colour as a dot: a dark ground lit up in its own hue, a grey one light. */
function dotColour(c: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16) / 255);
  if (![r, g, b].every(Number.isFinite)) return "#a9a6b8";
  const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
  if (d < 0.04) return max > 0.5 ? c : "#a9a6b8";
  const h = 60 * (max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4);
  return max > 0.6 ? c : `hsl(${Math.round(h)} 70% 66%)`;
}

/** A profile without an app of its own: its first page small, a dot of its colour for every key. */
export function ProfileKeys({ keys }: { keys?: (string | null)[] }) {
  if (!keys?.some(Boolean)) return <Icon name="layers" />;
  return (
    <svg className="pkeys" viewBox="0 0 26 16" aria-hidden="true">
      {keys.slice(0, 15).map((c, i) => (
        <rect key={i} x={1 + (i % 5) * 5} y={1 + Math.floor(i / 5) * 5} width="4" height="4" rx="1.1" fill={c ? dotColour(c) : "currentColor"} opacity={c ? 1 : 0.18} />
      ))}
    </svg>
  );
}

export function ProfilesList({ view, onOpenProfile, onNewProfile, onPicked }: { view: EngineView; onOpenProfile: () => void; onNewProfile: () => void; onPicked: () => void }) {
  useLanguage();
  const state = view.state;
  const apps = useApps(state?.foreground);
  useLinkedIcons(state?.profiles ?? [], apps);
  const [query, setQuery] = useState("");
  const [renaming, setRenaming] = useState<{ id: string; name: string } | null>(null);
  if (!state) return null;
  const q = query.trim().toLowerCase();
  // drafts live in the assistant until picked; ready profiles have their own group
  const found = state.profiles.filter((p) => !p.draft).filter((p) => !q || p.name.toLowerCase().includes(q) || p.apps.some((a) => a.toLowerCase().includes(q)));
  const list = found.filter((p) => !p.ready);
  const ready = found.filter((p) => p.ready);
  // the one on the deck first (an outside look at the window, 2026-12-21: it was somewhere down a long list), then
  // grouped (owner's pick A, 2026-10-22): home, the user's own, the ones that switch in with an app
  const rest = list.filter((p) => p.id !== state.active);
  const groups = [
    { key: "now", title: t("profiles.groupNow"), help: "", rows: list.filter((p) => p.id === state.active) },
    { key: "home", title: t("profiles.groupHome"), help: t("profiles.groupHomeHelp"), rows: rest.filter((p) => p.id === state.fallback) },
    { key: "own", title: t("profiles.groupOwn"), help: "", rows: rest.filter((p) => p.id !== state.fallback && p.apps.length === 0) },
    { key: "apps", title: t("profiles.groupApps"), help: t("profiles.groupAppsHelp"), rows: rest.filter((p) => p.id !== state.fallback && p.apps.length > 0) },
  ].filter((g) => g.rows.length > 0);
  const pick = (id: string, active: boolean) => {
    if (active) return onOpenProfile();
    void api.activate(id);
    onPicked();
  };
  return (
    <>
      <div className="lib-head">
        <div className="search">
          <Icon name="search" />
          <input className="input" placeholder={t("profiles.search")} aria-label={t("profiles.search")} value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        <button className="tool primary pm-add" data-guide="newDeck" onClick={onNewProfile}>
          <Icon name="plus" />
          {t("topbar.newDeck")}
        </button>
      </div>
      <div className="lib-groups lib-profiles">
        {groups.map((g) => (
        <section key={g.key} className="plist-group" aria-label={g.title}>
        <div className="plist-head" aria-hidden="true" title={g.help || undefined}>
          <span>{g.title}</span>
        </div>
        <ul className="plist">
          {g.rows.map((p) => {
            const icons = p.apps.map((a) => appIcon(apps, a)).filter(Boolean).slice(0, 3) as string[];
            const active = state.active === p.id;
            return (
              <li key={p.id} className={`prow${active ? " is-active" : ""}`} data-profile={p.id}>
                {renaming?.id === p.id ? (
                  <form
                    className="prow-rename"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const name = renaming.name.trim();
                      setRenaming(null);
                      if (name && name !== p.name) editProfile(p.id, (x) => ({ ...x, name }));
                    }}
                  >
                    <input className="input" autoFocus value={renaming.name} aria-label={t("profile.name")} onChange={(e) => setRenaming({ id: p.id, name: e.target.value })} onBlur={() => setRenaming(null)} />
                  </form>
                ) : (
                  <button className="prow-main" onClick={() => pick(p.id, active)} title={active ? t("topbar.profileSettings") : t("topbar.activate")}>
                    <span className="prow-ic">{icons.length ? icons.map((src) => <img key={src} src={src} alt="" width={16} height={16} />) : <ProfileKeys keys={p.keys} />}</span>
                    <span className="prow-text">
                      <b>{p.name}</b>
                      <small>
                        {/* its group says it is home; the one on the deck stands in another */}
                        {state.fallback === p.id && g.key !== "home" && <span className="tag">{t("profiles.home")}</span>}
                        {state.autoMade?.includes(p.id) && <span className="tag is-acc">{t("auto.new")}</span>}
                        {p.apps.length > 0 && <span className="mono">{p.apps.join(", ")}</span>}
                      </small>
                    </span>
                  </button>
                )}
                <span className="prow-tools">
                  {active && (
                    <button className="icon-btn" title={t("topbar.profileSettings")} aria-label={t("topbar.profileSettings")} onClick={onOpenProfile}>
                      <Icon name="settings" />
                    </button>
                  )}
                  {/* picking a profile only switches to it; home is set here (owner, 2026-10-22) */}
                  {state.fallback !== p.id && (
                    <button className="icon-btn" title={t("profiles.setHome")} aria-label={t("profiles.setHome")} onClick={() => api.settings({ fallback: p.id })}>
                      <Icon name="home" />
                    </button>
                  )}
                  <button className="icon-btn" title={t("profiles.rename")} aria-label={t("profiles.rename")} onClick={() => setRenaming({ id: p.id, name: p.name })}>
                    <Icon name="pencil" />
                  </button>
                  <button className="icon-btn" title={t("profile.duplicate")} aria-label={t("profile.duplicate")} onClick={() => api.createProfile(t("profile.copyName", { name: p.name }), p.id)}>
                    <Icon name="copy" />
                  </button>
                  <button className="icon-btn danger" title={t("profile.delete")} aria-label={t("profile.delete")} disabled={state.profiles.length <= 1} onClick={() => deleteProfile(p)}>
                    <Icon name="trash" />
                  </button>
                </span>
              </li>
            );
          })}
        </ul>
        </section>
        ))}
        {list.length === 0 && ready.length === 0 && <p className="help">{t("profiles.none")}</p>}
        {ready.length > 0 && (
          // owner's pick 1a, 2026-10-14: made at once for the apps installed, off until switched on
          <details className="ready-apps" open={!!q || undefined}>
            <summary className="plist-head">
              <span id="ready-title">{t("profiles.ready", { count: ready.length })}</span>
            </summary>
            <p className="help">{t("profiles.readyHelp")}</p>
            <ul className="plist">
              {ready.map((p) => {
                const icon = p.apps.map((a) => appIcon(apps, a)).find(Boolean);
                const active = state.active === p.id;
                return (
                  <li key={p.id} className={`prow${active ? " is-active" : ""}`} data-profile={p.id}>
                    <button className="prow-main" onClick={() => pick(p.id, active)} title={active ? t("topbar.profileSettings") : t("topbar.activate")}>
                      <span className="prow-ic">{icon ? <img src={icon} alt="" width={16} height={16} /> : <Icon name="app-window" />}</span>
                      <span className="prow-text">
                        <b>{p.name}</b>
                        <small>
                          {active && <span className="tag is-acc">{t("profiles.active")}</span>}
                          <span className="mono">{p.apps.join(", ")}</span>
                        </small>
                      </span>
                    </button>
                    <label className="bar-toggle" title={t("profiles.switchInHelp", { app: p.name })}>
                      <input type="checkbox" checked={p.switchIn !== false} aria-label={t("profiles.switchInFor", { app: p.name })} onChange={(e) => api.profileSwitchIn(p.id, e.target.checked).catch(() => {})} />
                    </label>
                    <span className="prow-tools">
                      <button className="icon-btn danger" title={t("profile.delete")} aria-label={t("profile.delete")} disabled={state.profiles.length <= 1} onClick={() => deleteProfile(p)}>
                        <Icon name="trash" />
                      </button>
                    </span>
                  </li>
                );
              })}
            </ul>
          </details>
        )}
      </div>
    </>
  );
}

/** "+" > For an app...: pick an app (open now or installed) and get a profile made for it. */
export function ForAppPanel({ view, kinds, onClose, onMade }: { view: EngineView; kinds?: string[]; onClose: () => void; onMade: (profileId: string) => void }) {
  useLanguage();
  const open = useApps(view.state?.foreground);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ai, setAi] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [codeCli, setCodeCli] = useState<boolean | null>(null);
  useEffect(() => {
    invoke<{ codeCli: boolean }>("mcp_info").then((i) => setCodeCli(i.codeCli), () => setCodeCli(false));
  }, []);
  /** "Build with AI": Claude Code builds it with HubDeck's tools; without Claude Code the request is copied. */
  const buildWithAi = async (exe: string, name: string, target: string, picture: string | null) => {
    const prompt = await api.aiPrompt(name, exe, target, picture, getLanguage());
    const before = new Set((await api.state()).profiles.map((p) => p.id));
    try {
      const said = await api.aiBuild(prompt);
      const file = (exe.split(/[\\/]/).pop() ?? exe).toLowerCase();
      const fresh = (await api.state()).profiles.filter((p) => !before.has(p.id));
      const made = fresh.find((p) => p.apps.some((a) => a.split(":")[0].toLowerCase() === file)) ?? fresh[0];
      setBusy(null);
      if (made) {
        await api.activate(made.id);
        onMade(made.id);
      } else {
        setNote(said || t("ai.nothing"));
      }
    } catch (e) {
      setBusy(null);
      if (String(e) !== "no-cli") throw e;
      await navigator.clipboard.writeText(prompt).catch(() => {});
      setNote(t("ai.copied"));
    }
  };
  const make = async (exe: string, name: string, target: string, item?: InstalledItem) => {
    setBusy(name);
    setError(null);
    setNote(null);
    try {
      const picture = item ? await api.installedPicture(item).catch(() => null) : null;
      if (ai) return await buildWithAi(exe, name, target, picture);
      const p = await api.profileForApp(exe, name, target, picture, kinds);
      await api.activate(p.id);
      onMade(p.id);
    } catch (e) {
      setError(String(e));
      setBusy(null);
    }
  };
  const running = open.filter((a) => a.running && !/^hubdeck/i.test(a.exe));
  return (
    <aside className="inspector sectioned side-panel">
      <PanelHead title={t("forApp.title")} crumb={t("topbar.newDeck")} icon="app-window" onClose={onClose} />
      <section className="sec">
        <p className="help">{t("forApp.help")}</p>
        <label className="check">
          <input type="checkbox" checked={ai} disabled={!!busy} onChange={(e) => setAi(e.target.checked)} />
          {t("ai.toggle")}
        </label>
        {ai && <p className="help">{codeCli === false ? t("ai.helpCopy") : t("ai.help")}</p>}
        {busy && (
          <p className="hint">
            <Icon name="sparkles" />
            {ai ? t("ai.making", { app: busy }) : t("forApp.making", { app: busy })}
          </p>
        )}
        {note && (
          <p className="hint">
            <Icon name="info" />
            {note}
          </p>
        )}
        {error && <p className="help">{error}</p>}
      </section>
      <section className="sec">
        {/* the search over both lists, first (an outside judge, 2026-12-22: it stood in the second part) */}
        <InstalledPicker
          games={false}
          title={t("forApp.installed")}
          but={running.map((a) => a.name ?? appName(a.exe))}
          onPick={(item) => !busy && make(item.exe || item.target, item.name, item.target, item)}
          above={(query) => {
            const open = running.filter((a) => (a.name ?? appName(a.exe)).toLowerCase().includes(query.trim().toLowerCase()));
            return open.length === 0 ? null : (
              <>
                <h3 className="sec-title">{t("forApp.open")}</h3>
                <div className="menu-list">
                  {open.map((a) => (
                    <button key={a.exe} className="menu-row compact" disabled={!!busy} title={a.exe} onClick={() => make(a.exe, a.name ?? appName(a.exe), a.path || a.exe)}>
                      <span className="menu-ic is-plain">{a.icon ? <img src={a.icon} alt="" width={20} height={20} /> : <Icon name="app-window" />}</span>
                      <span className="menu-text">
                        <b>{a.name ?? appName(a.exe)}</b>
                      </span>
                    </button>
                  ))}
                </div>
              </>
            );
          }}
        />
      </section>
    </aside>
  );
}

/** `Photoshop.exe` -> `Photoshop`. */
export const appName = (exe: string) => exe.replace(/\.exe$/i, "");

/** Help and feedback in the top bar (owner's pick 1a, 2026-10-16: "Report a problem" was only in
 * Settings): a bug report with the short diagnostics filled in (his 2a), a feature idea, a
 * question. Its button says Feedback, the owner's pick of three (C, 2026-10-16: people should report). */
export function HelpMenu() {
  useLanguage();
  const version = useAppVersion();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLSpanElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useDismiss(open, ref, close);
  const go = (url: string) => {
    setOpen(false);
    api.openLink(url).catch(() => {});
  };
  const report = () => {
    const versionField = `&version=${encodeURIComponent(`HubDeck ${version ?? "?"}, ${osName()}`)}`;
    share
      .diagnosticsBrief()
      .catch(() => "")
      .then((brief) => go(`${REPO}/issues/new?template=bug.yml${versionField}${brief ? `&diagnostics=${encodeURIComponent(brief)}` : ""}`));
  };
  // without a GitHub account (owner's "1 a", 2026-11-01: the account is the biggest barrier to
  // reports): the same short diagnostics go to the clipboard, the Discord opens, it is pasted in #help
  const reportOnDiscord = () => {
    const head = `HubDeck ${version ?? "?"}, ${osName()}`;
    share
      .diagnosticsBrief()
      .catch(() => "")
      .then((brief) => navigator.clipboard.writeText(brief ? `${head}
${brief}` : head).catch(() => {}))
      .then(() => {
        go(DISCORD);
        void told(t("help.discordReportCopied"), t("help.discordReportCopiedText"));
      });
  };
  return (
    <span className="pop-anchor help-menu" ref={ref}>
      <button className="tool ghost" aria-haspopup="menu" aria-expanded={open} title={t("help.title")} onClick={() => setOpen((o) => !o)}>
        <Icon name="message-square" />
        <span className="tb-label">{t("help.button")}</span>
      </button>
      {open && (
        <div className="popover help-pop" role="menu">
          <div className="pop-label">{t("help.title")}</div>
          <div className="menu-list">
            <button role="menuitem" className="menu-row compact" onClick={report}>
              <Icon name="alert" />
              <span className="menu-text">
                <b>{t("help.report")}</b>
                <small>{t("help.reportHelp")}</small>
              </span>
            </button>
            <button role="menuitem" className="menu-row compact" onClick={() => go(`${REPO}/issues/new?template=feature.yml`)}>
              <Icon name="sparkles" />
              <span className="menu-text">
                <b>{t("help.suggest")}</b>
              </span>
            </button>
            <button role="menuitem" className="menu-row compact" onClick={() => go(`${REPO}/discussions`)}>
              <Icon name="message-square" />
              <span className="menu-text">
                <b>{t("help.ask")}</b>
              </span>
            </button>
          </div>
          <p className="help">{t("help.menuText")}</p>
          {/* the server's one address (owner, 2026-10-30): no GitHub account needed */}
          <div className="menu-list">
            <button role="menuitem" className="menu-row compact" onClick={() => (setOpen(false), window.dispatchEvent(new CustomEvent("hubdeck:whats-new")))}>
              <Icon name="sparkles" />
              <span className="menu-text">
                <b>{t("whatsNew.menu")}</b>
              </span>
            </button>
            <button role="menuitem" className="menu-row compact" onClick={reportOnDiscord}>
              <Icon name="alert" />
              <span className="menu-text">
                <b>{t("help.discordReport")}</b>
                <small>{t("help.discordReportHelp")}</small>
              </span>
            </button>
            <button role="menuitem" className="menu-row compact" onClick={() => go(DISCORD)}>
              <Icon name="users" />
              <span className="menu-text">
                <b>{t("help.discord")}</b>
                <small>{t("help.discordHelp")}</small>
              </span>
            </button>
          </div>
        </div>
      )}
    </span>
  );
}
