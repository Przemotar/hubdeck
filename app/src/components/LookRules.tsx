import { invoke } from "@tauri-apps/api/core";
import { useEffect, useId, useState } from "react";
import { api, type AppInfo, type EngineView, type Look, type LookRule, type RuleCondition } from "../engine";
import { t, type Key } from "../i18n";
import { Icon } from "./Icon";
import { IconPicker } from "./IconPicker";
import { NamedField } from "./Inspector";

const KINDS: RuleCondition["kind"][] = ["metric", "playing", "micMuted", "appFront", "time", "homeAssistant"];
const COMPARE = ["is", "isNot", "above", "below"] as const;
const METRICS = ["cpu", "ram", "gpu", "cpuTemp", "gpuTemp"] as const;

/** A new rule of a kind, with a sensible start (CPU over 80 %, the evening). */
function fresh(kind: RuleCondition["kind"]): RuleCondition {
  switch (kind) {
    case "metric":
      return { kind, metric: "cpu", above: 80 };
    case "appFront":
      return { kind, app: "" };
    case "time":
      return { kind, from: "22:00", to: "06:00" };
    case "homeAssistant":
      return { kind, entity: "", op: "is", value: "on" };
    default:
      return { kind };
  }
}

type HaRule = Extract<RuleCondition, { kind: "homeAssistant" }>;

/** A Home Assistant entity and what its state must be, with the state it has now: a door says "on", not "open". */
function HaCondition({ when, onChange }: { when: HaRule; onChange: (w: HaRule) => void }) {
  const id = useId();
  const [states, setStates] = useState<Record<string, string>>({});
  useEffect(() => {
    const ask = () =>
      invoke<{ value: string; label: string }[] | null>("names_list", { what: "ha.states", arg: null }).then(
        (l) => Array.isArray(l) && setStates(Object.fromEntries(l.map((n) => [n.value, n.label]))),
        () => {},
      );
    ask();
    // read over the network: the first answer comes a moment after the first ask
    const timers = [window.setTimeout(ask, 1500), window.setInterval(ask, 3000)];
    return () => (window.clearTimeout(timers[0]), window.clearInterval(timers[1]));
  }, []);
  const now = states[when.entity];
  return (
    <>
      <NamedField id={id} value={when.entity} onChange={(entity) => onChange({ ...when, entity })} what="ha.any" />
      <div className="row rule-when">
        <select className="input rule-op" aria-label={t("rules.compare")} value={when.op} onChange={(e) => onChange({ ...when, op: e.target.value as HaRule["op"] })}>
          {COMPARE.map((op) => (
            <option key={op} value={op}>
              {t(`rules.op.${op}` as Key)}
            </option>
          ))}
        </select>
        <input className="input" aria-label={t("rules.state")} value={when.value} onChange={(e) => onChange({ ...when, value: e.target.value })} />
      </div>
      {now !== undefined && (
        <p className="help">
          {t("rules.stateNow", { state: now })}{" "}
          {now !== when.value && (
            <button type="button" className="link-btn" onClick={() => onChange({ ...when, value: now })}>
              {t("rules.useState")}
            </button>
          )}
        </p>
      )}
    </>
  );
}

/**
 * Looks by conditions (owner's "2 a", 2026-10-25, step 4; as Bitfocus Companion's feedbacks): each
 * rule says when, and how the key looks then; a later rule wins. The deck checks them four times
 * a second.
 */
