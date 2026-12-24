/** Finding things in the window by plain words, in the window's language or in English, with or without accents. */
export interface Found {
  id: string;
  /** What it is, as it is written in the window. */
  title: string;
  /** Where it is. */
  where: string;
  /** Other words people use for it. */
  words?: string;
  icon: string;
  /** Ordering among equal matches: lower comes first. */
  order: number;
}

/** "Jasność łączy" -> "jasnosc laczy": people type without accents. */
export const plain = (s: string) =>
  s
    .toLowerCase()
    .replace(/ł/g, "l")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "");

/** How well one word fits: a word of the title from its start, its middle, then the other words; 0 = not at all. */
function fits(word: string, title: string, rest: string): number {
  if (title.startsWith(word)) return 5;
  if (title.includes(` ${word}`)) return 4;
  if (` ${rest}`.includes(` ${word}`)) return 3;
  if (word.length > 2 && title.includes(word)) return 2;
  // an inflected end ("profilu", "ekranów"): the stem of a longer word is enough
  const stem = word.length > 7 ? word.slice(0, -3) : word.length > 5 ? word.slice(0, -2) : null;
  if (stem && (` ${title}`.includes(` ${stem}`) || ` ${rest}`.includes(` ${stem}`))) return 1;
  return 0;
}

/** Everything where every word fits, the best first. */
export function search<T extends Found>(all: T[], query: string, most = 12): T[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  return all
    .map((x) => {
      const [title, rest] = [plain(x.title), plain(`${x.words ?? ""} ${x.where}`)];
      const each = words.map((w) => fits(w, title, rest));
      const exact = title === words.join(" ") ? 3 : 0;
      return { x, score: each.includes(0) ? 0 : each.reduce((a, b) => a + b, 0) / words.length + exact };
    })
    .filter((r) => r.score > 0)
    .sort((a, b) => b.score - a.score || a.x.order - b.x.order)
    .slice(0, most)
    .map((r) => r.x);
}
