import { useEffect, useRef } from "react";
import { t } from "../../i18n";
import { Icon } from "../Icon";

/** Title row of a side panel: icon, small caption, title, close. */
/** A panel over the window (For an app, Gallery, Games, a deck's settings): the editor on the right stays. Esc or a click outside closes it. */
export function Sheet({ onClose, children }: { onClose: () => void; children: React.ReactNode }) {
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      // a popover inside closes first (its own Escape); the sheet only when nothing else is open
      if (e.key === "Escape" && !document.querySelector(".sheet .popover")) close.current();
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, []);
  return (
    <div className="sheet-backdrop" onMouseDown={(e) => e.target === e.currentTarget && close.current()}>
      <div className="sheet" role="dialog" aria-modal="true">
        {children}
      </div>
    </div>
  );
}

/** Which profiles a change here touches, said the same way everywhere about looks (an outside look at the window,
 * 2026-12-21: it was easy to change every profile without knowing). */
export const ScopeTag = ({ only }: { only?: string }) => <span className={`scope${only === undefined ? "" : " is-one"}`}>{only === undefined ? t("scope.all") : t("scope.only", { name: only })}</span>;

export function PanelHead({ title, crumb, icon, onClose, scope }: { title: string; crumb?: string; icon?: string; onClose?: () => void; scope?: React.ReactNode }) {
  return (
    <div className="insp-head panel-head">
      {icon && (
        <span className="ph-icon">
          <Icon name={icon} />
        </span>
      )}
      <div className="grow">
        {crumb && <div className="crumb">{crumb}</div>}
        <h2>{title}</h2>
      </div>
      {scope}
      {onClose && (
        <button className="icon-btn" onClick={onClose} aria-label={t("profile.close")} title={t("profile.close")}>
          <Icon name="x" />
        </button>
      )}
    </div>
  );
}
