import { useEffect, useRef, useState } from "react";

const DELAY_MS = 400;
/** Moving on to the next button this soon shows its tooltip at once. */
const WARM_MS = 300;
const GAP = 8;

interface Tip {
  element: Element;
  text: string;
  keys: string | undefined;
}

/** Explains whatever has a `data-tip`, and names the shortcut in `data-keys`. */
export function Tooltips() {
  const box = useRef<HTMLDivElement>(null);
  const [tip, setTip] = useState<Tip | null>(null);

  useEffect(() => {
    const closing = new AbortController();
    let timer: number | undefined;
    let current: Element | null = null;
    let hiddenAt = -WARM_MS;
    const hide = () => {
      window.clearTimeout(timer);
      setTip((shown) => {
        if (shown) hiddenAt = performance.now();
        return null;
      });
    };
    const point = (element: Element | null, isFocus = false) => {
      if (element === current && !isFocus) return;
      current = element;
      hide();
      const text = element?.getAttribute("data-tip");
      if (!element || !text) return;
      const show = () => element.isConnected && setTip({ element, text: element.getAttribute("data-tip") ?? text, keys: element.getAttribute("data-keys") ?? undefined });
      timer = window.setTimeout(show, performance.now() - hiddenAt < WARM_MS ? 0 : DELAY_MS);
    };
    const tipOf = (event: Event) => (event.target instanceof Element ? event.target.closest("[data-tip]") : null);
    const options = { capture: true, signal: closing.signal };
    window.addEventListener("pointerover", (event) => point(tipOf(event)), options);
    window.addEventListener("focusin", (event) => event.target instanceof Element && event.target.matches(":focus-visible") && point(tipOf(event), true), options);
    document.documentElement.addEventListener("pointerleave", () => point(null), { signal: closing.signal });
    for (const type of ["pointerdown", "keydown", "wheel", "focusout", "blur"]) window.addEventListener(type, hide, options);
    return () => {
      window.clearTimeout(timer);
      closing.abort();
    };
  }, []);

  useEffect(() => {
    const element = box.current;
    if (!tip || !element) return;
    // a popover lies above dialogs and menus too
    element.showPopover();
    const target = tip.element.getBoundingClientRect();
    const { offsetWidth: width, offsetHeight: height } = element;
    const left = target.left + target.width / 2 - width / 2;
    const below = target.bottom + GAP;
    element.style.left = `${Math.max(GAP, Math.min(left, window.innerWidth - width - GAP))}px`;
    element.style.top = `${below + height + GAP > window.innerHeight ? target.top - height - GAP : below}px`;
  }, [tip]);

  if (!tip) return null;
  return (
    <div ref={box} popover="manual" aria-hidden className="tooltip pointer-events-none fixed inset-auto m-0 max-w-80 items-center gap-2 rounded-xl border border-line bg-panel px-2.5 py-1.5 text-sm text-ink shadow-[0_10px_28px_-10px_oklch(0.1_0.01_260/0.5)] open:flex">
      <span className="wrap-anywhere">{tip.text}</span>
      {tip.keys && <kbd className="shrink-0 rounded-md bg-field px-1.5 font-sans text-xs leading-5 text-ink-2">{tip.keys}</kbd>}
    </div>
  );
}
