import { Ellipsis, PenLine } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "../../components/controls";
import type { AccountId } from "../../core/bindings/AccountId";
import { useClient } from "../../core/context";
import { type View, isSameView } from "./selection";

export interface Tabs {
  views: { view: View; name: string }[];
  current: View;
  onView: (view: View) => void;
  onMore: () => void;
}

interface HeaderProps {
  title: string;
  /** Which mailbox the title belongs to. */
  scope: string;
  /** The account a new message is written from, when the view belongs to one. */
  composeFrom: AccountId | null;
  /** The nearest folders, for as long as the sidebar does not show them all. */
  tabs: Tabs | null;
  children?: ReactNode;
}

export function ListHeader({ title, scope, composeFrom, tabs, children }: HeaderProps) {
  const client = useClient();
  const tab = "flex h-8.5 min-w-0 items-center rounded-full px-3 max-[1000px]:px-2.5 transition-colors duration-150";
  return (
    <header className="shrink-0 pt-3 pr-5 pb-3 pl-3">
      <div className="flex items-center gap-1.5">
        <div className="min-w-0 flex-1">
          <h2 className="truncate font-display text-[1.875rem] leading-tight font-semibold tracking-tight">{title}</h2>
          <p className="truncate text-ink-2">{scope}</p>
        </div>
        {children}
        <Button look="primary" icon={PenLine} className="h-11 max-[1000px]:w-11 max-[1000px]:px-0" aria-label="Schreiben" data-tip="Neue Nachricht" data-keys="Strg+N" onClick={() => void client.compose({ kind: "new", accountId: composeFrom, to: [] })}>
          <span className="max-[1000px]:hidden">Schreiben</span>
        </Button>
      </div>
      {tabs && (
        <nav aria-label="Ordner" className="mt-3 -ml-2 flex">
          {tabs.views.map(({ view, name }) => {
            const isCurrent = isSameView(view, tabs.current);
            return (
              <button key={name} type="button" aria-current={isCurrent ? "page" : undefined} onClick={() => tabs.onView(view)} className={`${tab} max-[1000px]:nth-4:hidden ${isCurrent ? "bg-selected font-semibold" : "text-ink-2 hover:bg-hover hover:text-ink"}`}>
                <span className="truncate">{name}</span>
              </button>
            );
          })}
          <button type="button" data-tip="Alle Ordner" aria-label="Alle Ordner" onClick={tabs.onMore} className={`${tab} shrink-0 text-ink-2 hover:bg-hover hover:text-ink`}>
            <Ellipsis size={18} aria-hidden />
          </button>
        </nav>
      )}
    </header>
  );
}
