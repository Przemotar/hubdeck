import { api, type EngineView, pageReachable } from "../../engine";
import { confirmed, told } from "../../confirm";
import { useEffect, useState } from "react";
import { type PageSource } from "./arrange";
import { pageSources } from "../../pages";
import { localizeError, t, useLanguage } from "../../i18n";
import { Icon } from "../Icon";

/** Every profile's pages that have keys, the shown profile first; read while `open` (a new page is named). */
function usePageSources(view: EngineView, open: boolean) {
  const [sources, setSources] = useState<{ profile: string; name: string; pages: PageSource[] }[]>([]);
  const shown = view.profile?.id;
  const list = (view.state?.profiles ?? []).filter((p) => !p.draft);
  useEffect(() => {
    if (!open) return;
    let live = true;
    const sorted = [...list].sort((a, b) => Number(b.id === shown) - Number(a.id === shown));
    Promise.all(sorted.map((s) => api.profile(s.id).catch(() => null))).then((all) => {
      if (live) setSources(all.filter((p) => p !== null).map((p) => ({ profile: p.id, name: p.name, pages: pageSources(p) })).filter((s) => s.pages.length));
    });
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, shown, list.map((p) => p.id).join()]);
  return sources;
}

export function PageBar({ view }: { view: EngineView }) {
  useLanguage();
  const profile = view.profile;
  const current = view.state?.page ?? null;
  const [naming, setNaming] = useState<{ id: string | null; name: string; from?: PageSource } | null>(null);
  const sources = usePageSources(view, naming?.id === null);
  if (!profile) return null;
  const pages = profile.pages ?? [];
  const currentPage = pages.find((p) => p.id === current);
  const submit = () => {
    if (!naming) return;
    const name = naming.name.trim();
    const editing = naming;
    setNaming(null);
    if (!name) return;
    if (editing.id) api.renamePage(profile.id, editing.id, name).catch((e) => console.error(e));
    else api.createPage(profile.id, name, editing.from ?? null).then((p) => api.setPage(p.id)).catch((e) => told(t("pages.copyFailed"), localizeError(String(e))));
  };
  return (
    <nav
      className="page-bar row wrap"
      aria-label={t("pages.title")}
      // the tabs may scroll sideways (narrow window): the mouse wheel moves them
      onWheel={(e) => {
        if (e.deltaY) e.currentTarget.scrollLeft += e.deltaY;
      }}
    >
      {/* a new page being named takes the whole bar: beside the tabs its list and button had no room */}
      <span className="label" hidden={naming?.id === null}>
        {t("pages.keys")}
      </span>
      <span className="seg" hidden={naming?.id === null}>
        <button className={`tab${current === null ? " is-active" : ""}`} onClick={() => api.setPage(null)}>
          {t("pages.main")}
        </button>
        {pages.map((p) => (
          <button key={p.id} className={`tab${current === p.id ? " is-active" : ""}`} onClick={() => api.setPage(p.id)}>
            {p.name}
          </button>
        ))}
      </span>
      {naming ? (
        <form
          className="row page-new"
          onSubmit={(e) => (e.preventDefault(), submit())}
          // leaving the name for the list beside it is not the end of naming
          onBlur={(e) => !e.currentTarget.contains(e.relatedTarget) && submit()}
          onKeyDown={(e) => e.key === "Escape" && (e.preventDefault(), e.stopPropagation(), setNaming(null))}
        >
          <input className="input tab-input" autoFocus placeholder={t("pages.name")} value={naming.name} onChange={(e) => setNaming({ ...naming, name: e.target.value })} />
          {naming.id === null && sources.length > 0 && (
            <select
              className="input page-from"
              aria-label={t("pages.from")}
              title={t("pages.fromHelp")}
              value={naming.from ? `${naming.from.profile}/${naming.from.page ?? ""}` : ""}
              onChange={(e) => {
                const from = sources.flatMap((s) => s.pages).find((p) => p.key === e.target.value);
                // the copied page's name, unless one was typed
                const typed = naming.name.trim() && naming.name !== naming.from?.name;
                setNaming({ ...naming, from, name: typed ? naming.name : (from?.name ?? "") });
              }}
            >
              <option value="">{t("pages.fromEmpty")}</option>
              {sources.map((s) => (
                <optgroup key={s.profile} label={s.name}>
                  {s.pages.map((p) => (
                    <option key={p.key} value={p.key}>
                      {t("pages.fromOne", { page: p.page === null ? t("pages.main") : p.name, profile: s.name })}
                    </option>
                  ))}
                </optgroup>
              ))}
            </select>
          )}
          {naming.id === null && (
            <button className="tool small" type="submit" disabled={!naming.name.trim()}>
              {t("pages.create")}
            </button>
          )}
        </form>
      ) : (
        <button className="tab icon-only" aria-label={t("pages.new")} title={t("pages.newHelp")} onClick={() => setNaming({ id: null, name: "" })}>
          <Icon name="plus" />
        </button>
      )}
      {currentPage && !naming && (
        <>
          {!pageReachable(profile, currentPage.id) && (
            <span className="page-warn row">
              <Icon name="alert" />
              {t("pages.unreachable")}
              <button className="tool small" title={t("pages.addWayHelp")} onClick={() => api.addWayToPage(profile.id, currentPage.id).catch((e) => told(t("error.addWay"), localizeError(String(e))))}>
                {t("pages.addWay")}
              </button>
            </span>
          )}
          <button className="tool ghost small" onClick={() => setNaming({ id: currentPage.id, name: currentPage.name })}>
            {t("pages.rename")}
          </button>
          <button
            className="tool danger small"
            onClick={() => {
              void confirmed(t("pages.confirmDelete", { name: currentPage.name })).then((yes) => yes && api.deletePage(profile.id, currentPage.id).catch((e) => console.error(e)));
            }}
          >
            {t("pages.delete")}
          </button>
        </>
      )}
    </nav>
  );
}
