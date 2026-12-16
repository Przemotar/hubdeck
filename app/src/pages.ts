import type { Profile } from "./engine";

/**
 * The pages of a profile that a new page can be copied from (#20): the main one and the others, each only
 * when it has a key. The main page's copy is called like its profile ("Everyday desk").
 */
export function pageSources(p: Profile): { key: string; profile: string; page: string | null; name: string }[] {
  const hasKeys = (page: string | null) => Object.keys(p.controls).some((id) => id.startsWith(page ? `${page}/keys.` : "keys."));
  return [{ page: null as string | null, name: p.name }, ...(p.pages ?? []).map((x) => ({ page: x.id as string | null, name: x.name }))]
    .filter((x) => hasKeys(x.page))
    .map((x) => ({ ...x, key: `${p.id}/${x.page ?? ""}`, profile: p.id }));
}
