import type { ReactNode } from "react";

/** A setting: what it does on the left, its control on the right. */
export function SettingRow({ name, hint, children }: { name: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex min-h-15 items-center justify-between gap-8 border-t border-line py-3 first-of-type:border-t-0">
      <div className="min-w-0">
        <p>{name}</p>
        {hint && <p className="max-w-[52ch] text-sm text-ink-2">{hint}</p>}
      </div>
      {children}
    </div>
  );
}
