import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { confirmed, told } from "../confirm";
import { hubsThere, type DeckSnapshot, type HubInfo, type ModuleKind } from "../deck";
import { api, type EngineView, type HubState } from "../engine";
import { t, useLanguage } from "../i18n";
import { Icon } from "./Icon";
import { useDismiss } from "./Panels";
import { CX, CY, GH, GW, MARGIN, placeModules, stageBox, U, type Placement } from "../layout";

const range = (n: number) => [...Array(n).keys()];
/** What tells a module from another at a glance, unturned, in the base's units: plain shapes, no filters. */
const MARKS: Partial<Record<ModuleKind, ReactNode>> = {
  keys: range(15).map((i) => <rect key={i} x={48 + (i % 5) * 62} y={52 + Math.floor(i / 5) * 66} width="52" height="56" rx="10" />),
  dial: <circle cx="100" cy="100" r="66" />,
  knobs: [[52, 63], [148, 63], [100, 138]].map(([x, y]) => <circle key={x} cx={x} cy={y} r="32" />),
  faders: range(5).map((i) => <rect key={i} x={44 + i * 72} y="38" width="24" height="124" rx="12" />),
  rollers: [45, 217].map((x) => <rect key={x} x={x} y="30" width="138" height="40" rx="8" />),
};

export const hubName = (hub: { name: string | null }, i: number) => hub.name ?? t("hubs.name", { n: i + 1 });
/** Why a hub's scene goes slower, or waits (0), said in full. */
export const paceText = (rate: number) => (rate ? t("hubs.slowed", { rate }) : t("hubs.waitsHelp"));

/** The hubs besides the one the window shows, by name. */
export const useOtherHubs = (view: EngineView) => (view.whole?.hubs ?? []).map((h, i) => ({ id: h.id, name: hubName(h, i) })).filter((h) => h.id !== view.hub);
/** The hub the window shows when it is one after the first, and what the first one is called. */
export function useFurtherHub(view: EngineView): { hub: HubState | null; first: string } {
  const hubs = view.whole?.hubs ?? [];
  const at = hubs.findIndex((h) => h.id === view.hub);
  return { hub: at > 0 ? hubs[at] : null, first: hubs.length ? hubName(hubs[0], 0) : "" };
}

let seen = false;

/** Several hubs above the large drawing, small and as each stands; a click shows one large, a double click names it, a right click
 * opens its menu (so does a click on one that is not attached: there is nothing else to do with it). `states`: how fast each one's
 * scene goes, and what it wears. */
export function HubStrip({ deck, states, saved, shown, onPick }: { deck: DeckSnapshot; states?: HubState[]; saved: Record<string, Placement>; shown?: string; onPick: (id: string) => void }) {
  useLanguage();
  const [naming, setNaming] = useState<string | null>(null);
  const [menu, setMenu] = useState<{ id: string; x: number; y: number } | null>(null);
  const open = menu && deck.hubs?.findIndex((h) => h.id === menu.id);
  useEffect(() => {
    if (!seen) api.insightsStep("hub.seen");
    seen = true;
  }, []);
  const rename = (hub: HubInfo, name: string) => {
    setNaming(null);
    if (name.trim() === (hub.name ?? "")) return;
    api.insightsStep("hub.renamed");
    api.renameHub(hub.id, name).catch((e) => console.error("hub_rename", e));
  };
  // a fader draws the window anew many times a second: the drawings only when a module or a hub changes
  const drawings = useMemo(() => (deck.hubs ?? []).map((h) => <Small key={h.id} deck={deck} hub={h} saved={saved} />), [deck, saved]);
  const there = hubsThere(deck);
  return (
    <div className="hubs" role="group" aria-label={t("hubs.title")}>
      {deck.hubs?.map((hub, i) => {
        const on = there.includes(hub);
        const state = hub.refused ? t("hubs.refusedHelp") : !on ? t("hubs.off") : hub.leftOut ? t("hubs.leftOut", { count: hub.leftOut }) : "";
        const name = hubName(hub, i);
        const pace = on ? states?.find((s) => s.id === hub.id)?.slowed : undefined;
        const menuAt = (e: React.MouseEvent) => {
          e.preventDefault();
          const box = e.currentTarget.getBoundingClientRect();
          // (a menu key has no place of its own)
          setMenu({ id: hub.id, x: e.clientX || box.left, y: e.clientY || box.bottom });
        };
        return naming === hub.id ? (
          <div key={hub.id} className="hub">
            {drawings[i]}
            <input
              autoFocus
              aria-label={t("hubs.nameLabel")}
              defaultValue={hub.name ?? ""}
              placeholder={t("hubs.name", { n: i + 1 })}
              maxLength={40}
              onBlur={(e) => rename(hub, e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
                if (e.key === "Escape") (e.preventDefault(), setNaming(null));
              }}
            />
          </div>
        ) : (
          <button
            key={hub.id}
            className={`hub${on ? "" : " is-off"}${hub.leftOut ? " is-short" : ""}`}
            aria-pressed={hub.id === shown}
            aria-label={[name, state].filter(Boolean).join(", ")}
            title={[name, state, pace !== undefined && paceText(pace), t("hubs.rename")].filter(Boolean).join("\n")}
            onClick={(e) => (!on ? menuAt(e) : hub.id !== shown && (api.insightsStep("hub.picked"), onPick(hub.id)))}
            onContextMenu={menuAt}
            onDoubleClick={() => setNaming(hub.id)}
            onKeyDown={(e) => e.key === "F2" && setNaming(hub.id)}
          >
            {drawings[i]}
            {pace !== undefined && <i className="hub-pace">{pace ? t("hubs.rate", { rate: pace }) : t("hubs.waits")}</i>}
            <span>{hub.refused ? t("hubs.refused") : name}</span>
          </button>
        );
      })}
      {menu && typeof open === "number" && open >= 0 && (
        <HubMenu hub={deck.hubs![open]} at={open} first={hubName(deck.hubs![0], 0)} known={!!states?.some((s) => s.id === menu.id)} x={menu.x} y={menu.y} onRename={() => setNaming(menu.id)} onClose={() => setMenu(null)} />
      )}
    </div>
  );
}

