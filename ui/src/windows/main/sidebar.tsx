import { Archive, ChevronDown, CircleAlert, CircleArrowUp, CloudOff, FileText, Folder as FolderIcon, Inbox, Layers, type LucideIcon, Mails, OctagonAlert, PenLine, Plus, RefreshCw, Send, Settings as SettingsIcon, Star, Tag, Trash2 } from "lucide-react";
import { type DragEvent, type MouseEvent, type ReactNode, useState } from "react";
import { AccountMark, initialOf } from "../../components/account-mark";
import { useContextMenu } from "../../components/context-menu";
import { Button, IconButton } from "../../components/controls";
import type { Account } from "../../core/bindings/Account";
import type { FolderId } from "../../core/bindings/FolderId";
import type { FolderRole } from "../../core/bindings/FolderRole";
import type { Folder } from "../../core/bindings/Folder";
import type { Label } from "../../core/bindings/Label";
import type { MessageId } from "../../core/bindings/MessageId";
import type { Navigation } from "../../core/bindings/Navigation";
import type { SyncState } from "../../core/bindings/SyncState";
import { useSyncStates, useUpdate } from "../../core/queries";
import { errorText, folderName } from "../../core/text";
import { useNavigationMenus } from "./menus";
import { ACCOUNTS, MAIL, UPDATES, useOpenPage } from "./pages";
import { DRAG_TYPE, type View, accountOf, isSameView } from "./selection";

const ROLE_ICONS: Record<FolderRole, LucideIcon> = { inbox: Inbox, drafts: FileText, sent: Send, archive: Archive, junk: OctagonAlert, trash: Trash2, all: Mails, other: FolderIcon };

interface EntryProps {
  icon: ReactNode;
  name: string;
  count: number;
  strong?: boolean;
  active: boolean;
  depth?: number;
  onOpen: () => void;
  onMenu: (event: MouseEvent) => void;
  onDropMessages?: (ids: MessageId[]) => void;
}

function Entry({ icon, name, count, strong = false, active, depth = 0, onOpen, onMenu, onDropMessages }: EntryProps) {
  const [isTarget, setIsTarget] = useState(false);
  const accepts = (event: DragEvent) => onDropMessages && event.dataTransfer.types.includes(DRAG_TYPE);
  return (
    <button
      type="button"
      aria-current={active ? "page" : undefined}
      onClick={onOpen}
      onContextMenu={onMenu}
      onDragOver={(event) => {
        if (!accepts(event)) return;
        event.preventDefault();
        setIsTarget(true);
      }}
      onDragLeave={() => setIsTarget(false)}
      onDrop={(event) => {
        setIsTarget(false);
        if (accepts(event)) onDropMessages?.(JSON.parse(event.dataTransfer.getData(DRAG_TYPE)));
      }}
      className={`flex h-8 w-full items-center gap-3 rounded-xl pr-3 text-left transition-colors duration-150 ${active ? "bg-selected font-semibold text-ink" : "text-ink-2 hover:bg-hover hover:text-ink data-menu-open:bg-hover data-menu-open:text-ink"} ${isTarget ? "ring-2 ring-accent" : ""}`}
      style={{ paddingLeft: 14 + depth * 20 }}
    >
      <span className="grid size-4.5 shrink-0 place-items-center">{icon}</span>
      <span className="min-w-0 flex-1 truncate">{name}</span>
      {count > 0 && <span className={`text-sm tabular-nums ${strong ? "font-semibold text-ink" : ""}`}>{count.toLocaleString("de")}</span>}
    </button>
  );
}

const icon = (Icon: LucideIcon) => <Icon size={17} strokeWidth={1.75} aria-hidden />;

function AccountState({ state, onFix }: { state: SyncState | undefined; onFix: () => void }) {
  switch (state?.kind) {
    case "syncing":
      return <RefreshCw size={14} className="shrink-0 animate-spin text-ink-2" data-tip="Wird abgeglichen" aria-label="wird abgeglichen" />;
    case "offline":
      return (
        <span data-tip={errorText(state.error)} className="shrink-0 text-ink-2">
          <CloudOff size={15} aria-label="offline" />
        </span>
      );
    case "failed":
      return (
        <button type="button" data-tip={errorText(state.error)} aria-label="Konto reparieren" onClick={onFix} className="shrink-0 text-danger">
          <CircleAlert size={16} aria-hidden />
        </button>
      );
    default:
      return null;
  }
}

interface GroupProps {
  account: Account;
  unread: number;
  state: SyncState | undefined;
  onMenu: (event: MouseEvent) => void;
  children: ReactNode;
}

