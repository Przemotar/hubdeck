import { createContext, useContext, useEffect, useRef, useState } from "react";
import { type Key, t, useLanguage } from "../../i18n";
import { refreshServices, SERVICE_NAME, type ServiceId } from "../../services";
import { Icon } from "../Icon";
import { PanelHead, Sheet } from "./parts";
import { api, type AppsState, type TwitchStatus } from "../../engine";
import { demoParam } from "../../demo/params";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** The service opened from elsewhere (its actions, the search): its fields show at once. */
const OpenService = createContext<string | null>(null);

/** One connected service: a row with its state that opens to its fields. */
function Service({ id, icon, hue, name, line, state, open, children }: { id: string; icon: string; hue: string; name: string; line: Key; state: [ok: boolean, text: string]; open?: boolean; children: React.ReactNode }) {
  const wanted = useContext(OpenService) === id;
  // the action list and the keys say the same as this row
  useEffect(() => void refreshServices(), [state[0]]);
  return (
    <details className={`svc${state[0] ? " is-ok" : ""}`} id={`svc-${id}`} open={open || wanted || undefined}>
      <summary>
        <span className="svc-ic" style={{ "--h": hue } as React.CSSProperties}>
          <Icon name={icon} />
        </span>
        <span className="grow svc-name">
          {name}
          <small>{t(line)}</small>
        </span>
        {/* what is off says what to do, not what it is */}
        <span className={state[0] ? "pill is-ok" : "svc-go"}>{state[0] || ![t("connections.stateOff"), t("connections.stateNotSet")].includes(state[1]) ? state[1] : t("services.connectShort")}</span>
        <Icon name="chevron-down" className="svc-chev" />
      </summary>
      <div className="svc-body">{children}</div>
    </details>
  );
}

/** Connections shared by every profile. Passwords and tokens go to the system credential store. */
export function Connections() {
  useLanguage();
  return (
    <section className="sec">
      <div className="svc-list">
        <h3 className="sec-title svc-now">{t("connections.now")}</h3>
        <h3 className="sec-title svc-more">{t("connections.more")}</h3>
        <ObsConnection />
        <StreamlabsConnection />
        <TwitchConnection />
        <HomeAssistantConnection />
        <SpotifyConnection />
        <ClaudeConnection />
        <AssistantConnection />
        <YourApps />
      </div>
    </section>
  );
}

const CONNECTION: Record<ServiceId, () => React.ReactNode> = { obs: ObsConnection, streamlabs: StreamlabsConnection, twitch: TwitchConnection, homeassistant: HomeAssistantConnection, spotify: SpotifyConnection, claude: ClaudeConnection };

/** One service's sign-in over the window, from the key or the list that needs it. */
export function ServiceSheet({ id, onClose }: { id: ServiceId; onClose: () => void }) {
  useLanguage();
  const One = CONNECTION[id];
  return (
    <Sheet onClose={onClose}>
      <aside className="inspector sectioned side-panel svc-sheet">
        <PanelHead title={t("services.connect", { name: SERVICE_NAME[id] })} onClose={onClose} />
        <section className="sec">
          <OpenService.Provider value={id}>
            <One />
          </OpenService.Provider>
        </section>
      </aside>
    </Sheet>
  );
}

