import type { Key } from "./i18n";

/**
 * What changed most in 1.0, the biggest first: what touches the whole program and the whole deck, then the single features together (the
 * owner's words, 2026-12-23: sorted from the biggest, the single features are extras). Each with its film
 * (`public/whatsnew`), its words (`new.<id>`, `new.<id>.why`) and where the button leads. One is shown at a time: a wall of 23 tiles was
 * refused (unreadable). The rest is in the details, the whole list of changes of every version.
 */
export interface NewThing {
  id: string;
  /** The film's name; `plain`: one for every language. */
  film: string;
  plain?: boolean;
  /** Scenes to try on the deck. */
  scenes?: string[];
  go?: "search" | "icons" | "dialFace" | "change" | "can";
}
export const NEW_THINGS: NewThing[] = [
  { id: "window", film: "window", go: "search" },
  { id: "scenes", film: "scenes", plain: true, scenes: ["christmas-gingerbread", "calm-aquarium", "japan-sakura-up", "japan-tokyo-rain", "neon-circuit", "winter-aurora", "calm-lava-lamp", "clockwork"] },
  { id: "icons", film: "icons", go: "icons" },
  { id: "change", film: "change", go: "change" },
  { id: "dial", film: "dial", go: "dialFace" },
  { id: "smooth", film: "smooth", plain: true },
  { id: "self", film: "self", go: "can" },
  { id: "keys", film: "keys", go: "can" },
];
export const newName = (id: string) => `new.${id}` as Key;
export const newWhy = (id: string) => `new.${id}.why` as Key;

/** The day each version came out, for the list of changes. */
const DAYS: Record<string, string> = { "1.1.0": "2026-12-30", "1.0.1": "2026-12-26", "1.0.0": "2026-12-25", "0.2.9": "2026-12-21", "0.2.8": "2026-12-17", "0.2.7": "2026-12-17", "0.2.6": "2026-12-16", "0.2.5": "2026-12-03", "0.2.4": "2026-11-09", "0.2.3": "2026-11-02", "0.2.2": "2026-11-02", "0.2.1": "2026-11-01", "0.2.0": "2026-10-31", "0.1.12": "2026-10-25", "0.1.11": "2026-10-23", "0.1.10": "2026-10-22", "0.1.9": "2026-10-20", "0.1.8": "2026-10-20", "0.1.7": "2026-10-19", "0.1.6": "2026-10-19", "0.1.5": "2026-10-19", "0.1.4": "2026-10-18", "0.1.3": "2026-10-17", "0.1.2": "2026-10-16", "0.1.1": "2026-10-16", "0.1.0": "2026-10-16" };

export interface Version {
  version: string;
  day?: string;
  /** Its part of the changelog, in lines: a heading, a paragraph or a point (`deep`: under another one). */
  lines: { kind: "head" | "text" | "point"; text: string; deep?: boolean }[];
}
/** The changelog's Markdown (headings, points, bold, code) as versions. */
export function versions(markdown: string): Version[] {
  return markdown.replace(/\r/g, "").split(/^## /m).slice(1).map((part) => {
    const [first, ...rest] = part.split("\n"), version = first.trim().split(" ")[0], lines: Version["lines"] = [];
    let open = false;
    for (const l of rest) {
      const point = /^( *)- (.*)/.exec(l);
      if (/^#+ /.test(l)) (lines.push({ kind: "head", text: l.replace(/^#+ /, "") }), (open = false));
      else if (point) (lines.push({ kind: "point", text: point[2], deep: point[1].length > 0 }), (open = true));
      else if (!l.trim()) open = false;
      else if (open) lines[lines.length - 1].text += ` ${l.trim()}`;
      else (lines.push({ kind: "text", text: l.trim() }), (open = true));
    }
    return { version, day: DAYS[version], lines };
  });
}
/** Every version's changes in this language, newest first; what was never translated stays in English. */
export async function allChanges(language: string): Promise<Version[]> {
  const english = versions((await import("../../CHANGELOG.md?raw")).default);
  if (language !== "pl") return english;
  const polish = new Map(versions((await import("./changelog.pl.md?raw")).default).map((v) => [v.version, v]));
  return english.map((v) => polish.get(v.version) ?? v);
}
