import { useEffect, useRef, useState } from "react";
import { api } from "../engine";
import { t, useLanguage, type Key } from "../i18n";
import { Icon } from "./Icon";
import { LETTER_SCENE, SIGNATURE } from "./letterScene";

/**
 * The author's card (owner, 2026-12-21): who makes HubDeck, a place to write back, a coffee for who
 * wants to give one. `engine/letter.rs` says when it is due; here it waits for a quiet moment: the
 * window in front and nothing else open, no call, no game, nobody typing. Settings > Help opens it at
 * any time (`hubdeck:letter`).
 */
const OPEN = "hubdeck:letter";
export const openLetter = () => window.dispatchEvent(new Event(OPEN));

/** Our own address, which leads on to Ko-fi: the server counts how often it is opened a day, nothing about who (`server/insights`). */
const COFFEE = "https://hubdeck-insights.przemotar.workers.dev/coffee";
const KINDS = ["missing", "trouble", "like"] as const;
/** The window is left alone this long before the card may come. */
const QUIET_MS = 20_000;

/** What was typed stays when the card is closed by accident, until it is sent or HubDeck ends. */
let draft = { kind: "", text: "", contact: "" };

const busy = () =>
  document.visibilityState !== "visible" ||
  !document.hasFocus() ||
  !!document.querySelector(".sheet-backdrop, .tour-page, .drop-overlay, .settings-page") ||
  /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName ?? "");

export function Letter({ hold }: { hold: boolean }) {
  useLanguage();
  // "asked": opened from Settings, it starts at the form and does not count as shown
  const [open, setOpen] = useState<"due" | "asked" | null>(null);
  const held = useRef(hold);
  held.current = hold;

  useEffect(() => {
    const show = () => setOpen("asked");
    window.addEventListener(OPEN, show);
    return () => window.removeEventListener(OPEN, show);
  }, []);
  useEffect(() => {
    let over = false;
    const id = window.setInterval(async () => {
      if (over || held.current || busy()) return;
      if (!(await api.letterDue().catch(() => false)) || over || held.current || busy()) return;
      over = true;
      window.clearInterval(id);
      void api.letterShown().catch(() => {});
      setOpen((now) => now ?? "due");
    }, QUIET_MS);
    return () => ((over = true), window.clearInterval(id));
  }, []);

  return open && <LetterCard form={open === "asked"} onClose={() => setOpen(null)} />;
}