/** Your own apps (docs/APP-CONTRACT.md): HubDeck listens to their state; keys show it. */
function YourApps() {
  useLanguage();
  const [state, setState] = useState<AppsState | null>(null);
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const load = () => api.appsState().then(setState, () => {});
  useEffect(() => {
    load();
    const timer = setInterval(load, 3000);
    return () => clearInterval(timer);
  }, []);
  const apps = state?.apps ?? [];
  const items = (id: string) => Object.entries(state?.states ?? {}).filter(([k]) => k.startsWith(`${id}.`));
  const add = () => {
    setBusy(true);
    setMessage(null);
    api.appConnect(url.trim()).then(
      (a) => (setMessage(t("apps.added", { name: a.name, id: a.id })), setUrl(""), setBusy(false), load()),
      (e) => (setMessage(String(e)), setBusy(false)),
    );
  };
  const copyPrompt = () =>
    api
      .appContractPrompt()
      .then((p) => navigator.clipboard.writeText(p))
      .then(() => setMessage(t("apps.promptCopied")), (e) => setMessage(String(e)));
  return (
    <Service id="apps" icon="app-window" hue="#3b82f6" name={t("apps.title")} line="connections.appsLine" state={[apps.length > 0, apps.length ? t("apps.count", { count: apps.length }) : t("connections.stateOff")]}>
      <p className="help">{t("apps.help")}</p>
      {apps.map((a) => {
        const list = items(a.id);
        const waiting = list.filter(([, i]) => i.state === "waiting").length;
        return (
          <div key={a.id} className="row wrap app-row">
            <span className="grow">
              <b>{a.name}</b> <span className="help mono">{a.id}.*</span>
              <br />
              <span className="help">{list.length ? t("apps.items", { count: list.length, waiting }) : t("apps.noItems")}</span>
            </span>
            <button className="icon-btn" title={t("apps.remove")} aria-label={t("apps.remove")} onClick={() => api.appRemove(a.id).then(load, () => {})}>
              <Icon name="x" />
            </button>
          </div>
        );
      })}
      <div className="field">
        <label htmlFor="app-url" className="label">
          {t("apps.address")}
        </label>
        <div className="row">
          <input id="app-url" className="input mono grow" placeholder="http://127.0.0.1:4317/hubdeck/manifest" value={url} onChange={(e) => setUrl(e.target.value)} />
          <button className="tool primary" disabled={busy || !url.trim()} onClick={add}>
            {t("apps.add")}
          </button>
        </div>
      </div>
      <button className="link-btn align-start" onClick={copyPrompt}>
        {t("apps.copyPrompt")}
      </button>
      {message && <p className="help">{message}</p>}
    </Service>
  );
}

function ObsConnection() {
  useLanguage();
  const [url, setUrl] = useState("");
  const [passwordSet, setPasswordSet] = useState(false);
  const [password, setPassword] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  useEffect(() => {
    api.integrations().then((i) => {
      setUrl(i.obsUrl);
      setPasswordSet(i.obsPasswordSet);
    }, () => {});
  }, []);
  return (
    <Service id="obs" icon="video" hue="#ecc94b" name="OBS Studio" line="connections.obs" state={[passwordSet, passwordSet ? t("connections.stateSet") : t("connections.stateNotSet")]} open={demoParam("svc") === "obs"}>
      <div className="field">
        <label htmlFor="obs-url" className="label">
          {t("connections.obsUrl")}
        </label>
        <input id="obs-url" className="input mono" value={url} onChange={(e) => setUrl(e.target.value)} />
      </div>
      <div className="field">
        <label htmlFor="obs-password" className="label">
          {t("connections.obsPassword")}
        </label>
        <input
          id="obs-password"
          className="input"
          type="password"
          autoComplete="off"
          placeholder={passwordSet ? t("connections.passwordKept") : t("connections.passwordNone")}
          value={password}
          onChange={(e) => setPassword(e.target.value)}
        />
      </div>
      <div className="row wrap">
        <button
          className="tool"
          onClick={() =>
            api.setIntegrations(url, password ? password : null).then(
              () => {
                if (password) setPasswordSet(true);
                setPassword("");
                setMessage(t("connections.saved"));
              },
              (e) => setMessage(String(e)),
            )
          }
        >
          {t("connections.save")}
        </button>
        {passwordSet && (
          <button
            className="tool ghost"
            onClick={() =>
              api.setIntegrations(url, "").then(
                () => {
                  setPasswordSet(false);
                  setMessage(t("connections.passwordRemoved"));
                },
                (e) => setMessage(String(e)),
              )
            }
          >
            {t("connections.removePassword")}
          </button>
        )}
      </div>
      <p className="help">{message ?? t("connections.obsHelp")}</p>
    </Service>
  );
}

