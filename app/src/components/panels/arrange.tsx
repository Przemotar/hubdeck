import { type LiveState } from "../../deck";
import { type Placement, placeModules } from "../../layout";
import { t, useLanguage } from "../../i18n";
import { PanelHead } from "./parts";
import { Icon } from "../Icon";
import { OwnedKinds } from "./gallery";
import { api } from "../../engine";
import { osName, useAppVersion } from "../../update";
import { REPO } from "./settings";

const TURNS: (number | null)[] = [null, 0, 90, 180, 270];

/** How the base lies on the desk. The sensor only tells "turned right" (90°) from the rest. */
/** The right column while arranging modules: what to check and how to finish (no key editor). */
export function ArrangePanel({ onDone, live, saved, onPlace }: { onDone: () => void; live: LiveState; saved: Record<string, Placement>; onPlace: (key: string, placement: Placement | null) => void }) {
  useLanguage();
  return (
    <aside className="inspector sectioned side-panel">
      <PanelHead title={t("stage.editLayout")} icon="layout-grid" />
      <section className="sec">
        <p className="help">{t("app.hintArranging")}</p>
        <button className="tool primary align-start" onClick={onDone}>
          <Icon name="check" />
          {t("stage.doneLayout")}
        </button>
      </section>
      {/* modules owned but not attached: set up before they are on the base (from the old welcome) */}
      <section className="sec">
        <h3 className="sec-title">{t("welcome.ownedTitle")}</h3>
        <p className="help">{t("welcome.owned")}</p>
        <OwnedKinds live={live} saved={saved} onPlace={onPlace} />
      </section>
    </aside>
  );
}

export function BaseTurnPicker({ live }: { live: LiveState }) {
  useLanguage();
  const { turnOverride, orientation } = live.deck;
  const sensed = orientation === "vertical" ? t("turn.standing") : orientation === "horizontal" ? t("turn.lying") : t("turn.noSensor");
  return (
    <div className="row wrap turn-picker" role="group" aria-label={t("turn.group")}>
      <span className="muted small">{t("turn.label")}</span>
      {TURNS.map((turn) => {
        const label = turn === null ? t("turn.auto") : `${turn}°`;
        return (
          <button key={String(turn)} className={`tool small${turnOverride === turn ? " is-active" : ""}`} onClick={() => api.setBaseTurn(turn, live.deck.shown)} title={turn === null ? t("turn.follow", { sensed }) : t("turn.always", { turn: label })}>
            {label}
          </button>
        );
      })}
    </div>
  );
}

/**
 * Arrange mode: share the modules the user placed by hand (slot, position, turn) on a GitHub issue
 * form, so slots not yet verified on hardware get right for everyone. Nothing else goes along.
 */
export function ShareArrangement({ live, saved }: { live: LiveState; saved: Record<string, Placement> }) {
  useLanguage();
  const version = useAppVersion();
  const placed = placeModules(live.deck.modules, saved).filter((p) => p.source === "user" && p.module.slot);
  if (!placed.length) return null;
  const lines = [`base turned ${live.deck.turn}°`, ...placed.map((p) => `${p.module.kind} slot ${p.module.slot}: column ${p.col}, row ${p.row}, turned ${p.rotation}°`)];
  const url = `${REPO}/issues/new?template=slots.yml&modules=${encodeURIComponent(lines.join("\n"))}&version=${encodeURIComponent(`HubDeck ${version ?? "?"}, ${osName()}`)}`;
  return (
    <button className="tool small ghost" title={t("arrange.shareHelp")} onClick={() => api.openLink(url).catch(() => {})}>
      <Icon name="globe" />
      {t("arrange.share")}
    </button>
  );
}

/** Key pages of the active profile: the deck shows the selected one. */
/** A page a new one can be copied from; `name` is what the copy is called. */
export type PageSource = { key: string; profile: string; page: string | null; name: string };
