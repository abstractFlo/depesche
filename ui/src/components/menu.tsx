import { type LucideIcon, Check } from "lucide-react";
import { type ReactNode, useId, useRef } from "react";
import { IconButton } from "./controls";

const GAP = 12;

/** A button that opens a list above everything else. The browser closes it on Escape and on a click elsewhere. */
export function Menu({ icon, label, look, children }: { icon: LucideIcon; label: string; look?: "plain" | "dock"; children: (close: () => void) => ReactNode }) {
  const id = useId();
  const list = useRef<HTMLDivElement>(null);
  const place = (button: HTMLElement) => {
    const { left, top, bottom } = button.getBoundingClientRect();
    const menu = list.current;
    if (!menu) return;
    menu.style.left = `${Math.min(left, window.innerWidth - 268)}px`;
    const opensUpwards = top > window.innerHeight / 2;
    menu.style.top = opensUpwards ? "auto" : `${bottom + GAP}px`;
    menu.style.bottom = opensUpwards ? `${window.innerHeight - top + GAP}px` : "auto";
    menu.style.maxHeight = `${(opensUpwards ? top : window.innerHeight - bottom) - 2 * GAP}px`;
  };
  return (
    <>
      <IconButton icon={icon} label={label} look={look} popoverTarget={id} onClick={(event) => place(event.currentTarget)} />
      <div ref={list} id={id} popover="auto" className="fixed inset-auto m-0 w-64 overflow-y-auto rounded-panel border border-line bg-panel p-2 text-ink shadow-panel">
        {children(() => list.current?.hidePopover())}
      </div>
    </>
  );
}

export function MenuItem({ checked, onSelect, children, depth = 0 }: { checked?: boolean; onSelect: () => void; children: ReactNode; depth?: number }) {
  return (
    <button type="button" onClick={onSelect} className="flex h-8 w-full items-center gap-2 rounded-xl px-2 text-left hover:bg-hover" style={{ paddingLeft: 8 + depth * 14 }}>
      <span className="flex min-w-0 flex-1 items-center gap-2 truncate">{children}</span>
      {checked && <Check size={16} className="shrink-0 text-accent" aria-label="ausgewählt" />}
    </button>
  );
}

export function MenuHeading({ children }: { children: ReactNode }) {
  return <p className="px-2 pt-2 pb-1 text-sm text-ink-2">{children}</p>;
}
