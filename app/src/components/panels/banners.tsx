import { localizeError, t, useLanguage } from "../../i18n";
import { useEffect, useState } from "react";
import { api, type CrashReport, type EngineView } from "../../engine";
import { Icon } from "../Icon";
import { demoParam } from "../../demo/params";
import { osName, updates, useAppVersion, useUpdateAvailable } from "../../update";
import { REPO } from "./settings";
import { CrashSheet } from "../Insights";
import { moduleName } from "./profiles";
import { type ModuleKind } from "../../deck";

/** A newer version found at start: a calm banner; installs only when asked. */
/** macOS: without Accessibility, shortcuts and typed text from the deck do nothing; say so and
 *  lead to the switch. Checked again every few seconds until it is on. */
export function AccessibilityBanner() {
  useLanguage();
  const [ok, setOk] = useState(true);
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    let live = true;
    const check = () => api.accessibilityOk().then((v) => live && setOk(v !== false), () => {});
    check();
    const timer = window.setInterval(check, 4000);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
  }, []);
  if (ok) return null;
  return (
    <div className="banner is-info" role="status">
      <Icon name="keyboard" />
      <span className="grow">{t("access.banner")}</span>
      <button className="tool small" onClick={() => api.accessibilityAsk().catch(() => {})}>
        {t("access.allow")}
      </button>
    </div>
  );
}

/** The official app runs beside HubDeck: both write to the deck, the keys flicker and modules stop answering. Said
 * until it is quit; looked at again every few seconds while the window is open. */
export function OfficialBanner() {
  useLanguage();
  const [runs, setRuns] = useState(false);
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return setRuns(demoParam("banner")?.includes("official") ?? false);
    let live = true;
    const check = () => api.officialRunning().then((v) => live && setRuns(v === true), () => {});
    check();
    const timer = window.setInterval(() => !document.hidden && check(), 8000);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
  }, []);
  if (!runs) return null;
  return (
    <div className="banner is-warn" role="status">
      <Icon name="alert" />
      <span className="grow">{t("banner.official")}</span>
    </div>
  );
}

/** After HubDeck ended without quitting (a crash, Task Manager): when, and the details to copy. */
export function CrashBanner() {
  useLanguage();
  const [report, setReport] = useState<CrashReport | null>(null);
  const [copied, setCopied] = useState(false);
  const [sheet, setSheet] = useState(false);
  const [sent, setSent] = useState(false);
  const [direct, setDirect] = useState(false);
  const appVersion = useAppVersion();
  useEffect(() => {
    api.insights().then((v) => setDirect(v.available), () => {});
    api.crashReport().then(setReport, () => setReport(null));
  }, []);
  if (!report) return null;
  const at = report.at.slice(11, 16);
  const ran = report.ranSeconds === undefined ? "" : ` It had run for ${report.ranSeconds < 120 ? `${report.ranSeconds} s` : `${Math.round(report.ranSeconds / 60)} min`}; exit code ${report.exit ?? "not known"}.`;
  const head = [`HubDeck ended without quitting at ${report.at}${report.restarted ? " (started again by its guard)" : ""}.${ran}`, report.panic ?? ""];
  const brief = [...head, ...report.log.slice(-25).map((l) => l.slice(0, 220))].join("\n").slice(0, 5000);
  const onGitHub = () => {
    const version = `&version=${encodeURIComponent(`HubDeck ${appVersion ?? "?"}, ${osName()}`)}`;
    api.openLink(`${REPO}/issues/new?template=bug.yml&title=${encodeURIComponent(`HubDeck stopped at ${at}`)}${version}&diagnostics=${encodeURIComponent(brief)}`).catch(() => {});
  };
  const details = [...head, "", ...report.log].join("\n");
  return (
    <div className="banner is-warn" role="status">
      <Icon name="alert" />
      <span className="grow">{sent ? t("insights.crashSent") : t(report.restarted ? "crash.back" : "crash.stopped", { at })}</span>
      <button className="tool small" onClick={() => navigator.clipboard.writeText(details).then(() => setCopied(true), () => {})}>
        <Icon name="copy" />
        {copied ? t("crash.copied") : t("crash.copy")}
      </button>
      <button
        className="tool small primary"
        onClick={() => {
          // the moment people report most willingly (owner's pick 1a, 2026-10-16); the log is
          // scrubbed by crash_report, cut to what the form's address takes
          if (direct) setSheet(true);
          else onGitHub();
        }}
      >
        <Icon name="alert" />
        {t("crash.report")}
      </button>
      <button className="tool small" onClick={() => (api.crashSeen(), setReport(null))}>
        {t("crash.ok")}
      </button>
      {sheet && <CrashSheet text={brief} onGitHub={onGitHub} onClose={() => setSheet(false)} onSent={() => (setSheet(false), setSent(true))} />}
    </div>
  );
}

