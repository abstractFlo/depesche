import { useQueryClient } from "@tanstack/react-query";
import { Inbox, ListFilter, Paperclip, Reply, SearchX, Star, Trash2 } from "lucide-react";
import { type MouseEvent, type ReactNode, useEffect, useRef } from "react";
import { AccountMark } from "../../components/account-mark";
import { Avatar } from "../../components/avatar";
import { Button, IconButton, LabelChip } from "../../components/controls";
import type { Account } from "../../core/bindings/Account";
import type { AccountId } from "../../core/bindings/AccountId";
import type { ConversationSummary } from "../../core/bindings/ConversationSummary";
import type { Folder } from "../../core/bindings/Folder";
import type { Label } from "../../core/bindings/Label";
import type { Settings } from "../../core/bindings/Settings";
import { useClient } from "../../core/context";
import { displayName, longDate, period, shortDate } from "../../core/text";
import { ListHeader, type Tabs } from "./list-header";
import { DRAG_TYPE, rowKey } from "./selection";

interface RowProps {
  row: ConversationSummary;
  /** Given where a list mixes accounts. */
  account: Account | undefined;
  labels: Label[];
  showRecipients: boolean;
  compact: boolean;
  selected: boolean;
  /** Where the selection moved last. */
  isHead: boolean;
  dragged: () => ConversationSummary[];
  onClick: (event: MouseEvent) => void;
  onMenu: (event: MouseEvent) => void;
  onFlag: () => void;
}

