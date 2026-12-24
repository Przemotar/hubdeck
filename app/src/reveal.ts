/**
 * Bring something in the window into view and light it once: where a search result, a banner's Show or a link leads.
 * The place may still be opening, so it is waited for (up to 2 s); what is folded around it opens.
 */
export function reveal(selector: string): Promise<boolean> {
  return new Promise((done) => {
    const until = Date.now() + 2000;
    const look = () => {
      const el = document.querySelector<HTMLElement>(selector);
      if (!el) return Date.now() < until ? void window.setTimeout(look, 40) : done(false);
      for (let d = el.closest("details"); d; d = d.parentElement?.closest("details") ?? null) d.open = true;
      // a small control is lit with its label around it
      const lit = el.matches("input, select") ? (el.closest<HTMLElement>(".field, .check, label") ?? el) : el;
      lit.scrollIntoView({ block: "center", behavior: "smooth" });
      lit.classList.remove("is-found");
      void lit.offsetWidth; // the light again on a second find
      lit.classList.add("is-found");
      window.setTimeout(() => lit.classList.remove("is-found"), 2400);
      if (el.matches("input, select, button")) el.focus({ preventScroll: true });
      done(true);
    };
    look();
  });
}
