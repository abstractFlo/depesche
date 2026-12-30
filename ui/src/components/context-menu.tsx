import { Check, ChevronRight, type LucideIcon } from "lucide-react";
import { type MouseEvent as ReactMouseEvent, type ReactNode, createContext, useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useClient } from "../core/context";
import { textMenu } from "./text-menu";

export interface MenuItemEntry {
  label: string;
  icon?: LucideIcon;
  /** The colour of a dot in place of the icon. */
  color?: string;
  /** The shortcut that does the same. */
  keys?: string;
  checked?: boolean;
  disabled?: boolean;
  danger?: boolean;
  /** How deep it sits below other entries. */
  depth?: number;
  run?: () => void;
  /** Opens to the side. */
  entries?: MenuEntry[];
}
export type MenuEntry = MenuItemEntry | "line";

type OpenMenu = (event: ReactMouseEvent, entries: MenuEntry[]) => void;
const MenuContext = createContext<OpenMenu>(() => {
  throw new Error("useContextMenu is used outside of ContextMenuProvider");
});

/** Opens the menu of an element. What lies under the pointer, such as a link or selected text, comes first. */
export const useContextMenu = () => useContext(MenuContext);

/** Lines only between entries. */
const tidy = (entries: MenuEntry[]) => entries.filter((entry, index) => entry !== "line" || (index > 0 && index < entries.length - 1 && entries[index - 1] !== "line"));

const EDGE = 8;

interface ListProps {
  entries: MenuEntry[];
  active: number | null;
  /** Where it goes, once its size is known. */
  place: (width: number, height: number) => { left: number; top: number };
  onActive: (index: number) => void;
  onChoose: (entry: MenuItemEntry, index: number) => void;
}

function List({ entries, active, place, onActive, onChoose }: ListProps) {
  const list = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = list.current;
    if (!element) return;
    const { left, top } = place(element.offsetWidth, element.offsetHeight);
    element.style.left = `${Math.max(EDGE, left)}px`;
    element.style.top = `${Math.max(EDGE, Math.min(top, window.innerHeight - element.offsetHeight - EDGE))}px`;
  });
  useEffect(() => {
    list.current?.querySelector("[data-active]")?.scrollIntoView({ block: "nearest" });
  }, [active]);
  return (
    <div ref={list} role="menu" className="fixed max-h-[calc(100vh-1rem)] max-w-80 min-w-56 overflow-y-auto rounded-2xl border border-line bg-panel p-1.5 text-ink shadow-[0_16px_40px_-12px_oklch(0.1_0.01_260/0.45)]">
      {entries.map((entry, index) => {
        if (entry === "line") return <hr key={index} className="mx-2.5 my-1.5 border-line" />;
        const { label, icon: Icon, color, keys, checked, disabled, danger, depth = 0 } = entry;
        return (
          <button
            key={index}
            type="button"
            role={checked === undefined ? "menuitem" : "menuitemcheckbox"}
            aria-checked={checked}
            aria-haspopup={entry.entries ? "menu" : undefined}
            disabled={disabled}
            data-active={active === index || undefined}
            onPointerEnter={() => onActive(index)}
            onClick={() => onChoose(entry, index)}
            className={`flex h-8 w-full items-center gap-2.5 rounded-xl px-2.5 text-left disabled:opacity-40 data-active:bg-hover ${danger ? "text-danger" : ""}`}
            style={{ paddingLeft: 10 + depth * 16 }}
          >
            {Icon && <Icon size={16} strokeWidth={1.75} aria-hidden className={`shrink-0 ${danger ? "" : "text-ink-2"}`} />}
            {color && <span aria-hidden className="mx-0.75 size-2.5 shrink-0 rounded-full" style={{ background: color }} />}
            <span className="min-w-0 flex-1 truncate">{label}</span>
            {keys && <span className="shrink-0 pl-4 text-xs text-ink-2">{keys}</span>}
            {checked && <Check size={16} className="shrink-0" aria-hidden />}
            {entry.entries && <ChevronRight size={15} className="-mr-1 shrink-0 text-ink-2" aria-hidden />}
          </button>
        );
      })}
    </div>
  );
}

interface Shown {
  x: number;
  y: number;
  entries: MenuEntry[];
}
/** The active entry, and the active one beside it. `sub` is null while nothing is open to the side, -1 while nothing there is active. */
interface Path {
  index: number;
  sub: number | null;
}
const START: Path = { index: -1, sub: null };

const isUsable = (entry: MenuEntry | undefined): entry is MenuItemEntry => entry !== undefined && entry !== "line" && !entry.disabled;

/** The next usable entry in a direction, around the end if need be. */
function step(entries: MenuEntry[], from: number, direction: 1 | -1): number {
  for (let count = 1, index = from; count <= entries.length; count++) {
    index = index < 0 && direction < 0 ? entries.length - 1 : (index + direction + entries.length) % entries.length;
    if (isUsable(entries[index])) return index;
  }
  return from;
}