function AccountGroup({ account, unread, state, onMenu, children }: GroupProps) {
  const openPage = useOpenPage();
  const storageKey = `closed-account-${account.id}`;
  const [isOpen, setIsOpen] = useState(() => localStorage.getItem(storageKey) === null);
  const toggle = () => {
    if (isOpen) localStorage.setItem(storageKey, "1");
    else localStorage.removeItem(storageKey);
    setIsOpen(!isOpen);
  };
  return (
    <section aria-label={account.label} className="mt-2.5">
      <div className="flex items-center gap-2 pr-2">
        <button type="button" aria-expanded={isOpen} onClick={toggle} onContextMenu={onMenu} className="flex h-12 min-w-0 flex-1 items-center gap-3 rounded-2xl pr-2.5 pl-1.5 text-left transition-colors duration-150 hover:bg-hover data-menu-open:bg-hover">
          <AccountMark account={account} size={36} />
          <span className="min-w-0 flex-1 leading-tight">
            <span className="block truncate font-semibold">{account.label}</span>
            <span className="block truncate text-xs text-ink-2">{account.address}</span>
          </span>
          {!isOpen && unread > 0 && <span className="text-sm font-semibold tabular-nums">{unread}</span>}
          <ChevronDown size={16} aria-hidden className={`shrink-0 text-ink-2 transition-transform duration-150 ${isOpen ? "" : "-rotate-90"}`} />
        </button>
        <AccountState state={state} onFix={() => openPage({ kind: "account", id: account.id, back: MAIL })} />
      </div>
      {isOpen && <div className="mt-1 grid gap-px">{children}</div>}
    </section>
  );
}

interface SidebarProps {
  accounts: Account[];
  labels: Label[];
  navigation: Navigation;
  view: View;
  onView: (view: View) => void;
  onMove: (ids: MessageId[], folder: FolderId) => void;
  onDeleteFolder: (folder: Folder) => void;
  onClearFolder: (folder: Folder) => void;
}

/** Every folder of every account. */
export function Sidebar({ accounts, labels, navigation, view, onView, onMove, onDeleteFolder, onClearFolder }: SidebarProps) {
  const openPage = useOpenPage();
  const states = useSyncStates();
  const { data: update } = useUpdate();
  const openMenu = useContextMenu();
  const menus = useNavigationMenus(navigation.folders, onDeleteFolder, onClearFolder);
  const entry = (target: View, unread: number) => ({ active: isSameView(view, target), onOpen: () => onView(target), onMenu: (event: MouseEvent) => openMenu(event, menus.view(target, unread)) });
  const unreadOf = (label: Label) => navigation.labelUnread.find(([id]) => id === label.id)?.[1] ?? 0;

  return (
    <div className="flex min-h-0 w-68 shrink-0 flex-col">
      <nav aria-label="Postfächer" className="min-h-0 flex-1 overflow-y-auto pt-3 pr-2.5 pb-8 pl-3.5 mask-[linear-gradient(#000_calc(100%-28px),transparent)] [scrollbar-width:none]">
        <div className="grid gap-px">
          <Entry icon={icon(Inbox)} name="Alle Posteingänge" count={navigation.inboxUnread} strong {...entry({ kind: "inbox" }, navigation.inboxUnread)} />
          <Entry icon={icon(Star)} name="Markiert" count={navigation.flagged} {...entry({ kind: "flagged" }, navigation.flagged)} />
          <Entry icon={icon(PenLine)} name="Entwürfe" count={navigation.drafts} {...entry({ kind: "drafts" }, 0)} />
        </div>

        {accounts.map((account) => (
          <AccountGroup key={account.id} account={account} unread={inboxOf(account, navigation)?.unread ?? 0} state={states.get(account.id)} onMenu={(event) => openMenu(event, menus.account(account))}>
            {navigation.folders
              .filter(({ accountId }) => accountId === account.id)
              .map((folder) => (
                <Entry
                  key={folder.id}
                  icon={icon(ROLE_ICONS[folder.role])}
                  name={folderName(folder)}
                  count={folder.role === "trash" || folder.role === "sent" ? 0 : folder.unread}
                  strong={folder.role === "inbox"}
                  depth={folder.depth}
                  {...entry({ kind: "folder", id: folder.id }, folder.unread)}
                  onDropMessages={(ids) => onMove(ids, folder.id)}
                />
              ))}
          </AccountGroup>
        ))}

        <section aria-label="Labels" className="mt-3">
          <div className="flex h-9 items-center justify-between pl-3.5">
            <h2 className="font-semibold">Labels</h2>
            <IconButton icon={Plus} label="Labels verwalten" onClick={() => openPage({ kind: "settings", section: "labels" })} />
          </div>
          {labels.map((label) => (
            <Entry key={label.id} icon={<Tag size={16} strokeWidth={1.75} aria-hidden style={{ color: label.color }} />} name={label.name} count={unreadOf(label)} {...entry({ kind: "label", id: label.id }, unreadOf(label))} />
          ))}
        </section>
      </nav>
      <div className="flex items-center gap-1 pr-2.5 pb-1 pl-3.5">
        <IconButton icon={SettingsIcon} label="Einstellungen" keys="Strg+," onClick={() => openPage(ACCOUNTS)} />
        <IconButton icon={Plus} label="Konto hinzufügen" onClick={() => openPage({ kind: "account", id: null, back: MAIL })} />
        {update && (
          <Button look="primary" icon={CircleArrowUp} className="ml-auto" data-tip={`Version ${update.version} ist da`} onClick={() => openPage(UPDATES)}>
            Update
          </Button>
        )}
      </div>
    </div>
  );
}

