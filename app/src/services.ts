import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { api } from "./engine";

/** The services HubDeck's own actions need, by their group in the action list. */
export type ServiceId = "obs" | "streamlabs" | "twitch" | "homeassistant" | "spotify" | "claude";
export const SERVICE_OF: Record<string, ServiceId> = { obs: "obs", streamlabs: "streamlabs", twitch: "twitch", ha: "homeassistant", spotify: "spotify", claude: "claude" };
export const SERVICE_NAME: Record<ServiceId, string> = { obs: "OBS Studio", streamlabs: "Streamlabs Desktop", twitch: "Twitch", homeassistant: "Home Assistant", spotify: "Spotify", claude: "Claude Code" };
/** One mark and one colour of a service wherever it is named: the action list, Services, the catalog. */
export const SERVICE_MARK: Record<ServiceId, [icon: string, hue: string]> = { obs: ["video", "#ecc94b"], streamlabs: ["radio", "#80f5d2"], twitch: ["twitch", "#a970ff"], homeassistant: ["home", "#41bdf5"], spotify: ["music", "#1ed760"], claude: ["bot", "#d97757"] };

/** `on`: it answers or is signed in; `set`: its details are saved (it may be closed now); `off`: nothing yet. */
export type ServiceState = "on" | "set" | "off";
export type Services = Partial<Record<ServiceId, ServiceState>>;

/** The service an action needs (`obs.scene` -> obs), none for the rest and for plugins. */
export const serviceOf = (action: string): ServiceId | undefined => (action.includes("/") ? undefined : SERVICE_OF[action.split(".")[0]]);

/** An action of a service that does nothing until somebody signed in to it (OBS may only be closed). */
export const needsSignIn = (action: string, services: Services): boolean => {
  const id = serviceOf(action);
  return (id === "twitch" || id === "spotify" || id === "homeassistant") && services[id] === "off";
};

let known: Services = {};
let asking: Promise<Services> | null = null;
const listeners = new Set<(s: Services) => void>();

/** Ask every service once; the answers are shared by all who show them. */
export function refreshServices(): Promise<Services> {
  asking ??= (async () => {
    const next: Services = {};
    const part = (job: Promise<void>) => job.catch(() => {});
    await Promise.all([
      part(
        api.integrations().then((i) => {
          next.obs = i.obsConnected ? "on" : i.obsPasswordSet ? "set" : "off";
          next.streamlabs = i.streamlabsTokenSet ? "set" : "off";
          next.homeassistant = i.haTokenSet && i.haUrl ? "set" : "off";
        }),
      ),
      part(api.spotifyStatus().then(([, ok]) => void (next.spotify = ok ? "on" : "off"))),
      part(api.twitchStatus().then((s) => void (next.twitch = s.connected ? "on" : "off"))),
      part(invoke<boolean>("claude_status").then((on) => void (next.claude = on ? "on" : "off"))),
    ]);
    asking = null;
    known = next;
    listeners.forEach((l) => l(next));
    return next;
  })();
  return asking;
}

/** Which services are ready; asked again when the window comes back to the front. */
export function useServices(): Services {
  const [now, setNow] = useState(known);
  useEffect(() => {
    listeners.add(setNow);
    const ask = () => void refreshServices();
    ask();
    window.addEventListener("focus", ask);
    return () => (listeners.delete(setNow), window.removeEventListener("focus", ask));
  }, []);
  return now;
}
