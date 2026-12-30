import type { LucideIcon } from "lucide-react";
import { type ButtonHTMLAttributes, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes, useId } from "react";

type ButtonLook = "primary" | "plain" | "danger";

const LOOKS: Record<ButtonLook, string> = {
  primary: "bg-accent text-accent-ink font-semibold hover:bg-accent-hover",
  plain: "bg-field text-ink hover:bg-selected",
  danger: "bg-field text-danger hover:bg-danger hover:text-panel",
};

export function Button({ look = "plain", icon: Icon, className = "", children, ...rest }: { look?: ButtonLook; icon?: LucideIcon } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" className={`inline-flex h-8 shrink-0 items-center justify-center gap-2 rounded-full px-4 whitespace-nowrap transition-colors duration-150 disabled:opacity-50 ${LOOKS[look]} ${className}`} {...rest}>
      {Icon && <Icon size={16} strokeWidth={1.75} aria-hidden />}
      {children}
    </button>
  );
}

type IconLook = "plain" | "dock";

const ICON_LOOKS: Record<IconLook, string> = {
  plain: "size-9 rounded-xl hover:bg-hover",
  dock: "size-10 rounded-full text-accent-ink hover:bg-accent-ink/15 focus-visible:outline-accent-ink",
};

export function IconButton({ icon: Icon, label, keys, look = "plain", active = false, filled = false, className = "", ...rest }: { icon: LucideIcon; label: string; /** The shortcut that does the same. */ keys?: string; look?: IconLook; active?: boolean; filled?: boolean } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button
      type="button"
      data-tip={label}
      data-keys={keys}
      aria-label={label}
      aria-pressed={active || undefined}
      className={`grid shrink-0 place-items-center transition-colors duration-150 disabled:opacity-40 ${ICON_LOOKS[look]} ${look === "dock" ? "" : active ? "bg-selected text-ink" : "text-ink-2 hover:text-ink"} ${className}`}
      {...rest}
    >
      <Icon size={18} strokeWidth={1.75} fill={filled ? "currentColor" : "none"} aria-hidden />
    </button>
  );
}

const FIELD = "h-9 w-full min-w-0 rounded-xl border border-transparent bg-field px-3 text-ink transition-colors duration-150 hover:border-line focus:border-accent focus:outline-none disabled:opacity-50";

export function TextInput({ className = "", ...rest }: InputHTMLAttributes<HTMLInputElement>) {
  return <input className={`${FIELD} ${className}`} spellCheck={false} {...rest} />;
}

export function Select({ className = "", children, ...rest }: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <select className={`${FIELD} [&>option]:bg-panel ${className}`} {...rest}>
      {children}
    </select>
  );
}

/** A field below its name, for forms. */
export function Field({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <label className="block min-w-0">
      <span className="mb-1 block text-sm text-ink-2">{label}</span>
      {children}
      {hint && <span className="mt-1 block text-sm text-ink-2">{hint}</span>}
    </label>
  );
}

export function Switch({ checked, onChange, label }: { checked: boolean; onChange: (checked: boolean) => void; label: string }) {
  return (
    <button type="button" role="switch" aria-checked={checked} aria-label={label} onClick={() => onChange(!checked)} className={`relative h-5 w-9 shrink-0 rounded-full transition-colors duration-150 ${checked ? "bg-accent" : "bg-ink-2/45"}`}>
      <span className={`absolute top-0.5 left-0.5 size-4 rounded-full bg-panel transition-transform duration-150 ${checked ? "translate-x-4" : ""}`} />
    </button>
  );
}

/** One of a few choices, all in sight. */
export function Segments<T extends string>({ value, options, onChange, label }: { value: T; options: readonly (readonly [T, string])[]; onChange: (value: T) => void; label: string }) {
  const name = useId();
  return (
    <div role="radiogroup" aria-label={label} className="flex shrink-0 rounded-full bg-field p-0.5">
      {options.map(([option, text]) => (
        <label key={option} className="flex h-7 items-center rounded-full px-3 text-sm text-ink-2 transition-colors duration-150 hover:text-ink has-checked:bg-panel has-checked:font-semibold has-checked:text-ink has-checked:shadow-sm has-focus-visible:outline-2 has-focus-visible:outline-accent dark:has-checked:bg-selected">
          <input type="radio" name={name} className="sr-only" checked={option === value} onChange={() => onChange(option)} />
          {text}
        </label>
      ))}
    </div>
  );
}

export const COLORS = ["#4a7fd6", "#2f9e8f", "#4f9d55", "#c98a1b", "#d2603a", "#cc4b6c", "#9a5cc6", "#6f7b8c"] as const;

export function ColorPicker({ value, onChange }: { value: string; onChange: (color: string) => void }) {
  const name = useId();
  return (
    <div role="radiogroup" aria-label="Farbe" className="flex flex-wrap gap-1.5">
      {COLORS.map((color) => (
        <label key={color} className="grid size-7 place-items-center rounded-full has-checked:ring-2 has-checked:ring-ink has-focus-visible:ring-2 has-focus-visible:ring-accent">
          <input type="radio" name={name} className="sr-only" checked={color === value} onChange={() => onChange(color)} aria-label={color} />
          <span className="size-5 rounded-full" style={{ background: color }} />
        </label>
      ))}
    </div>
  );
}

export function LabelChip({ name, color }: { name: string; color: string }) {
  return (
    <span className="inline-flex h-5 max-w-40 shrink-0 items-center gap-1.5 rounded-full bg-field px-2 text-xs text-ink">
      <span className="size-2 shrink-0 rounded-full" style={{ background: color }} />
      <span className="truncate">{name}</span>
    </span>
  );
}

export function ErrorNote({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="selectable rounded-xl bg-danger/12 px-3 py-2 text-danger">
      {children}
    </p>
  );
}