/** Claude Code: HubDeck's hooks in ~/.claude/settings.json, so session keys show each session's state. */
function ClaudeConnection() {
  useLanguage();
  const [on, setOn] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [approve, setApprove] = useState(false);
  useEffect(() => {
    invoke<boolean>("claude_status").then((v) => setOn(!!v), () => {});
    invoke<boolean>("claude_approving").then((v) => setApprove(!!v), () => {});
  }, []);
  return (
    <Service id="claude" icon="bot" hue="#d97757" name="Claude Code" line="connections.claudeLine" state={[on, on ? t("connections.stateConnected") : t("connections.stateOff")]}>
      <div className="row wrap">
        <button
          className={`tool${on ? " ghost" : ""}`}
          disabled={busy}
          onClick={() => {
            setBusy(true);
            setMessage(null);
            invoke<boolean>("claude_connect", { on: !on }).then(
              (v) => (setOn(!!v), setBusy(false)),
              (e) => (setMessage(String(e)), setBusy(false)),
            );
          }}
        >
          <Icon name="link" />
          {on ? t("connections.claudeDisconnect") : t("connections.claudeConnect")}
        </button>
      </div>
      {on && (
        <label className="check" title={t("connections.claudeApproveHelp")}>
          <input
            type="checkbox"
            checked={approve}
            disabled={busy}
            onChange={(e) => {
              const next = e.target.checked;
              setBusy(true);
              invoke<boolean>("claude_connect", { on: true, approve: next }).then(
                () => (setApprove(next), setBusy(false)),
                (err) => (setMessage(String(err)), setBusy(false)),
              );
            }}
          />
          {t("connections.claudeApprove")}
        </label>
      )}
      <p className="help">{message ?? t("connections.claudeHelp")}</p>
    </Service>
  );
}

/** What `mcp_info` tells about connecting an AI assistant (`engine/mcp.rs`). */
interface McpInfo {
  exe: string;
  desktop: boolean;
  codeCli: boolean;
  codeCommand: string;
  deckCommand?: string;
  snippet: string;
}

/** The user's own AI assistant builds profiles through `hubdeck --mcp` (docs/MCP.md). */
function AssistantConnection() {
  useLanguage();
  const [info, setInfo] = useState<McpInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const load = () => invoke<McpInfo>("mcp_info").then(setInfo, () => {});
  useEffect(() => {
    load();
  }, []);
  const copy = (text: string) => navigator.clipboard.writeText(text).then(() => setMessage(t("connections.mcpCopied")), (e) => setMessage(String(e)));
  const run = (job: Promise<string>) => {
    setBusy(true);
    setMessage(null);
    job.then(
      (m) => (setMessage(m), setBusy(false), load()),
      (e) => (setMessage(String(e)), setBusy(false)),
    );
  };
  return (
    <Service id="assistant" icon="sparkles" hue="#8b7cf6" name={t("connections.mcpName")} line="connections.mcpLine" state={[!!info?.desktop, info?.desktop ? t("connections.mcpDesktopOn") : t("connections.stateOff")]}>
      <div className="row wrap">
        <button
          className="tool"
          disabled={busy || !info}
          onClick={() => run(invoke<string | null>("mcp_connect_desktop").then((backup) => t("connections.mcpDesktopDone", { backup: backup ?? "-" })))}
        >
          <Icon name="link" />
          {t("connections.mcpDesktop")}
        </button>
        <button
          className="tool"
          disabled={busy || !info}
          onClick={() => (info?.codeCli ? run(invoke<string>("mcp_connect_code").then(() => t("connections.mcpCodeDone"))) : info && copy(info.codeCommand))}
        >
          <Icon name={info?.codeCli ? "link" : "copy"} />
          {info?.codeCli ? t("connections.mcpCode") : t("connections.mcpCodeCopy")}
        </button>
        <button className="tool ghost" disabled={!info} onClick={() => info && copy(info.snippet)}>
          <Icon name="copy" />
          {t("connections.mcpSnippet")}
        </button>
        <button className="tool ghost" disabled={!info?.deckCommand} title={t("connections.mcpDeckHelp")} onClick={() => info?.deckCommand && copy(info.deckCommand)}>
          <Icon name="copy" />
          {t("connections.mcpDeck")}
        </button>
      </div>
      <p className="help">{message ?? t("connections.mcpHelp")}</p>
    </Service>
  );
}