export function LookRules({ view, look, onChange }: { view: EngineView; look: Look; onChange: (l: Look) => void }) {
  const rules = look.rules ?? [];
  const [apps, setApps] = useState<AppInfo[]>([]);
  // the rule whose icon is being picked
  const [picking, setPicking] = useState<number | null>(null);
  useEffect(() => {
    api.apps().then((a) => setApps(Array.isArray(a) ? a : []), () => {});
  }, []);
  const set = (next: LookRule[]) => onChange({ ...look, rules: next.length ? next : undefined });
  const at = (i: number, r: LookRule) => set(rules.map((x, j) => (j === i ? r : x)));
  const appName = (exe: string) => exe.split(/[\\/]/).pop()!;
  return (
    <div className="rules">
      <p className="help">{t("rules.help")}</p>
      {rules.map((r, i) => (
        <section key={i} className="rule" aria-label={t("rules.rule", { n: i + 1 })}>
          <div className="row rule-when">
            <select className="input" aria-label={t("rules.when")} value={r.when.kind} onChange={(e) => at(i, { ...r, when: fresh(e.target.value as RuleCondition["kind"]) })}>
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {t(`rules.kind.${k}` as Key)}
                </option>
              ))}
            </select>
            <button className="tool small ghost icon-only" aria-label={t("rules.remove", { n: i + 1 })} title={t("rules.remove", { n: i + 1 })} onClick={() => (setPicking(null), set(rules.filter((_, j) => j !== i)))}>
              <Icon name="trash" />
            </button>
          </div>
          {r.when.kind === "metric" && (
            <div className="row rule-when">
              <select className="input" aria-label={t("rules.metric")} value={r.when.metric} onChange={(e) => at(i, { ...r, when: { ...r.when, metric: e.target.value } as RuleCondition })}>
                {METRICS.map((m) => (
                  <option key={m} value={m}>
                    {t(`rules.metric.${m}` as Key)}
                  </option>
                ))}
              </select>
              <span className="label">{t("rules.above")}</span>
              <input className="input rule-num" type="number" aria-label={t("rules.above")} min={0} max={150} value={r.when.above} onChange={(e) => at(i, { ...r, when: { ...r.when, above: Number(e.target.value) } as RuleCondition })} />
            </div>
          )}
          {r.when.kind === "appFront" && (
            <select className="input" aria-label={t("rules.app")} value={r.when.app} onChange={(e) => at(i, { ...r, when: { kind: "appFront", app: e.target.value } })}>
              <option value="">{t("rules.pickApp")}</option>
              {(() => {
                // the app the rule names, kept in the list when it is not running now
                const app = r.when.kind === "appFront" ? r.when.app : "";
                return app && !apps.some((a) => appName(a.exe) === app) ? <option value={app}>{app}</option> : null;
              })()}
              {apps.map((a) => (
                <option key={a.exe} value={appName(a.exe)}>
                  {a.title || appName(a.exe)}
                </option>
              ))}
            </select>
          )}
          {r.when.kind === "time" && (
            <div className="row rule-when">
              <input className="input" type="time" aria-label={t("rules.from")} value={r.when.from} onChange={(e) => at(i, { ...r, when: { ...r.when, from: e.target.value } as RuleCondition })} />
              <span className="label">–</span>
              <input className="input" type="time" aria-label={t("rules.to")} value={r.when.to} onChange={(e) => at(i, { ...r, when: { ...r.when, to: e.target.value } as RuleCondition })} />
            </div>
          )}
          {r.when.kind === "homeAssistant" && <HaCondition when={r.when} onChange={(when) => at(i, { ...r, when })} />}
          <span className="label">{t("rules.then")}</span>
          <div className="row rule-then">
            {/* each part on or off, with its color: a rule changes only what it turns on */}
            <label className="check">
              <input type="checkbox" checked={!!r.look.bg} onChange={(e) => at(i, { ...r, look: { ...r.look, bg: e.target.checked ? "#c0392b" : undefined } })} />
              {t("look.background")}
            </label>
            {r.look.bg && <input type="color" aria-label={t("rules.bgColor")} value={r.look.bg} onChange={(e) => at(i, { ...r, look: { ...r.look, bg: e.target.value } })} />}
            <label className="check">
              <input type="checkbox" checked={!!r.look.ring} onChange={(e) => at(i, { ...r, look: { ...r.look, ring: e.target.checked ? "#f5c542" : undefined } })} />
              {t("designer.frameColor")}
            </label>
            {r.look.ring && <input type="color" aria-label={t("designer.ringColor")} value={r.look.ring} onChange={(e) => at(i, { ...r, look: { ...r.look, ring: e.target.value } })} />}
            <select className="input" aria-label={t("designer.motion")} value={r.look.motion ?? ""} onChange={(e) => at(i, { ...r, look: { ...r.look, motion: (e.target.value || undefined) as Look["motion"] } })}>
              <option value="">{t("rules.noMotion")}</option>
              <option value="pulse">{t("designer.motion.pulse")}</option>
              <option value="shine">{t("designer.motion.shine")}</option>
              <option value="glow">{t("designer.motion.glow")}</option>
              <option value="sweep">{t("designer.motion.sweep")}</option>
              <option value="sparkle">{t("designer.motion.sparkle")}</option>
            </select>
          </div>
          <div className="row rule-then">
            <label className="check">
              <input
                type="checkbox"
                checked={!!(r.look.icon || r.look.image)}
                onChange={(e) => {
                  at(i, { ...r, look: { ...r.look, icon: e.target.checked ? "bell" : undefined, image: undefined } });
                  setPicking(e.target.checked ? i : null);
                }}
              />
              {t("look.icon")}
            </label>
            {(r.look.icon || r.look.image) && (
              <button type="button" className="tool small" aria-expanded={picking === i} onClick={() => setPicking(picking === i ? null : i)}>
                {r.look.icon && !r.look.image && <span className="rule-icon" aria-hidden dangerouslySetInnerHTML={{ __html: view.icons.find((x) => x.name === r.look.icon)?.svg ?? "" }} />}
                {t("look.changeIcon")}
              </button>
            )}
            <label className="check">
              <input type="checkbox" checked={r.look.label !== undefined && r.look.label !== null} onChange={(e) => at(i, { ...r, look: { ...r.look, label: e.target.checked ? (look.label ?? "") : undefined } })} />
              {t("look.label")}
            </label>
            {r.look.label !== undefined && r.look.label !== null && <input className="input rule-label" aria-label={t("rules.label")} value={r.look.label} onChange={(e) => at(i, { ...r, look: { ...r.look, label: e.target.value } })} />}
          </div>
          {picking === i && (
            <div className="rule-icons">
              <IconPicker view={view} value={r.look.icon} onChange={(icon) => at(i, { ...r, look: { ...r.look, icon, image: undefined } })} onPicture={(image) => at(i, { ...r, look: { ...r.look, image, icon: undefined } })} />
            </div>
          )}
        </section>
      ))}
      <button className="tool small align-start" onClick={() => set([...rules, { when: fresh("metric"), look: { bg: "#c0392b" } }])}>
        <Icon name="plus" />
        {t("rules.add")}
      </button>
    </div>
  );
}

/** The values a label can show, to put in with a click (`{cpu}` and the like, `rules.rs`). */
export const LABEL_VALUES = ["cpu", "ram", "gpu", "cpuTemp", "gpuTemp", "time", "date", "song", "artist", "app"] as const;

export function LabelValues({ label, onChange }: { label: string; onChange: (label: string) => void }) {
  return (
    <div className="label-values" role="group" aria-label={t("rules.values")}>
      <span className="label">{t("rules.values")}</span>
      {LABEL_VALUES.map((v) => (
        <button key={v} className="chip small" title={`{${v}}`} onClick={() => onChange(`${label}${label && !label.endsWith(" ") && !label.endsWith("\n") ? " " : ""}{${v}}`)}>
          {t(`rules.value.${v}` as Key)}
        </button>
      ))}
    </div>
  );
}
