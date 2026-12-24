import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t, tNode, useLanguage, type Key } from "../i18n";
import { Icon } from "./Icon";

/** Mirrors PanelGeometry in src-tauri/src/engine/render.rs. */
interface Geometry {
  x0: number;
  y0: number;
  dx: number;
  dy: number;
  w: number;
  h: number;
}

interface Calibration {
  geometry: Geometry;
  selected: number;
}

const PARAMS: (keyof Geometry)[] = ["x0", "y0", "dx", "dy", "w", "h"];

const DEFAULTS: Geometry = { x0: 0, y0: 0, dx: 100, dy: 99, w: 79, h: 75 };

const VARIANTS: [string, Key, Key][] = [
  ["A", "compare.a", "compare.aHelp"],
  ["B", "compare.b", "compare.bHelp"],
  ["C", "compare.c", "compare.cHelp"],
];

/** Switch the keys between drawing methods to compare them on the hardware. */
export function ComparePicker() {
  useLanguage();
  const [variant, setVariant] = useState<string | null>(null);
  const pick = (v: string | null) => {
    setVariant(v);
    invoke("render_compare", { variant: v }).catch((e) => console.error(e));
  };
  useEffect(() => () => void invoke("render_compare", { variant: null }).catch(() => {}), []);
  return (
    <section className="sec compare">
      {/* for finding a fault of the hardware, not for setting the keys up: folded away */}
      <details className="more-opts">
      <summary>{t("compare.title")}</summary>
      <p className="help">{t("compare.help")}</p>
      <div className="row wrap">
        {VARIANTS.map(([v, label, help]) => (
          <button key={v} className={`tool small${variant === v ? " is-active" : ""}`} title={t(help)} onClick={() => pick(v)}>
            {t(label)}
          </button>
        ))}
        <button className={`tool small${variant === null ? " is-active" : ""}`} onClick={() => pick(null)}>
          {t("compare.off")}
        </button>
      </div>
      {variant && <p className="help">{t(VARIANTS.find(([v]) => v === variant)?.[2] ?? "compare.off")}</p>}
      </details>
    </section>
  );
}

/** A key as it looks behind the deck's frame while the drawing is off by (x, y) px: what lies past the window is hidden by the frame. */
function KeyPicture({ x, y, size = 1 }: { x: number; y: number; size?: number }) {
  const id = `calib-win-${x}-${y}`;
  const [w, h] = [79 * size, 75 * size];
  return (
    <svg className="calib-key" viewBox="0 0 103 99" aria-hidden="true">
      <defs>
        <clipPath id={id}>
          <rect x="12" y="12" width="79" height="75" rx="7" />
        </clipPath>
      </defs>
      <rect width="103" height="99" rx="10" className="calib-frame" />
      <g clipPath={`url(#${id})`}>
        <rect x="12" y="12" width="79" height="75" fill="#0b0a0e" />
        <g transform={`translate(${12 + x} ${12 + y})`}>
          <rect width={w} height={h} fill="#26232f" />
          <rect x="-1.5" y="-1.5" width={w + 3} height={h + 3} fill="none" stroke="#ff2d2d" strokeWidth="3" />
          <rect x="1.5" y="1.5" width={w - 3} height={h - 3} fill="none" stroke="#2dff6a" strokeWidth="3" />
        </g>
      </g>
    </svg>
  );
}

/** Which way the arrows go, as the user sees them: right, down, left, up. */
const SIDES = [
  ["right", "arrow-right", 1, 0],
  ["down", "arrow-down", 0, 1],
  ["left", "arrow-left", -1, 0],
  ["up", "arrow-up", 0, -1],
] as const;

/** A step to a side the user sees, in the panel's own directions: a module that stands on its side has its columns running down. */
export function inPanel(dx: number, dy: number, turn: number): [number, number] {
  const quarter = ((Math.round(turn / 90) % 4) + 4) % 4;
  let [x, y] = [dx, dy];
  for (let i = 0; i < quarter; i++) [x, y] = [y, -x];
  return [x + 0, y + 0];
}

