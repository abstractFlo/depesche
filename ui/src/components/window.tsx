import { Copy, Minus, X } from "lucide-react";
import { type ReactNode, useEffect } from "react";
import { useFrame } from "../core/context";

function Controls() {
  const frame = useFrame();
  const button = "grid h-full w-11 place-items-center text-ink-2 transition-colors duration-150";
  return (
    <div className="flex h-full shrink-0">
      <button type="button" data-tip="Minimieren" aria-label="Minimieren" className={`${button} hover:bg-hover hover:text-ink`} onClick={() => void frame.minimize()}>
        <Minus size={16} strokeWidth={1.5} aria-hidden />
      </button>
      <button type="button" data-tip="Maximieren" aria-label="Maximieren" className={`${button} hover:bg-hover hover:text-ink`} onClick={() => void frame.toggleMaximize()}>
        <Copy size={13} strokeWidth={1.5} className="-scale-x-100" aria-hidden />
      </button>
      <button type="button" data-tip="Schließen" aria-label="Schließen" className={`${button} hover:bg-[#c42b1c] hover:text-white`} onClick={() => void frame.close()}>
        <X size={17} strokeWidth={1.5} aria-hidden />
      </button>
    </div>
  );
}

/** A whole window: the bar to move it by, a title or more, and the content below. */
export function WindowLayout({ bar, children }: { bar: ReactNode; children: ReactNode }) {
  const frame = useFrame();
  // windows open hidden, so that nobody sees an empty one
  useEffect(() => void frame.show(), [frame]);
  return (
    <div className="flex h-full flex-col">
      <header data-tauri-drag-region className="flex h-13 shrink-0 items-center gap-1 pl-6">
        {typeof bar === "string" ? (
          <h1 data-tauri-drag-region className="flex-1 truncate font-display text-lg font-semibold">
            {bar}
          </h1>
        ) : (
          bar
        )}
        <div className="h-9 self-start">
          <Controls />
        </div>
      </header>
      <div className="relative flex min-h-0 flex-1 pr-3 pb-3">{children}</div>
    </div>
  );
}

/** The large surface for what is open. */
export function Stage({ className = "", children, ...rest }: { className?: string; children: ReactNode; "aria-label"?: string }) {
  return (
    <section className={`@container relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-stage bg-stage ${className}`} {...rest}>
      {children}
    </section>
  );
}
