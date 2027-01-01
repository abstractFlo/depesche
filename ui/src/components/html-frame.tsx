import { useEffect, useRef, useState } from "react";
import { useClient } from "../core/context";
import { followLink, linkTarget } from "../core/links";
import { useTheme } from "../core/theme";

const SCROLLBAR_HEIGHT = 12;
const LONGEST_PATH = 120;
/** Of `--panel` in the dark. */
const PANEL_LIGHTNESS = 0.375;
const QUOTES = "blockquote[type=cite], .gmail_quote, #divRplyFwdMsg";

function page(html: string, options: { dark: boolean; remoteImages: boolean }): string {
  const colors = getComputedStyle(document.documentElement);
  const policy = `default-src 'none'; style-src 'unsafe-inline'; img-src data:${options.remoteImages ? " http: https:" : ""}`;
  return `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="x-dns-prefetch-control" content="off"><meta http-equiv="Content-Security-Policy" content="${policy}"><style>
    :root { color-scheme: ${options.dark ? "dark" : "light"} !important; }
    html { overflow-y: hidden; scrollbar-width: thin; }
    /* The frame takes its height from the page. A page as high as its frame, as some mail asks for, would stay at nothing. */
    :root:root:root, :root:root:root > body { height: auto !important; min-height: 0 !important; max-height: none !important; }
    body { margin: 0; overflow-wrap: break-word; font: 14px/1.55 "Segoe UI Variable Text", "Segoe UI", sans-serif; color: ${colors.getPropertyValue("--ink")}; }
    a { color: ${colors.getPropertyValue("--accent")}; text-underline-offset: 2px; }
    p { margin: 0 0 .75em; } img { max-width: 100%; height: auto; } pre { white-space: pre-wrap; }
    blockquote[type=cite] { margin: 0; padding-left: 12px; border-left: 1px solid; opacity: .8; }
    summary { width: fit-content; margin: 8px 0; padding: 0 8px; border-radius: 6px; list-style: none; cursor: default; user-select: none; font: 13px/22px "Segoe UI", sans-serif; background: color-mix(in srgb, currentColor 12%, transparent); }
  </style></head><body>${html}</body></html>`;
}

const SURFACES = ["background-color", "border-top-color", "border-right-color", "border-bottom-color", "border-left-color"];

/**
 * Mail is written for white paper. In the dark its light surfaces become dark, white the same as the app's panel, and its
 * dark text becomes light. Both keep their hue, and surfaces that are dark already, such as a button, stay as they are.
 */
function darken(content: Document) {
  const elements = [content.body, ...content.body.querySelectorAll<HTMLElement>("*")];
  // read them all before the first change, because children inherit
  const looks = elements.map((element) => {
    const style = getComputedStyle(element);
    return { text: style.color, hasPicture: style.backgroundImage !== "none", surfaces: SURFACES.map((name) => [name, style.getPropertyValue(name)] as const) };
  });
  for (const [index, element] of elements.entries()) {
    const look = looks[index];
    if (!look) continue;
    element.style.setProperty("color", `oklch(from ${look.text} max(l, calc(0.93 - l * 0.4)) c h / alpha)`, "important");
    // nobody can tell whether text stays readable on it
    if (look.hasPicture) element.style.setProperty("background-image", "none", "important");
    for (const [name, color] of look.surfaces) {
      if (color !== "rgba(0, 0, 0, 0)") element.style.setProperty(name, `oklch(from ${color} min(l, calc(${PANEL_LIGHTNESS} + (1 - l) * 0.7)) c h / alpha)`, "important");
    }
  }
}

/** Folds the quoted earlier messages away: the conversation shows them already. */
function foldQuotes(content: Document) {
  const quote = [...content.querySelectorAll(QUOTES)].find((element) => !element.parentElement?.closest(QUOTES));
  if (!quote || !content.body.textContent?.replace(quote.textContent ?? "", "").trim()) return;
  const details = content.createElement("details");
  const summary = content.createElement("summary");
  summary.textContent = "Zitierter Text";
  quote.replaceWith(details);
  details.append(summary, quote);
}

