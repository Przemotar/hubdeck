// For which of several hubs a part of the look is: on a further hub as on the first one until something in it is changed there.
import { createContext, useContext } from "react";
import { api } from "../engine";
import { t, useLanguage } from "../i18n";

/** The further hub the window shows: its id, what the first one is called, and the parts that are its own (`HubState.own`). */
export interface HubLook {
  id: string;
  first: string;
  own: string[];
}
/** `null` with one hub and on the first one. `again`: the panel reads its settings anew. */
export const HubContext = createContext<{ hub: HubLook | null; again: () => void }>({ hub: null, again: () => {} });

export function HubPart({ part }: { part: "lights" | "motion" | "saver" | "text" }) {
  useLanguage();
  const { hub, again } = useContext(HubContext);
  if (!hub) return null;
  const own = hub.own.includes(part);
  return (
    <section className="sec">
      <div className="field">
        <span className="label">{t("hubs.part")}</span>
        <div className="seg full" role="radiogroup" aria-label={t("hubs.part")} data-hub-part={part}>
          {[false, true].map((its) => (
            <button key={String(its)} type="button" role="radio" aria-checked={own === its} className={`tab${own === its ? " is-active" : ""}`} onClick={() => own !== its && api.hubStyle(hub.id, part, its).then(again, (e) => console.error("hub_style", e))}>
              {its ? t("hubs.own") : t("hubs.asFirst", { name: hub.first })}
            </button>
          ))}
        </div>
      </div>
    </section>
  );
}

/** Beside settings that are one for all hubs. */
export function HubsAll() {
  useLanguage();
  return useContext(HubContext).hub ? <p className="help">{t("hubs.forAll")}</p> : null;
}
