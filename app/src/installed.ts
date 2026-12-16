import type { InstalledItem } from "./engine";

/**
 * The installed apps or games a picker shows for a search, in the order the engine lists them (by name).
 * Never cut to a number of rows: cut at 80 and 60 the lists ended at "H" on a PC with many programs (#28).
 */
export function installedMatches(items: InstalledItem[] | null, query: string, skip: (item: InstalledItem) => boolean = () => false): InstalledItem[] {
  const q = query.trim().toLowerCase();
  return (items ?? []).filter((i) => (!q || i.name.toLowerCase().includes(q)) && !skip(i));
}