/** A timer that ran out says where it is and stops from here (a timer on another page or profile
 * only lights the base's edge; owner, 2026-10-16). */
export function RingingBanner({ view }: { view: EngineView }) {
  useLanguage();
  const ringing = view.state?.ringing ?? [];
  return (
    <>
      {ringing.map((r) => {
        const name = r.label ?? t("ringing.timer");
        const page = r.page && view.profile?.id === r.profile ? (view.profile.pages?.find((p) => p.id === r.page)?.name ?? r.page) : r.page;
        const where = r.profile !== view.state?.active ? t("ringing.onProfile", { profile: r.profileName }) : page ? t("ringing.onPage", { page }) : "";
        return (
          <div key={`${r.profile}/${r.control}`} className="banner is-warn" role="alert">
            <Icon name="timer" />
            <span className="grow">{t("ringing.text", { name, where })}</span>
            <button className="tool small primary" onClick={() => api.timerStop(r.profile, r.control).catch(() => {})}>
              {t("ringing.stop")}
            </button>
          </div>
        );
      })}
    </>
  );
}

export function UpdateBanner() {
  useLanguage();
  const [info, dismiss] = useUpdateAvailable();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const version = info?.version;
  useEffect(() => {
    if (version) api.insightsStep("update.seen");
  }, [version]);
  if (!info) return null;
  return (
    <>
      <div className="banner is-info" role="status">
        <Icon name="sparkles" />
        <span className="grow">
          {t("updates.available", { version: info.version })}
          {error && <span className="banner-note"> ({localizeError(error)})</span>}
        </span>
        {info.notes && (
          <button className="tool ghost small" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
            {t("updates.whatsNew")}
          </button>
        )}
        <button
          className="tool small primary"
          disabled={busy}
          onClick={() => {
            setBusy(true);
            setError(null);
            api.insightsStep("update.install");
            updates.install().catch((e) => (setError(String(e)), setBusy(false)));
          }}
        >
          <Icon name="download" />
          {busy ? t("updates.installing") : t("updates.install")}
        </button>
        <button className="icon-btn" aria-label={t("updates.later")} title={t("updates.later")} onClick={() => (api.insightsStep("update.later"), dismiss())}>
          <Icon name="x" />
        </button>
      </div>
      {open && <div className="banner-notes">{info.notes}</div>}
    </>
  );
}

const IS_WINDOWS = navigator.userAgent.includes("Windows");

/** Restart a wedged module's USB device (Windows, with a UAC prompt); reseating always works. */
export function Unresponsive({ kind }: { kind: string }) {
  useLanguage();
  const [state, setState] = useState<"idle" | "busy" | string>("idle");
  const name = ["base", "keys", "faders", "knobs", "rollers", "dial"].includes(kind) ? moduleName(kind as ModuleKind) : kind;
  return (
    <div className="banner is-warn" role="alert">
      <Icon name="alert" />
      <span className="grow">
        {t(IS_WINDOWS ? "banner.unresponsiveWin" : "banner.unresponsive", { name })}
        {state !== "idle" && state !== "busy" && <span className="banner-note"> ({state})</span>}
      </span>
      {IS_WINDOWS && (
        <button
          className="tool small"
          disabled={state === "busy"}
          onClick={() => {
            setState("busy");
            api.restartModule(kind).then(
              () => setState(t("banner.restarted")),
              (e) => setState(String(e)),
            );
          }}
        >
          <Icon name="refresh-cw" />
          {state === "busy" ? t("banner.restarting") : t("banner.restart")}
        </button>
      )}
    </div>
  );
}