const inboxOf = (account: Account, navigation: Navigation) => navigation.folders.find(({ accountId, role }) => accountId === account.id && role === "inbox");

function RailButton({ label, color, isCurrent, unread, failed, onOpen, onMenu, children }: { label: string; color?: string; isCurrent: boolean; unread: number; failed: boolean; onOpen: () => void; onMenu: (event: MouseEvent) => void; children: ReactNode }) {
  const notes = [label, unread > 0 && `${unread} ungelesen`, failed && "Verbindung gestört"].filter(Boolean).join(", ");
  return (
    <button type="button" data-tip={notes} aria-label={notes} aria-current={isCurrent ? "page" : undefined} onClick={onOpen} onContextMenu={onMenu} style={{ background: color }} className={`relative grid size-13 shrink-0 place-items-center font-display text-xl font-semibold transition-[border-radius,background-color] duration-300 ease-out ${isCurrent ? "rounded-[50%] ring-2 ring-ink ring-offset-2 ring-offset-canvas" : "rounded-[34%]"} ${color ? "text-white" : isCurrent ? "bg-accent text-accent-ink" : "bg-field text-ink-2 hover:text-ink"}`}>
      {children}
      {(failed || unread > 0) && (
        <span className={`absolute -top-1.5 -right-1.5 grid h-5.5 min-w-5.5 place-items-center rounded-full border-2 border-canvas px-1 font-sans text-[0.6875rem] ${failed ? "bg-danger text-canvas" : "bg-accent text-accent-ink"}`}>{failed ? "!" : unread > 99 ? "99+" : unread}</span>
      )}
    </button>
  );
}

/** The sidebar at its narrowest: one button for each account, which opens its inbox. */
export function Rail({ accounts, navigation, view, onView }: Pick<SidebarProps, "accounts" | "navigation" | "view" | "onView">) {
  const openPage = useOpenPage();
  const states = useSyncStates();
  const { data: update } = useUpdate();
  const openMenu = useContextMenu();
  const menus = useNavigationMenus(navigation.folders);
  const currentAccount = accountOf(view, navigation.folders);
  return (
    <div className="flex min-h-0 w-21 shrink-0 flex-col items-center">
      <nav aria-label="Postfächer" className="flex min-h-0 flex-1 flex-col items-center gap-3.5 self-stretch overflow-y-auto pt-2.5 [scrollbar-width:none]">
        <RailButton label="Alle Postfächer" isCurrent={currentAccount === null} unread={0} failed={false} onOpen={() => onView({ kind: "inbox" })} onMenu={(event) => openMenu(event, menus.view({ kind: "inbox" }, navigation.inboxUnread))}>
          <Layers size={21} strokeWidth={1.75} aria-hidden />
        </RailButton>
        {accounts.map((account) => {
          const inbox = inboxOf(account, navigation);
          const failed = states.get(account.id)?.kind === "failed";
          return (
            <RailButton
              key={account.id}
              label={account.label}
              color={account.color}
              isCurrent={account.id === currentAccount}
              unread={inbox?.unread ?? 0}
              failed={failed}
              onOpen={() => (inbox ? onView({ kind: "folder", id: inbox.id }) : openPage({ kind: "account", id: account.id, back: MAIL }))}
              onMenu={(event) => openMenu(event, menus.account(account))}
            >
              {initialOf(account)}
            </RailButton>
          );
        })}
      </nav>
      {update && <IconButton icon={CircleArrowUp} label={`Update: Version ${update.version} ist da`} active onClick={() => openPage(UPDATES)} />}
      <IconButton icon={SettingsIcon} label="Einstellungen" keys="Strg+," className="mt-1 mb-1" onClick={() => openPage(ACCOUNTS)} />
    </div>
  );
}