/** Where Spotify sends the browser back after the sign-in (spotify.rs `REDIRECT`). */
const SPOTIFY_REDIRECT = "http://127.0.0.1:43123/callback";

/**
 * Spotify needs an app of the user's own (Spotify gives apps for everyone only to companies), so
 * the setup is walked in four steps with the link and the address to copy (owner's 1a, 2026-10-19,
 * as Essentials for Spotify guides it); once connected, who it is and whether they have Premium.
 */
function SpotifyConnection() {
  useLanguage();
  const [clientId, setClientId] = useState("");
  const [connected, setConnected] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  useEffect(() => {
    api.spotifyStatus().then(([id, ok]) => (setClientId(id), setConnected(ok)), () => {});
  }, []);
  const connect = () => {
    setBusy(true);
    setMessage(t("connections.spotifyWaiting"));
    api.spotifyConnect(clientId).then(
      (a) => {
        setConnected(true);
        setBusy(false);
        const who = a.name ? t("connections.spotifyAs", { name: a.name }) : t("connections.spotifyConnected");
        setMessage(a.premium === false ? `${who} ${t("connections.spotifyNoPremium")}` : who);
      },
      (e) => (setMessage(String(e)), setBusy(false)),
    );
  };
  const button = (
    <button className="tool" disabled={busy || clientId.trim().length < 16} onClick={connect}>
      <Icon name="link" />
      {connected ? t("connections.spotifyReconnect") : t("connections.spotifyConnect")}
    </button>
  );
  const wrong = idTrouble(clientId, /^[0-9a-f]{32}$/i);
  const steps = (
    <div className="steps spotify-steps">
      <SetupStep n={1} says={t("connections.spotifyStep1")}>
        <LinkButton url="https://developer.spotify.com/dashboard" says={t("connections.spotifyOpenDashboard")} />
      </SetupStep>
      <SetupStep n={2} says={t("connections.spotifyStep2")} />
      <SetupStep n={3} says={t("connections.spotifyStep3")}>
        <CopyLine text={SPOTIFY_REDIRECT} />
      </SetupStep>
      <SetupStep n={4} says={t("connections.spotifyStep4")} of="spotify-id">
        <input id="spotify-id" className="input mono" placeholder={t("connections.spotifyIdPlaceholder")} value={clientId} onChange={(e) => setClientId(e.target.value)} />
        {wrong && <p className="help is-wrong">{t(wrong, { example: t("connections.spotifyIdPlaceholder") })}</p>}
        <div className="row wrap">{button}</div>
      </SetupStep>
    </div>
  );
  return (
    <Service id="spotify" icon="music" hue="#1ed760" name="Spotify" line="connections.spotifyLine" state={[connected, connected ? t("connections.stateConnected") : t("connections.stateOff")]}>
      {connected ? (
        <>
          <div className="row wrap">
            {button}
            <button className="tool ghost" onClick={() => api.spotifyDisconnect().then(() => (setConnected(false), setMessage(null)))}>
              {t("connections.spotifyDisconnect")}
            </button>
          </div>
          {message && <p className="help">{message}</p>}
          <details className="spotify-how">
            <summary className="help">{t("connections.spotifyHowAgain")}</summary>
            {steps}
          </details>
        </>
      ) : (
        <>
          <p className="help">{t("connections.spotifyWhy")}</p>
          {steps}
          {message && <p className="help">{message}</p>}
        </>
      )}
    </Service>
  );
}

