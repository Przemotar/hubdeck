import { useCallback, useEffect, useRef, useState } from "react";
import { buyCoffee } from "../coffee";
import { api, DISCORD } from "../engine";
import { t, useLanguage, type Key } from "../i18n";
import { share } from "../share";
import { Icon } from "./Icon";
import { useDismiss } from "./Panels";
import { REPO } from "./panels/settings";

const KINDS = ["trouble", "missing", "like"] as const;
type Kind = (typeof KINDS)[number];
type Shown = null | "form" | "coffee" | "sent";
const SITE = "https://przemotar.github.io/hubdeck/";

let draft: { kind: Kind; text: string; contact: string } = { kind: "trouble", text: "", contact: "" };

export function Feedback() {
  useLanguage();
  const [shown, setShown] = useState<Shown>(null);
  const ref = useRef<HTMLSpanElement>(null);
  const close = useCallback(() => setShown(null), []);
  useDismiss(!!shown, ref, close);
  const open = (to: Shown) => {
    if (to === "form") api.insightsStep("help.seen");
    setShown(to);
  };
  return (
    <span className="pop-anchor help-menu" ref={ref}>
      <button className="tool ghost icon-only cup" aria-label={t("coffee.button")} title={t("coffee.button")} aria-expanded={shown === "coffee"} onClick={() => open(shown === "coffee" ? null : "coffee")}>
        <Icon name="coffee" />
      </button>
      <button className="tool ghost" aria-expanded={shown === "form" || shown === "sent"} title={t("help.title")} onClick={() => open(shown === "form" || shown === "sent" ? null : "form")}>
        <Icon name="message-square" />
        <span className="tb-label">{t("help.button")}</span>
      </button>
      {shown && (
        <div className="popover fb-pop" role="dialog" aria-label={t(shown === "form" ? "feedback.title" : "coffee.button")}>
          {shown === "form" ? <Form onSent={() => open("sent")} onClose={close} /> : <Coffee sent={shown === "sent"} onWrite={() => open("form")} />}
        </div>
      )}
    </span>
  );
}

function Form({ onSent, onClose }: { onSent: () => void; onClose: () => void }) {
  const [kind, setKind] = useState(draft.kind);
  const [text, setText] = useState(draft.text);
  const [contact, setContact] = useState(draft.contact);
  const [attach, setAttach] = useState(true);
  const [brief, setBrief] = useState("");
  const [state, setState] = useState<"" | "now" | "failed">("");
  draft = { kind, text, contact };
  useEffect(() => {
    share.diagnosticsBrief().then(setBrief, () => {});
  }, []);
  const trouble = kind === "trouble";
  const send = () => {
    setState("now");
    api.letterSend(kind, text, trouble ? contact : "", trouble && attach ? brief : undefined).then(
      () => {
        draft = { kind, text: "", contact };
        api.insightsStep("help.sent");
        onSent();
      },
      () => setState("failed"),
    );
  };
  const link = (url: string) => (onClose(), void api.openLink(url).catch(() => {}));
  return (
    <form className="contents" onSubmit={(e) => (e.preventDefault(), text.trim() && state !== "now" && send())}>
      <h2>{t("feedback.title")}</h2>
      <div className="fb-kinds">
        {KINDS.map((k) => (
          <button key={k} type="button" aria-pressed={k === kind} onClick={() => setKind(k)}>
            {t(`feedback.${k}` as Key)}
          </button>
        ))}
      </div>
      <textarea className="input" rows={4} maxLength={2500} autoFocus value={text} placeholder={t(`feedback.${kind}.ask` as Key)} aria-label={t("feedback.title")} onChange={(e) => setText(e.target.value)} />
      {trouble && (
        <>
          <label className="check">
            <input type="checkbox" checked={attach} onChange={(e) => setAttach(e.target.checked)} />
            {t("feedback.attach")}
          </label>
          {attach && brief && (
            <details>
              <summary>{t("feedback.attached")}</summary>
              <pre>{brief}</pre>
            </details>
          )}
          <input className="input" maxLength={200} value={contact} placeholder={t("feedback.contact")} aria-label={t("feedback.contact")} onChange={(e) => setContact(e.target.value)} />
        </>
      )}
      {state === "failed" && (
        <p className="help is-error" role="alert">
          {t("letter.failed")}
        </p>
      )}
      <button className="tool primary" disabled={!text.trim() || state === "now"}>
        {t(state === "now" ? "letter.sending" : "letter.send")}
      </button>
      <p>{t("feedback.read")}</p>
      <div className="fb-links">
        <button type="button" className="link-btn" onClick={() => link(DISCORD)}>
          Discord
        </button>
        <button type="button" className="link-btn" onClick={() => link(`${REPO}/issues`)}>
          GitHub
        </button>
        <button type="button" className="link-btn" onClick={() => (onClose(), window.dispatchEvent(new CustomEvent("hubdeck:whats-new")))}>
          {t("whatsNew.menu")}
        </button>
      </div>
    </form>
  );
}

function Coffee({ sent, onWrite }: { sent: boolean; onWrite: () => void }) {
  const [copied, setCopied] = useState(false);
  return (
    <>
      <h2>{t(sent ? "feedback.thanks" : "coffee.title")}</h2>
      <p>{t(sent ? "feedback.thanksSay" : "coffee.say")}</p>
      <button className="tool is-coffee" onClick={() => buyCoffee(sent ? "sent" : "cup")}>
        <Icon name="coffee" />
        {t("letter.coffee")}
      </button>
      {sent && draft.kind === "like" && (
        <button className="tool" onClick={() => navigator.clipboard.writeText(SITE).then(() => setCopied(true), () => {})}>
          <Icon name={copied ? "check" : "copy"} />
          {t(copied ? "feedback.copied" : "feedback.share")}
        </button>
      )}
      <button className="tool ghost" onClick={onWrite}>
        {t(sent ? "feedback.more" : "coffee.write")}
      </button>
    </>
  );
}
