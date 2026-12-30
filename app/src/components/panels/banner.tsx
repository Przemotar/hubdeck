import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { type LiveState } from "../../deck";
import { api, type EngineView, type Imported } from "../../engine";
import { localizeError, t, useLanguage } from "../../i18n";
import { AccessibilityBanner, CrashBanner, OfficialBanner, RingingBanner, Unresponsive, UpdateBanner } from "./banners";
import { Icon } from "../Icon";
import { controlLabel } from "./profiles";
import { askInWindow } from "../../confirm";

/** One bar at a time, the most important; the rest behind "2 more": three at once took 130 px from the deck and none was read
 * (an outside judge, 2026-12-22). What each child shows is its own matter, so the bars are counted where they stand. */
function OneAtATime({ children }: { children: ReactNode }) {
  useLanguage();
  const ref = useRef<HTMLDivElement>(null);
  const [n, setN] = useState(0);
  const [open, setOpen] = useState(false);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const count = () => setN(el.querySelectorAll(":scope > .banner").length);
    count();
    const seen = new MutationObserver(count);
    seen.observe(el, { childList: true });
    return () => seen.disconnect();
  }, []);
  return (
    <div className={`banners${n > 1 ? " has-more" : ""}${open && n > 1 ? " is-open" : ""}`} ref={ref}>
      {children}
      {n > 1 && (
        <button className="banner-more" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t("banner.less") : t("banner.more", { count: n - 1 })}
          <Icon name="chevron-down" />
        </button>
      )}
    </div>
  );
}

export function Banner({ live, view, onOpenProfiles, onOpenConnections, onShow }: { live: LiveState; view: EngineView; onOpenProfiles?: (ids: string[]) => void; onOpenConnections?: () => void; onShow?: (control: string) => void }) {
  useLanguage();
  const made = (view.state?.autoMade ?? []).map((id) => view.state?.profiles.find((p) => p.id === id)?.name).filter(Boolean) as string[];
  const names = made.length > 4 ? `${made.slice(0, 4).join(", ")} +${made.length - 4}` : made.join(", ");
  return (
    <OneAtATime>
      {view.error && <KeyError error={view.error} onClose={view.closeError} onOpenConnections={onOpenConnections} onShow={onShow} />}
      {live.deck.unresponsive.map((kind) => (
        <Unresponsive key={kind} kind={kind} />
      ))}
      <RingingBanner view={view} />
      <CrashBanner />
      <OfficialBanner />
      {live.deck.paused && (
        <div className="banner is-info" role="status">
          <Icon name="pause" />
          <span className="grow">{t("banner.paused")}</span>
          <button className="tool small" onClick={() => api.pauseDeck(false)}>
            <Icon name="play" />
            {t("banner.resume")}
          </button>
        </div>
      )}
      <UpdateBanner />
      <AccessibilityBanner />
      {view.state?.interruptedTry && (
        // a restart in the middle of a try took the draft off the deck (owner, 2026-10-22)
        <div className="banner is-info" role="status">
          <Icon name="sparkles" />
          <span className="grow">{t("try.interrupted", { name: view.state.profiles.find((p) => p.id === view.state?.interruptedTry)?.name ?? "" })}</span>
          <button className="tool small" onClick={() => api.tryProfile(view.state?.interruptedTry ?? null)}>
            {t("try.putBack")}
          </button>
          <button className="tool small" onClick={() => api.settleDraft(view.state?.interruptedTry ?? "", true)}>
            {t("try.useThis")}
          </button>
          <button className="icon-btn" aria-label={t("banner.close")} title={t("banner.close")} onClick={() => api.tryProfile(null)}>
            <Icon name="x" />
          </button>
        </div>
      )}
      {made.length > 0 && (
        <div className="banner is-info" role="status">
          <Icon name="sparkles" />
          <span className="grow">{t(made.length === 1 ? "auto.bannerOne" : "auto.banner", { names })}</span>
          {onOpenProfiles && (
            <button className="tool small" onClick={() => (onOpenProfiles(view.state?.autoMade ?? []), api.autoSeen())}>
              {t("auto.show")}
            </button>
          )}
          <button className="icon-btn" aria-label={t("banner.close")} title={t("banner.close")} onClick={() => api.autoSeen()}>
            <Icon name="x" />
          </button>
        </div>
      )}
      {(view.state?.appsJoined?.length ?? 0) > 0 && (
        <div className="banner is-info" role="status">
          <Icon name="link" />
          <span className="grow">{t("apps.joined", { names: view.state?.appsJoined?.join(", ") ?? "" })}</span>
          {onOpenConnections && (
            <button className="tool small" onClick={() => (onOpenConnections(), api.appsSeen())}>
              {t("auto.show")}
            </button>
          )}
          <button className="icon-btn" aria-label={t("banner.close")} title={t("banner.close")} onClick={() => api.appsSeen()}>
            <Icon name="x" />
          </button>
        </div>
      )}
      {view.state?.playing && (
        <div className="banner is-info" role="status">
          <Icon name="play" />
          <span className="grow">{t("games.banner")}</span>
          <button className="tool small" onClick={() => api.playGames(false)}>
            {t("games.stop")}
          </button>
        </div>
      )}
    </OneAtATime>
  );
}

