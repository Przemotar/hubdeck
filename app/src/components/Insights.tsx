import { useEffect, useRef, useState } from "react";
import { api, type InsightsView } from "../engine";
import { t, useLanguage, type Key } from "../i18n";
import { Icon } from "./Icon";

/**
 * "Help improve HubDeck" (owner, 2026-12-17): a weekly report of what is used and what breaks, only
 * after a yes, and the yes only beside the very report that would go (`engine/insights.rs`). A build
 * without a server shows none of it.
 */
interface Report {
  version: string;
  os: string;
  osVersion: string;
  language: string;
  profiles: number;
  modules: Record<string, number>;
  presets: string[];
  layers: string[];
  savers: string[];
  features: string[];
  actions: Record<string, { set: number; used: number; failed: number }>;
  errors: Record<string, number>;
  crashes: number;
}

/** Another place in the window changed the answer. */
const CHANGED = "hubdeck:insights";
const SYSTEMS: Record<string, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };

function useInsights(): [InsightsView | null, (on: boolean) => void] {
  const [view, setView] = useState<InsightsView | null>(null);
  useEffect(() => {
    const read = () => api.insights().then(setView, () => setView(null));
    read();
    window.addEventListener(CHANGED, read);
    return () => window.removeEventListener(CHANGED, read);
  }, []);
  return [view, (on) => void api.insightsSet(on).then(() => window.dispatchEvent(new Event(CHANGED)), () => {})];
}

/** A dialog over the window: Escape and a click beside it close it, the focus starts inside. */
function Sheet({ title, onClose, children, foot }: { title: string; onClose: () => void; children: React.ReactNode; foot: React.ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    box.current?.focus();
    return () => before?.focus?.();
  }, []);
  useEffect(() => {
    const on = (e: KeyboardEvent) => e.key === "Escape" && (e.stopPropagation(), onClose());
    window.addEventListener("keydown", on, true);
    return () => window.removeEventListener("keydown", on, true);
  });
  return (
    <div className="sheet-backdrop confirm-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="confirm insights" role="dialog" aria-modal="true" aria-labelledby="insights-title" tabIndex={-1} ref={box}>
        <h2 id="insights-title">{title}</h2>
        {children}
        <div className="confirm-foot">{foot}</div>
      </div>
    </div>
  );
}

const sum = (o: Record<string, number>) => Object.values(o).reduce((a, b) => a + b, 0);

function Decide({ on, onAnswer, onClose }: { on: boolean; onAnswer: (yes: boolean) => void; onClose: () => void }) {
  useLanguage();
  const [report, setReport] = useState<Report | null>(null);
  useEffect(() => {
    api.insightsReport().then((r) => setReport(r as Report | null), () => {});
  }, []);
  const used = report ? Object.values(report.actions).reduce((a, b) => a + b.used, 0) : 0;
  const rows: [Key, string][] = report
    ? [
        ["insights.row.system", `HubDeck ${report.version}, ${SYSTEMS[report.os] ?? report.os} ${report.osVersion}`],
        ["insights.row.modules", Object.entries(report.modules).map(([k, n]) => `${t(`module.${k}` as Key)}${n > 1 ? ` × ${n}` : ""}`).join(", ") || t("insights.none")],
        ["insights.row.looks", t("insights.looksValue", { presets: report.presets.length, layers: report.layers.length, savers: report.savers.length })],
        ["insights.row.actions", t("insights.actionsValue", { n: Object.keys(report.actions).length, used })],
        ["insights.row.settings", t("insights.settingsValue", { n: report.features.length, profiles: report.profiles })],
        ["insights.row.errors", t("insights.errorsValue", { n: sum(report.errors), crashes: report.crashes })],
      ]
    : [];
  return (
    <Sheet
      title={t("insights.title")}
      onClose={onClose}
      foot={
        on ? (
          <button className="tool" onClick={onClose}>
            {t("insights.close")}
          </button>
        ) : (
          <>
            <button className="tool" onClick={() => onAnswer(false)}>
              {t("insights.no")}
            </button>
            <button className="tool primary" onClick={() => onAnswer(true)}>
              {t("insights.yes")}
            </button>
          </>
        )
      }
    >
      <p>{t("insights.lead")}</p>
      <dl className="insights-rows">
        {rows.map(([label, value]) => (
          <div key={label}>
            <dt>{t(label)}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <p className="insights-never">
        <Icon name="lock" />
        <span>{t("insights.never")}</span>
      </p>
      {report && (
        <details className="insights-exact">
          <summary>{t("insights.exact")}</summary>
          <pre>{JSON.stringify(report, null, 2)}</pre>
        </details>
      )}
    </Sheet>
  );
}

/** The one question, some days after the start; either answer is kept. */
export function InsightsBanner() {
  useLanguage();
  const [view, answer] = useInsights();
  const [open, setOpen] = useState(false);
  if (!view?.available || !view.ask) return null;
  return (
    <>
      <div className="banner is-info" role="status">
        <Icon name="gauge" />
        <span className="grow">{t("insights.ask")}</span>
        <button className="tool small" onClick={() => answer(false)}>
          {t("insights.no")}
        </button>
        <button className="tool small primary" onClick={() => setOpen(true)}>
          {t("insights.see")}
        </button>
      </div>
      {open && <Decide on={false} onClose={() => setOpen(false)} onAnswer={answer} />}
    </>
  );
}

/** Settings > Help: the switch, and what is sent. */
export function InsightsSettings() {
  useLanguage();
  const [view, answer] = useInsights();
  const [open, setOpen] = useState(false);
  if (!view?.available) return null;
  return (
    <section className="sec">
      <h3 className="sec-title">{t("insights.title")}</h3>
      <label className="check">
        {/* on only from beside the report; off at once */}
        <input type="checkbox" checked={view.on} onChange={(e) => (e.target.checked ? setOpen(true) : answer(false))} />
        {t("insights.switch")}
      </label>
      <p className="help">{view.on ? (view.sent ? t("insights.sentOn", { day: view.sent }) : t("insights.soon")) : t("insights.off")}</p>
      {view.on && (
        <button className="tool align-start" onClick={() => setOpen(true)}>
          <Icon name="eye" />
          {t("insights.see")}
        </button>
      )}
      {open && <Decide on={view.on} onClose={() => setOpen(false)} onAnswer={(yes) => (setOpen(false), answer(yes))} />}
    </section>
  );
}

/** A crash report read and sent with a click, no GitHub account; GitHub stays the other way. */
export function CrashSheet({ text, onGitHub, onClose, onSent }: { text: string; onGitHub: () => void; onClose: () => void; onSent: () => void }) {
  useLanguage();
  const [state, setState] = useState<"idle" | "sending" | "failed">("idle");
  return (
    <Sheet
      title={t("insights.crashTitle")}
      onClose={onClose}
      foot={
        <>
          <button className="tool" onClick={() => (onGitHub(), onClose())}>
            {t("insights.crashGitHub")}
          </button>
          <button
            className="tool primary"
            disabled={state === "sending"}
            onClick={() => {
              setState("sending");
              api.insightsCrash(text).then(onSent, () => setState("failed"));
            }}
          >
            {t(state === "sending" ? "insights.crashSending" : "insights.crashSend")}
          </button>
        </>
      }
    >
      <p>{t("insights.crashLead")}</p>
      <pre className="insights-crash" tabIndex={0}>
        {text}
      </pre>
      {state === "failed" && <p role="alert">{t("insights.crashFailed")}</p>}
    </Sheet>
  );
}