/** Fine-tune where the keys sit on the panel, with double borders shown on the hardware. `turn`: how the keys module stands, degrees. */
export function CalibrationPanel({ onClose, turn = 0 }: { onClose: () => void; turn?: number }) {
  useLanguage();
  const [cal, setCal] = useState<Calibration | null>(null);
  const [finer, setFiner] = useState(false);

  useEffect(() => {
    invoke<Calibration>("calibration_start").then(setCal);
    const un = listen<Calibration | null>("engine://calibration", (e) => e.payload && setCal(e.payload));
    return () => {
      un.then((u) => u());
    };
  }, []);

  if (!cal) return <aside className="inspector sectioned side-panel" />;

  const push = (geometry: Geometry, selected = cal.selected) => {
    setCal({ geometry, selected });
    invoke("calibration_set", { geometry, selected }).catch((e) => console.error(e));
  };
  const finish = (save: boolean) => invoke("calibration_stop", { save }).finally(onClose);
  const g = cal.geometry;
  const sideways = Math.round(turn / 90) % 2 !== 0;
  /** One number with its minus and plus, lit while the dial on the deck changes it. */
  const row = (key: keyof Geometry, name: string, help?: string) => (
    <div key={key} role="listitem" className={`calib-row${cal.selected === PARAMS.indexOf(key) ? " is-active" : ""}`}>
      <button className="calib-name" onClick={() => push(g, PARAMS.indexOf(key))}>
        <b>{name}</b>
        {help && <small>{help}</small>}
      </button>
      <button className="icon-btn" aria-label={t("calib.minus", { name })} onClick={() => push({ ...g, [key]: g[key] - 1 }, PARAMS.indexOf(key))}>
        <Icon name="minus" />
      </button>
      <span className="mono calib-value">{g[key]}</span>
      <button className="icon-btn" aria-label={t("calib.plus", { name })} onClick={() => push({ ...g, [key]: g[key] + 1 }, PARAMS.indexOf(key))}>
        <Icon name="plus" />
      </button>
    </div>
  );
  const red = <b style={{ color: "#ff5a5a" }}>{t("calib.red")}</b>;
  // the gaps are for the few whose first keys fit and the last do not
  const gaps = finer || PARAMS[cal.selected] === "dx" || PARAMS[cal.selected] === "dy";

  return (
    <aside className="inspector sectioned side-panel">
      <div className="insp-head panel-head">
        <span className="ph-icon">
          <Icon name="crosshair" />
        </span>
        <div className="grow">
          <div className="crumb">{t("module.keys")}</div>
          <h2>{t("calib.title")}</h2>
        </div>
        <button className="icon-btn" onClick={() => finish(false)} aria-label={t("calib.cancel")} title={t("calib.cancel")}>
          <Icon name="x" />
        </button>
      </div>
      {/* pictures instead of a paragraph about lines (owner, 2026-12-23) */}
      <section className="sec">
        <div className="calib-pair">
          <figure>
            <KeyPicture x={-6} y={0} />
            <figcaption>
              <b>{t("calib.bad")}</b>
              <small>{t("calib.badHelp")}</small>
            </figcaption>
          </figure>
          <figure className="is-good">
            <KeyPicture x={0} y={0} />
            <figcaption>
              <b>{t("calib.good")}</b>
              <small>{t("calib.goodHelp")}</small>
            </figcaption>
          </figure>
        </div>
      </section>
      <section className="sec">
        <p className="calib-say">{tNode("calib.push", { red })}</p>
        <div className="calib-pad">
          {SIDES.map(([side, icon, dx, dy]) => {
            const [x, y] = inPanel(dx, dy, turn);
            const at = x !== 0 ? 0 : 1;
            return (
              <button key={side} className={`calib-arrow is-${side}${cal.selected === at ? " is-active" : ""}`} aria-label={t(`calib.${side}`)} title={t(`calib.${side}`)} onClick={() => push({ ...g, x0: g.x0 + x, y0: g.y0 + y }, at)}>
                <Icon name={icon} />
              </button>
            );
          })}
          <KeyPicture x={0} y={0} />
        </div>
      </section>
      <section className="sec">
        <h3 className="sec-title">{t("calib.size")}</h3>
        <p className="help">{tNode("calib.sizeHelp", { red })}</p>
        <div className="calib-list" role="list">
          {row(sideways ? "h" : "w", t("calib.w"))}
          {row(sideways ? "w" : "h", t("calib.h"))}
        </div>
        <details className="more-opts" open={gaps} onToggle={(e) => setFiner(e.currentTarget.open)}>
          <summary>{t("calib.finer")}</summary>
          <div className="calib-list" role="list">
            {row(sideways ? "dy" : "dx", t("calib.dx"))}
            {row(sideways ? "dx" : "dy", t("calib.dy"))}
          </div>
        </details>
        <div className="calib-tip">
          <Icon name="info" />
          <span>{t("calib.deck")}</span>
        </div>
      </section>
      {/* diagnostic, dev builds only (owner's decision 2026-10-09) */}
      {import.meta.env.DEV && <ComparePicker />}
      <section className="sec end">
        <div className="row">
          <button className="tool primary grow" onClick={() => finish(true)}>
            <Icon name="check" />
            {t("calib.save")}
          </button>
          <button className="tool" onClick={() => finish(false)}>
            {t("calib.cancel")}
          </button>
        </div>
        <button className="tool ghost small align-start" onClick={() => push(DEFAULTS)}>
          <Icon name="rotate-cw" />
          {t("calib.reset")}
        </button>
      </section>
    </aside>
  );
}
