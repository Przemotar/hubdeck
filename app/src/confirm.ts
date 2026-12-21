import { useSyncExternalStore } from "react";
import { invoke } from "@tauri-apps/api/core";
import * as dialog from "@tauri-apps/plugin-dialog";
import { t } from "./i18n";

/**
 * Questions before something that cannot be undone, asked in HubDeck's own window (owner's pick
 * 1b, 2026-10-23: like Discord, Spotify and VS
 * Code's custom dialogs, in the window's look, the button named for what it does). Not
 * `window.confirm`: in HubDeck's window it goes to a dialog command the plugin no longer has and
 * returns a promise, which an `if` takes as yes; the profile was deleted without a question
 * (2026-10-18). `ConfirmHost` shows them, one at a time.
 */
export interface Question {
  title: string;
  body?: string;
  /** What it touches, one line each (the keys that use a plugin). */
  details?: string[];
  ok: string;
  cancel?: string;
  /** The answer deletes or removes something: the OK button is red. */
  danger?: boolean;
  /** Only something to read (an error): one button, no Cancel. */
  notice?: boolean;
}
type Asked = Question & { answer: (yes: boolean) => void };

let queue: Asked[] = [];
const listeners = new Set<() => void>();
const changed = () => listeners.forEach((l) => l());

/** Asks in the window and waits for the answer (Cancel, Escape or a click beside it: no). */
export function askInWindow(q: Question): Promise<boolean> {
  return new Promise((resolve) => {
    const asked: Asked = {
      ...q,
      answer: (yes) => {
        queue = queue.filter((a) => a !== asked);
        changed();
        resolve(yes);
      },
    };
    queue = [...queue, asked];
    changed();
  });
}

/** A question as one sentence, with a red Delete. */
export function confirmed(message: string, ok: string = t("confirm.delete")): Promise<boolean> {
  return askInWindow({ title: message, ok, danger: true });
}

/** Something went wrong: said in the window, in its look, with one OK (not `window.alert`, a system
 * box outside HubDeck's look; ROADMAP Now, 2026-11-01). */
export function told(title: string, body?: string): Promise<void> {
  return askInWindow({ title, body, ok: t("confirm.gotIt"), notice: true }).then(() => undefined);
}

/** The question shown now, for `ConfirmHost`. */
export function useQuestion(): Asked | null {
  return useSyncExternalStore(
    (l) => (listeners.add(l), () => listeners.delete(l)),
    () => queue[0] ?? null,
  );
}

/**
 * The system's file dialogs. A test copy (`HUBDECK_AUTOMATION`, its window off screen) never shows
 * one: a dialog would come up on the owner's screen and take his focus (2026-10-23, a walk's
 * Uninstall question did, when it was still the system's). There the engine's start script sets
 * `__HUBDECK_TEST__` and a file dialog picks nothing.
 */
const testCopy = () => typeof window !== "undefined" && "__HUBDECK_TEST__" in window;

/**
 * On Linux the dialog plugin always draws GTK's dialog, so KDE users (and others) never see their
 * own. There the engine asks the desktop portal first (engine/filepick.rs), which shows the
 * desktop's dialog; only when no portal answers does the plugin's GTK dialog open, as before.
 */
const linux = typeof navigator !== "undefined" && navigator.userAgent.includes("Linux");

type Portal = { outcome: "chosen"; paths: string[] } | { outcome: "cancelled" } | { outcome: "unavailable" };

const viaPortal = (command: "portal_open" | "portal_save", options: object | undefined): Promise<Portal> =>
  invoke<Portal>(command, { options: options ?? {} }).catch(() => ({ outcome: "unavailable" }) as const);

export const open: typeof dialog.open = (async (options?: dialog.OpenDialogOptions) => {
  if (testCopy()) return null;
  if (linux) {
    const answer = await viaPortal("portal_open", options);
    if (answer.outcome === "chosen") return options?.multiple ? answer.paths : answer.paths[0];
    if (answer.outcome === "cancelled") return null;
  }
  return dialog.open(options);
}) as typeof dialog.open;

export const save: typeof dialog.save = async (options) => {
  if (testCopy()) return null;
  if (linux) {
    const answer = await viaPortal("portal_save", options);
    if (answer.outcome === "chosen") return answer.paths[0];
    if (answer.outcome === "cancelled") return null;
  }
  return dialog.save(options);
};