const SERVICES = /\b(OBS|Streamlabs|Home Assistant|Spotify|Twitch)\b/;

function KeyError({ error, onClose, onOpenConnections, onShow }: { error: NonNullable<EngineView["error"]>; onClose: () => void; onOpenConnections?: () => void; onShow?: (control: string) => void }) {
  const control = /^([^/]+\/)?((keys|knobs|faders|rollers)\.\d+|dial)/.test(error.control);
  const service = SERVICES.exec(`${error.control} ${error.message}`)?.[1];
  const name = error.name || controlLabel(error.control);
  const why = error.why || localizeError(error.message).replace(/\s*\((wss?|https?):[^)]*\)/, "");
  const said = service && control && !why.includes(service) ? (/^(It does not answer|Nie odpowiada|応答がありません)$/.test(why) ? t("fault.silent", { service }) : `${service}: ${why}`) : why;
  const sentence = /[.!?。…]$/.test(said) ? said : `${said}.`;
  return (
    <div className="banner is-err" role="alert" title={error.message}>
      <Icon name="alert" />
      <span className="grow">
        <b>{t(!control ? "fault.service" : /(^|\/)keys\./.test(error.control) ? "fault.key" : "fault.other", { name })}</b> {sentence}
      </span>
      {service && onOpenConnections && (
        <button className="tool small" onClick={() => (onOpenConnections(), onClose())}>
          {t("fault.connections")}
        </button>
      )}
      {!service && control && onShow && (
        <button className="tool small" onClick={() => (onShow(error.control), onClose())}>
          {t("fault.show")}
        </button>
      )}
      <button className="icon-btn" aria-label={t("banner.close")} title={t("banner.close")} onClick={onClose}>
        <Icon name="x" />
      </button>
    </div>
  );
}

/**
 * An imported profile that runs commands, web requests or scripts: the user sees them and keeps it
 * or removes it before it is ever used (release audit, 2026-10-13). True = keep.
 */
export async function keepImported(p: Imported): Promise<boolean> {
  const runs = p.runs ?? [];
  if (!runs.length) return true;
  const list = runs.slice(0, 8).map((r) => `• ${r.length > 90 ? `${r.slice(0, 90)}…` : r}`).join("\n") + (runs.length > 8 ? `\n${t("import.runsMore", { count: runs.length - 8 })}` : "");
  const keep = await askInWindow({ title: t("import.runsTitle"), body: t("import.runsAsk", { name: p.name, list }), ok: t("import.keep"), cancel: t("import.remove") });
  if (!keep) await api.deleteProfile(p.id).catch(() => {});
  return keep;
}