function ContextMenu({ shown, onClose }: { shown: Shown; onClose: () => void }) {
  const root = useRef<HTMLDivElement>(null);
  const [path, setPath] = useState(START);
  const parent = shown.entries[path.index];
  const side = path.sub !== null && isUsable(parent) ? parent.entries : undefined;

  const choose = (entry: MenuItemEntry | undefined, open: Path) => {
    if (entry?.entries) return setPath(open);
    onClose();
    entry?.run?.();
  };
  const onKey = (event: KeyboardEvent) => {
    event.preventDefault();
    event.stopImmediatePropagation();
    const isAside = side !== undefined && path.sub !== null && path.sub >= 0;
    switch (event.key) {
      case "ArrowDown":
      case "ArrowUp": {
        const direction = event.key === "ArrowDown" ? 1 : -1;
        return setPath(isAside ? { ...path, sub: step(side, path.sub ?? -1, direction) } : { index: step(shown.entries, path.index, direction), sub: null });
      }
      case "ArrowRight":
        if (isUsable(parent) && parent.entries && !isAside) setPath({ ...path, sub: step(parent.entries, -1, 1) });
        return;
      case "ArrowLeft":
        return setPath({ ...path, sub: null });
      case "Enter":
      case " ": {
        const entry = isAside ? side[path.sub ?? 0] : parent;
        if (isUsable(entry)) choose(entry, { ...path, sub: entry.entries ? step(entry.entries, -1, 1) : null });
        return;
      }
      case "Escape":
        return side ? setPath({ ...path, sub: null }) : onClose();
    }
  };
  const latest = useRef({ onKey, onClose });
  latest.current = { onKey, onClose };
  useEffect(() => {
    const closing = new AbortController();
    const close = (event: Event) => {
      if (!(event.target instanceof Node && root.current?.contains(event.target))) latest.current.onClose();
    };
    const options = { capture: true, signal: closing.signal };
    for (const type of ["pointerdown", "wheel", "blur", "resize"]) window.addEventListener(type, close, options);
    window.addEventListener("keydown", (event) => latest.current.onKey(event), options);
    return () => closing.abort();
  }, []);

  return (
    // keeps the focus, and with it the selection the menu is about, where it was
    <div ref={root} className="fixed z-50" onMouseDown={(event) => event.preventDefault()} onContextMenu={(event) => event.preventDefault()}>
      <List
        entries={shown.entries}
        active={path.index}
        place={(width, height) => ({ left: shown.x + width + EDGE > window.innerWidth ? shown.x - width : shown.x, top: shown.y + height + EDGE > window.innerHeight ? shown.y - height : shown.y })}
        onActive={(index) => index !== path.index && setPath({ index, sub: -1 })}
        onChoose={(entry, index) => choose(entry, { index, sub: -1 })}
      />
      {side && (
        <List
          key={path.index}
          entries={side}
          active={path.sub}
          place={(width) => {
            const { left = 0, right = 0, top = 0 } = root.current?.querySelector("[data-active]")?.getBoundingClientRect() ?? {};
            return { left: right + width + EDGE > window.innerWidth ? left - width : right + 2, top: top - 7 };
          }}
          onActive={(sub) => setPath({ ...path, sub })}
          onChoose={(entry) => choose(entry, path)}
        />
      )}
    </div>
  );
}

/** Replaces the menu of the web view everywhere. Without entries of its own, an element shows none. */
export function ContextMenuProvider({ children }: { children: ReactNode }) {
  const client = useClient();
  const [shown, setShown] = useState<Shown | null>(null);
  const marked = useRef<HTMLElement>(null);

  const close = useCallback(() => {
    delete marked.current?.dataset.menuOpen;
    marked.current = null;
    setShown(null);
  }, []);
  const show = useCallback(
    (event: Pick<MouseEvent, "target" | "clientX" | "clientY" | "preventDefault">, own: MenuEntry[], element: HTMLElement | null) => {
      event.preventDefault();
      close();
      if (!(event.target instanceof Element)) return;
      const { clientX: x, clientY: y } = event;
      const text = textMenu(client, event.target, x, y);
      const entries = tidy(text.isField ? text.entries : [...text.entries, "line", ...own]);
      if (entries.length === 0) return;
      if (element && !text.isField) {
        element.dataset.menuOpen = "";
        marked.current = element;
      }
      setShown({ x, y, entries });
    },
    [client, close],
  );
  const open = useCallback<OpenMenu>(
    (event, entries) => {
      event.stopPropagation();
      show(event.nativeEvent, entries, event.currentTarget as HTMLElement);
    },
    [show],
  );
  useEffect(() => {
    const onMenu = (event: MouseEvent) => {
      if (!event.defaultPrevented) show(event, [], null);
    };
    window.addEventListener("contextmenu", onMenu);
    return () => window.removeEventListener("contextmenu", onMenu);
  }, [show]);

  return (
    <MenuContext value={open}>
      {children}
      {shown && <ContextMenu key={`${shown.x} ${shown.y}`} shown={shown} onClose={close} />}
    </MenuContext>
  );
}