/** One step of a setup in somebody else's page: its number, one thing to do, what it takes. */
function SetupStep({ n, says, of, children }: { n: number; says: string; of?: string; children?: React.ReactNode }) {
  return (
    <div className="step">
      <div className="step-head">
        <span className="step-n">{n}</span>
        {of ? (
          <label htmlFor={of} className="grow">
            {says}
          </label>
        ) : (
          <span className="grow">{says}</span>
        )}
      </div>
      {children}
    </div>
  );
}

function LinkButton({ url, says, onOpen }: { url: string; says: string; onOpen?: () => void }) {
  return (
    <button type="button" className="tool ghost align-start" onClick={() => (onOpen?.(), api.openLink(url).catch(() => {}))}>
      <Icon name="globe" />
      {says}
    </button>
  );
}

/** What has to be typed there, to copy; `onChange`: it may be changed first. */
function CopyLine({ text, onChange, id }: { text: string; onChange?: (text: string) => void; id?: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () => navigator.clipboard.writeText(text).then(() => (setCopied(true), window.setTimeout(() => setCopied(false), 1600)), () => {});
  return (
    <div className="row">
      {onChange ? <input id={id} className="input mono grow" value={text} onChange={(e) => onChange(e.target.value)} /> : <code className="input mono grow spotify-uri">{text}</code>}
      <button type="button" className="tool ghost" onClick={copy}>
        <Icon name={copied ? "check" : "copy"} />
        {copied ? t("connections.mcpCopied") : t("connections.spotifyCopy")}
      </button>
    </div>
  );
}

/** What is wrong with a pasted ID, in plain words; null while the field is empty or it is one. */
export function idTrouble(text: string, one: RegExp): Key | null {
  const id = text.trim();
  if (!id || one.test(id)) return null;
  return /[/:.]/.test(id) ? "connections.idAddress" : "connections.idWrong";
}

/** The ID in what was pasted from Twitch: itself, or the one in the address of the app's own page there. */
export const twitchId = (text: string) => /^https:\/\/dev\.twitch\.tv\/console\/apps\/([a-z0-9]{30})$/.exec(text.trim())?.[1] ?? text.trim();
export const TWITCH_ID = /^[a-z0-9]{30}$/;
/** What the engine says went wrong (`twitch.rs` `Trouble`), as a sentence with what to do. */
const TWITCH_TROUBLE: Record<string, Key> = { type: "twitch.wrongType", id: "twitch.unknownId", expired: "twitch.expired", denied: "twitch.denied", offline: "twitch.offline" };

/**
 * Twitch by an app of the user's own, as with Spotify (the owner, 2026-12-29: "an identifier of their own for everyone, made so
 * that it is easy for the user"): one thing to do in each step, in the words of Twitch's page. A build that has an ID of
 * HubDeck's asks only for the sign-in.
 */
function TwitchConnection() {
  useLanguage();
  const [status, setStatus] = useState<TwitchStatus | null>(null);
  const [id, setId] = useState("");
  // any word makes the name one that nobody has yet
  const [name, setName] = useState(() => `HubDeck ${Math.random().toString(36).slice(2, 6)}`);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const tried = useRef("");
  const row = useRef<HTMLDivElement>(null);
  useEffect(() => {
    api.twitchStatus().then((s) => (setStatus(s), setId(s.clientId), (tried.current = s.clientId)), () => {});
  }, []);
  // the code Twitch shows on its page, to see that it is this sign-in
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    const off = listen<string>("twitch://code", (e) => setMessage(t("twitch.code", { code: e.payload })));
    return () => void off.then((f) => f());
  }, []);
  const connected = !!status?.connected;
  // seen once somebody opens it, and only while there is something to set up
  useEffect(() => {
    const box = row.current?.closest("details");
    if (!box || !status || connected) return;
    let said = false;
    const seen = () => {
      if (!box.open || said) return;
      said = true;
      api.insightsStep("twitch.seen");
    };
    seen();
    box.addEventListener("toggle", seen);
    return () => box.removeEventListener("toggle", seen);
  }, [status, connected]);
  const connect = (clientId: string) => {
    tried.current = clientId;
    setBusy(true);
    setFailed(false);
    setMessage(t("connections.twitchWaiting"));
    api.twitchConnect(clientId).then(
      (who) => {
        api.insightsStep("twitch.done");
        setStatus((s) => s && { ...s, clientId, connected: true });
        setMessage(who ? t("twitch.as", { name: who }) : t("connections.twitchConnected"));
        setBusy(false);
        void refreshServices();
      },
      (e) => {
        api.insightsStep("twitch.failed");
        const known = TWITCH_TROUBLE[String(e)];
        setMessage(known ? t(known) : String(e));
        setFailed(true);
        setBusy(false);
      },
    );
  };
  // a whole ID begins the sign-in by itself, each once
  const paste = (text: string) => {
    const clean = twitchId(text);
    setId(clean);
    if (!TWITCH_ID.test(clean) || clean === tried.current || busy) return;
    api.insightsStep("twitch.id");
    connect(clean);
  };
  const own = TWITCH_ID.test(id);
  const wrong = idTrouble(id, TWITCH_ID);
  const button = (
    <button className="tool" disabled={busy || !(own || status?.builtIn)} onClick={() => connect(own ? id : "")}>
      <Icon name="link" />
      {connected ? t("connections.spotifyReconnect") : t("twitch.signIn")}
    </button>
  );
  const says = message && <p className={`help${failed ? " is-wrong" : ""}`}>{message}</p>;
  const steps = (
    <div className="steps spotify-steps">
      <SetupStep n={1} says={t("twitch.step1")}>
        <LinkButton url="https://www.twitch.tv/settings/security" says={t("twitch.openSecurity")} />
      </SetupStep>
      <SetupStep n={2} says={t("twitch.step2")}>
        <LinkButton url="https://dev.twitch.tv/console/apps/create" says={t("twitch.openForm")} onOpen={() => api.insightsStep("twitch.form")} />
      </SetupStep>
      <SetupStep n={3} says={t("twitch.step3")} of="twitch-name">
        <CopyLine id="twitch-name" text={name} onChange={setName} />
      </SetupStep>
      <SetupStep n={4} says={t("twitch.step4")}>
        <CopyLine text="http://localhost" />
      </SetupStep>
      <SetupStep n={5} says={t("twitch.step5")} />
      <SetupStep n={6} says={t("twitch.step6")}>
        <p className="help">{t("twitch.step6Look")}</p>
      </SetupStep>
      <SetupStep n={7} says={t("twitch.step7")}>
        <p className="help">{t("twitch.step7Agreement")}</p>
      </SetupStep>
      <SetupStep n={8} says={t("twitch.step8")} of="twitch-id">
        <input id="twitch-id" className="input mono" autoComplete="off" spellCheck={false} placeholder={t("twitch.idPlaceholder")} value={id} disabled={busy} onChange={(e) => paste(e.target.value)} />
        {wrong && <p className="help is-wrong">{t(wrong, { example: t("twitch.idPlaceholder") })}</p>}
        <div className="row wrap">{button}</div>
        {!connected && says}
      </SetupStep>
    </div>
  );
  return (
    <Service id="twitch" icon="twitch" hue="#a970ff" name={t("connections.twitch")} line="connections.twitchLine" state={[connected, connected ? t("connections.stateConnected") : t("connections.stateOff")]}>
      <div ref={row} />
      {connected || status?.builtIn ? (
        <>
          <div className="row wrap">
            {button}
            {connected && (
              <button className="tool ghost" onClick={() => api.twitchDisconnect().then(() => (setStatus((s) => s && { ...s, connected: false }), setMessage(null)))}>
                {t("connections.spotifyDisconnect")}
              </button>
            )}
          </div>
          {says || <p className="help">{t("connections.twitchHelp")}</p>}
          <details className="spotify-how">
            <summary className="help">{t(status?.builtIn ? "twitch.ownId" : "connections.spotifyHowAgain")}</summary>
            {steps}
          </details>
        </>
      ) : (
        <>
          <p className="help">{t("twitch.why")}</p>
          {steps}
        </>
      )}
    </Service>
  );
}