/** Names the target of a link in the corner, as browsers do: its text can claim anything. The host is never cut off. */
function LinkTarget({ href }: { href: string }) {
  const box = useRef<HTMLDivElement>(null);
  // a popover lies above everything else
  useEffect(() => box.current?.showPopover(), []);
  const { before, host, after } = linkTarget(href);
  return (
    <div ref={box} popover="manual" aria-hidden className="pointer-events-none fixed inset-auto bottom-2 left-2 m-0 max-w-[min(44rem,calc(100vw-1rem))] rounded-xl border border-line bg-panel px-2.5 py-1 text-sm wrap-anywhere text-ink-2 shadow-panel">
      {before}
      <span className="font-semibold text-ink">{host}</span>
      {after.length > LONGEST_PATH ? `${after.slice(0, LONGEST_PATH)}…` : after}
    </div>
  );
}

/**
 * Shows the HTML of a stranger. The app has removed scripts and forms already; the frame runs no scripts either way,
 * and its own content policy keeps remote pictures out until the user wants them.
 */
export function HtmlFrame({ html, remoteImages, fold = false }: { html: string; remoteImages: boolean; fold?: boolean }) {
  const client = useClient();
  const theme = useTheme();
  const frame = useRef<HTMLIFrameElement>(null);
  const [height, setHeight] = useState(0);
  const [source, setSource] = useState("");
  const [target, setTarget] = useState<string | null>(null);

  // after the theme's colours are on the page
  useEffect(() => setSource(page(html, { dark: theme === "dark", remoteImages })), [html, theme, remoteImages]);

  const observer = useRef<ResizeObserver>(undefined);
  useEffect(() => () => observer.current?.disconnect(), []);

  const prepare = () => {
    const content = frame.current?.contentDocument;
    if (!content?.body) return;
    setTarget(null);
    if (theme === "dark") darken(content);
    if (fold) foldQuotes(content);
    content.addEventListener("click", (event) => {
      const link = (event.target as Element).closest?.("a[href]");
      if (!link) return;
      event.preventDefault();
      void followLink(client, link.getAttribute("href") ?? "").catch(() => undefined);
    });
    // so do right clicks, and any click that closes a menu
    content.addEventListener("pointerdown", () => frame.current?.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
    content.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      const { left = 0, top = 0 } = frame.current?.getBoundingClientRect() ?? {};
      frame.current?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: left + event.clientX, clientY: top + event.clientY }));
    });
    // keys pressed inside belong to the app
    content.addEventListener("keydown", (event) => {
      if (frame.current?.dispatchEvent(new KeyboardEvent("keydown", event)) === false) event.preventDefault();
    });
    for (const type of ["pointerover", "focusin"]) {
      content.addEventListener(type, (event) => setTarget((event.target as Element).closest?.("a[href]")?.getAttribute("href") ?? null));
    }
    for (const type of ["pointerleave", "focusout"]) content.documentElement.addEventListener(type, () => setTarget(null));
    const measure = () => {
      const { documentElement: root } = content;
      // a page wider than the window scrolls sideways, and its scrollbar needs room
      const scrollbar = root.scrollWidth > root.clientWidth ? SCROLLBAR_HEIGHT : 0;
      setHeight(Math.ceil(root.getBoundingClientRect().height) + scrollbar);
    };
    observer.current?.disconnect();
    observer.current = new ResizeObserver(measure);
    observer.current.observe(content.documentElement);
    measure();
  };

  return (
    <div className="overflow-hidden rounded-xl">
      <iframe ref={frame} title="Inhalt der Nachricht" sandbox="allow-same-origin" srcDoc={source} onLoad={prepare} className="block w-full border-0" style={{ height, colorScheme: theme }} />
      {target && <LinkTarget key={target} href={target} />}
    </div>
  );
}
