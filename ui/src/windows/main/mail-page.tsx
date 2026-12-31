import { useQueryClient } from "@tanstack/react-query";
import { MailPlus, Moon, PanelLeft, RefreshCw, Search, Sun, X } from "lucide-react";
import { type MouseEvent, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { Button, ErrorNote, IconButton } from "../../components/controls";
import { useContextMenu } from "../../components/context-menu";
import { Logo } from "../../components/logo";
import { useNotices } from "../../components/notices";
import { Stage, WindowLayout } from "../../components/window";
import type { ComposeRequest } from "../../core/bindings/ComposeRequest";
import type { ConversationSummary } from "../../core/bindings/ConversationSummary";
import type { MailView } from "../../core/bindings/MailView";
import type { MessageId } from "../../core/bindings/MessageId";
import type { Settings } from "../../core/bindings/Settings";
import type { Folder } from "../../core/bindings/Folder";
import type { FolderRole } from "../../core/bindings/FolderRole";
import { useClient } from "../../core/context";
import { useMedia } from "../../core/media";
import { useAccounts, useConversations, useLabels, useNavigation } from "../../core/queries";
import { errorText, folderName } from "../../core/text";
import { useTheme } from "../../core/theme";
import { canBeCleared, useClearFolder, useMailActions } from "./actions";
import { ConversationList } from "./conversation-list";
import { DeleteFolderDialog } from "./delete-folder-dialog";
import { DraftList } from "./draft-list";
import type { Tabs } from "./list-header";
import { useConversationMenu } from "./menus";
import { ACCOUNTS, MAIL, useOpenPage } from "./pages";
import { Reader } from "./reader";
import { EVERYTHING, type View, accountOf, isSameView, rowKey, viewScope, viewTitle } from "./selection";
import { useShortcuts } from "./shortcuts";
import { Rail, Sidebar } from "./sidebar";

const PAGE = 100;
const INBOX: MailView = { kind: "inbox" };
const TAB_ROLES: FolderRole[] = ["inbox", "sent", "drafts", "archive"];
const SIDEBAR_KEY = "sidebar-closed";

function Welcome() {
  const openPage = useOpenPage();
  return (
    <Stage className="ml-3">
      <div className="grid flex-1 content-center justify-items-center p-8 text-center">
        <MailPlus size={34} strokeWidth={1.4} aria-hidden />
        <h2 className="mt-4 font-display text-[1.875rem] leading-tight font-semibold tracking-tight">Verbinde dein erstes Postfach</h2>
        <p className="mt-1.5 max-w-sm text-ink-2">Deine Nachrichten werden auf diesem Computer gespeichert und bleiben auch ohne Internet lesbar. Das Passwort verwahrt Windows.</p>
        <Button look="primary" className="mt-6 h-11 px-5" onClick={() => openPage({ kind: "account", id: null, back: MAIL })}>
          Konto hinzufügen
        </Button>
      </div>
    </Stage>
  );
}

export function MailPage({ settings }: { settings: Settings }) {
  const client = useClient();
  const { data: accounts } = useAccounts();
  const { data: labels = [] } = useLabels();
  const { data: navigation, error } = useNavigation();
  const [view, setView] = useState<View>(INBOX);
  const [search, setSearch] = useState("");
  const [unreadOnly, setUnreadOnly] = useState(false);
  /** How many rows the list draws, and how many are loaded: all of them once all are selected. */
  const [shown, setShown] = useState(PAGE);
  const [loadsAll, setLoadsAll] = useState(false);
  const [selected, setSelected] = useState<ReadonlySet<number>>(new Set());
  /** The row the selection starts from, the one it reaches to, and the message whose conversation is open. */
  const [current, setCurrent] = useState<{ key: number; head: number; anchor: MessageId } | null>(null);
  const theme = useTheme();
  const { attempt } = useNotices();
  const openPage = useOpenPage();
  const queries = useQueryClient();
  // a narrow window has no room for all folders: there they lie above the list until one is chosen
  const isNarrow = useMedia("(max-width: 1179px)");
  const [isSidebarClosed, setIsSidebarClosed] = useState(() => localStorage.getItem(SIDEBAR_KEY) !== null);
  const [isPeeking, setIsPeeking] = useState(false);
  const [folderToDelete, setFolderToDelete] = useState<Folder | null>(null);
  const showsSidebar = isNarrow ? isPeeking : !isSidebarClosed;
  const toggleSidebar = () => {
    if (isNarrow) return setIsPeeking(!isPeeking);
    if (isSidebarClosed) localStorage.removeItem(SIDEBAR_KEY);
    else localStorage.setItem(SIDEBAR_KEY, "1");
    setIsSidebarClosed(!isSidebarClosed);
  };
  const searchField = useRef<HTMLInputElement>(null);

  const grouped = settings.groupConversations;
  const mailView = view.kind === "drafts" ? INBOX : view;
  const query = { view: mailView, search: useDeferredValue(search), unreadOnly, limit: loadsAll ? EVERYTHING : shown };
  const { data: rows, isPlaceholderData } = useConversations(query);
  const selectedRows = useMemo(() => rows?.filter((row) => selected.has(rowKey(row, grouped))) ?? [], [rows, selected, grouped]);

  const choose = (row: ConversationSummary | undefined) => {
    setSelected(new Set(row ? [rowKey(row, grouped)] : []));
    setCurrent(row ? { key: rowKey(row, grouped), head: rowKey(row, grouped), anchor: row.latest.id } : null);
  };
  const open = (next: View) => {
    setIsPeeking(false);
    if (isSameView(next, view)) return;
    setView(next);
    setShown(PAGE);
    setLoadsAll(false);
    setSearch("");
    choose(undefined);
  };
  /** Selects from the row the selection starts at to this one. */
  const selectTo = (index: number) => {
    const row = rows?.[index];
    if (!rows || !row) return;
    if (!current) return choose(row);
    const start = Math.max(indexOf(current.key), 0);
    setSelected(new Set(rows.slice(Math.min(start, index), Math.max(start, index) + 1).map((other) => rowKey(other, grouped))));
    setCurrent({ ...current, head: rowKey(row, grouped) });
  };
  const indexOf = (key: number | undefined) => rows?.findIndex((row) => rowKey(row, grouped) === key) ?? -1;
  const latestQuery = useRef("");
  latestQuery.current = JSON.stringify([query.view, query.search, query.unreadOnly]);
  const selectAll = async () => {
    const asked = latestQuery.current;
    const everything = { ...query, limit: EVERYTHING };
    await attempt(async () => {
      const all = await queries.fetchQuery({ queryKey: ["conversations", everything], queryFn: () => client.conversations(everything) });
      // another folder may have been opened meanwhile
      if (latestQuery.current !== asked) return;
      setLoadsAll(true);
      setSelected(new Set(all.map((row) => rowKey(row, grouped))));
    });
  };
  // the open folder was deleted, here or elsewhere
  const isGone = view.kind === "folder" && navigation !== undefined && !navigation.folders.some(({ id }) => id === view.id);
  useEffect(() => {
    if (isGone) open(INBOX);
  });
  const select = (row: ConversationSummary, event: MouseEvent) => {
    const key = rowKey(row, grouped);
    if (event.shiftKey && current && rows) {
      selectTo(rows.indexOf(row));
    } else if (event.ctrlKey) {
      const next = new Set(selected);
      if (!next.delete(key)) next.add(key);
      setSelected(next);
      if (next.size === 1) choose(rows?.find((other) => next.has(rowKey(other, grouped))));
    } else {
      choose(row);
    }
  };
  /** The next row takes over when the selected ones go. */
  const selectNext = (gone: MessageId[]) => {
    const goneIds = new Set(gone);
    const leaves = (row: ConversationSummary) => row.messageIds.some((id) => goneIds.has(id));
    if (!selectedRows.some(leaves)) return;
    const last = rows?.findLastIndex(leaves) ?? -1;
    choose(rows?.slice(last + 1).find((row) => !leaves(row)) ?? rows?.slice(0, last).findLast((row) => !leaves(row)));
  };
  const actionsFor = useMailActions(navigation?.folders ?? [], selectNext);
  const actions = actionsFor(selectedRows);
  const openMenu = useContextMenu();
  const conversationMenu = useConversationMenu(navigation?.folders ?? [], labels, () => void selectAll());
  /** A right click means the whole selection when it hits one of it, and otherwise only its row, without opening that. */
  const openRowMenu = (row: ConversationSummary, event: MouseEvent) => {
    const targets = selected.has(rowKey(row, grouped)) ? selectedRows : [row];
    openMenu(event, conversationMenu(targets, actionsFor(targets)));
  };

  const step = (direction: 1 | -1) => {
    if (!rows?.length) return;
    const index = indexOf(current?.head);
    choose(rows[index < 0 ? 0 : Math.min(Math.max(index + direction, 0), rows.length - 1)]);
  };
  const folders = navigation?.folders ?? [];
  const clearFolder = useClearFolder((folder) => {
    if (view.kind === "folder" && view.id === folder.id) choose(undefined);
  });
  const clearable = folders.find((folder) => view.kind === "folder" && folder.id === view.id && canBeCleared(folder));
  const newest = selectedRows[0]?.latest.id;
  const hasList = view.kind !== "drafts";
  /** What acts on the list does nothing while the drafts are shown. */
  const inList = (run: () => void) => () => {
    if (hasList) run();
  };
  const answer = (request: (messageId: MessageId) => ComposeRequest) => inList(() => newest && void attempt(() => client.compose(request(newest))));
  const extend = (direction: 1 | -1) => inList(() => selectTo(indexOf(current?.head) + direction));
  useShortcuts({
    next: inList(() => step(1)),
    previous: inList(() => step(-1)),
    extendDown: extend(1),
    extendUp: extend(-1),
    selectAll: inList(() => void selectAll()),
    clear: () => {
      if (isPeeking) setIsPeeking(false);
      else choose(selected.size > 1 ? rows?.[indexOf(current?.key)] : undefined);
    },
    archive: inList(actions.archive),
    remove: inList(actions.remove),
    toggleSeen: inList(actions.toggleSeen),
    toggleFlagged: inList(actions.toggleFlagged),
    compose: () => void attempt(() => client.compose({ kind: "new", accountId: accountOf(view, folders), to: [] })),
    reply: answer((messageId) => ({ kind: "reply", messageId, everyone: false })),
    replyAll: answer((messageId) => ({ kind: "reply", messageId, everyone: true })),
    forward: answer((messageId) => ({ kind: "forward", messageId })),
    search: () => searchField.current?.select(),
    refresh: () => void attempt(() => client.refresh()),
    toggleSidebar,
    settings: () => openPage(ACCOUNTS),
    help: () => openPage({ kind: "settings", section: "shortcuts" }),
  });

  const bar = (
    <>
      <div data-tauri-drag-region className={`flex shrink-0 items-center gap-2 font-display text-lg font-semibold ${showsSidebar && !isNarrow ? "w-60" : "w-14"}`}>
        <IconButton icon={PanelLeft} label={showsSidebar ? "Ordner einklappen" : "Ordner ausklappen"} keys="Strg+B" aria-expanded={showsSidebar} onClick={toggleSidebar} />
        {showsSidebar && !isNarrow && (
          <>
            <Logo />
            Depesche
          </>
        )}
      </div>
      <label className="flex h-9.5 w-full max-w-97 items-center gap-2.5 rounded-xl bg-field px-3.5 focus-within:outline-2 focus-within:outline-accent">
        <Search size={16} strokeWidth={1.75} className="shrink-0 text-ink-2" aria-hidden />
        <input ref={searchField} value={search} disabled={view.kind === "drafts"} onChange={(event) => setSearch(event.target.value)} onKeyDown={(event) => event.key === "Escape" && (setSearch(""), event.currentTarget.blur())} placeholder={`In „${viewTitle(mailView, folders, labels)}“ suchen`} aria-label="Suchen" spellCheck={false} className="min-w-0 flex-1 bg-transparent focus-visible:outline-none" />
        {search && (
          <button type="button" data-tip="Suche leeren" aria-label="Suche leeren" onClick={() => setSearch("")} className="text-ink-2 hover:text-ink">
            <X size={16} aria-hidden />
          </button>
        )}
      </label>
      <span data-tauri-drag-region className="flex-1 self-stretch" />
      <IconButton icon={RefreshCw} label="Jetzt abrufen" keys="F5" onClick={() => void client.refresh()} />
      <IconButton icon={theme === "dark" ? Sun : Moon} label={theme === "dark" ? "Zum hellen Design" : "Zum dunklen Design"} onClick={() => void attempt(() => client.saveSettings({ ...settings, theme: theme === "dark" ? "light" : "dark" }))} />
    </>
  );

  if (error) {
    return (
      <WindowLayout bar="Depesche">
        <Stage className="ml-3 p-6">
          <ErrorNote>{errorText(error)}</ErrorNote>
        </Stage>
      </WindowLayout>
    );
  }
  if (!accounts || !navigation) return null;
  if (accounts.length === 0) {
    return (
      <WindowLayout bar="Depesche">
        <Welcome />
      </WindowLayout>
    );
  }
  const accountId = accountOf(view, folders);
  const tabs: Tabs | null =
    showsSidebar && !isNarrow
      ? null
      : {
          current: view,
          onView: open,
          onMore: toggleSidebar,
          views:
            accountId === null
              ? ([INBOX, { kind: "flagged" }, { kind: "drafts" }] satisfies View[]).map((tab) => ({ view: tab, name: viewTitle(tab, folders, labels) }))
              : TAB_ROLES.flatMap((role) => folders.filter((folder) => folder.accountId === accountId && folder.role === role)).map((folder) => ({ view: { kind: "folder", id: folder.id }, name: folderName(folder) })),
        };
  const sidebar = <Sidebar accounts={accounts} labels={labels} navigation={navigation} view={view} onView={open} onMove={actions.move} onDeleteFolder={setFolderToDelete} onClearFolder={(folder) => void clearFolder(folder)} />;
  return (
    <WindowLayout bar={bar}>
      {showsSidebar && !isNarrow ? sidebar : <Rail accounts={accounts} navigation={navigation} view={view} onView={open} />}
      {folderToDelete && <DeleteFolderDialog folder={folderToDelete} folders={folders} onClose={() => setFolderToDelete(null)} />}
      {isPeeking && isNarrow && (
        <>
          <button type="button" aria-label="Ordner schließen" className="absolute inset-0 z-3" onClick={() => setIsPeeking(false)} />
          <div className="absolute inset-y-0 left-0 z-4 flex rounded-r-stage bg-canvas shadow-[0_18px_60px_-10px_oklch(0.1_0.01_260/0.5)]">{sidebar}</div>
        </>
      )}
      {view.kind === "drafts" ? (
        <DraftList tabs={tabs} />
      ) : (
        <>
          <ConversationList
            title={viewTitle(view, folders, labels)}
            scope={viewScope(view, folders, accounts)}
            composeFrom={accountId}
            tabs={tabs}
            rows={isPlaceholderData && shown === PAGE && !loadsAll && search === "" ? undefined : rows}
            shown={shown}
            selected={selected}
            head={current?.head ?? null}
            settings={settings}
            accounts={accounts}
            folders={folders}
            labels={labels}
            mixesAccounts={view.kind !== "folder" && accounts.length > 1}
            unreadOnly={unreadOnly}
            isSearch={search !== ""}
            onUnreadOnly={setUnreadOnly}
            onClear={clearable ? () => void clearFolder(clearable) : null}
            onSelect={select}
            onMenu={openRowMenu}
            onEnd={() => rows && rows.length >= shown && setShown(shown + PAGE)}
          />
          <Reader anchor={current?.anchor ?? null} selectedCount={selectedRows.length} settings={settings} accounts={accounts} folders={folders} labels={labels} actions={actions} />
        </>
      )}
    </WindowLayout>
  );
}