function StreamlabsConnection() {
  useLanguage();
  const [url, setUrl] = useState("");
  const [tokenSet, setTokenSet] = useState(false);
  const [token, setToken] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  useEffect(() => {
    api.integrations().then((i) => {
      setUrl(i.streamlabsUrl);
      setTokenSet(i.streamlabsTokenSet);
    }, () => {});
  }, []);
  const save = (tok: string | null) =>
    api.setStreamlabs(url, tok).then(
      () => {
        if (tok !== null) setTokenSet(tok !== "");
        setToken("");
        setMessage(t("connections.saved"));
      },
      (e) => setMessage(String(e)),
    );
  return (
    <Service id="streamlabs" icon="radio" hue="#80f5d2" name="Streamlabs Desktop" line="connections.streamlabs" state={[tokenSet, tokenSet ? t("connections.stateSet") : t("connections.stateOff")]}>
      <div className="field">
        <label htmlFor="sl-url" className="label">
          {t("connections.streamlabsUrl")}
        </label>
        <input id="sl-url" className="input mono" value={url} onChange={(e) => setUrl(e.target.value)} />
      </div>
      <div className="field">
        <label htmlFor="sl-token" className="label">
          {t("connections.streamlabsToken")}
        </label>
        <input
          id="sl-token"
          className="input"
          type="password"
          autoComplete="off"
          placeholder={tokenSet ? t("connections.passwordKept") : t("connections.tokenNone")}
          value={token}
          onChange={(e) => setToken(e.target.value)}
        />
      </div>
      <div className="row wrap">
        <button className="tool" onClick={() => save(token ? token : null)}>
          {t("connections.save")}
        </button>
        {tokenSet && (
          <button className="tool ghost" onClick={() => save("")}>
            {t("connections.removeToken")}
          </button>
        )}
      </div>
      <p className="help">{message ?? t("connections.streamlabsHelp")}</p>
    </Service>
  );
}