/** What can be done with a hub: its name, the first hub's profile on it or its own, and letting go of one that is not attached. */
function HubMenu({ hub, at, first, known, x, y, onRename, onClose }: { hub: HubInfo; at: number; first: string; known: boolean; x: number; y: number; onRename: () => void; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useDismiss(true, ref, onClose);
  const name = hubName(hub, at);
  const row = (icon: string, text: string, on: () => void, more: { checked?: boolean; danger?: boolean } = {}) => (
    <button role={more.checked === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={more.checked} className={`menu-row compact${more.danger ? " danger" : ""}`} onClick={() => (onClose(), on())}>
      <Icon name={icon} />
      <span className="menu-text">{text}</span>
      {more.checked && <Icon name="check" />}
    </button>
  );
  const forget = async () => {
    if (await confirmed(t("hubs.forgetAsk", { name }), t("hubs.forgetOk"), t("hubs.forgetBody"))) api.forgetHub(hub.id).catch((e) => told(String(e)));
  };
  return (
    <div className="popover ctx-menu hub-menu" role="menu" aria-label={t("hubs.menu")} ref={ref} style={{ position: "fixed", left: Math.min(x, window.innerWidth - 260), top: Math.min(y + 6, window.innerHeight - 170) }}>
      <div className="pop-label">{name}</div>
      <div className="menu-list">
        {row("pencil", t("profiles.rename"), onRename)}
        {/* (one HubDeck has not met yet, or runs one too many of, has nothing to keep) */}
        {known && at > 0 && row("layers", t("hubs.same", { name: first }), () => void api.hubSame(hub.id, !hub.same).catch((e) => told(String(e))), { checked: hub.same })}
        {known && !hub.attached && row("trash", t("hubs.forget"), () => void forget(), { danger: true })}
      </div>
    </div>
  );
}

function Small({ deck, hub, saved }: { deck: DeckSnapshot; hub: HubInfo; saved: Record<string, Placement> }) {
  const placed = placeModules(deck.modules.filter((m) => m.hub === hub.id), saved);
  return (
    <svg viewBox={stageBox(placed, hub.turn).box.join(" ")} aria-hidden="true">
      <g transform={`rotate(${hub.turn} ${CX} ${CY})`}>
        <rect className="hub-board" x={-MARGIN} y={-MARGIN} width={GW + 2 * MARGIN} height={GH + 2 * MARGIN} rx="36" />
        {placed.map((p) => (
          <g key={p.module.id} data-kind={p.module.kind} transform={`translate(${(p.col + p.cols / 2) * U} ${(p.row + p.rows / 2) * U}) rotate(${p.rotation}) translate(${(-p.baseCols * U) / 2} ${(-p.baseRows * U) / 2})`}>
            <rect className="hub-module" x="6" y="6" width={p.baseCols * U - 12} height={p.baseRows * U - 12} rx="24" />
            {MARKS[p.module.kind]}
          </g>
        ))}
      </g>
    </svg>
  );
}