function LetterCard({ form, onClose }: { form: boolean; onClose: () => void }) {
  useLanguage();
  const [step, setStep] = useState<"letter" | "form" | "thanks">(form ? "form" : "letter");
  const [kind, setKind] = useState<string>(draft.kind);
  const [text, setText] = useState(draft.text);
  const [contact, setContact] = useState(draft.contact);
  draft = { kind, text, contact };
  const [sending, setSending] = useState<"" | "now" | "failed">("");
  const box = useRef<HTMLDivElement>(null);
  const art = useRef<HTMLDivElement>(null);
  // each page once an opening: Back shows the letter again, and the form opened from Settings is not a step from the card
  const seen = useRef(new Set<string>(form ? ["form"] : []));
  useEffect(() => {
    if (seen.current.has(step)) return;
    seen.current.add(step);
    api.insightsStep(step === "letter" ? "card.seen" : step === "form" ? "card.form" : "card.sent");
  }, [step]);
  const calm = useRef(0);

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    box.current?.focus();
    return () => (window.clearTimeout(calm.current), before?.focus?.());
  }, []);
  useEffect(() => {
    const on = (e: KeyboardEvent) => e.key === "Escape" && (e.stopPropagation(), onClose());
    window.addEventListener("keydown", on, true);
    return () => window.removeEventListener("keydown", on, true);
  });

  /** Mochi answers: a hop, hearts, the keys lit in a wave. */
  const play = (what: string[], ms: number) => {
    const el = art.current;
    if (!el) return;
    window.clearTimeout(calm.current);
    el.classList.remove("is-now", "is-love", "is-wave");
    void el.offsetWidth;
    el.classList.add(...what);
    calm.current = window.setTimeout(() => el.classList.remove("is-now", "is-love", "is-wave", "is-glad"), ms);
  };
  const joy = () => play(["is-now", "is-love", "is-glad"], 1900);
  const wave = () => play(["is-wave", "is-glad"], 1200);
  useEffect(() => {
    if (step === "thanks") joy();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step]);

  const send = () => {
    setSending("now");
    api.letterSend(kind, text, contact).then(
      () => (setKind(""), setText(""), setSending(""), setStep("thanks")),
      () => setSending("failed"),
    );
  };
  const who = (title: Key) => (
    <div className="letter-who">
      <img src="/przemek.jpg" width={108} height={108} alt="Przemek" />
      <h2 id="letter-title">{t(title)}</h2>
    </div>
  );
  const sign = (
    <svg className="letter-sign" viewBox="0 6 292 86" role="img" aria-label="Przemek">
      <path d={SIGNATURE} />
    </svg>
  );
  const coffee = (
    <button className="letter-coffee" onPointerEnter={joy} onFocus={joy} onClick={() => (api.insightsStep("card.coffee"), api.openLink(COFFEE).catch(() => {}))}>
      <Icon name="coffee" />
      {t("letter.coffee")}
    </button>
  );
  return (
    <div className="letter-back" onMouseDown={(e) => e.target === e.currentTarget && step !== "form" && onClose()}>
      <div className="letter" role="dialog" aria-modal="true" aria-labelledby="letter-title" tabIndex={-1} ref={box}>
        <button className="letter-x" onClick={onClose} aria-label={t("letter.close")}>
          <Icon name="x" />
        </button>
        {/* a drawing of our own from letterScene.ts, no text of anybody's in it */}
        {step !== "form" && <div className="letter-scene" ref={art} onClick={joy} dangerouslySetInnerHTML={{ __html: LETTER_SCENE }} />}
        {step === "letter" && (
          <div className="letter-body">
            {who("letter.hello")}
            <p className="letter-say">{t("letter.say")}</p>
            {sign}
            <button className="tool primary letter-go" onPointerEnter={wave} onClick={() => setStep("form")}>
              {t("letter.write")}
            </button>
            {coffee}
            <p className="letter-free">{t("letter.free")}</p>
            <button className="tool ghost small letter-never" onClick={() => (api.insightsStep("card.never"), void api.letterNever().catch(() => {}), onClose())}>
              {t("letter.never")}
            </button>
          </div>
        )}
        {step === "form" && (
          <form className="letter-body is-form" onSubmit={(e) => (e.preventDefault(), text.trim() && sending !== "now" && send())}>
            <h2 id="letter-title">{t("letter.formTitle")}</h2>
            <div className="letter-kinds">
              {KINDS.map((k) => (
                <button key={k} type="button" className="letter-chip" aria-pressed={kind === k} onClick={() => setKind(kind === k ? "" : k)}>
                  {t(`letter.kind.${k}`)}
                </button>
              ))}
            </div>
            <textarea className="input" rows={5} maxLength={4000} autoFocus value={text} placeholder={t("letter.placeholder")} aria-label={t("letter.formTitle")} onChange={(e) => setText(e.target.value)} />
            <input className="input" maxLength={200} value={contact} placeholder={t("letter.contact")} aria-label={t("letter.contact")} onChange={(e) => setContact(e.target.value)} />
            {sending === "failed" && (
              <p className="letter-failed" role="alert">
                {t("letter.failed")}
              </p>
            )}
            <div className="letter-row">
              <button className="tool primary letter-go" disabled={!text.trim() || sending === "now"}>
                {t(sending === "now" ? "letter.sending" : "letter.send")}
              </button>
              <button type="button" className="tool ghost" onClick={() => (form ? onClose() : setStep("letter"))}>
                {t(form ? "letter.close" : "letter.back")}
              </button>
            </div>
            <p className="letter-free">{t("letter.where")}</p>
          </form>
        )}
        {step === "thanks" && (
          <div className="letter-body">
            {who("letter.thanks")}
            <p className="letter-say">{t("letter.thanksSay")}</p>
            {sign}
            {coffee}
            <p className="letter-free">{t("letter.free")}</p>
            <button className="tool ghost small letter-never" onClick={onClose}>
              {t("letter.close")}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