function HomeAssistantConnection() {
  useLanguage();
  const [url, setUrl] = useState("");
  const [tokenSet, setTokenSet] = useState(false);
  const [token, setToken] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  useEffect(() => {
    api.integrations().then((i) => {
      setUrl(i.haUrl);
      setTokenSet(i.haTokenSet);
    }, () => {});
  }, []);
  const save = (tok: string | null) =>
    api.setHomeAssistant(url, tok).then(
      () => {
        if (tok !== null) setTokenSet(tok !== "");
        setToken("");
        setMessage(t("connections.saved"));
      },
      (e) => setMessage(String(e)),
    );
  return (
    <Service id="homeassistant" icon="home" hue="#41bdf5" name="Home Assistant" line="connections.haLine" state={[tokenSet && !!url, tokenSet && url ? t("connections.stateSet") : t("connections.stateOff")]}>
      <div className="field">
        <label htmlFor="ha-url" className="label">
          {t("connections.haUrl")}
        </label>
        <input id="ha-url" className="input mono" placeholder="http://homeassistant.local:8123" value={url} onChange={(e) => setUrl(e.target.value)} />
      </div>
      <div className="field">
        <label htmlFor="ha-token" className="label">
          {t("connections.haToken")}
        </label>
        <input
          id="ha-token"
          className="input"
          type="password"
          autoComplete="off"
          placeholder={tokenSet ? t("connections.passwordKept") : t("connections.tokenNone")}
          value={token}
          onChange={(e) => setToken(e.target.value)}
        />
      </div>
      <div className="row wrap">
        <button className="tool" onClick={() => save(token ? token : null)}>
          {t("connections.save")}
        </button>
        {tokenSet && (
          <button className="tool ghost" onClick={() => save("")}>
            {t("connections.removeToken")}
          </button>
        )}
      </div>
      <p className="help">{message ?? t("connections.haHelp")}</p>
    </Service>
  );
}
