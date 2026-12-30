import { type LiveState, type ModuleKind } from "../../deck";
import { detachedKinds, keysOfKind, MODULE_KINDS, ownedKey, type Placement } from "../../layout";
import { t, useLanguage } from "../../i18n";
import { useEffect, useState } from "react";
import { type GalleryEntry, share } from "../../share";
import { keepImported } from "./banner";
import { movedNote } from "./profiles";
import { api } from "../../engine";
import { PanelHead } from "./parts";
import { Icon } from "../Icon";
import { ModuleThumb } from "../DeckView";
import { ExternalLink, REPO } from "./settings";

const KINDS = ["keys", "faders", "dial", "knobs", "rollers"] as const;

/** Profiles other people share (the gallery): preview, modules it needs, Add. */
export function GalleryPanel({ live, saved, onClose }: { live: LiveState; saved: Record<string, Placement>; onClose: () => void }) {
  useLanguage();
  const [entries, setEntries] = useState<GalleryEntry[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [state, setState] = useState<Record<string, "adding" | "added" | string>>({});
  // what was copied to fit the user's modules, per added entry
  const [notes, setNotes] = useState<Record<string, string>>({});
  const load = () => {
    setFailed(false);
    setEntries(null);
    share.gallery().then(setEntries, () => setFailed(true));
  };
  useEffect(load, []);
  // the user's modules: attached ones and the ones on the shelf
  const owned = new Set<string>([...live.deck.modules.map((m) => m.kind), ...(live.deck.elsewhere ?? []), ...detachedKinds(live.deck.modules, saved)]);
  const add = (e: GalleryEntry) => {
    setState((s) => ({ ...s, [e.id]: "adding" }));
    share.add(e.package).then(
      async (p) => {
        if (!(await keepImported(p))) return setState((s) => ({ ...s, [e.id]: "" }));
        setState((s) => ({ ...s, [e.id]: "added" }));
        setNotes((n) => ({ ...n, [e.id]: movedNote(p.moved, p.pages) }));
        api.activate(p.id);
      },
      (err) => setState((s) => ({ ...s, [e.id]: String(err) })),
    );
  };
  return (
    <aside className="inspector sectioned side-panel">
      <PanelHead title={t("gallery.title")} crumb={t("gallery.crumb")} icon="layers" onClose={onClose} />
      {failed ? (
        <div className="empty">
          <span className="eic">
            <Icon name="globe" />
          </span>
          <b>{t("gallery.offlineTitle")}</b>
          <span>{t("gallery.offline")}</span>
          <button className="tool small" onClick={load}>
            <Icon name="refresh-cw" />
            {t("gallery.retry")}
          </button>
        </div>
      ) : entries === null ? (
        <div className="empty">
          <span className="eic spin">
            <Icon name="refresh-cw" />
          </span>
          <span>{t("gallery.loading")}</span>
        </div>
      ) : entries.length === 0 ? (
        <div className="empty">
          <span className="eic">
            <Icon name="layers" />
          </span>
          <b>{t("gallery.emptyTitle")}</b>
          <span>{t("gallery.offline")}</span>
        </div>
      ) : (
        <section className="sec">
          <ul className="cards">
            {entries.map((e) => {
              const missing = e.kinds.filter((k) => !owned.has(k));
              const st = state[e.id];
              return (
                <li key={e.id} className="card gallery-card">
                  <div className="gallery-preview">
                    {e.preview ? (
                      <img src={e.preview} alt="" loading="lazy" />
                    ) : (
                      <span className="gallery-kinds">
                        {KINDS.filter((k) => e.kinds.includes(k)).map((k) => (
                          <ModuleThumb key={k} kind={k} muted={!owned.has(k)} />
                        ))}
                      </span>
                    )}
                  </div>
                  <div className="row">
                    <div className="grow">
                      <strong>{e.name}</strong>
                      {e.author && <div className="help">{t("gallery.by", { author: e.author })}</div>}
                    </div>
                    <button className={"tool small"} disabled={st === "adding" || st === "added"} onClick={() => add(e)}>
                      <Icon name={st === "added" ? "check" : "download"} />
                      {st === "adding" ? t("gallery.adding") : st === "added" ? t("gallery.added") : t("gallery.add")}
                    </button>
                  </div>
                  {e.description && <p className="gallery-desc">{e.description}</p>}
                  <div className="perm">
                    {t("gallery.needs")}
                    {KINDS.filter((k) => e.kinds.includes(k)).map((k) => (
                      <span key={k} className={`pill${owned.has(k) ? "" : " is-missing"}`} title={owned.has(k) ? undefined : t("gallery.missing")}>
                        {t(`kind.${k}`)}
                      </span>
                    ))}
                    {e.tags.map((tag) => (
                      <span key={tag} className="tag">
                        #{tag}
                      </span>
                    ))}
                  </div>
                  {missing.length > 0 && <p className="help">{t("gallery.missingHelp", { list: missing.map((k) => t(`kind.${k as ModuleKind}`)).join(", ") })}</p>}
                  {st && st !== "adding" && st !== "added" && <p className="help">{st}</p>}
                  {notes[e.id] && <p className="help">{notes[e.id]}</p>}
                </li>
              );
            })}
          </ul>
        </section>
      )}
      <section className="sec end">
        <p className="help">
          {t("gallery.share")} <ExternalLink href={`${REPO}/blob/main/docs/SHARING.md`}>{t("gallery.howTo")}</ExternalLink>
        </p>
      </section>
    </aside>
  );
}

/** The five kinds of module as tiles: attached ones ticked and fixed, the others toggle "I own one". */
export function OwnedKinds({ live, saved, onPlace }: { live: LiveState; saved: Record<string, Placement>; onPlace: (key: string, placement: Placement | null) => void }) {
  const attached = new Set([...live.deck.modules.map((m) => m.kind), ...(live.deck.elsewhere ?? [])]);
  return (
    <div className="owned-kinds" role="group" aria-label={t("welcome.ownedTitle")}>
      {MODULE_KINDS.map((kind) => {
        const isAttached = attached.has(kind);
        const owned = isAttached || keysOfKind(saved, kind).length > 0;
        return (
          <button
            key={kind}
            className="owned-kind"
            role="checkbox"
            aria-checked={owned}
            disabled={isAttached}
            onClick={() => (owned ? keysOfKind(saved, kind).forEach((k) => onPlace(k, null)) : onPlace(ownedKey(kind), { col: 0, row: 0, rotation: 0 }))}
          >
            <span className="owned-tick" aria-hidden="true">
              {owned && (
                <svg viewBox="0 0 24 24">
                  <path d="M20 6 9 17l-5-5" />
                </svg>
              )}
            </span>
            <ModuleThumb kind={kind} muted={!owned} />
            {t(`module.${kind}`)}
            {isAttached && <small>{t("welcome.attached")}</small>}
          </button>
        );
      })}
    </div>
  );
}