function Row({ row, account, labels, showRecipients, compact, selected, isHead, dragged, onClick, onMenu, onFlag }: RowProps) {
  const element = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (isHead) element.current?.scrollIntoView({ block: "nearest" });
  }, [isHead]);
  const { latest } = row;
  const people = showRecipients ? `An: ${latest.envelope.to.map(displayName).join(", ")}` : row.participants.join(", ") || displayName(latest.envelope.from);
  const rowLabels = labels.filter(({ id }) => row.labelIds.includes(id));
  return (
    <div
      ref={element}
      role="option"
      aria-selected={selected}
      tabIndex={-1}
      draggable
      onDragStart={(event) => {
        event.dataTransfer.setData(DRAG_TYPE, JSON.stringify(dragged().flatMap(({ messageIds }) => messageIds)));
        event.dataTransfer.effectAllowed = "move";
      }}
      onClick={onClick}
      onContextMenu={onMenu}
      className={`group relative focus-visible:outline-none flex scroll-my-10 gap-3.5 pl-5 ${compact ? "items-center py-2" : "py-3"} ${selected ? "joins-stage z-1 rounded-l-panel pr-8" : "mr-3.5 rounded-panel pr-4.5 transition-colors duration-150 hover:bg-hover data-menu-open:bg-selected"}`}
    >
      {/* as high as the avatar, which centres the dot on it */}
      <div className="relative h-fit shrink-0">
        {row.unread && <span aria-hidden className="absolute top-1/2 right-full mr-1.25 size-2.5 -translate-y-1/2 rounded-full bg-unread" />}
        <Avatar person={(showRecipients ? latest.envelope.to[0] : latest.envelope.from) ?? null} look={selected ? "open" : "quiet"} size={compact ? 36 : 50} />
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline gap-2">
          {row.unread && <span className="sr-only">Ungelesen:</span>}
          <span className={`min-w-0 truncate ${row.unread ? "font-bold" : ""}`}>{people}</span>
          {row.messageCount > 1 && <span className="shrink-0 text-xs text-ink-2 tabular-nums">{row.messageCount}</span>}
          {account && <AccountMark account={account} size={18} className="ml-auto self-center" />}
          <time data-tip={longDate(latest.envelope.date)} className={`${account ? "" : "ml-auto"} shrink-0 text-xs tabular-nums ${row.unread ? "font-semibold" : "text-ink-2"}`}>
            {shortDate(latest.envelope.date)}
          </time>
        </div>
        <div className="flex items-center gap-1.5">
          {latest.answered && <Reply size={14} className="shrink-0 text-ink-2" data-tip="Beantwortet" aria-label="beantwortet" />}
          <span className={`min-w-0 flex-1 truncate ${row.unread ? "font-bold" : "text-ink-2"}`}>{latest.envelope.subject || "(kein Betreff)"}</span>
          {row.hasAttachments && <Paperclip size={14} className="shrink-0 text-ink-2" data-tip="Mit Anhang" aria-label="mit Anhang" />}
          <button
            type="button"
            data-tip={row.flagged ? "Stern entfernen" : "Mit Stern markieren"}
            aria-label={row.flagged ? "Stern entfernen" : "Mit Stern markieren"}
            aria-pressed={row.flagged}
            onClick={(event) => {
              event.stopPropagation();
              onFlag();
            }}
            className={`-m-1 shrink-0 p-1 transition-opacity duration-100 ${row.flagged ? "text-star" : "text-ink-2 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"}`}
          >
            <Star size={15} strokeWidth={1.75} fill={row.flagged ? "currentColor" : "none"} aria-hidden />
          </button>
        </div>
        {!compact && <p className="truncate text-sm text-ink-2">{latest.preview}</p>}
        {rowLabels.length > 0 && (
          <div className={`flex flex-wrap items-center gap-1.5 ${compact ? "mt-0.5" : "mt-1.5"}`}>
            {rowLabels.map((label) => (
              <LabelChip key={label.id} name={label.name} color={label.color} />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

function Empty({ icon: Icon, title, children }: { icon: typeof Inbox; title: string; children: ReactNode }) {
  return (
    <div className="grid flex-1 content-center justify-items-center gap-1 p-8 text-center text-ink-2">
      <Icon size={26} strokeWidth={1.5} aria-hidden className="mb-2" />
      <p className="font-semibold text-ink">{title}</p>
      <p className="text-sm">{children}</p>
    </div>
  );
}

interface ListProps {
  title: string;
  scope: string;
  composeFrom: AccountId | null;
  tabs: Tabs | null;
  rows: ConversationSummary[] | undefined;
  /** How many of the rows to draw. */
  shown: number;
  selected: ReadonlySet<number>;
  head: number | null;
  settings: Settings;
  accounts: Account[];
  folders: Folder[];
  labels: Label[];
  mixesAccounts: boolean;
  unreadOnly: boolean;
  isSearch: boolean;
  onUnreadOnly: (on: boolean) => void;
  /** Empties the folder, where that is possible. */
  onClear: (() => void) | null;
  onSelect: (row: ConversationSummary, event: MouseEvent) => void;
  onMenu: (row: ConversationSummary, event: MouseEvent) => void;
  onEnd: () => void;
}

export function ConversationList({ title, scope, composeFrom, tabs, rows, shown, selected, head, settings, accounts, folders, labels, mixesAccounts, unreadOnly, isSearch, onUnreadOnly, onClear, onSelect, onMenu, onEnd }: ListProps) {
  const client = useClient();
  const queries = useQueryClient();
  const sent = new Set(folders.filter(({ role }) => role === "sent").map(({ id }) => id));
  const isSelected = (row: ConversationSummary) => selected.has(rowKey(row, settings.groupConversations));
  let lastPeriod = "";

  return (
    <section aria-label="Nachrichten" className="ml-2 flex w-98 shrink-0 flex-col max-[1340px]:w-88 max-[1000px]:w-82">
      <ListHeader title={title} scope={scope} composeFrom={composeFrom} tabs={tabs}>
        <IconButton icon={ListFilter} label={unreadOnly ? "Alle anzeigen" : "Nur ungelesene anzeigen"} active={unreadOnly} onClick={() => onUnreadOnly(!unreadOnly)} />
      </ListHeader>
      {onClear && rows !== undefined && rows.length > 0 && (
        <div className="shrink-0 px-3 pb-4">
          <Button icon={Trash2} onClick={onClear}>
            {title} leeren
          </Button>
        </div>
      )}
      {rows?.length === 0 ? (
        isSearch ? (
          <Empty icon={SearchX} title="Nichts gefunden">
            Suche nach weniger oder anderen Wörtern. Durchsucht werden Absender, Betreff und Text in diesem Ordner.
          </Empty>
        ) : unreadOnly ? (
          <Empty icon={Inbox} title="Alles gelesen">
            Hier wartet nichts Ungelesenes auf dich.
          </Empty>
        ) : (
          <Empty icon={Inbox} title="Noch leer">
            Neue Nachrichten erscheinen hier von selbst.
          </Empty>
        )
      ) : (
        <div
          role="listbox"
          aria-label={title}
          aria-multiselectable
          tabIndex={0}
          className="min-h-0 flex-1 overflow-y-auto pt-5 pb-6 -mt-3 -ml-2 [scrollbar-width:none] focus-visible:outline-none"
          onScroll={({ currentTarget: { scrollTop, clientHeight, scrollHeight } }) => {
            if (scrollTop + clientHeight > scrollHeight - 400) onEnd();
          }}
        >
          {rows?.slice(0, shown).map((row) => {
            const rowPeriod = period(row.latest.envelope.date);
            // today at the top needs no heading
            const heading = rowPeriod !== lastPeriod && !(lastPeriod === "" && rowPeriod === "Heute");
            lastPeriod = rowPeriod;
            return (
              <div key={rowKey(row, settings.groupConversations)} role="presentation">
                {heading && <h3 className="sticky -top-5 z-2 bg-canvas pr-3.5 pl-5.5 pt-3 pb-2 text-sm text-ink-2">{rowPeriod}</h3>}
                <Row
                  row={row}
                  account={mixesAccounts ? accounts.find(({ id }) => id === row.latest.accountId) : undefined}
                  labels={labels}
                  showRecipients={sent.has(row.latest.folderId)}
                  compact={settings.density === "compact"}
                  selected={isSelected(row)}
                  isHead={rowKey(row, settings.groupConversations) === head}
                  dragged={() => (isSelected(row) ? rows.filter(isSelected) : [row])}
                  onClick={(event) => onSelect(row, event)}
                  onMenu={(event) => onMenu(row, event)}
                  onFlag={() => void client.setFlagged(row.flagged ? row.messageIds : [row.latest.id], !row.flagged).then(() => queries.invalidateQueries({ queryKey: ["conversations"] }))}
                />
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
