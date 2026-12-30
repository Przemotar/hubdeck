import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useLanguage } from "../i18n";
import { demoArt } from "./demoScenes";

const LOOP_MS = 5400;
const REST = 0.8;

export function Demo({ id, loops = 3 }: { id: string; loops?: number }) {
  const lang = useLanguage();
  const uid = useId().replace(/[^a-zA-Z0-9]/g, "");
  const art = useMemo(() => ({ __html: demoArt(id, uid) }), [id, uid, lang]);
  const box = useRef<HTMLDivElement>(null);
  const [on, setOn] = useState(false);
  useEffect(() => {
    const seen = new IntersectionObserver(([e]) => e.isIntersecting && (seen.disconnect(), setOn(true)), { threshold: 0.5 });
    seen.observe(box.current!);
    return () => seen.disconnect();
  }, [id]);
  useEffect(() => {
    if (!on) return;
    const timer = window.setTimeout(() => setOn(false), LOOP_MS * (loops - 1 + REST));
    return () => window.clearTimeout(timer);
  }, [on, loops]);
  return (
    <div className={`demo${on ? " on" : ""}`} ref={box} onPointerEnter={() => setOn(true)} aria-hidden="true">
      <svg viewBox="0 0 328 152" dangerouslySetInnerHTML={art} />
    </div>
  );
}
